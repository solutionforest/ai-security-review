use crate::skills::{SkillPack, category_set};
use crate::types::{
    Completion, Coverage, CriticItem, CriticResponse, FindingStatus, MAX_FINDINGS, Review,
    SkillReviews,
};
use std::collections::BTreeMap;
use std::error::Error;

pub fn parse_review(
    body: &[u8],
    files: &BTreeMap<String, String>,
    skills: &[&SkillPack],
) -> Result<SkillReviews, Box<dyn Error>> {
    let completion: Completion =
        serde_json::from_slice(body).map_err(|_| "invalid model API response envelope")?;
    let [choice] = completion.choices.as_slice() else {
        return Err("expected exactly one model result".into());
    };
    let content = choice
        .message
        .content
        .as_deref()
        .ok_or("the model returned no review")?;
    if content.trim().is_empty() {
        return Err(format!(
            "the model returned empty content (finish_reason={})",
            choice.finish_reason
        )
        .into());
    }
    if !matches!(choice.finish_reason.as_str(), "stop" | "length") {
        return Err(format!(
            "the model did not finish the review (finish_reason={})",
            choice.finish_reason
        )
        .into());
    }
    let json_text = extract_json_object(content);
    let value: serde_json::Value = serde_json::from_str(json_text).map_err(|_| {
        format!(
            "invalid or truncated review JSON (finish_reason={})",
            choice.finish_reason
        )
    })?;
    if skills.len() == 1 {
        let review: Review = serde_json::from_value(value)
            .map_err(|_| "invalid review JSON for the selected skill")?;
        validate_review(&review, files, skills[0])?;
        return Ok(SkillReviews::Single(review));
    }
    let Some(map) = value.get("skills").and_then(|entry| entry.as_object()) else {
        return Err("multi-skill review JSON must contain a skills object".into());
    };
    let mut reviews = BTreeMap::new();
    for pack in skills {
        let Some(entry) = map.get(pack.id) else {
            return Err(format!("multi-skill review is missing skill '{}'", pack.id).into());
        };
        let review: Review = serde_json::from_value(entry.clone())
            .map_err(|_| format!("invalid review JSON for skill '{}'", pack.id))?;
        validate_review(&review, files, pack)?;
        reviews.insert(pack.id.to_owned(), review);
    }
    if map.len() != skills.len() {
        return Err("multi-skill review contains unexpected skill IDs".into());
    }
    Ok(SkillReviews::Multi(reviews))
}

pub fn validate_review(
    review: &Review,
    files: &BTreeMap<String, String>,
    pack: &SkillPack,
) -> Result<(), Box<dyn Error>> {
    let expected = category_set(pack);
    if review.coverage.keys().ne(expected.iter()) {
        return Err(format!(
            "coverage for skill '{}' must include all of its category IDs",
            pack.id
        )
        .into());
    }
    if review.findings.len() > MAX_FINDINGS {
        return Err(format!("findings must not exceed {MAX_FINDINGS} items").into());
    }
    for finding in &review.findings {
        let line_count = files
            .get(&finding.path)
            .map_or(0, |source| source.lines().count());
        if !expected.contains(&finding.category) || finding.line == 0 || finding.line > line_count {
            return Err(format!(
                "a finding in skill '{}' contains an invalid category or source location",
                pack.id
            )
            .into());
        }
        if review.coverage.get(&finding.category) == Some(&Coverage::NotApplicable) {
            return Err(format!(
                "skill '{}' has a finding for a not_applicable category",
                pack.id
            )
            .into());
        }
        if [&finding.evidence, &finding.impact, &finding.remediation]
            .iter()
            .any(|field| field.trim().is_empty())
        {
            return Err("a finding is missing evidence, impact, or remediation".into());
        }
        match finding.status {
            FindingStatus::NeedsValidation => {
                if finding
                    .missing_fact
                    .as_deref()
                    .is_none_or(|fact| fact.trim().is_empty())
                {
                    return Err("a finding needs a specific missing fact for validation".into());
                }
            }
            FindingStatus::SourceSupported => {
                if finding
                    .missing_fact
                    .as_deref()
                    .is_some_and(|fact| !fact.trim().is_empty())
                {
                    return Err("source_supported findings must set missing_fact to null".into());
                }
            }
        }
    }
    Ok(())
}

pub fn parse_critic(
    body: &[u8],
    expected: &[serde_json::Value],
    source: &serde_json::Value,
) -> Result<Vec<CriticItem>, Box<dyn Error>> {
    let completion: Completion =
        serde_json::from_slice(body).map_err(|_| "invalid critic API response envelope")?;
    let [choice] = completion.choices.as_slice() else {
        return Err("expected exactly one critic result".into());
    };
    let content = choice
        .message
        .content
        .as_deref()
        .ok_or("the critic returned no review")?;
    if content.trim().is_empty() {
        return Err(format!(
            "the critic returned empty content (finish_reason={})",
            choice.finish_reason
        )
        .into());
    }
    if !matches!(choice.finish_reason.as_str(), "stop" | "length") {
        return Err(format!(
            "the critic did not finish (finish_reason={})",
            choice.finish_reason
        )
        .into());
    }
    let json_text = extract_json_object(content);
    let parsed: CriticResponse = serde_json::from_str(json_text).map_err(|_| {
        format!(
            "invalid or truncated critic JSON (finish_reason={})",
            choice.finish_reason
        )
    })?;
    validate_critic(&parsed.reviews, expected, source)?;
    Ok(parsed.reviews)
}

/// Trim whitespace and unwrap a single outer markdown code fence (e.g. ```json ... ```).
pub fn extract_json_object(content: &str) -> &str {
    let trimmed = content.trim();
    let Some(rest) = trimmed.strip_prefix("```") else {
        return trimmed;
    };
    let Some(first_newline) = rest.find('\n') else {
        return trimmed;
    };
    let body = &rest[first_newline + 1..];
    let Some(inner) = body.trim_end().strip_suffix("```") else {
        return trimmed;
    };
    inner.trim()
}

pub fn validate_critic(
    reviews: &[CriticItem],
    expected: &[serde_json::Value],
    source: &serde_json::Value,
) -> Result<(), Box<dyn Error>> {
    if reviews.len() != expected.len() {
        return Err(format!(
            "critic must return exactly {} reviews (got {})",
            expected.len(),
            reviews.len()
        )
        .into());
    }
    let files = source
        .as_object()
        .ok_or("critic source payload must be an object")?;
    for (item, expected_finding) in reviews.iter().zip(expected.iter()) {
        if item.skill != expected_finding["skill"].as_str().unwrap_or_default()
            || item.category != expected_finding["category"].as_str().unwrap_or_default()
            || item.path != expected_finding["path"].as_str().unwrap_or_default()
            || item.line != expected_finding["line"].as_u64().unwrap_or(0) as usize
        {
            return Err("critic review order/identity does not match input findings".into());
        }
        let Some(text) = files.get(&item.path).and_then(|value| value.as_str()) else {
            return Err("critic referenced an unknown path".into());
        };
        let line_count = text.lines().count();
        if item.line == 0 || item.line > line_count {
            return Err("critic referenced an invalid line".into());
        }
        if item.note.trim().is_empty() {
            return Err("critic note must not be empty".into());
        }
    }
    Ok(())
}
