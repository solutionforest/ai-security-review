use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Default, Serialize, PartialEq, Eq)]
pub struct StackProfile {
    pub languages: Vec<String>,
    pub frameworks: Vec<String>,
    pub recommended_skills: Vec<String>,
}

pub fn detect_stack(files: &BTreeMap<String, String>) -> StackProfile {
    let mut languages = BTreeSet::new();
    let mut frameworks = BTreeSet::new();
    let mut blob = String::new();

    for (path, source) in files {
        let lower_path = path.to_ascii_lowercase();
        detect_language(&lower_path, &mut languages);
        detect_framework_from_path(&lower_path, &mut frameworks);
        if blob.len() < 24 * 1024 {
            let remaining = 24 * 1024 - blob.len();
            blob.push_str(&source.chars().take(remaining).collect::<String>());
            blob.push('\n');
        }
    }

    let lower_blob = blob.to_ascii_lowercase();
    detect_framework_from_content(&lower_blob, &mut frameworks);
    if looks_like_llm(&lower_blob) {
        frameworks.insert("llm-app".into());
    }
    if looks_like_graphql(&lower_blob) {
        frameworks.insert("graphql".into());
    }

    let recommended = recommend_skills(&languages, &frameworks);
    StackProfile {
        languages: languages.into_iter().collect(),
        frameworks: frameworks.into_iter().collect(),
        recommended_skills: recommended,
    }
}

fn detect_language(path: &str, languages: &mut BTreeSet<String>) {
    let rules: &[(&str, &str)] = &[
        (".php", "php"),
        (".blade.php", "php"),
        (".rs", "rust"),
        (".py", "python"),
        (".ts", "typescript"),
        (".tsx", "typescript"),
        (".js", "javascript"),
        (".jsx", "javascript"),
        (".vue", "javascript"),
        (".go", "go"),
        (".java", "java"),
        (".kt", "kotlin"),
        (".cs", "csharp"),
        (".rb", "ruby"),
        (".swift", "swift"),
    ];
    for (ext, language) in rules {
        if path.ends_with(ext) {
            languages.insert((*language).into());
        }
    }
}

fn detect_framework_from_path(path: &str, frameworks: &mut BTreeSet<String>) {
    if path.contains("/app/http/")
        || path.contains("/app/models/")
        || path.contains("/app/filament/")
        || path.contains("/routes/web.php")
        || path.contains("/routes/api.php")
        || path.ends_with(".blade.php")
    {
        frameworks.insert("laravel".into());
    }
    if path.contains("/pages/api/")
        || path.contains("/app/api/")
        || path.contains("next.config")
        || path.contains("/src/app/") && path.ends_with("route.ts")
    {
        frameworks.insert("node".into());
    }
    if path.contains("manage.py") || path.contains("/django/") || path.ends_with("urls.py") {
        frameworks.insert("python".into());
    }
    if path.contains("cargo.toml") || path.ends_with(".rs") {
        // language only; no dedicated rust skill pack yet
    }
}

fn detect_framework_from_content(blob: &str, frameworks: &mut BTreeSet<String>) {
    let laravel_markers = [
        "illuminate\\",
        "use illuminate",
        "filament\\",
        "livewire\\",
        "extends controller",
        "Eloquent",
        "artisan",
        "@csrf",
        "formrequest",
    ];
    if laravel_markers
        .iter()
        .any(|m| blob.contains(&m.to_ascii_lowercase()))
    {
        frameworks.insert("laravel".into());
    }

    let node_markers = [
        "from 'express'",
        "from \"express\"",
        "require('express')",
        "require(\"express\")",
        "@nestjs/",
        "next/server",
        "fastify",
        "createServer(",
        // Avoid bare app.get(/app.post( — FastAPI/Flask use the same shape.
        "express()",
        "router.get(",
        "router.post(",
    ];
    if node_markers
        .iter()
        .any(|m| blob.contains(&m.to_ascii_lowercase()))
    {
        frameworks.insert("node".into());
    }

    let python_markers = [
        "django.",
        "from django",
        "fastapi(",
        "from fastapi",
        "from flask",
        "import flask",
        "@app.route",
        "apirouter(",
        "jinja2",
    ];
    if python_markers
        .iter()
        .any(|m| blob.contains(&m.to_ascii_lowercase()))
    {
        frameworks.insert("python".into());
    }
}

fn looks_like_llm(blob: &str) -> bool {
    const MARKERS: [&str; 14] = [
        "openai",
        "chatcompletion",
        "chat_completions",
        "langchain",
        "llamaindex",
        "anthropic",
        "prompt_template",
        "system_prompt",
        "embedding",
        "vectorstore",
        "tool_call",
        "mcp",
        "rag",
        "agentsdk",
    ];
    MARKERS.iter().any(|marker| blob.contains(marker))
}

fn looks_like_graphql(blob: &str) -> bool {
    const MARKERS: [&str; 12] = [
        "graphql",
        "gql`",
        "apollo",
        "type query",
        "type mutation",
        "graphene",
        "strawberry.federation",
        "asyncgraphql",
        "graphql-tag",
        "@nestjs/graphql",
        "buildschemadefinitions",
        "resolver(",
    ];
    MARKERS.iter().any(|marker| blob.contains(marker))
}

fn recommend_skills(languages: &BTreeSet<String>, frameworks: &BTreeSet<String>) -> Vec<String> {
    let mut skills = Vec::new();
    let mut push = |id: &str| {
        if !skills.iter().any(|existing| existing == id) {
            skills.push(id.to_owned());
        }
    };

    // Core packs every web/source review should attempt.
    push("owasp");
    push("secrets");

    // One primary framework pack — avoid stacking laravel + asvs + controls + llm
    // (multi-skill coverage JSON gets too large and models fail validation).
    // Prefer the pack that matches detected languages when markers collide.
    if frameworks.contains("laravel") {
        push("laravel");
    } else if frameworks.contains("python") && languages.contains("python") {
        push("python");
    } else if frameworks.contains("node")
        && (languages.contains("javascript") || languages.contains("typescript"))
    {
        push("node");
    } else if frameworks.contains("python") {
        push("python");
    } else if frameworks.contains("node") {
        push("node");
    } else if frameworks.contains("graphql") {
        push("graphql");
    } else if frameworks.contains("llm-app") {
        push("llm");
    } else if languages.contains("php")
        || languages.contains("javascript")
        || languages.contains("typescript")
        || languages.contains("python")
        || languages.contains("java")
        || languages.contains("csharp")
        || languages.contains("ruby")
        || languages.contains("go")
    {
        push("asvs");
    }

    // Hard cap: each pack requires full category coverage in one model response.
    // 3 packs (~20–30 coverage keys) is the reliable ceiling for current models.
    // Pass more packs explicitly via AI_REVIEW_SKILLS when you need aisvs/controls/llm too.
    skills.truncate(3);
    skills
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_laravel_php_stack() {
        let files = BTreeMap::from([(
            "app/Http/Controllers/ProfileController.php".into(),
            "<?php\nnamespace App\\Http\\Controllers;\nuse Illuminate\\Http\\Request;\nclass ProfileController extends Controller {\n public function show(Request $request) { return User::find($request->id); }\n}\n".into(),
        )]);
        let profile = detect_stack(&files);
        assert!(profile.languages.contains(&"php".into()));
        assert!(profile.frameworks.contains(&"laravel".into()));
        assert!(profile.recommended_skills.contains(&"laravel".into()));
        assert!(profile.recommended_skills.contains(&"owasp".into()));
        assert!(profile.recommended_skills.contains(&"secrets".into()));
    }

    #[test]
    fn detects_node_and_llm_markers() {
        let files = BTreeMap::from([(
            "src/routes/chat.ts".into(),
            "import express from 'express';\nimport OpenAI from 'openai';\nconst client = new OpenAI();\napp.post('/chat', async (req,res) => { await client.chat.completions.create({}); });\n".into(),
        )]);
        let profile = detect_stack(&files);
        assert!(profile.languages.iter().any(|l| l == "typescript"));
        assert!(profile.frameworks.contains(&"node".into()));
        assert!(profile.frameworks.contains(&"llm-app".into()));
        assert!(profile.recommended_skills.contains(&"node".into()));
        // Auto caps at 3 packs so multi-skill coverage stays model-survivable.
        assert_eq!(
            profile.recommended_skills,
            vec![
                "owasp".to_string(),
                "secrets".to_string(),
                "node".to_string()
            ]
        );
        assert!(!profile.recommended_skills.contains(&"asvs".into()));
        assert!(!profile.recommended_skills.contains(&"aisvs".into()));
        assert!(!profile.recommended_skills.contains(&"controls".into()));
    }

    #[test]
    fn laravel_plus_typescript_does_not_stack_asvs_controls_llm() {
        let files = BTreeMap::from([
            (
                "app/Http/Controllers/Pay.php".into(),
                "<?php\nnamespace App\\Http\\Controllers;\nuse Illuminate\\Http\\Request;\nclass Pay extends Controller {}\n".into(),
            ),
            (
                "resources/js/chat.ts".into(),
                "import OpenAI from 'openai';\nconst client = new OpenAI();\n".into(),
            ),
        ]);
        let profile = detect_stack(&files);
        assert!(profile.frameworks.contains(&"laravel".into()));
        assert!(profile.frameworks.contains(&"llm-app".into()));
        assert_eq!(
            profile.recommended_skills,
            vec![
                "owasp".to_string(),
                "secrets".to_string(),
                "laravel".to_string()
            ]
        );
    }

    #[test]
    fn detects_graphql_stack() {
        let files = BTreeMap::from([(
            "src/schema.ts".into(),
            "import { gql } from 'graphql-tag';\nconst typeDefs = gql` type Query { me: User } type Mutation { updateUser(id: ID!): User } `;\n".into(),
        )]);
        let profile = detect_stack(&files);
        assert!(profile.frameworks.contains(&"graphql".into()));
        assert!(profile.recommended_skills.contains(&"graphql".into()));
    }
}
