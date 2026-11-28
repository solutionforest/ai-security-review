use super::*;
use serde_json::Value;
use skills::CATALOG;

fn owasp_pack() -> &'static SkillPack {
    CATALOG.iter().find(|pack| pack.id == "owasp").unwrap()
}

fn secrets_pack() -> &'static SkillPack {
    CATALOG.iter().find(|pack| pack.id == "secrets").unwrap()
}

fn completion(review: &Value, finish_reason: &str) -> Vec<u8> {
    serde_json::to_vec(&json!({
        "choices": [{
            "finish_reason": finish_reason,
            "message": {"content": review.to_string()}
        }]
    }))
    .unwrap()
}

fn fixture() -> (Value, BTreeMap<String, String>) {
    let coverage: BTreeMap<_, _> = (1..=10)
        .map(|id| (format!("A{id:02}:2025"), "insufficient_evidence"))
        .collect();
    let review = json!({
        "coverage": coverage,
        "findings": [{
            "category": "A01:2025",
            "path": "fixtures/policy.txt",
            "line": 2,
            "status": "needs_validation",
            "evidence": "Caller identity is defined outside the supplied scope.",
            "impact": "Authorization depends on the identity check.",
            "remediation": "Verify that the caller is authenticated.",
            "missing_fact": "The upstream authentication policy."
        }]
    });
    let files = BTreeMap::from([("fixtures/policy.txt".into(), "policy\nidentity\n".into())]);
    (review, files)
}

#[test]
fn accepts_a_complete_report_with_a_source_location() {
    let (review, files) = fixture();
    let parsed = parse_review(&completion(&review, "stop"), &files, &[owasp_pack()]).unwrap();
    let SkillReviews::Single(parsed) = parsed else {
        panic!("expected single skill review");
    };
    assert_eq!(parsed.findings.len(), 1);
    assert_eq!(parsed.coverage.len(), 10);
}

#[test]
fn accepts_length_finish_when_json_is_complete() {
    let (review, files) = fixture();
    let parsed = parse_review(&completion(&review, "length"), &files, &[owasp_pack()]).unwrap();
    assert!(matches!(parsed, SkillReviews::Single(_)));
}

#[test]
fn rejects_missing_coverage_and_broken_output() {
    let (mut review, files) = fixture();
    assert!(
        parse_review(
            &completion(&review, "content_filter"),
            &files,
            &[owasp_pack()]
        )
        .is_err()
    );
    assert!(
        parse_review(
            br#"{"choices":[{"finish_reason":"length","message":{"content":"{\"coverage\":"}}]}"#,
            &files,
            &[owasp_pack()]
        )
        .is_err()
    );
    review["coverage"]
        .as_object_mut()
        .unwrap()
        .remove("A10:2025");
    assert!(parse_review(&completion(&review, "stop"), &files, &[owasp_pack()]).is_err());
}

#[test]
fn rejects_invalid_findings() {
    let (review, files) = fixture();
    for (key, value) in [
        ("category", json!("A01:2021")),
        ("line", json!(3)),
        ("path", json!("other.txt")),
        ("missing_fact", Value::Null),
    ] {
        let mut invalid = review.clone();
        invalid["findings"][0][key] = value;
        assert!(parse_review(&completion(&invalid, "stop"), &files, &[owasp_pack()]).is_err());
    }
}

#[test]
fn rejects_source_supported_with_missing_fact_and_na_coverage_conflict() {
    let (mut review, files) = fixture();
    review["findings"][0]["status"] = json!("source_supported");
    review["findings"][0]["missing_fact"] = json!("still set");
    assert!(parse_review(&completion(&review, "stop"), &files, &[owasp_pack()]).is_err());

    let (mut review, files) = fixture();
    review["coverage"]["A01:2025"] = json!("not_applicable");
    assert!(parse_review(&completion(&review, "stop"), &files, &[owasp_pack()]).is_err());
}

#[test]
fn accepts_multi_skill_report() {
    let (owasp, files) = fixture();
    let secrets = json!({
        "coverage": {
            "SEC01": "reviewed",
            "SEC02": "not_applicable",
            "SEC03": "not_applicable",
            "SEC04": "not_applicable",
            "SEC05": "not_applicable"
        },
        "findings": []
    });
    let multi = json!({"skills": {"owasp": owasp, "secrets": secrets}});
    let parsed = parse_review(
        &completion(&multi, "stop"),
        &files,
        &[owasp_pack(), secrets_pack()],
    )
    .unwrap();
    let SkillReviews::Multi(map) = parsed else {
        panic!("expected multi skill review");
    };
    assert_eq!(map["secrets"].coverage.len(), 5);
}

#[test]
fn builds_multi_model_consensus() {
    let (review, _) = fixture();
    let mut other = review.clone();
    other["coverage"]["A02:2025"] = json!("not_applicable");
    other["findings"] = json!([]);
    let left: Review = serde_json::from_value(review).unwrap();
    let right: Review = serde_json::from_value(other).unwrap();
    let consensus = build_consensus(
        &["deepseek-flash".into(), "z-ai/glm-5.3-flash".into()],
        &[left, right],
        owasp_pack(),
    );
    assert_eq!(consensus["coverage"]["A01:2025"]["agreement"], "unanimous");
    assert_eq!(consensus["coverage"]["A02:2025"]["agreement"], "disputed");
    assert_eq!(consensus["findings"][0]["confidence"], "low");
    assert_eq!(
        consensus["findings"][0]["models"],
        json!(["deepseek-flash"])
    );
}

#[test]
fn reads_committed_source_and_rejects_unscoped_inputs() {
    let repo = env!("CARGO_MANIFEST_DIR");
    let head = git_read(repo, &["rev-parse", "HEAD"], 65).unwrap();
    let sha = std::str::from_utf8(&head).unwrap().trim();
    let files = collect_source(repo, sha, &["README.md".into()]).unwrap();
    assert!(!files["README.md"].is_empty());
    for invalid in ["../README.md", "missing-file", "/README.md"] {
        assert!(collect_source(repo, sha, &[invalid.into()]).is_err());
    }
    assert!(collect_source(repo, "HEAD", &["README.md".into()]).is_err());
    assert!(collect_source(repo, sha, &["README.md".into(), "README.md".into()]).is_err());
    assert!(git_read(repo, &["rev-parse", "HEAD"], 1).is_err());
}

#[test]
fn auto_diff_selects_changed_source_files() {
    let dir = std::env::temp_dir().join(format!("ai-review-autodiff-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    let repo = dir.to_str().unwrap();
    let git = |args: &[&str]| {
        let status = Command::new("git")
            .args([
                "-C",
                repo,
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@example.com",
            ])
            .args(args)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?} failed");
    };
    git(&["init", "-q"]);
    std::fs::write(dir.join("README.md"), "base\n").unwrap();
    std::fs::write(dir.join("src/auth.rs"), "fn login() {}\n").unwrap();
    git(&["add", "."]);
    git(&["commit", "-q", "-m", "base"]);
    let base = String::from_utf8(git_read(repo, &["rev-parse", "HEAD"], 65).unwrap())
        .unwrap()
        .trim()
        .to_owned();
    std::fs::write(dir.join("src/auth.rs"), "fn login() { todo!() }\n").unwrap();
    std::fs::write(dir.join("src/util.rs"), "fn helper() {}\n").unwrap();
    git(&["add", "."]);
    git(&["commit", "-q", "-m", "change"]);
    let head = String::from_utf8(git_read(repo, &["rev-parse", "HEAD"], 65).unwrap())
        .unwrap()
        .trim()
        .to_owned();
    let files = collect_auto_diff(repo, &head, &base).unwrap();
    assert!(files.contains_key("src/auth.rs"));
    assert!(files.contains_key("src/util.rs"));
    assert!(!files.contains_key("README.md"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn rejects_source_over_the_input_budget() {
    let dir = std::env::temp_dir().join(format!("ai-review-oversize-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let repo = dir.to_str().unwrap();
    let git = |args: &[&str]| {
        let status = Command::new("git")
            .args([
                "-C",
                repo,
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@example.com",
            ])
            .args(args)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?} failed");
    };
    git(&["init", "-q"]);
    std::fs::write(dir.join("big.txt"), "a".repeat(MAX_SOURCE_BYTES * 4)).unwrap();
    git(&["add", "big.txt"]);
    git(&["commit", "-q", "-m", "big"]);
    let head = git_read(repo, &["rev-parse", "HEAD"], 65).unwrap();
    let sha = std::str::from_utf8(&head).unwrap().trim().to_owned();

    let (tx, rx) = std::sync::mpsc::channel();
    let path = repo.to_owned();
    std::thread::spawn(move || {
        let result = collect_source(&path, &sha, &["big.txt".into()]).map(|_| ());
        tx.send(result.map_err(|error| error.to_string())).unwrap();
    });
    let result = rx
        .recv_timeout(Duration::from_secs(20))
        .expect("collect_source did not finish on an oversized blob");
    assert!(result.unwrap_err().contains("64 KiB"));
    let _ = std::fs::remove_dir_all(&dir);
}

fn provider(vars: &[(&str, &str)]) -> Result<Provider, Box<dyn Error>> {
    let vars: BTreeMap<String, String> = vars
        .iter()
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect();
    Provider::from_lookup(|name| vars.get(name).cloned())
}

#[test]
fn defaults_to_deepseek_and_keeps_the_legacy_key_name() {
    let deepseek = provider(&[("DEEPSEEK_API_KEY", "k")]).unwrap();
    assert_eq!(
        deepseek.endpoint,
        "https://api.deepseek.com/chat/completions"
    );
    assert_eq!(deepseek.model, "deepseek-flash");
    assert_eq!(deepseek.skills.len(), 1);
    assert_eq!(deepseek.skills[0].id, "owasp");
    let body = deepseek
        .body_with_shape(&BTreeMap::new(), RequestShape::SystemJson)
        .unwrap();
    assert_eq!(body["thinking"]["type"], "disabled");
    assert_eq!(body["max_tokens"], DEFAULT_MAX_TOKENS);
    assert!(provider(&[]).is_err());
    assert!(provider(&[("AI_REVIEW_API_KEY", "  ")]).is_err());
}

#[test]
fn accepts_any_openai_compatible_host_and_model() {
    let openai = provider(&[
        ("AI_REVIEW_API_KEY", "new"),
        ("DEEPSEEK_API_KEY", "old"),
        ("AI_REVIEW_BASE_URL", "https://api.openai.com/v1/"),
        ("AI_REVIEW_MODEL", "gpt-5-mini"),
        ("AI_REVIEW_MAX_TOKENS", "8192"),
    ])
    .unwrap();
    assert_eq!(openai.key, "new");
    assert_eq!(
        openai.endpoint,
        "https://api.openai.com/v1/chat/completions"
    );
    let body = openai
        .body_with_shape(&BTreeMap::new(), RequestShape::SystemJson)
        .unwrap();
    assert_eq!(body["model"], "gpt-5-mini");
    assert_eq!(body["max_tokens"], 8192);
    assert!(body.get("thinking").is_none());
    let local = provider(&[
        ("AI_REVIEW_API_KEY", "k"),
        ("AI_REVIEW_BASE_URL", "http://localhost:8000/v1"),
    ])
    .unwrap();
    assert_eq!(local.endpoint, "http://localhost:8000/v1/chat/completions");
    let private = provider(&[
        ("AI_REVIEW_API_KEY", "k"),
        ("AI_REVIEW_BASE_URL", "http://172.16.1.162:7899/v1"),
        ("AI_REVIEW_MODEL", "deepseek-flash"),
    ])
    .unwrap();
    assert_eq!(
        private.endpoint,
        "http://172.16.1.162:7899/v1/chat/completions"
    );
    let body = private
        .body_with_shape(&BTreeMap::new(), RequestShape::SystemJson)
        .unwrap();
    assert_eq!(body["thinking"]["type"], "disabled");
}

#[test]
fn parses_multi_model_and_resolves_auto_skills() {
    let multi = provider(&[
        ("AI_REVIEW_API_KEY", "k"),
        ("AI_REVIEW_MODELS", "deepseek-flash, z-ai/glm-5.3-flash"),
    ])
    .unwrap();
    assert_eq!(
        multi.models,
        vec![
            "deepseek-flash".to_string(),
            "z-ai/glm-5.3-flash".to_string()
        ]
    );
    assert!(
        provider(&[
            ("AI_REVIEW_API_KEY", "k"),
            ("AI_REVIEW_MODELS", "same,same"),
        ])
        .is_err()
    );

    let laravel_files = BTreeMap::from([(
        "app/Http/Controllers/X.php".into(),
        "<?php use Illuminate\\Http\\Request; class X extends Controller {}".into(),
    )]);
    let auto = resolve_skills(Some("auto".into()), &laravel_files, false).unwrap();
    assert!(auto.auto);
    assert!(auto.stack.frameworks.iter().any(|f| f == "laravel"));
    assert!(auto.skills.iter().any(|pack| pack.id == "laravel"));
    assert!(auto.skills.iter().any(|pack| pack.id == "owasp"));
    assert!(auto.skills.iter().any(|pack| pack.id == "secrets"));

    let mut provider_with_skills = provider(&[("AI_REVIEW_API_KEY", "k")]).unwrap();
    provider_with_skills.set_skills(auto.skills.clone());
    assert!(provider_with_skills.prompt.contains("Skill pack: laravel"));

    let merged = resolve_skills(Some("owasp,auto".into()), &laravel_files, true).unwrap();
    assert!(merged.skills.iter().any(|pack| pack.id == "diff"));
    assert!(resolve_skills(Some("owasp,nope".into()), &laravel_files, false).is_err());
}

#[test]
fn builds_user_json_and_auto_shape_helpers() {
    let forced = provider(&[
        ("AI_REVIEW_API_KEY", "k"),
        ("AI_REVIEW_REQUEST_SHAPE", "user_json"),
    ])
    .unwrap();
    assert_eq!(forced.forced_request_shape, Some(RequestShape::UserJson));
    let body = forced
        .body_with_shape(
            &BTreeMap::from([("a.rs".into(), "fn main() {}".into())]),
            RequestShape::UserJson,
        )
        .unwrap();
    assert_eq!(body["messages"].as_array().unwrap().len(), 1);
    assert_eq!(body["messages"][0]["role"], "user");
    assert!(
        body["messages"][0]["content"]
            .as_str()
            .unwrap()
            .contains("INPUT JSON")
    );
    assert_eq!(body["response_format"]["type"], "json_object");

    let auto = provider(&[
        ("AI_REVIEW_API_KEY", "k"),
        ("AI_REVIEW_REQUEST_SHAPE", "auto"),
    ])
    .unwrap();
    assert_eq!(auto.forced_request_shape, None);
    assert_eq!(
        request_shapes_to_try(None),
        vec![
            RequestShape::SystemJson,
            RequestShape::UserJson,
            RequestShape::SystemPlain
        ]
    );
    assert!(
        provider(&[
            ("AI_REVIEW_API_KEY", "k"),
            ("AI_REVIEW_REQUEST_SHAPE", "nope"),
        ])
        .is_err()
    );
}

#[test]
fn parses_and_validates_critic_reviews() {
    let files = json!({
        "fixtures/policy.txt": "policy\nidentity\n"
    });
    let expected = vec![json!({
        "skill": "owasp",
        "category": "A01:2025",
        "path": "fixtures/policy.txt",
        "line": 2,
        "status": "needs_validation",
        "evidence": "Caller identity is defined outside the supplied scope.",
        "impact": "Authorization depends on the identity check.",
        "remediation": "Verify that the caller is authenticated.",
        "missing_fact": "The upstream authentication policy."
    })];
    let critic = json!({
        "reviews": [{
            "skill": "owasp",
            "category": "A01:2025",
            "path": "fixtures/policy.txt",
            "line": 2,
            "verdict": "overstated",
            "severity_adjust": "lower",
            "missing_evidence": "Whether an upstream gate already authenticates.",
            "note": "Impact assumes a missing control that is not shown as absent."
        }]
    });
    let body = serde_json::to_vec(&json!({
        "choices": [{
            "finish_reason": "stop",
            "message": {"content": critic.to_string()}
        }]
    }))
    .unwrap();
    let parsed = parse_critic(&body, &expected, &files).unwrap();
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].verdict, CriticVerdict::Overstated);

    let mismatched = json!({
        "reviews": [{
            "skill": "secrets",
            "category": "A01:2025",
            "path": "fixtures/policy.txt",
            "line": 2,
            "verdict": "sound",
            "severity_adjust": "same",
            "missing_evidence": null,
            "note": "ok"
        }]
    });
    let bad = serde_json::to_vec(&json!({
        "choices": [{
            "finish_reason": "stop",
            "message": {"content": mismatched.to_string()}
        }]
    }))
    .unwrap();
    assert!(parse_critic(&bad, &expected, &files).is_err());
}

#[test]
fn compose_prompt_includes_controls_and_critic_rules() {
    let controls = CATALOG.iter().find(|pack| pack.id == "controls").unwrap();
    let prompt = compose_prompt(&[controls]);
    assert!(prompt.contains("Pre-emit critic"));
    assert!(prompt.contains("CTL01"));
    assert!(prompt.contains("Skill pack: controls"));
    let graphql = CATALOG.iter().find(|pack| pack.id == "graphql").unwrap();
    assert!(compose_prompt(&[graphql]).contains("GQL01"));
}

#[test]
fn rejects_unsafe_base_urls() {
    for base in [
        "http://api.example.com/v1",
        "http://localhost.evil.com/v1",
        "http://8.8.8.8/v1",
        "ftp://api.example.com",
        "https://api.deepseek.com@evil.com",
        "https://api.example.com/v1?x=1",
        "https://",
    ] {
        let result = provider(&[("AI_REVIEW_API_KEY", "k"), ("AI_REVIEW_BASE_URL", base)]);
        assert!(result.is_err(), "{base} should be rejected");
    }
}
