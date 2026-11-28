# Security review skills

This repository's Rust CLI embeds source-only skill packs under
[`src/skills/`](src/skills/). Select them at runtime with `AI_REVIEW_SKILLS`.
The default is `owasp`, which keeps the original flat report shape.

## Runtime skill packs

| Skill ID | What it checks | Category IDs |
| --- | --- | --- |
| `owasp` | [OWASP Web Top 10:2025](https://top10.owasp.org/2025/) | `A01:2025` … `A10:2025` |
| `secrets` | Hardcoded credentials, key material, secret leakage | `SEC01` … `SEC05` |
| `asvs` | Compact ASVS 5.0-inspired authn/authz/session/validation/crypto pass | `ASVS-AUTH`, `ASVS-AUTHZ`, `ASVS-SESSION`, `ASVS-VALID`, `ASVS-CRYPTO` |
| `llm` | [OWASP LLM Top 10:2025](https://genai.owasp.org/llmtop10/) for agent/RAG/tool code | `LLM01:2025` … `LLM10:2025` |
| `diff` | Change-focused controls for new/changed paths | `DIFF01` … `DIFF05` |

Examples:

```sh
# Default OWASP-only flat report
target/release/ai-security-review . "$(git rev-parse HEAD)" fixtures/policy.txt

# Broader app review
export AI_REVIEW_SKILLS='owasp,secrets,asvs'
target/release/ai-security-review ../my-app "$COMMIT" src/auth.php src/Policy.php

# LLM / agent surfaces
export AI_REVIEW_SKILLS='owasp,llm'
target/release/ai-security-review ../my-app "$COMMIT" app/Services/Ai/*.php

# Changed files with differential skill
export AI_REVIEW_SKILLS='owasp,secrets,diff'
target/release/ai-security-review ../my-app "$COMMIT" --auto-diff "$BASE"
```

Multi-skill reports nest results under `skills.<id>.coverage` / `findings`.
Combine with `AI_REVIEW_MODELS` for per-skill consensus.

Shared finding triage lives in [`src/skills/common.md`](src/skills/common.md)
and incorporates source-review principles from the
[Cloudflare security-audit skill](https://github.com/cloudflare/security-audit-skill/blob/c1c8a8c1471069fb0e188eeaff69b8e8db6564a8/skills/security-audit/SKILL.md).
The CLI still makes a single tool-free model request per selected model.

## Optional human / agent references

These upstream skills are references for reviewing the CLI, runner setup, or a
target app. They are not loaded at runtime unless adapted into `src/skills/`.

| Review area | Suggested guidance | What to check |
| --- | --- | --- |
| Application source | [UnitOneAI secure-code-review](https://github.com/UnitOneAI/SecuritySkills/blob/main/skills/appsec/secure-code-review/SKILL.md) | Trace input validation and authorization through their callers. Use ASVS or CWE as supplementary references. |
| Changed files and related code | [Red Hat differential-review](https://github.com/RedHatProductSecurity/prodsec-skills/blob/main/module/skills/differential-review/SKILL.md) | Inspect affected call paths, security assumptions, relevant tests, and gaps in the provided source. |
| Runner and supply chain | [UnitOneAI pipeline-security](https://github.com/UnitOneAI/SecuritySkills/blob/main/skills/devsecops/pipeline-security/SKILL.md) | Inspect workflow triggers, runner access, token scopes, dependency and action pins, and artifact permissions. |
| LLM, MCP, or RAG application code | [llm-security-skills catalog](https://github.com/fevziegeyurtsevenler/llm-security-skills#the-skills) | Static checklist guidance for model input trust, tool permissions, output handling, and retrieval isolation. |

For dependency advisories, use [RustSec](https://rustsec.org/) alongside the AI
review. Prefer a short list of evidence-backed findings with a concrete fix and
flag anything that requires deployment facts.
