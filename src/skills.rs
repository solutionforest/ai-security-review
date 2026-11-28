use std::collections::BTreeSet;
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
        id: "diff",
        categories: &["DIFF01", "DIFF02", "DIFF03", "DIFF04", "DIFF05"],
        body: include_str!("skills/diff.md"),
    },
];

pub fn parse_skills(raw: Option<String>) -> Result<Vec<&'static SkillPack>, Box<dyn Error>> {
    let list = raw.unwrap_or_else(|| "owasp".into());
    let mut selected = Vec::new();
    let mut seen = BTreeSet::new();
    for part in list.split(',') {
        let id = part.trim();
        if id.is_empty() {
            continue;
        }
        let pack = CATALOG.iter().find(|pack| pack.id == id).ok_or_else(|| {
            format!(
                "unknown AI_REVIEW_SKILLS entry '{id}' (supported: {})",
                CATALOG
                    .iter()
                    .map(|pack| pack.id)
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        })?;
        if !seen.insert(pack.id) {
            return Err("AI_REVIEW_SKILLS must not repeat skill IDs".into());
        }
        selected.push(pack);
    }
    if selected.is_empty() {
        return Err("AI_REVIEW_SKILLS must list at least one skill".into());
    }
    if selected.len() > CATALOG.len() {
        return Err("AI_REVIEW_SKILLS lists too many skills".into());
    }
    Ok(selected)
}

pub fn compose_prompt(skills: &[&SkillPack]) -> String {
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
