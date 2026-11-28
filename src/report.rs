use crate::skills::{SkillPack, category_set};
use crate::types::{Finding, FindingStatus, MAX_FINDINGS, Review, SkillReviews};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fs::OpenOptions;
use std::io::Write;

pub fn model_entry(model: &str, reviews: &SkillReviews) -> Value {
    match reviews {
        SkillReviews::Single(review) => json!({
            "model": model,
            "coverage": review.coverage,
            "findings": review.findings,
        }),
        SkillReviews::Multi(map) => json!({
            "model": model,
            "skills": map,
        }),
    }
}

pub fn skill_map_from_entry(entry: &Value, skill_ids: &[String]) -> Result<Value, Box<dyn Error>> {
    if let Some(skills) = entry.get("skills") {
        return Ok(skills.clone());
    }
    if skill_ids.len() == 1 {
        return Ok(json!({
            skill_ids[0].clone(): {
                "coverage": entry["coverage"].clone(),
                "findings": entry["findings"].clone(),
            }
        }));
    }
    Err("model entry is missing skills".into())
}

pub fn reviews_from_entry(
    entry: &Value,
    skill_ids: &[String],
) -> Result<SkillReviews, Box<dyn Error>> {
    if let Some(skills) = entry.get("skills") {
        let mut map = BTreeMap::new();
        for id in skill_ids {
            let review: Review = serde_json::from_value(skills[id].clone())?;
            map.insert(id.clone(), review);
        }
        return Ok(SkillReviews::Multi(map));
    }
    if skill_ids.len() == 1 {
        let review: Review = serde_json::from_value(json!({
            "coverage": entry["coverage"],
            "findings": entry["findings"],
        }))?;
        return Ok(SkillReviews::Single(review));
    }
    Err("could not rebuild skill reviews from model entry".into())
}

pub fn flatten_findings_for_critic(
    per_model: &[Value],
    skill_ids: &[String],
) -> Result<(Vec<Value>, bool), Box<dyn Error>> {
    let mut supported = Vec::new();
    let mut needs_val = Vec::new();
    let mut seen = BTreeSet::new();

    for entry in per_model {
        let reviews = reviews_from_entry(entry, skill_ids)?;
        match reviews {
            SkillReviews::Single(review) => {
                let skill = skill_ids
                    .first()
                    .map(String::as_str)
                    .unwrap_or("owasp")
                    .to_owned();
                push_findings_for_critic(
                    &skill,
                    review.findings,
                    &mut seen,
                    &mut supported,
                    &mut needs_val,
                );
            }
            SkillReviews::Multi(map) => {
                for (skill, review) in map {
                    push_findings_for_critic(
                        &skill,
                        review.findings,
                        &mut seen,
                        &mut supported,
                        &mut needs_val,
                    );
                }
            }
        }
    }

    supported.extend(needs_val);
    let truncated = supported.len() > MAX_FINDINGS;
    supported.truncate(MAX_FINDINGS);
    Ok((supported, truncated))
}

fn push_findings_for_critic(
    skill: &str,
    findings: Vec<Finding>,
    seen: &mut BTreeSet<(String, String, String, usize)>,
    supported: &mut Vec<Value>,
    needs_val: &mut Vec<Value>,
) {
    for finding in findings {
        let key = (
            skill.to_owned(),
            finding.category.clone(),
            finding.path.clone(),
            finding.line,
        );
        if !seen.insert(key) {
            continue;
        }
        let is_supported = finding.status == FindingStatus::SourceSupported;
        let value = json!({
            "skill": skill,
            "category": finding.category,
            "path": finding.path,
            "line": finding.line,
            "status": finding.status,
            "evidence": finding.evidence,
            "impact": finding.impact,
            "remediation": finding.remediation,
            "missing_fact": finding.missing_fact,
        });
        if is_supported {
            supported.push(value);
        } else {
            needs_val.push(value);
        }
    }
}

pub fn build_multi_consensus(
    models: &[String],
    skill_ids: &[String],
    reviews: &[SkillReviews],
    packs: &[&SkillPack],
) -> Value {
    if skill_ids == ["owasp"] {
        let flat: Vec<Review> = reviews
            .iter()
            .map(|entry| match entry {
                SkillReviews::Single(review) => review.clone(),
                SkillReviews::Multi(map) => map["owasp"].clone(),
            })
            .collect();
        return build_consensus(models, &flat, packs[0]);
    }
    let mut by_skill = BTreeMap::new();
    for pack in packs {
        let flat: Vec<Review> = reviews
            .iter()
            .map(|entry| match entry {
                SkillReviews::Single(review) => review.clone(),
                SkillReviews::Multi(map) => map[pack.id].clone(),
            })
            .collect();
        by_skill.insert(pack.id.to_owned(), build_consensus(models, &flat, pack));
    }
    json!({ "skills": by_skill })
}

pub fn build_consensus(models: &[String], reviews: &[Review], pack: &SkillPack) -> Value {
    let mut coverage = BTreeMap::new();
    for category in category_set(pack) {
        let mut by_model = BTreeMap::new();
        for (model, review) in models.iter().zip(reviews.iter()) {
            if let Some(status) = review.coverage.get(&category) {
                by_model.insert(model.clone(), status.clone());
            }
        }
        let values: BTreeSet<_> = by_model.values().cloned().collect();
        let agreement = if values.len() == 1 {
            "unanimous"
        } else {
            "disputed"
        };
        let status = if values.len() == 1 {
            by_model.values().next().cloned()
        } else {
            None
        };
        coverage.insert(
            category,
            json!({
                "agreement": agreement,
                "status": status,
                "by_model": by_model,
            }),
        );
    }

    let mut groups: BTreeMap<(String, String, usize), Vec<(String, Finding)>> = BTreeMap::new();
    for (model, review) in models.iter().zip(reviews.iter()) {
        for finding in &review.findings {
            let key = (finding.category.clone(), finding.path.clone(), finding.line);
            let matched = groups
                .keys()
                .find(|(category, path, line)| {
                    category == &finding.category
                        && path == &finding.path
                        && line.abs_diff(finding.line) <= 2
                })
                .cloned();
            let bucket = matched.unwrap_or(key);
            groups
                .entry(bucket)
                .or_default()
                .push((model.clone(), finding.clone()));
        }
    }

    let mut findings = Vec::new();
    for ((category, path, line), entries) in groups {
        let model_names: Vec<_> = entries.iter().map(|(model, _)| model.clone()).collect();
        let confidence = if model_names.len() == models.len() {
            "high"
        } else if model_names.len() > 1 {
            "medium"
        } else {
            "low"
        };
        let statuses: BTreeMap<_, _> = entries
            .iter()
            .map(|(model, finding)| (model.clone(), finding.status.clone()))
            .collect();
        let evidence_summary = entries
            .first()
            .map(|(_, finding)| finding.evidence.clone())
            .unwrap_or_default();
        findings.push(json!({
            "confidence": confidence,
            "models": model_names,
            "skill": pack.id,
            "category": category,
            "path": path,
            "line": line,
            "statuses": statuses,
            "evidence_summary": evidence_summary,
        }));
    }

    json!({
        "coverage": coverage,
        "findings": findings,
    })
}

#[derive(Clone, Debug)]
struct FlatFinding {
    model: String,
    skill: String,
    category: String,
    path: String,
    line: usize,
    status: String,
    evidence: String,
    impact: String,
    remediation: String,
    missing_fact: Option<String>,
}

fn collect_flat_findings(report: &Value) -> Vec<FlatFinding> {
    let mut out = Vec::new();
    if let Some(per_model) = report.get("per_model").and_then(Value::as_array) {
        for entry in per_model {
            let model = entry
                .get("model")
                .and_then(Value::as_str)
                .unwrap_or("unknown");
            collect_model_findings(model, entry, &mut out);
        }
    } else {
        let model = report
            .get("model")
            .and_then(Value::as_str)
            .unwrap_or("unknown");
        collect_model_findings(model, report, &mut out);
    }
    out
}

fn collect_model_findings(model: &str, container: &Value, out: &mut Vec<FlatFinding>) {
    if let Some(findings) = container.get("findings").and_then(Value::as_array) {
        let default_skill = container
            .get("selected_skills")
            .and_then(Value::as_array)
            .and_then(|arr| arr.first())
            .and_then(Value::as_str)
            .unwrap_or("owasp");
        push_raw_findings(model, default_skill, findings, out);
    }
    if let Some(skills) = container.get("skills").and_then(Value::as_object) {
        for (skill, block) in skills {
            if let Some(findings) = block.get("findings").and_then(Value::as_array) {
                push_raw_findings(model, skill, findings, out);
            }
        }
    }
}

fn push_raw_findings(model: &str, skill: &str, findings: &[Value], out: &mut Vec<FlatFinding>) {
    for item in findings {
        let Some(path) = item.get("path").and_then(Value::as_str) else {
            continue;
        };
        let Some(category) = item.get("category").and_then(Value::as_str) else {
            continue;
        };
        let line = item.get("line").and_then(Value::as_u64).unwrap_or(0) as usize;
        if line == 0 {
            continue;
        }
        out.push(FlatFinding {
            model: model.to_owned(),
            skill: skill.to_owned(),
            category: category.to_owned(),
            path: path.to_owned(),
            line,
            status: item
                .get("status")
                .and_then(Value::as_str)
                .unwrap_or("needs_validation")
                .to_owned(),
            evidence: item
                .get("evidence")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            impact: item
                .get("impact")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            remediation: item
                .get("remediation")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            missing_fact: item
                .get("missing_fact")
                .and_then(Value::as_str)
                .map(str::to_owned),
        });
    }
}

#[derive(Clone, Debug)]
pub struct UniqueLocation {
    pub path: String,
    pub line: usize,
    pub skills: BTreeSet<String>,
    pub categories: BTreeSet<String>,
    pub models: BTreeSet<String>,
    pub status: String,
    pub evidence: String,
    pub impact: String,
    pub remediation: String,
    pub missing_fact: Option<String>,
    pub critic_verdicts: Vec<String>,
}

impl UniqueLocation {
    pub fn is_refuted(&self) -> bool {
        !self.critic_verdicts.is_empty()
            && self
                .critic_verdicts
                .iter()
                .all(|verdict| matches!(verdict.as_str(), "refuted" | "unsafe_to_report"))
    }

    pub fn to_json(&self) -> Value {
        json!({
            "path": self.path,
            "line": self.line,
            "skills": self.skills.iter().collect::<Vec<_>>(),
            "categories": self.categories.iter().collect::<Vec<_>>(),
            "models": self.models.iter().collect::<Vec<_>>(),
            "status": self.status,
            "critic_verdicts": self.critic_verdicts,
            "evidence": self.evidence,
            "impact": self.impact,
            "remediation": self.remediation,
            "missing_fact": self.missing_fact,
        })
    }
}

pub fn build_unique_locations(report: &Value) -> Vec<UniqueLocation> {
    let mut flat = collect_flat_findings(report);
    flat.sort_by(|left, right| {
        left.path
            .cmp(&right.path)
            .then(left.line.cmp(&right.line))
            .then(left.skill.cmp(&right.skill))
            .then(left.category.cmp(&right.category))
    });
    let critic_map = index_critic_verdicts(report);

    let mut groups: BTreeMap<(String, usize), Vec<FlatFinding>> = BTreeMap::new();
    for item in flat {
        let matched = groups
            .keys()
            .find(|(path, line)| path == &item.path && line.abs_diff(item.line) <= 2)
            .cloned();
        let bucket = matched.unwrap_or_else(|| (item.path.clone(), item.line));
        groups.entry(bucket).or_default().push(item);
    }

    let mut unique = Vec::new();
    for ((path, line), entries) in groups {
        let mut skills = BTreeSet::new();
        let mut categories = BTreeSet::new();
        let mut models = BTreeSet::new();
        let mut verdicts = Vec::new();
        let mut has_supported = false;

        for entry in &entries {
            skills.insert(entry.skill.clone());
            categories.insert(entry.category.clone());
            models.insert(entry.model.clone());
            if entry.status == "source_supported" {
                has_supported = true;
            }
            if let Some(verdict) = critic_map.get(&(
                entry.skill.clone(),
                entry.category.clone(),
                entry.path.clone(),
                entry.line,
            )) && !verdicts.contains(verdict)
            {
                verdicts.push(verdict.clone());
            }
        }

        let representative = entries
            .iter()
            .find(|entry| entry.status == "source_supported")
            .unwrap_or(&entries[0]);
        let status = if has_supported {
            "source_supported".to_owned()
        } else {
            "needs_validation".to_owned()
        };
        unique.push(UniqueLocation {
            path,
            line,
            skills,
            categories,
            models,
            status,
            evidence: representative.evidence.clone(),
            impact: representative.impact.clone(),
            remediation: representative.remediation.clone(),
            missing_fact: if has_supported {
                None
            } else {
                representative.missing_fact.clone()
            },
            critic_verdicts: verdicts,
        });
    }
    unique
}

pub fn build_unique_findings_json(report: &Value) -> Vec<Value> {
    build_unique_locations(report)
        .into_iter()
        .map(|loc| loc.to_json())
        .collect()
}

fn index_critic_verdicts(report: &Value) -> BTreeMap<(String, String, String, usize), String> {
    let mut map = BTreeMap::new();
    let Some(reviews) = report
        .get("critic")
        .and_then(|critic| critic.get("reviews"))
        .and_then(Value::as_array)
    else {
        return map;
    };
    for item in reviews {
        let (Some(skill), Some(category), Some(path), Some(line), Some(verdict)) = (
            item.get("skill").and_then(Value::as_str),
            item.get("category").and_then(Value::as_str),
            item.get("path").and_then(Value::as_str),
            item.get("line").and_then(Value::as_u64),
            item.get("verdict").and_then(Value::as_str),
        ) else {
            continue;
        };
        map.insert(
            (
                skill.to_owned(),
                category.to_owned(),
                path.to_owned(),
                line as usize,
            ),
            verdict.to_owned(),
        );
    }
    map
}

fn consensus_findings_list(report: &Value) -> Vec<&Value> {
    let Some(consensus) = report.get("consensus").and_then(Value::as_object) else {
        return Vec::new();
    };
    if let Some(findings) = consensus.get("findings").and_then(Value::as_array) {
        return findings.iter().collect();
    }
    let Some(skills) = consensus.get("skills").and_then(Value::as_object) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for block in skills.values() {
        if let Some(findings) = block.get("findings").and_then(Value::as_array) {
            out.extend(findings.iter());
        }
    }
    out
}

pub fn build_summary(report: &Value) -> Value {
    let flat = collect_flat_findings(report);
    let unique = build_unique_locations(report);
    let consensus = consensus_findings_list(report);

    let source_supported = flat
        .iter()
        .filter(|item| item.status == "source_supported")
        .count();
    let needs_validation = flat
        .iter()
        .filter(|item| item.status == "needs_validation")
        .count();

    let high = consensus
        .iter()
        .filter(|item| item.get("confidence").and_then(Value::as_str) == Some("high"))
        .count();
    let medium = consensus
        .iter()
        .filter(|item| item.get("confidence").and_then(Value::as_str) == Some("medium"))
        .count();
    let low = consensus
        .iter()
        .filter(|item| item.get("confidence").and_then(Value::as_str) == Some("low"))
        .count();

    let mut sound = 0usize;
    let mut overstated = 0usize;
    let mut unsafe_to_report = 0usize;
    let mut refuted = 0usize;
    if let Some(reviews) = report
        .get("critic")
        .and_then(|c| c.get("reviews"))
        .and_then(Value::as_array)
    {
        for item in reviews {
            match item.get("verdict").and_then(Value::as_str) {
                Some("sound") => sound += 1,
                Some("overstated") => overstated += 1,
                Some("unsafe_to_report") => unsafe_to_report += 1,
                Some("refuted") => refuted += 1,
                _ => {}
            }
        }
    }

    let models: Vec<String> = report
        .get("models")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_else(|| {
            report
                .get("model")
                .and_then(Value::as_str)
                .map(|m| vec![m.to_owned()])
                .unwrap_or_default()
        });

    let selected_skills: Vec<String> = report
        .get("selected_skills")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_else(|| {
            if report.get("coverage").is_some() {
                vec!["owasp".into()]
            } else {
                Vec::new()
            }
        });

    let failed_model_count = report
        .get("failed_models")
        .and_then(Value::as_array)
        .map_or(0, Vec::len);

    // Distinct actionable locations:
    // - Multi-model with >=2 active models: unique locations agreed on by all active models and not refuted
    // - Single-model (or 1 surviving model): unique source_supported locations not refuted
    let actionable = if models.len() >= 2 && !consensus.is_empty() {
        unique
            .iter()
            .filter(|loc| loc.models.len() == models.len() && !loc.is_refuted())
            .count()
    } else {
        unique
            .iter()
            .filter(|loc| loc.status == "source_supported" && !loc.is_refuted())
            .count()
    };

    json!({
        "reviewed_commit": report.get("reviewed_commit").cloned().unwrap_or(Value::Null),
        "reviewed_paths": report.get("reviewed_paths").cloned().unwrap_or_else(|| json!([])),
        "models": models,
        "failed_model_count": failed_model_count,
        "selected_skills": selected_skills,
        "finding_count": flat.len(),
        "unique_finding_count": unique.len(),
        "source_supported_count": source_supported,
        "needs_validation_count": needs_validation,
        "consensus_high_count": high,
        "consensus_medium_count": medium,
        "consensus_low_count": low,
        "critic_status": report.get("critic").and_then(|c| c.get("status")).cloned().unwrap_or(Value::Null),
        "critic_counts": {
            "sound": sound,
            "overstated": overstated,
            "unsafe_to_report": unsafe_to_report,
            "refuted": refuted,
        },
        "actionable_count": actionable,
        "has_findings": !flat.is_empty(),
        "has_actionable": actionable > 0,
    })
}

pub fn build_sarif(report: &Value) -> Value {
    let unique = build_unique_locations(report);
    let mut rule_ids = BTreeSet::new();
    let mut results = Vec::new();

    for loc in &unique {
        let primary_rule = loc
            .categories
            .iter()
            .next()
            .cloned()
            .unwrap_or_else(|| "REVIEW".into());
        rule_ids.insert(primary_rule.clone());

        let level = if loc.is_refuted() {
            "note"
        } else if loc.status == "source_supported"
            && !loc.critic_verdicts.iter().any(|v| v == "overstated")
        {
            "error"
        } else {
            "warning"
        };

        let mut message = format!("{} Impact: {}", loc.evidence, loc.impact);
        if !loc.remediation.is_empty() {
            message.push_str(&format!(" Remediation: {}", loc.remediation));
        }
        if let Some(missing) = loc.missing_fact.as_deref() {
            message.push_str(&format!(" Missing fact: {missing}"));
        }

        results.push(json!({
            "ruleId": primary_rule,
            "level": level,
            "message": { "text": message },
            "locations": [{
                "physicalLocation": {
                    "artifactLocation": { "uri": loc.path },
                    "region": { "startLine": loc.line }
                }
            }],
            "properties": {
                "skills": loc.skills.iter().collect::<Vec<_>>(),
                "categories": loc.categories.iter().collect::<Vec<_>>(),
                "models": loc.models.iter().collect::<Vec<_>>(),
                "status": loc.status,
                "critic_verdicts": loc.critic_verdicts,
                "advisory": true,
            }
        }));
    }

    let rules: Vec<Value> = rule_ids
        .into_iter()
        .map(|id| {
            json!({
                "id": id,
                "name": id,
                "shortDescription": { "text": format!("Advisory security review category {id}") },
                "properties": { "tags": ["security", "advisory"] }
            })
        })
        .collect();

    json!({
        "$schema": "https://json.schemastore.org/sarif-2.1.0.json",
        "version": "2.1.0",
        "runs": [{
            "tool": {
                "driver": {
                    "name": "ai-security-review",
                    "version": env!("CARGO_PKG_VERSION"),
                    "informationUri": "https://github.com/solutionforest/ai-security-review",
                    "rules": rules,
                }
            },
            "results": results,
        }]
    })
}

pub fn write_github_output(summary: &Value, path: &str) -> Result<(), Box<dyn Error>> {
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    let models = summary["models"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(",")
        })
        .unwrap_or_default();
    let skills = summary["selected_skills"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(",")
        })
        .unwrap_or_default();

    writeln!(
        file,
        "reviewed_commit={}",
        summary["reviewed_commit"].as_str().unwrap_or("")
    )?;
    writeln!(file, "finding_count={}", summary["finding_count"])?;
    writeln!(
        file,
        "unique_finding_count={}",
        summary["unique_finding_count"]
    )?;
    writeln!(
        file,
        "source_supported_count={}",
        summary["source_supported_count"]
    )?;
    writeln!(
        file,
        "needs_validation_count={}",
        summary["needs_validation_count"]
    )?;
    writeln!(
        file,
        "consensus_high_count={}",
        summary["consensus_high_count"]
    )?;
    writeln!(file, "actionable_count={}", summary["actionable_count"])?;
    writeln!(file, "has_findings={}", summary["has_findings"])?;
    writeln!(file, "has_actionable={}", summary["has_actionable"])?;
    writeln!(file, "models={models}")?;
    writeln!(file, "selected_skills={skills}")?;
    writeln!(
        file,
        "summary_json<<EOF\n{}\nEOF",
        serde_json::to_string(summary)?
    )?;
    Ok(())
}

pub fn write_step_summary(summary: &Value, path: &str) -> Result<(), Box<dyn Error>> {
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    let models = summary["models"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default();
    let skills = summary["selected_skills"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default();

    writeln!(file, "## AI security review summary\n")?;
    writeln!(
        file,
        "- commit: `{}`",
        summary["reviewed_commit"].as_str().unwrap_or("unknown")
    )?;
    writeln!(
        file,
        "- models: {}",
        if models.is_empty() { "(none)" } else { &models }
    )?;
    writeln!(
        file,
        "- skills: {}",
        if skills.is_empty() { "(none)" } else { &skills }
    )?;
    writeln!(
        file,
        "- findings: **{}** ({} unique locations; source_supported={}, needs_validation={})",
        summary["finding_count"],
        summary["unique_finding_count"],
        summary["source_supported_count"],
        summary["needs_validation_count"],
    )?;
    writeln!(file, "- actionable: **{}**", summary["actionable_count"])?;

    let high = summary["consensus_high_count"].as_u64().unwrap_or(0);
    let med = summary["consensus_medium_count"].as_u64().unwrap_or(0);
    let low = summary["consensus_low_count"].as_u64().unwrap_or(0);
    if high > 0 || med > 0 || low > 0 {
        writeln!(file, "- consensus: high={high}, medium={med}, low={low}")?;
    }
    if let Some(status) = summary["critic_status"].as_str() {
        let counts = &summary["critic_counts"];
        writeln!(
            file,
            "- critic: {status} (sound={}, overstated={}, unsafe_to_report={}, refuted={})",
            counts["sound"], counts["overstated"], counts["unsafe_to_report"], counts["refuted"]
        )?;
    }
    let failed = summary["failed_model_count"].as_u64().unwrap_or(0);
    if failed > 0 {
        writeln!(file, "- failed_models: {failed}")?;
    }
    writeln!(file)?;
    Ok(())
}
