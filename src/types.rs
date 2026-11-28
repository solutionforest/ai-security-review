use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const DEFAULT_BASE_URL: &str = "https://api.deepseek.com";
pub const DEFAULT_MODEL: &str = "deepseek-flash";
pub const DEFAULT_MAX_TOKENS: u32 = 16_384;
pub const DEFAULT_TIMEOUT_SECS: u64 = 180;
pub const SECRET_VARS: [&str; 2] = ["AI_REVIEW_API_KEY", "DEEPSEEK_API_KEY"];
pub const MAX_SOURCE_BYTES: usize = 64 * 1024;
pub const MAX_RESPONSE_BYTES: usize = 512 * 1024;
pub const MAX_FILES: usize = 20;
pub const MAX_FINDINGS: usize = 50;

#[derive(Deserialize)]
pub struct Completion {
    pub choices: Vec<Choice>,
}

#[derive(Deserialize)]
pub struct Choice {
    pub finish_reason: String,
    pub message: Message,
}

#[derive(Deserialize)]
pub struct Message {
    pub content: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Coverage {
    Reviewed,
    NotApplicable,
    InsufficientEvidence,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FindingStatus {
    SourceSupported,
    NeedsValidation,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Finding {
    pub category: String,
    pub path: String,
    pub line: usize,
    pub status: FindingStatus,
    pub evidence: String,
    pub impact: String,
    pub remediation: String,
    pub missing_fact: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Review {
    pub coverage: BTreeMap<String, Coverage>,
    pub findings: Vec<Finding>,
}

#[derive(Clone, Debug)]
pub enum SkillReviews {
    Single(Review),
    Multi(BTreeMap<String, Review>),
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CriticVerdict {
    Sound,
    Overstated,
    UnsafeToReport,
    Refuted,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SeverityAdjust {
    Same,
    Lower,
    Higher,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CriticItem {
    pub skill: String,
    pub category: String,
    pub path: String,
    pub line: usize,
    pub verdict: CriticVerdict,
    pub severity_adjust: SeverityAdjust,
    pub missing_evidence: Option<String>,
    pub note: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CriticResponse {
    pub reviews: Vec<CriticItem>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RequestShape {
    SystemJson,
    UserJson,
    SystemPlain,
}

impl RequestShape {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SystemJson => "system_json",
            Self::UserJson => "user_json",
            Self::SystemPlain => "system_plain",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineRange {
    pub start: usize,
    pub end: usize,
}

impl LineRange {
    pub fn format(&self) -> String {
        if self.start == self.end {
            self.start.to_string()
        } else {
            format!("{}-{}", self.start, self.end)
        }
    }
}

#[derive(Clone, Debug)]
pub struct CollectedSource {
    pub files: BTreeMap<String, String>,
    pub changed_lines: BTreeMap<String, Vec<LineRange>>,
}

#[derive(Clone, Debug)]
pub struct ReviewOutcome {
    pub reviews: SkillReviews,
    pub request_shape: RequestShape,
}

#[derive(Clone, Debug, Serialize)]
pub struct FailedModel {
    pub model: String,
    pub error: String,
}

#[derive(Clone, Debug)]
pub struct ParallelReviews {
    pub succeeded: Vec<(String, ReviewOutcome)>,
    pub failed: Vec<FailedModel>,
}
