use crate::report::{build_summary, build_unique_locations};
use serde_json::Value;
use std::fmt::Write as _;

pub fn build_html_report(report: &Value) -> String {
    let summary = build_summary(report);
    let unique = build_unique_locations(report);

    let commit = summary["reviewed_commit"].as_str().unwrap_or("unknown");
    let short_commit = if commit.len() > 12 {
        &commit[..12]
    } else {
        commit
    };

    let models = string_list(&summary["models"]);
    let skills = string_list(&summary["selected_skills"]);
    let reviewed_paths = string_list(&summary["reviewed_paths"]);
    let languages = report
        .get("stack")
        .and_then(|s| s.get("languages"))
        .map(string_list)
        .unwrap_or_default();
    let frameworks = report
        .get("stack")
        .and_then(|s| s.get("frameworks"))
        .map(string_list)
        .unwrap_or_default();

    let actionable = summary["actionable_count"].as_u64().unwrap_or(0);
    let unique_count = summary["unique_finding_count"].as_u64().unwrap_or(0);
    let raw_count = summary["finding_count"].as_u64().unwrap_or(0);
    let supported = summary["source_supported_count"].as_u64().unwrap_or(0);
    let needs_val = summary["needs_validation_count"].as_u64().unwrap_or(0);
    let refuted = summary["critic_counts"]["refuted"].as_u64().unwrap_or(0)
        + summary["critic_counts"]["unsafe_to_report"]
            .as_u64()
            .unwrap_or(0);
    let overstated = summary["critic_counts"]["overstated"].as_u64().unwrap_or(0);
    let critic_status = summary["critic_status"].as_str();
    let critic_model = report
        .get("critic")
        .and_then(|c| c.get("model"))
        .and_then(Value::as_str);
    let cross_model = report
        .get("critic")
        .and_then(|c| c.get("cross_model"))
        .and_then(Value::as_bool)
        .unwrap_or(false);

    let mut out = String::with_capacity(16 * 1024);
    out.push_str(HTML_HEAD);
    let _ = writeln!(
        out,
        "<title>AI Security Review — {}</title>\n</head>\n<body>",
        escape_html(short_commit)
    );

    // Header
    out.push_str("<div class=\"wrap\">\n<header class=\"hero\">\n");
    out.push_str("  <div class=\"hero-top\">\n");
    out.push_str("    <div>\n");
    out.push_str("      <div class=\"eyebrow\">Advisory Source-Only Report</div>\n");
    out.push_str("      <h1>AI Security Review</h1>\n");
    out.push_str("    </div>\n");
    let badge_class = if actionable > 0 {
        "badge-warn"
    } else {
        "badge-ok"
    };
    let badge_text = if actionable > 0 {
        format!("{actionable} actionable")
    } else {
        "0 actionable".to_owned()
    };
    let _ = writeln!(
        out,
        "    <div class=\"status-badge {badge_class}\">{}</div>",
        escape_html(&badge_text)
    );
    out.push_str("  </div>\n");

    // Metadata strip
    out.push_str("  <div class=\"meta-grid\">\n");
    push_meta(&mut out, "Commit", commit, true);
    push_meta(
        &mut out,
        "Models",
        &if models.is_empty() {
            "—".into()
        } else {
            models.join(", ")
        },
        false,
    );
    push_meta(
        &mut out,
        "Skills",
        &if skills.is_empty() {
            "—".into()
        } else {
            skills.join(", ")
        },
        false,
    );
    let stack_str = if languages.is_empty() && frameworks.is_empty() {
        "—".to_owned()
    } else {
        let mut parts = Vec::new();
        if !languages.is_empty() {
            parts.push(languages.join("/"));
        }
        if !frameworks.is_empty() {
            parts.push(frameworks.join(", "));
        }
        parts.join(" · ")
    };
    push_meta(&mut out, "Stack", &stack_str, false);
    if let Some(status) = critic_status {
        let mut critic_label = status.to_owned();
        if let Some(m) = critic_model {
            critic_label.push_str(&format!(
                " ({m}{})",
                if cross_model { ", cross-model" } else { "" }
            ));
        }
        push_meta(&mut out, "Critic", &critic_label, false);
    }
    out.push_str("  </div>\n");

    // Failed models notice
    if let Some(failed) = report.get("failed_models").and_then(Value::as_array)
        && !failed.is_empty()
    {
        out.push_str("  <div class=\"alert\"><strong>Partial run — failed models:</strong><ul>");
        for item in failed {
            let m = item.get("model").and_then(Value::as_str).unwrap_or("?");
            let err = item.get("error").and_then(Value::as_str).unwrap_or("");
            let _ = write!(
                out,
                "<li><code>{}</code>: {}</li>",
                escape_html(m),
                escape_html(err)
            );
        }
        out.push_str("</ul></div>\n");
    }
    out.push_str("</header>\n");

    // KPI cards
    out.push_str("<section class=\"kpis\">\n");
    push_kpi(
        &mut out,
        "Actionable",
        actionable,
        if actionable > 0 {
            "kpi-danger"
        } else {
            "kpi-ok"
        },
    );
    push_kpi(&mut out, "Unique Locations", unique_count, "");
    push_kpi(&mut out, "Raw Findings", raw_count, "");
    push_kpi(&mut out, "Source Supported", supported, "");
    push_kpi(&mut out, "Needs Validation", needs_val, "");
    push_kpi(&mut out, "Critic Refuted / Unsafe", refuted, "");
    push_kpi(&mut out, "Critic Overstated", overstated, "");
    out.push_str("</section>\n");

    // Findings section with filter bar
    out.push_str("<section class=\"card\">\n");
    out.push_str("  <div class=\"section-head\">\n");
    let _ = writeln!(out, "    <h2>Findings ({unique_count} unique)</h2>");
    out.push_str(
        "    <div class=\"controls\">\n\
      <button class=\"btn active\" data-filter=\"all\">All</button>\n\
      <button class=\"btn\" data-filter=\"actionable\">Actionable</button>\n\
      <button class=\"btn\" data-filter=\"source_supported\">Source supported</button>\n\
      <button class=\"btn\" data-filter=\"needs_validation\">Needs validation</button>\n\
      <label class=\"toggle\"><input type=\"checkbox\" id=\"hideRefuted\"> Hide refuted</label>\n\
      <input type=\"search\" id=\"searchBox\" class=\"search\" placeholder=\"Filter path, category, text...\">\n\
    </div>\n",
    );
    out.push_str("  </div>\n");

    if unique.is_empty() {
        out.push_str("  <p class=\"empty\">No findings reported for the reviewed files.</p>\n");
    } else {
        let active_models = models.len();
        out.push_str("  <div class=\"findings\" id=\"findingsList\">\n");
        for loc in &unique {
            let is_refuted = loc.is_refuted();
            let is_actionable = if active_models >= 2 {
                loc.models.len() == active_models && !is_refuted
            } else {
                loc.status == "source_supported" && !is_refuted
            };
            let cats: Vec<_> = loc.categories.iter().cloned().collect();
            let skill_list: Vec<_> = loc.skills.iter().cloned().collect();
            let model_list: Vec<_> = loc.models.iter().cloned().collect();
            let search_blob = format!(
                "{} {} {} {} {} {}",
                loc.path,
                cats.join(" "),
                skill_list.join(" "),
                loc.evidence,
                loc.impact,
                loc.remediation
            )
            .to_ascii_lowercase();

            let _ = writeln!(
                out,
                "    <article class=\"finding{}\" data-status=\"{}\" data-actionable=\"{}\" data-refuted=\"{}\" data-search=\"{}\">",
                if is_refuted { " is-refuted" } else { "" },
                escape_html(&loc.status),
                is_actionable,
                is_refuted,
                escape_html(&search_blob),
            );
            out.push_str("      <div class=\"finding-head\">\n");
            let _ = writeln!(
                out,
                "        <code class=\"loc\">{}:{}</code>",
                escape_html(&loc.path),
                loc.line
            );
            out.push_str("        <div class=\"pills\">");
            let status_cls = if loc.status == "source_supported" {
                "pill-red"
            } else {
                "pill-amber"
            };
            let _ = write!(
                out,
                "<span class=\"pill {status_cls}\">{}</span>",
                escape_html(&loc.status)
            );
            for verdict in &loc.critic_verdicts {
                let v_cls = match verdict.as_str() {
                    "sound" => "pill-red",
                    "overstated" => "pill-amber",
                    "refuted" | "unsafe_to_report" => "pill-muted",
                    _ => "pill-blue",
                };
                let _ = write!(
                    out,
                    "<span class=\"pill {v_cls}\">critic: {}</span>",
                    escape_html(verdict)
                );
            }
            for cat in &cats {
                let _ = write!(
                    out,
                    "<span class=\"pill pill-blue\">{}</span>",
                    escape_html(cat)
                );
            }
            out.push_str("</div>\n      </div>\n");

            out.push_str("      <div class=\"finding-meta\">");
            let _ = write!(
                out,
                "<span><strong>Skills:</strong> {}</span><span><strong>Models:</strong> {}</span>",
                escape_html(&skill_list.join(", ")),
                escape_html(&model_list.join(", "))
            );
            out.push_str("</div>\n");

            out.push_str("      <dl class=\"fields\">\n");
            push_field(&mut out, "Evidence", &loc.evidence);
            push_field(&mut out, "Impact", &loc.impact);
            push_field(&mut out, "Remediation", &loc.remediation);
            if let Some(missing) = loc.missing_fact.as_deref()
                && !missing.trim().is_empty()
            {
                push_field(&mut out, "Missing fact", missing);
            }
            out.push_str("      </dl>\n    </article>\n");
        }
        out.push_str("  </div>\n");
    }
    out.push_str("</section>\n");

    // Critic details (collapsible)
    if let Some(reviews) = report
        .get("critic")
        .and_then(|c| c.get("reviews"))
        .and_then(Value::as_array)
        && !reviews.is_empty()
    {
        out.push_str("<details class=\"card\">\n");
        let _ = writeln!(
            out,
            "  <summary>Critic verdicts ({} reviewed)</summary>",
            reviews.len()
        );
        out.push_str("  <table class=\"tbl\"><thead><tr><th>Verdict</th><th>Adjust</th><th>Location</th><th>Skill / Cat</th><th>Note</th></tr></thead><tbody>\n");
        for item in reviews {
            let verdict = item.get("verdict").and_then(Value::as_str).unwrap_or("");
            let adjust = item
                .get("severity_adjust")
                .and_then(Value::as_str)
                .unwrap_or("");
            let path = item.get("path").and_then(Value::as_str).unwrap_or("");
            let line = item.get("line").and_then(Value::as_u64).unwrap_or(0);
            let skill = item.get("skill").and_then(Value::as_str).unwrap_or("");
            let cat = item.get("category").and_then(Value::as_str).unwrap_or("");
            let note = item.get("note").and_then(Value::as_str).unwrap_or("");
            let _ = writeln!(
                out,
                "    <tr><td><span class=\"pill pill-muted\">{}</span></td><td>{}</td><td><code>{}:{}</code></td><td><code>{}/{}</code></td><td>{}</td></tr>",
                escape_html(verdict),
                escape_html(adjust),
                escape_html(path),
                line,
                escape_html(skill),
                escape_html(cat),
                escape_html(note),
            );
        }
        out.push_str("  </tbody></table>\n</details>\n");
    }

    // Coverage matrix (collapsible)
    render_coverage_section(&mut out, report);

    // Reviewed paths & changed lines
    out.push_str("<details class=\"card\">\n");
    let _ = writeln!(
        out,
        "  <summary>Reviewed files ({})</summary>",
        reviewed_paths.len()
    );
    out.push_str("  <ul class=\"file-list\">\n");
    let changed = report.get("changed_lines").and_then(Value::as_object);
    for path in &reviewed_paths {
        let diff_note = changed
            .and_then(|map| map.get(path))
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .filter(|s| !s.is_empty());
        if let Some(lines) = diff_note {
            let _ = writeln!(
                out,
                "    <li><code>{}</code> <span class=\"muted\">(changed lines: {})</span></li>",
                escape_html(path),
                escape_html(&lines)
            );
        } else {
            let _ = writeln!(out, "    <li><code>{}</code></li>", escape_html(path));
        }
    }
    out.push_str("  </ul>\n</details>\n");

    out.push_str("<footer>Generated by <code>ai-security-review</code> — advisory output only; verify findings in source before changing production code.</footer>\n");
    out.push_str("</div>\n");
    out.push_str(HTML_SCRIPT);
    out.push_str("</body>\n</html>\n");
    out
}

fn render_coverage_section(out: &mut String, report: &Value) {
    let mut rows: Vec<(String, String, String)> = Vec::new();
    if let Some(consensus) = report.get("consensus").and_then(Value::as_object) {
        if let Some(cov) = consensus.get("coverage").and_then(Value::as_object) {
            for (cat, entry) in cov {
                rows.push(("owasp".into(), cat.clone(), format_consensus_cov(entry)));
            }
        } else if let Some(skills) = consensus.get("skills").and_then(Value::as_object) {
            for (skill, block) in skills {
                if let Some(cov) = block.get("coverage").and_then(Value::as_object) {
                    for (cat, entry) in cov {
                        rows.push((skill.clone(), cat.clone(), format_consensus_cov(entry)));
                    }
                }
            }
        }
    } else if let Some(cov) = report.get("coverage").and_then(Value::as_object) {
        for (cat, status) in cov {
            rows.push((
                "owasp".into(),
                cat.clone(),
                status.as_str().unwrap_or("").to_owned(),
            ));
        }
    } else if let Some(skills) = report.get("skills").and_then(Value::as_object) {
        for (skill, block) in skills {
            if let Some(cov) = block.get("coverage").and_then(Value::as_object) {
                for (cat, status) in cov {
                    rows.push((
                        skill.clone(),
                        cat.clone(),
                        status.as_str().unwrap_or("").to_owned(),
                    ));
                }
            }
        }
    }

    if rows.is_empty() {
        return;
    }
    out.push_str("<details class=\"card\">\n");
    let _ = writeln!(
        out,
        "  <summary>Coverage matrix ({} categories)</summary>",
        rows.len()
    );
    out.push_str("  <table class=\"tbl\"><thead><tr><th>Skill</th><th>Category</th><th>Status</th></tr></thead><tbody>\n");
    for (skill, cat, status) in rows {
        let _ = writeln!(
            out,
            "    <tr><td><code>{}</code></td><td><code>{}</code></td><td>{}</td></tr>",
            escape_html(&skill),
            escape_html(&cat),
            escape_html(&status),
        );
    }
    out.push_str("  </tbody></table>\n</details>\n");
}

fn format_consensus_cov(entry: &Value) -> String {
    let agreement = entry
        .get("agreement")
        .and_then(Value::as_str)
        .unwrap_or("unknown");
    if let Some(status) = entry.get("status").and_then(Value::as_str) {
        return format!("{agreement}: {status}");
    }
    if let Some(by_model) = entry.get("by_model").and_then(Value::as_object) {
        let detail = by_model
            .iter()
            .map(|(m, v)| format!("{m}={}", v.as_str().unwrap_or("?")))
            .collect::<Vec<_>>()
            .join(", ");
        return format!("{agreement} ({detail})");
    }
    agreement.to_owned()
}

fn push_meta(out: &mut String, label: &str, value: &str, mono: bool) {
    let inner = if mono {
        format!("<code>{}</code>", escape_html(value))
    } else {
        escape_html(value)
    };
    let _ = writeln!(
        out,
        "    <div class=\"meta-item\"><span class=\"meta-label\">{}</span><span class=\"meta-val\">{}</span></div>",
        escape_html(label),
        inner
    );
}

fn push_kpi(out: &mut String, label: &str, value: u64, extra_class: &str) {
    let _ = writeln!(
        out,
        "  <div class=\"kpi {extra_class}\"><div class=\"kpi-num\">{value}</div><div class=\"kpi-label\">{}</div></div>",
        escape_html(label)
    );
}

fn push_field(out: &mut String, label: &str, value: &str) {
    let _ = writeln!(
        out,
        "        <dt>{}</dt><dd>{}</dd>",
        escape_html(label),
        escape_html(value)
    );
}

fn string_list(value: &Value) -> Vec<String> {
    value
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

pub fn escape_html(input: &str) -> String {
    let mut escaped = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#x27;"),
            _ => escaped.push(ch),
        }
    }
    escaped
}

const HTML_HEAD: &str = r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline';">
<style>
  :root {
    --bg: #f6f8fa; --surface: #ffffff; --border: #d8dee4; --text: #1f2328; --muted: #59636e;
    --accent: #0969da; --red-bg: #ffebe9; --red-fg: #cf222e; --amber-bg: #fff8c5; --amber-fg: #9a6700;
    --ok-bg: #dafbe1; --ok-fg: #1a7f37; --blue-bg: #ddf4ff; --blue-fg: #0969da; --chip-bg: #eff1f3;
  }
  @media (prefers-color-scheme: dark) {
    :root {
      --bg: #0d1117; --surface: #161b22; --border: #30363d; --text: #e6edf3; --muted: #8b949e;
      --accent: #58a6ff; --red-bg: #3d161b; --red-fg: #ff7b72; --amber-bg: #3b2e07; --amber-fg: #e3b341;
      --ok-bg: #12331f; --ok-fg: #3fb950; --blue-bg: #132c47; --blue-fg: #79c0ff; --chip-bg: #21262d;
    }
  }
  * { box-sizing: border-box; }
  body { margin: 0; font: 14px/1.5 -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif; background: var(--bg); color: var(--text); }
  code { font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; font-size: 12.5px; }
  .wrap { max-width: 1120px; margin: 0 auto; padding: 24px 18px 48px; }
  .hero { background: var(--surface); border: 1px solid var(--border); border-radius: 12px; padding: 20px 22px; margin-bottom: 16px; }
  .hero-top { display: flex; justify-content: space-between; align-items: flex-start; gap: 12px; flex-wrap: wrap; }
  .eyebrow { font-size: 11px; text-transform: uppercase; letter-spacing: .08em; color: var(--muted); font-weight: 600; }
  h1 { margin: 2px 0 0; font-size: 22px; }
  h2 { margin: 0; font-size: 16px; }
  .status-badge { padding: 6px 12px; border-radius: 999px; font-weight: 600; font-size: 13px; }
  .badge-warn { background: var(--red-bg); color: var(--red-fg); }
  .badge-ok { background: var(--ok-bg); color: var(--ok-fg); }
  .meta-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(220px, 1fr)); gap: 10px 18px; margin-top: 16px; padding-top: 14px; border-top: 1px solid var(--border); }
  .meta-label { display: block; font-size: 11px; text-transform: uppercase; letter-spacing: .05em; color: var(--muted); }
  .meta-val { font-size: 13px; word-break: break-all; }
  .alert { margin-top: 14px; padding: 10px 14px; border-radius: 8px; background: var(--amber-bg); color: var(--amber-fg); font-size: 13px; }
  .alert ul { margin: 6px 0 0; padding-left: 18px; }
  .kpis { display: grid; grid-template-columns: repeat(auto-fit, minmax(135px, 1fr)); gap: 10px; margin-bottom: 16px; }
  .kpi { background: var(--surface); border: 1px solid var(--border); border-radius: 10px; padding: 14px; }
  .kpi-num { font-size: 24px; font-weight: 700; line-height: 1.1; }
  .kpi-label { font-size: 12px; color: var(--muted); margin-top: 4px; }
  .kpi-danger .kpi-num { color: var(--red-fg); }
  .kpi-ok .kpi-num { color: var(--ok-fg); }
  .card { background: var(--surface); border: 1px solid var(--border); border-radius: 12px; padding: 16px 20px; margin-bottom: 14px; }
  details.card > summary { cursor: pointer; font-weight: 600; font-size: 15px; list-style: none; }
  details.card > summary::-webkit-details-marker { display: none; }
  details.card > summary::before { content: "▸ "; color: var(--muted); }
  details.card[open] > summary::before { content: "▾ "; }
  .section-head { display: flex; justify-content: space-between; align-items: center; gap: 12px; flex-wrap: wrap; margin-bottom: 14px; }
  .controls { display: flex; gap: 6px; align-items: center; flex-wrap: wrap; }
  .btn { border: 1px solid var(--border); background: var(--surface); color: var(--text); padding: 5px 10px; border-radius: 6px; cursor: pointer; font-size: 12.5px; }
  .btn.active { background: var(--accent); color: #fff; border-color: var(--accent); }
  .toggle { font-size: 12.5px; color: var(--muted); display: inline-flex; align-items: center; gap: 4px; margin-left: 4px; cursor: pointer; }
  .search { border: 1px solid var(--border); background: var(--bg); color: var(--text); border-radius: 6px; padding: 5px 10px; font-size: 12.5px; min-width: 200px; }
  .findings { display: flex; flex-direction: column; gap: 12px; }
  .finding { border: 1px solid var(--border); border-radius: 10px; padding: 14px 16px; background: var(--bg); }
  .finding.is-refuted { opacity: .62; }
  .finding.hidden { display: none; }
  .finding-head { display: flex; justify-content: space-between; align-items: center; gap: 10px; flex-wrap: wrap; }
  .loc { font-weight: 600; color: var(--accent); word-break: break-all; }
  .pills { display: flex; gap: 6px; flex-wrap: wrap; }
  .pill { padding: 2px 8px; border-radius: 999px; font-size: 11.5px; font-weight: 600; }
  .pill-red { background: var(--red-bg); color: var(--red-fg); }
  .pill-amber { background: var(--amber-bg); color: var(--amber-fg); }
  .pill-blue { background: var(--blue-bg); color: var(--blue-fg); }
  .pill-muted { background: var(--chip-bg); color: var(--muted); }
  .finding-meta { margin-top: 6px; font-size: 12px; color: var(--muted); display: flex; gap: 16px; flex-wrap: wrap; }
  .fields { margin: 10px 0 0; display: grid; grid-template-columns: 110px 1fr; gap: 6px 12px; }
  .fields dt { font-weight: 600; color: var(--muted); font-size: 12.5px; }
  .fields dd { margin: 0; font-size: 13px; }
  .tbl { width: 100%; border-collapse: collapse; margin-top: 12px; font-size: 12.5px; }
  .tbl th, .tbl td { text-align: left; padding: 8px 10px; border-bottom: 1px solid var(--border); vertical-align: top; }
  .tbl th { color: var(--muted); font-weight: 600; }
  .file-list { margin: 10px 0 0; padding-left: 18px; }
  .file-list li { margin: 4px 0; }
  .muted { color: var(--muted); font-size: 12px; }
  .empty { color: var(--muted); margin: 6px 0 0; }
  footer { margin-top: 18px; text-align: center; font-size: 12px; color: var(--muted); }
  @media (max-width: 640px) { .fields { grid-template-columns: 1fr; } }
</style>
"#;

const HTML_SCRIPT: &str = r#"<script>
(() => {
  const cards = Array.from(document.querySelectorAll('.finding'));
  if (!cards.length) return;
  let filter = 'all';
  const buttons = document.querySelectorAll('.controls .btn');
  const hideRefuted = document.getElementById('hideRefuted');
  const searchBox = document.getElementById('searchBox');
  function apply() {
    const q = (searchBox.value || '').trim().toLowerCase();
    for (const el of cards) {
      const status = el.dataset.status;
      const actionable = el.dataset.actionable === 'true';
      const refuted = el.dataset.refuted === 'true';
      const text = el.dataset.search || '';
      let show = true;
      if (filter === 'actionable' && !actionable) show = false;
      if (filter === 'source_supported' && status !== 'source_supported') show = false;
      if (filter === 'needs_validation' && status !== 'needs_validation') show = false;
      if (hideRefuted.checked && refuted) show = false;
      if (q && !text.includes(q)) show = false;
      el.classList.toggle('hidden', !show);
    }
  }
  buttons.forEach(btn => btn.addEventListener('click', () => {
    buttons.forEach(b => b.classList.remove('active'));
    btn.classList.add('active');
    filter = btn.dataset.filter;
    apply();
  }));
  hideRefuted.addEventListener('change', apply);
  searchBox.addEventListener('input', apply);
})();
</script>
"#;
