use crate::detect::{StackProfile, detect_stack};
use crate::types::LineRange;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

#[derive(Clone, Copy)]
pub struct SkillPack {
    pub id: &'static str,
    pub categories: &'static [&'static str],
    pub body: &'static str,
}

const COMMON: &str = include_str!("skills/common.md");

pub const CATALOG: &[SkillPack] = &[
    SkillPack {
        id: "owasp",
        categories: &[
            "A01:2025", "A02:2025", "A03:2025", "A04:2025", "A05:2025", "A06:2025", "A07:2025",
            "A08:2025", "A09:2025", "A10:2025",
        ],
        body: include_str!("skills/owasp.md"),
    },
    SkillPack {
        id: "secrets",
        categories: &["SEC01", "SEC02", "SEC03", "SEC04", "SEC05"],
        body: include_str!("skills/secrets.md"),
    },
    SkillPack {
        id: "asvs",
        categories: &[
            "ASVS-AUTH",
            "ASVS-AUTHZ",
            "ASVS-SESSION",
            "ASVS-VALID",
            "ASVS-CRYPTO",
        ],
        body: include_str!("skills/asvs.md"),
    },
    SkillPack {
        id: "controls",
        categories: &[
            "CTL01", "CTL02", "CTL03", "CTL04", "CTL05", "CTL06", "CTL07", "CTL08", "CTL09",
            "CTL10", "CTL11", "CTL12",
        ],
        body: include_str!("skills/controls.md"),
    },
    SkillPack {
        id: "llm",
        categories: &[
            "LLM01:2025",
            "LLM02:2025",
            "LLM03:2025",
            "LLM04:2025",
            "LLM05:2025",
            "LLM06:2025",
            "LLM07:2025",
            "LLM08:2025",
            "LLM09:2025",
            "LLM10:2025",
        ],
        body: include_str!("skills/llm.md"),
    },
    SkillPack {
        id: "aisvs",
        categories: &[
            "AISVS-INPUT",
            "AISVS-ACCESS",
            "AISVS-OUTPUT",
            "AISVS-RAG",
            "AISVS-AGENT",
            "AISVS-MCP",
            "AISVS-SUPPLY",
        ],
        body: include_str!("skills/aisvs.md"),
    },
    SkillPack {
        id: "diff",
        categories: &["DIFF01", "DIFF02", "DIFF03", "DIFF04", "DIFF05"],
        body: include_str!("skills/diff.md"),
    },
    SkillPack {
        id: "laravel",
        categories: &[
            "LAR01", "LAR02", "LAR03", "LAR04", "LAR05", "LAR06", "LAR07", "LAR08",
        ],
        body: include_str!("skills/laravel.md"),
    },
    SkillPack {
        id: "node",
        categories: &[
            "NODE01", "NODE02", "NODE03", "NODE04", "NODE05", "NODE06", "NODE07", "NODE08",
        ],
        body: include_str!("skills/node.md"),
    },
    SkillPack {
        id: "python",
        categories: &[
            "PY01", "PY02", "PY03", "PY04", "PY05", "PY06", "PY07", "PY08",
        ],
        body: include_str!("skills/python.md"),
    },
    SkillPack {
        id: "graphql",
        categories: &["GQL01", "GQL02", "GQL03", "GQL04", "GQL05", "GQL06"],
        body: include_str!("skills/graphql.md"),
    },
];

#[derive(Clone)]
pub struct SkillSelection {
    pub skills: Vec<&'static SkillPack>,
    pub stack: StackProfile,
    pub auto: bool,
}

pub fn resolve_skills(
    raw: Option<String>,
    files: &BTreeMap<String, String>,
    auto_diff: bool,
) -> Result<SkillSelection, Box<dyn Error>> {
    let stack = detect_stack(files);
    let raw = raw.unwrap_or_else(|| "owasp".into());
    let parts: Vec<_> = raw
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect();
    if parts.is_empty() {
        return Err("AI_REVIEW_SKILLS must list at least one skill or auto".into());
    }

    let wants_auto = parts.iter().any(|part| part.eq_ignore_ascii_case("auto"));
    let mut ids = Vec::new();
    let mut seen = BTreeSet::new();

    let mut push = |id: &str| -> Result<(), Box<dyn Error>> {
        if id.eq_ignore_ascii_case("auto") {
            return Ok(());
        }
        if !CATALOG.iter().any(|pack| pack.id == id) {
            return Err(format!(
                "unknown AI_REVIEW_SKILLS entry '{id}' (supported: auto, {})",
                CATALOG
                    .iter()
                    .map(|pack| pack.id)
                    .collect::<Vec<_>>()
                    .join(", ")
            )
            .into());
        }
        if seen.insert(id.to_owned()) {
            ids.push(id.to_owned());
        }
        Ok(())
    };

    if wants_auto && parts.len() == 1 {
        for id in &stack.recommended_skills {
            push(id)?;
        }
    } else {
        for part in &parts {
            push(part)?;
        }
        if wants_auto {
            for id in &stack.recommended_skills {
                push(id)?;
            }
        }
    }

    if auto_diff {
        push("diff")?;
    }

    if ids.is_empty() {
        seen.insert("owasp".into());
        ids.push("owasp".into());
    }
    if ids.len() > 7 {
        ids.truncate(7);
    }

    let skills = ids
        .iter()
        .map(|id| {
            CATALOG
                .iter()
                .find(|pack| pack.id == id.as_str())
                .expect("skill id validated")
        })
        .collect();

    Ok(SkillSelection {
        skills,
        stack,
        auto: wants_auto || auto_diff,
    })
}

pub fn compose_prompt(skills: &[&SkillPack]) -> String {
    compose_prompt_with_diff(skills, &BTreeMap::new())
}

pub fn compose_prompt_with_diff(
    skills: &[&SkillPack],
    changed_lines: &BTreeMap<String, Vec<LineRange>>,
) -> String {
    let mut prompt = String::from(COMMON);
    prompt.push_str("\n\nSelected skill packs: ");
    prompt.push_str(
        &skills
            .iter()
            .map(|pack| pack.id)
            .collect::<Vec<_>>()
            .join(", "),
    );
    prompt.push('\n');
    for pack in skills {
        prompt.push('\n');
        prompt.push_str(pack.body);
        prompt.push('\n');
    }
    if !changed_lines.is_empty() {
        prompt.push_str(
            "\nChanged line ranges in this diff (1-based; prioritize issues introduced or exposed by these lines):\n",
        );
        for (path, ranges) in changed_lines {
            let formatted = ranges
                .iter()
                .map(LineRange::format)
                .collect::<Vec<_>>()
                .join(", ");
            prompt.push_str(&format!("- {path}: {formatted}\n"));
        }
    }
    if skills.len() == 1 {
        prompt.push_str(
            "\nReturn a JSON object with exactly two keys, coverage and findings.\n\
Coverage maps every category ID for the selected skill to reviewed,\n\
not_applicable, or insufficient_evidence. Findings is an array.\n",
        );
    } else {
        prompt.push_str(
            "\nReturn a JSON object with exactly one top-level key, skills.\n\
skills maps each selected skill pack ID to an object with coverage and findings.\n\
Each coverage map must include every category ID for that skill pack.\n",
        );
    }
    prompt
}

pub fn category_set(pack: &SkillPack) -> BTreeSet<String> {
    pack.categories
        .iter()
        .map(|category| (*category).to_owned())
        .collect()
}
