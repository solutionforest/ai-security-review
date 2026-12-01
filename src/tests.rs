use crate::detect::detect_stack;
use crate::git::{
    collect_auto_diff, collect_auto_tree, collect_source, git_read, looks_like_test_path,
    parse_unified_diff_hunks,
};
use crate::html::build_html_report;
use crate::provider::{
    Provider, format_numbered_files, request_shapes_to_try, select_critic_model,
};
use crate::report::{
    build_consensus, build_sarif, build_summary, build_unique_locations, reviews_from_entry,
};
use crate::skills::{CATALOG, SkillPack, compose_prompt, compose_prompt_with_diff, resolve_skills};
use crate::types::{
    CriticVerdict, DEFAULT_MAX_TOKENS, LineRange, MAX_SOURCE_BYTES, RequestShape, Review,
    SkillReviews,
};
use crate::validate::{extract_json_object, parse_critic, parse_review};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::error::Error;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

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
fn rebuilds_single_non_owasp_skill_from_model_entry() {
    let entry = json!({
        "model": "deepseek-flash",
        "coverage": {
            "SEC01": "reviewed",
            "SEC02": "not_applicable",
            "SEC03": "not_applicable",
            "SEC04": "not_applicable",
            "SEC05": "not_applicable"
        },
        "findings": []
    });
    let rebuilt = reviews_from_entry(&entry, &["secrets".into()]).unwrap();
    assert!(matches!(rebuilt, SkillReviews::Single(_)));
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
        &["deepseek-flash".into(), "deepseek-v4-pro".into()],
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
    let collected = collect_source(repo, sha, &["README.md".into()]).unwrap();
    assert!(!collected.files["README.md"].is_empty());
    assert!(collected.changed_lines.is_empty());
    for invalid in ["../README.md", "missing-file", "/README.md"] {
        assert!(collect_source(repo, sha, &[invalid.into()]).is_err());
    }
    assert!(collect_source(repo, "HEAD", &["README.md".into()]).is_err());
    assert!(collect_source(repo, sha, &["README.md".into(), "README.md".into()]).is_err());
    assert!(git_read(repo, &["rev-parse", "HEAD"], 1).is_err());
}

#[test]
fn parses_unified_diff_hunks_and_merges_adjacent_ranges() {
    let diff = "\
diff --git a/src/auth.rs b/src/auth.rs
--- a/src/auth.rs
+++ b/src/auth.rs
@@ -1,0 +2,3 @@
+line2
+line3
+line4
@@ -10 +5,2 @@
+line5
+line6
@@ -20 +20 @@
+line20
";
    let ranges = parse_unified_diff_hunks(diff);
    assert_eq!(
        ranges["src/auth.rs"],
        vec![
            LineRange { start: 2, end: 6 },
            LineRange { start: 20, end: 20 }
        ]
    );
    let prompt = compose_prompt_with_diff(&[owasp_pack()], &ranges);
    assert!(prompt.contains("src/auth.rs: 2-6, 20"));
}

#[test]
fn auto_diff_selects_changed_source_files_and_line_ranges() {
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
    std::fs::write(
        dir.join("src/auth.rs"),
        "fn login() {\n    let ok = true;\n}\n",
    )
    .unwrap();
    std::fs::write(dir.join("src/util.rs"), "fn helper() {}\n").unwrap();
    git(&["add", "."]);
    git(&["commit", "-q", "-m", "change"]);
    let head = String::from_utf8(git_read(repo, &["rev-parse", "HEAD"], 65).unwrap())
        .unwrap()
        .trim()
        .to_owned();
    let collected = collect_auto_diff(repo, &head, &base).unwrap();
    assert!(collected.files.contains_key("src/auth.rs"));
    assert!(collected.files.contains_key("src/util.rs"));
    assert!(!collected.files.contains_key("README.md"));
    assert!(!collected.changed_lines["src/auth.rs"].is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn auto_tree_risk_ranks_source_across_the_commit() {
    let dir = std::env::temp_dir().join(format!("ai-review-tree-{}", std::process::id()));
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
    std::fs::create_dir_all(dir.join("e2e/tests")).unwrap();
    std::fs::create_dir_all(dir.join("tests/Unit")).unwrap();
    std::fs::write(dir.join("README.md"), "docs\n").unwrap();
    std::fs::write(dir.join("src/util.rs"), "fn helper() {}\n").unwrap();
    std::fs::write(dir.join("src/auth.rs"), "fn login() {}\n").unwrap();
    std::fs::write(
        dir.join("e2e/tests/admin-login-payment.spec.ts"),
        "test('login', () => {});\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("tests/Unit/AuthLoginTest.php"),
        "<?php class AuthLoginTest {}\n",
    )
    .unwrap();
    git(&["add", "."]);
    git(&["commit", "-q", "-m", "tree"]);
    let head = String::from_utf8(git_read(repo, &["rev-parse", "HEAD"], 65).unwrap())
        .unwrap()
        .trim()
        .to_owned();
    let collected = collect_auto_tree(repo, &head).unwrap();
    assert!(collected.files.contains_key("src/auth.rs"));
    assert!(collected.files.contains_key("src/util.rs"));
    assert!(!collected.files.contains_key("README.md"));
    assert!(
        !collected
            .files
            .contains_key("e2e/tests/admin-login-payment.spec.ts")
    );
    assert!(!collected.files.contains_key("tests/Unit/AuthLoginTest.php"));
    assert!(collected.changed_lines.is_empty());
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
    assert!(!deepseek.critic);
    assert!(!deepseek.allow_partial);
    let body = deepseek
        .body_with_shape(&BTreeMap::new(), RequestShape::SystemJson)
        .unwrap();
    assert_eq!(body["thinking"]["type"], "disabled");
    assert_eq!(body["max_tokens"], DEFAULT_MAX_TOKENS);
    assert!(provider(&[]).is_err());
    assert!(provider(&[("AI_REVIEW_API_KEY", "  ")]).is_err());
}

#[test]
fn selects_cross_model_critic_automatically_and_by_override() {
    let multi = provider(&[
        ("AI_REVIEW_API_KEY", "k"),
        ("AI_REVIEW_MODELS", "deepseek-flash,deepseek-v4-pro"),
        ("AI_REVIEW_CRITIC", "1"),
    ])
    .unwrap();
    assert!(multi.critic);
    let (model, cross) =
        select_critic_model(&multi, &["deepseek-flash".into(), "deepseek-v4-pro".into()]);
    assert_eq!(model, "deepseek-v4-pro");
    assert!(cross);

    let override_critic = provider(&[
        ("AI_REVIEW_API_KEY", "k"),
        ("AI_REVIEW_MODEL", "deepseek-flash"),
        ("AI_REVIEW_CRITIC", "true"),
        ("AI_REVIEW_CRITIC_MODEL", "deepseek-v4-pro"),
    ])
    .unwrap();
    let (model, cross) = select_critic_model(&override_critic, &["deepseek-flash".into()]);
    assert_eq!(model, "deepseek-v4-pro");
    assert!(cross);

    let single = provider(&[("AI_REVIEW_API_KEY", "k"), ("AI_REVIEW_CRITIC", "1")]).unwrap();
    let (model, cross) = select_critic_model(&single, &["deepseek-flash".into()]);
    assert_eq!(model, "deepseek-flash");
    assert!(!cross);
}

#[test]
fn accepts_any_openai_compatible_host_and_model() {
    let openai = provider(&[
        ("AI_REVIEW_API_KEY", "new"),
        ("DEEPSEEK_API_KEY", "old"),
        ("AI_REVIEW_BASE_URL", "https://api.openai.com/v1/"),
        ("AI_REVIEW_MODEL", "gpt-5-mini"),
        ("AI_REVIEW_MAX_TOKENS", "8192"),
        ("AI_REVIEW_ALLOW_PARTIAL", "1"),
    ])
    .unwrap();
    assert_eq!(openai.key, "new");
    assert!(openai.allow_partial);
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

    let ipv6_local = provider(&[
        ("AI_REVIEW_API_KEY", "k"),
        ("AI_REVIEW_BASE_URL", "http://[::1]:8000/v1"),
    ])
    .unwrap();
    assert_eq!(ipv6_local.endpoint, "http://[::1]:8000/v1/chat/completions");

    let private = provider(&[
        ("AI_REVIEW_API_KEY", "k"),
        ("AI_REVIEW_BASE_URL", "http://10.0.0.2:7899/v1"),
        ("AI_REVIEW_MODEL", "deepseek-flash"),
    ])
    .unwrap();
    assert_eq!(private.endpoint, "http://10.0.0.2:7899/v1/chat/completions");
    let body = private
        .body_with_shape(&BTreeMap::new(), RequestShape::SystemJson)
        .unwrap();
    assert_eq!(body["thinking"]["type"], "disabled");
}

#[test]
fn parses_multi_model_and_resolves_auto_skills() {
    let multi = provider(&[
        ("AI_REVIEW_API_KEY", "k"),
        ("AI_REVIEW_MODELS", "deepseek-flash, deepseek-v4-pro"),
    ])
    .unwrap();
    assert_eq!(
        multi.models,
        vec!["deepseek-flash".to_string(), "deepseek-v4-pro".to_string()]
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
    provider_with_skills.set_skills_with_diff(auto.skills.clone(), &BTreeMap::new());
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
fn deduplicates_locations_summarizes_and_emits_sarif() {
    let report = json!({
        "model": "deepseek-flash",
        "reviewed_commit": "a1b2c3d4e5f60718293a4b5c6d7e8f9012345678",
        "reviewed_paths": ["app/Http/Controllers/ProfileController.php"],
        "selected_skills": ["owasp", "controls", "laravel"],
        "skills": {
            "owasp": {
                "coverage": {},
                "findings": [
                    {
                        "category": "A01:2025",
                        "path": "app/Http/Controllers/ProfileController.php",
                        "line": 42,
                        "status": "source_supported",
                        "evidence": "Missing authorize().",
                        "impact": "IDOR.",
                        "remediation": "Add policy check.",
                        "missing_fact": null
                    },
                    {
                        "category": "A05:2025",
                        "path": "app/Http/Controllers/ProfileController.php",
                        "line": 58,
                        "status": "source_supported",
                        "evidence": "Refuted candidate.",
                        "impact": "None.",
                        "remediation": "None.",
                        "missing_fact": null
                    }
                ]
            },
            "controls": {
                "coverage": {},
                "findings": [
                    {
                        "category": "CTL01",
                        "path": "app/Http/Controllers/ProfileController.php",
                        "line": 43,
                        "status": "source_supported",
                        "evidence": "Object-level authz missing.",
                        "impact": "IDOR.",
                        "remediation": "Add ownership check.",
                        "missing_fact": null
                    }
                ]
            },
            "laravel": {
                "coverage": {},
                "findings": []
            }
        },
        "critic": {
            "status": "ok",
            "reviews": [
                {
                    "skill": "owasp",
                    "category": "A01:2025",
                    "path": "app/Http/Controllers/ProfileController.php",
                    "line": 42,
                    "verdict": "sound",
                    "severity_adjust": "same",
                    "missing_evidence": null,
                    "note": "Confirmed."
                },
                {
                    "skill": "owasp",
                    "category": "A05:2025",
                    "path": "app/Http/Controllers/ProfileController.php",
                    "line": 58,
                    "verdict": "refuted",
                    "severity_adjust": "lower",
                    "missing_evidence": null,
                    "note": "Already parameterized."
                }
            ]
        }
    });

    let unique = build_unique_locations(&report);
    assert_eq!(unique.len(), 2);
    assert_eq!(unique[0].line, 42);
    assert!(unique[0].skills.contains("owasp"));
    assert!(unique[0].skills.contains("controls"));
    assert!(unique[1].is_refuted());

    let summary = build_summary(&report);
    assert_eq!(summary["finding_count"], 3);
    assert_eq!(summary["unique_finding_count"], 2);
    assert_eq!(summary["actionable_count"], 1);
    assert_eq!(summary["has_actionable"], true);

    let sarif = build_sarif(&report);
    assert_eq!(sarif["version"], "2.1.0");
    let results = sarif["runs"][0]["results"].as_array().unwrap();
    assert_eq!(results.len(), 2);
    assert_eq!(results[0]["level"], "error");
    assert_eq!(results[1]["level"], "note");
}

#[test]
fn builds_escaped_self_contained_html_report() {
    let report = json!({
        "model": "deepseek-flash",
        "reviewed_commit": "a1b2c3d4e5f60718293a4b5c6d7e8f9012345678",
        "reviewed_paths": ["app/<evil>.php"],
        "stack": {"languages": ["php"], "frameworks": ["laravel"]},
        "coverage": {"A01:2025": "reviewed"},
        "findings": [{
            "category": "A01:2025",
            "path": "app/<evil>.php",
            "line": 12,
            "status": "source_supported",
            "evidence": "Missing check <script>alert(1)</script>",
            "impact": "Cross-user access & data leak",
            "remediation": "Use Gate::authorize('view', $user);",
            "missing_fact": null
        }]
    });
    let html = build_html_report(&report);
    assert!(html.contains("<!doctype html>"));
    assert!(html.contains("AI Security Review"));
    assert!(html.contains("1 actionable"));
    assert!(!html.contains("<script>alert(1)</script>"));
    assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
    assert!(html.contains("app/&lt;evil&gt;.php:12"));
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
    let aisvs = CATALOG.iter().find(|pack| pack.id == "aisvs").unwrap();
    let aisvs_prompt = compose_prompt(&[aisvs]);
    assert!(aisvs_prompt.contains("AISVS-INPUT"));
    assert!(aisvs_prompt.contains("AISVS-MCP"));
    assert!(aisvs_prompt.contains("OWASP AISVS"));
    assert!(aisvs_prompt.contains("deny-by-default"));
    assert!(aisvs_prompt.contains("human-in-the-loop"));
    let llm = CATALOG.iter().find(|pack| pack.id == "llm").unwrap();
    let llm_prompt = compose_prompt(&[llm]);
    assert!(llm_prompt.contains("LLM06:2025"));
    assert!(llm_prompt.contains("auto-approve"));
}

#[test]
fn mcp_agent_fixture_detects_llm_app_stack() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let source = std::fs::read_to_string(root.join("fixtures/bench/vuln_mcp_agent.ts")).unwrap();
    let files = BTreeMap::from([("fixtures/bench/vuln_mcp_agent.ts".into(), source)]);
    let stack = detect_stack(&files);
    assert!(stack.frameworks.contains(&"llm-app".into()));
    // No Express/Nest markers → framework pack is llm (aisvs stays explicit).
    assert_eq!(
        stack.recommended_skills,
        vec![
            "owasp".to_string(),
            "secrets".to_string(),
            "llm".to_string()
        ]
    );
}

#[test]
fn bench_fixtures_route_to_expected_stacks_and_skills() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let manifest_raw = std::fs::read_to_string(root.join("fixtures/bench/manifest.json")).unwrap();
    let manifest: Value = serde_json::from_str(&manifest_raw).unwrap();
    for case in manifest["cases"].as_array().unwrap() {
        let rel = case["path"].as_str().unwrap();
        let source = std::fs::read_to_string(root.join(rel)).unwrap();
        let files = BTreeMap::from([(rel.to_owned(), source)]);
        let stack = detect_stack(&files);
        for lang in case["expected_languages"].as_array().unwrap() {
            assert!(
                stack.languages.iter().any(|l| l == lang.as_str().unwrap()),
                "{rel}: missing language {lang}"
            );
        }
        for fw in case["expected_frameworks"].as_array().unwrap() {
            assert!(
                stack.frameworks.iter().any(|f| f == fw.as_str().unwrap()),
                "{rel}: missing framework {fw}"
            );
        }
        for skill in case["expected_skills"].as_array().unwrap() {
            assert!(
                stack
                    .recommended_skills
                    .iter()
                    .any(|s| s == skill.as_str().unwrap()),
                "{rel}: missing recommended skill {skill}"
            );
        }
    }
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

#[test]
fn numbers_source_lines_for_reviewer_payloads() {
    let files = BTreeMap::from([
        ("a.rs".into(), "fn a() {}\nfn b() {}\n".into()),
        ("empty.rs".into(), String::new()),
    ]);
    let numbered = format_numbered_files(&files);
    assert_eq!(numbered["a.rs"], "   1| fn a() {}\n   2| fn b() {}");
    assert_eq!(numbered["empty.rs"], "");

    let prov = provider(&[("AI_REVIEW_API_KEY", "k")]).unwrap();
    let body = prov
        .body_with_shape(&files, RequestShape::SystemJson)
        .unwrap();
    let user = body["messages"][1]["content"].as_str().unwrap();
    let decoded: BTreeMap<String, String> = serde_json::from_str(user).unwrap();
    assert_eq!(decoded["a.rs"], "   1| fn a() {}\n   2| fn b() {}");
}

#[test]
fn strips_markdown_json_fences_in_review_and_critic_parsers() {
    let (review, files) = fixture();
    let fenced_content = format!("```json\n{}\n```", serde_json::to_string(&review).unwrap());
    assert_eq!(
        extract_json_object(&fenced_content),
        serde_json::to_string(&review).unwrap()
    );
    let body = serde_json::to_vec(&json!({
        "choices": [{
            "finish_reason": "stop",
            "message": { "content": fenced_content }
        }]
    }))
    .unwrap();
    let parsed = parse_review(&body, &files, &[owasp_pack()]).unwrap();
    assert!(matches!(parsed, SkillReviews::Single(_)));

    let source = json!({ "fixtures/policy.txt": "   1| policy\n   2| identity" });
    let expected = vec![json!({
        "skill": "owasp",
        "category": "A01:2025",
        "path": "fixtures/policy.txt",
        "line": 2,
    })];
    let critic_inner = json!({
        "reviews": [{
            "skill": "owasp",
            "category": "A01:2025",
            "path": "fixtures/policy.txt",
            "line": 2,
            "verdict": "overstated",
            "severity_adjust": "lower",
            "missing_evidence": null,
            "note": "Line check verified."
        }]
    });
    let critic_body = serde_json::to_vec(&json!({
        "choices": [{
            "finish_reason": "stop",
            "message": { "content": format!("```\n{}\n```", serde_json::to_string(&critic_inner).unwrap()) }
        }]
    }))
    .unwrap();
    let parsed_critic = parse_critic(&critic_body, &expected, &source).unwrap();
    assert_eq!(parsed_critic.len(), 1);
    assert_eq!(parsed_critic[0].verdict, CriticVerdict::Overstated);
}

#[test]
fn classifies_common_test_paths_across_ecosystems() {
    for path in [
        "e2e/tests/login.spec.ts",
        "src/auth.test.tsx",
        "tests/Feature/AuthTest.php",
        "pkg/auth/handler_test.go",
        "backend/test_auth.py",
        "spec/requests/login_spec.rb",
        "fixtures/bench/vuln_laravel.php",
    ] {
        assert!(looks_like_test_path(path), "{path} should count as test");
    }
    for path in [
        "src/auth/login.ts",
        "app/Http/Controllers/AuthController.php",
        "internal/auth/handler.go",
        "app/api/attestation.py",
    ] {
        assert!(!looks_like_test_path(path), "{path} should stay production");
    }
}
