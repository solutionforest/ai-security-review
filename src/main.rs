mod detect;
mod git;
mod html;
mod provider;
mod report;
mod skills;
mod types;
mod validate;

use git::{collect_auto_diff, collect_auto_tree, collect_source};
use html::build_html_report;
use provider::{Provider, request_reviews_parallel, run_critic_pass};
use report::{
    build_multi_consensus, build_sarif, build_summary, build_unique_findings_json,
    flatten_findings_for_critic, model_entry, reviews_from_entry, skill_map_from_entry,
    write_github_output, write_step_summary,
};
use serde_json::{Value, json};
use skills::{CATALOG, resolve_skills};
use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::path::PathBuf;
use types::{DEFAULT_BASE_URL, DEFAULT_MAX_TOKENS, DEFAULT_MODEL, DEFAULT_TIMEOUT_SECS, LineRange};

const AUTO_DIFF_FLAG: &str = "--auto-diff";
const AUTO_TREE_FLAG: &str = "--auto-tree";

fn main() {
    match run() {
        Ok(code) => {
            if code != 0 {
                std::process::exit(code);
            }
        }
        Err(error) => {
            eprintln!("Review failed: {error}");
            std::process::exit(1);
        }
    }
}

fn run() -> Result<i32, Box<dyn Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.is_empty() || args == ["--help"] || args == ["-h"] {
        print_help();
        return Ok(0);
    }

    match args[0].as_str() {
        "summary" => run_summary_command(&args[1..]),
        "sarif" => run_sarif_command(&args[1..]),
        "html" => run_html_command(&args[1..]),
        _ => run_review_command(&args),
    }
}

fn run_review_command(args: &[String]) -> Result<i32, Box<dyn Error>> {
    let [repo, commit, rest @ ..] = args else {
        return Err(
            "expected REPOSITORY COMMIT FILE [FILE ...] | --auto-diff BASE | --auto-tree; see --help"
                .into(),
        );
    };
    let selection = parse_path_args(rest)?;
    let used_auto_diff = matches!(selection, PathSelection::AutoDiff(_));
    let collected = match &selection {
        PathSelection::AutoDiff(base) => collect_auto_diff(repo, commit, base)?,
        PathSelection::AutoTree => collect_auto_tree(repo, commit)?,
        PathSelection::Files(paths) => collect_source(repo, commit, paths)?,
    };

    let skill_raw = std::env::var("AI_REVIEW_SKILLS").ok();
    let selection = resolve_skills(skill_raw, &collected.files, used_auto_diff)?;
    if selection.auto {
        eprintln!(
            "Reviewer note: detected languages={:?} frameworks={:?} skills={:?}",
            selection.stack.languages,
            selection.stack.frameworks,
            selection
                .skills
                .iter()
                .map(|pack| pack.id)
                .collect::<Vec<_>>()
        );
    }

    let mut provider = Provider::from_lookup(|name| std::env::var(name).ok())?;
    provider.set_skills_with_diff(selection.skills.clone(), &collected.changed_lines);

    let requested_multi = provider.models.len() > 1;
    let skill_ids: Vec<_> = provider
        .skills
        .iter()
        .map(|pack| pack.id.to_owned())
        .collect();

    let parallel = request_reviews_parallel(&provider, &collected.files)?;
    let succeeded = parallel.succeeded;
    let failed = parallel.failed;
    let succeeded_models: Vec<String> = succeeded.iter().map(|(model, _)| model.clone()).collect();
    let mut per_model = Vec::with_capacity(succeeded.len());
    for (model, outcome) in &succeeded {
        let mut entry = model_entry(model, &outcome.reviews);
        entry["request_shape"] = json!(outcome.request_shape.as_str());
        per_model.push(entry);
    }

    let stack_json = json!({
        "languages": selection.stack.languages,
        "frameworks": selection.stack.frameworks,
        "recommended_skills": selection.stack.recommended_skills,
        "auto": selection.auto,
    });

    let mut report = if !requested_multi && skill_ids == ["owasp"] {
        let entry = &per_model[0];
        json!({
            "model": succeeded_models[0],
            "reviewed_commit": commit,
            "reviewed_paths": collected.files.keys().collect::<Vec<_>>(),
            "request_shape": entry["request_shape"],
            "stack": stack_json,
            "coverage": entry["coverage"],
            "findings": entry["findings"],
        })
    } else if !requested_multi {
        json!({
            "model": succeeded_models[0],
            "reviewed_commit": commit,
            "reviewed_paths": collected.files.keys().collect::<Vec<_>>(),
            "request_shape": per_model[0]["request_shape"],
            "selected_skills": skill_ids,
            "stack": stack_json,
            "skills": skill_map_from_entry(&per_model[0], &skill_ids)?,
        })
    } else {
        let model_reviews = per_model
            .iter()
            .map(|entry| reviews_from_entry(entry, &skill_ids))
            .collect::<Result<Vec<_>, Box<dyn Error>>>()?;
        let mut obj = json!({
            "models": succeeded_models,
            "reviewed_commit": commit,
            "reviewed_paths": collected.files.keys().collect::<Vec<_>>(),
            "selected_skills": skill_ids,
            "stack": stack_json,
            "per_model": per_model,
            "consensus": build_multi_consensus(&succeeded_models, &skill_ids, &model_reviews, &provider.skills),
        });
        if !failed.is_empty() {
            obj["failed_models"] = json!(failed);
        }
        obj
    };

    if !collected.changed_lines.is_empty() {
        let formatted: BTreeMap<String, Vec<String>> = collected
            .changed_lines
            .iter()
            .map(|(path, ranges)| {
                (
                    path.clone(),
                    ranges.iter().map(LineRange::format).collect::<Vec<_>>(),
                )
            })
            .collect();
        report["changed_lines"] = json!(formatted);
    }

    if provider.critic {
        let (findings, truncated) = flatten_findings_for_critic(&per_model, &skill_ids)?;
        report["critic"] = match run_critic_pass(
            &provider,
            &succeeded_models,
            &collected.files,
            &findings,
            truncated,
        ) {
            Ok(value) => value,
            Err(error) => json!({
                "status": "error",
                "error": error.to_string(),
            }),
        };
    }

    if requested_multi || skill_ids.len() > 1 {
        report["unique_findings"] = json!(build_unique_findings_json(&report));
    }

    if let Ok(html_path) = std::env::var("AI_REVIEW_HTML_OUT")
        && !html_path.trim().is_empty()
    {
        fs::write(html_path.trim(), build_html_report(&report))?;
        eprintln!("Reviewer note: wrote HTML report to {}", html_path.trim());
    }

    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(0)
}

fn run_summary_command(args: &[String]) -> Result<i32, Box<dyn Error>> {
    let mut report_path: Option<PathBuf> = None;
    let mut out_path: Option<PathBuf> = None;
    let mut sarif_path: Option<PathBuf> = None;
    let mut html_path: Option<PathBuf> = None;
    let mut github_output = false;
    let mut step_summary = false;
    let mut fail_on_actionable = false;

    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--out" => {
                index += 1;
                let value = args.get(index).ok_or("--out requires a file path")?;
                out_path = Some(PathBuf::from(value));
            }
            "--sarif" => {
                index += 1;
                let value = args.get(index).ok_or("--sarif requires a file path")?;
                sarif_path = Some(PathBuf::from(value));
            }
            "--html" => {
                index += 1;
                let value = args.get(index).ok_or("--html requires a file path")?;
                html_path = Some(PathBuf::from(value));
            }
            "--github-output" => github_output = true,
            "--step-summary" => step_summary = true,
            "--fail-on-actionable" => fail_on_actionable = true,
            flag if flag.starts_with('-') => {
                return Err(format!("unknown summary flag '{flag}'").into());
            }
            path => {
                if report_path.is_some() {
                    return Err("summary accepts exactly one REPORT.json path".into());
                }
                report_path = Some(PathBuf::from(path));
            }
        }
        index += 1;
    }

    let report_path =
        report_path.ok_or("usage: ai-security-review summary REPORT.json [options]")?;
    let report = read_json_object(&report_path)?;
    let summary = build_summary(&report);
    let pretty = serde_json::to_string_pretty(&summary)?;

    if let Some(path) = out_path {
        fs::write(&path, format!("{pretty}\n"))?;
    }
    if let Some(path) = sarif_path {
        let sarif = build_sarif(&report);
        fs::write(
            &path,
            format!("{}\n", serde_json::to_string_pretty(&sarif)?),
        )?;
    }
    if let Some(path) = html_path {
        fs::write(&path, build_html_report(&report))?;
    }
    if github_output {
        let target = std::env::var("GITHUB_OUTPUT")
            .map_err(|_| "GITHUB_OUTPUT is not set; omit --github-output outside Actions")?;
        write_github_output(&summary, &target)?;
    }
    if step_summary
        && let Ok(target) = std::env::var("GITHUB_STEP_SUMMARY")
        && !target.trim().is_empty()
    {
        write_step_summary(&summary, &target)?;
    }

    println!("{pretty}");
    if fail_on_actionable && summary["actionable_count"].as_u64().unwrap_or(0) > 0 {
        return Ok(2);
    }
    Ok(0)
}

fn run_html_command(args: &[String]) -> Result<i32, Box<dyn Error>> {
    let mut report_path: Option<PathBuf> = None;
    let mut out_path: Option<PathBuf> = None;

    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--out" => {
                index += 1;
                let value = args.get(index).ok_or("--out requires a file path")?;
                out_path = Some(PathBuf::from(value));
            }
            flag if flag.starts_with('-') => {
                return Err(format!("unknown html flag '{flag}'").into());
            }
            path => {
                if report_path.is_some() {
                    return Err("html accepts exactly one REPORT.json path".into());
                }
                report_path = Some(PathBuf::from(path));
            }
        }
        index += 1;
    }

    let report_path =
        report_path.ok_or("usage: ai-security-review html REPORT.json [--out FILE]")?;
    let report = read_json_object(&report_path)?;
    let html = build_html_report(&report);

    if let Some(path) = out_path {
        fs::write(&path, html)?;
    } else {
        print!("{html}");
    }
    Ok(0)
}

fn run_sarif_command(args: &[String]) -> Result<i32, Box<dyn Error>> {
    let mut report_path: Option<PathBuf> = None;
    let mut out_path: Option<PathBuf> = None;

    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--out" => {
                index += 1;
                let value = args.get(index).ok_or("--out requires a file path")?;
                out_path = Some(PathBuf::from(value));
            }
            flag if flag.starts_with('-') => {
                return Err(format!("unknown sarif flag '{flag}'").into());
            }
            path => {
                if report_path.is_some() {
                    return Err("sarif accepts exactly one REPORT.json path".into());
                }
                report_path = Some(PathBuf::from(path));
            }
        }
        index += 1;
    }

    let report_path =
        report_path.ok_or("usage: ai-security-review sarif REPORT.json [--out FILE]")?;
    let report = read_json_object(&report_path)?;
    let sarif = build_sarif(&report);
    let pretty = serde_json::to_string_pretty(&sarif)?;

    if let Some(path) = out_path {
        fs::write(&path, format!("{pretty}\n"))?;
    } else {
        println!("{pretty}");
    }
    Ok(0)
}

fn read_json_object(path: &PathBuf) -> Result<Value, Box<dyn Error>> {
    let raw = fs::read_to_string(path)?;
    let value: Value = serde_json::from_str(&raw)?;
    if !value.is_object() {
        return Err("review report must be a JSON object".into());
    }
    Ok(value)
}

fn print_help() {
    println!("Usage:");
    println!("  ai-security-review REPOSITORY COMMIT FILE [FILE ...]");
    println!("  ai-security-review REPOSITORY COMMIT --auto-diff BASE_COMMIT");
    println!("  ai-security-review REPOSITORY COMMIT --auto-tree");
    println!(
        "  ai-security-review summary REPORT.json [--out FILE] [--sarif FILE] [--html FILE] [--github-output] [--step-summary] [--fail-on-actionable]"
    );
    println!("  ai-security-review sarif REPORT.json [--out FILE]");
    println!("  ai-security-review html REPORT.json [--out FILE]");
    println!();
    println!("Sends selected source to an OpenAI-compatible chat completions API.");
    println!("--auto-tree risk-ranks the whole tree (still capped at 20 files / 64 KiB).");
    println!("Set AI_REVIEW_API_KEY (or DEEPSEEK_API_KEY). Optional:");
    println!(
        "  AI_REVIEW_BASE_URL      (default {DEFAULT_BASE_URL}; http:// for loopback/RFC1918)"
    );
    println!("  AI_REVIEW_MODEL         (default {DEFAULT_MODEL})");
    println!("  AI_REVIEW_MODELS        comma-separated models (max 5; runs in parallel)");
    println!(
        "  AI_REVIEW_SKILLS        comma-separated packs or 'auto' (default owasp; supported: auto, {})",
        CATALOG
            .iter()
            .map(|pack| pack.id)
            .collect::<Vec<_>>()
            .join(", ")
    );
    println!("  AI_REVIEW_MAX_TOKENS    (default {DEFAULT_MAX_TOKENS})");
    println!("  AI_REVIEW_TIMEOUT_SECS  (default {DEFAULT_TIMEOUT_SECS})");
    println!("  AI_REVIEW_REQUEST_SHAPE auto|system_json|user_json|system_plain (default auto)");
    println!("  AI_REVIEW_CRITIC        1/true to run a second-pass critic over findings");
    println!(
        "  AI_REVIEW_CRITIC_MODEL  optional model ID for cross-model critic (defaults to 2nd model)"
    );
    println!(
        "  AI_REVIEW_ALLOW_PARTIAL 1/true to keep multi-model report if at least 1 model succeeds"
    );
    println!(
        "  AI_REVIEW_HTML_OUT      optional file path to write a self-contained HTML report after review"
    );
}

enum PathSelection {
    Files(Vec<String>),
    AutoDiff(String),
    AutoTree,
}

fn parse_path_args(rest: &[String]) -> Result<PathSelection, Box<dyn Error>> {
    if rest.first().is_some_and(|arg| arg == AUTO_TREE_FLAG) {
        if rest.len() != 1 {
            return Err("--auto-tree cannot be combined with other path selectors".into());
        }
        return Ok(PathSelection::AutoTree);
    }
    if rest
        .first()
        .is_some_and(|arg| arg == AUTO_DIFF_FLAG || arg.starts_with("--auto-diff="))
    {
        let base = if rest[0] == AUTO_DIFF_FLAG {
            rest.get(1)
                .cloned()
                .ok_or("--auto-diff requires a BASE commit SHA")?
        } else {
            rest[0].strip_prefix("--auto-diff=").unwrap().to_owned()
        };
        if rest[0] == AUTO_DIFF_FLAG && rest.len() != 2 {
            return Err("--auto-diff cannot be combined with explicit file paths".into());
        }
        if rest[0] != AUTO_DIFF_FLAG && rest.len() != 1 {
            return Err("--auto-diff cannot be combined with explicit file paths".into());
        }
        return Ok(PathSelection::AutoDiff(base));
    }
    if rest.is_empty() {
        return Err(
            "select between 1 and 20 source files, or pass --auto-diff BASE / --auto-tree".into(),
        );
    }
    if rest
        .iter()
        .any(|arg| arg == AUTO_TREE_FLAG || arg == AUTO_DIFF_FLAG)
    {
        return Err("do not mix explicit files with --auto-diff / --auto-tree".into());
    }
    Ok(PathSelection::Files(rest.to_vec()))
}

#[cfg(test)]
mod tests;
