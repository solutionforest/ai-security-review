# Security review skills

This repository's Rust CLI embeds source-only skill packs under
[`src/skills/`](src/skills/). Select them at runtime with `AI_REVIEW_SKILLS`.
The default is `owasp`, which keeps the original flat report shape.

## Auto detection

Set `AI_REVIEW_SKILLS=auto` to detect languages/frameworks from the selected
paths and source text, then enable matching packs (capped at 6).

```sh
export AI_REVIEW_SKILLS=auto
target/release/ai-security-review ../my-app "$COMMIT" app/Http/Controllers/AuthController.php
```

Detection looks at file extensions and content markers (Laravel/Filament,
Express/Nest/Next, Django/Flask/FastAPI, LLM/RAG clients, and more). Reports
include a `stack` object with `languages`, `frameworks`, and
`recommended_skills`.

You can also merge:

```sh
# Start from explicit packs, then append detected ones (+ diff when --auto-diff)
export AI_REVIEW_SKILLS='owasp,auto'
```

## Runtime skill packs

| Skill ID | What it checks | Category IDs |
| --- | --- | --- |
| `owasp` | [OWASP Web Top 10:2025](https://top10.owasp.org/2025/) | `A01:2025` … `A10:2025` |
| `secrets` | Hardcoded credentials, key material, secret leakage | `SEC01` … `SEC05` |
| `asvs` | Compact ASVS 5.0-inspired authn/authz/session/validation/crypto pass | `ASVS-AUTH` … `ASVS-CRYPTO` |
| `llm` | [OWASP LLM Top 10:2025](https://genai.owasp.org/llmtop10/) for agent/RAG/tool code | `LLM01:2025` … `LLM10:2025` |
| `diff` | Change-focused controls for new/changed paths | `DIFF01` … `DIFF05` |
| `laravel` | Laravel/Filament/Livewire mass-assignment, policies, Eloquent, Blade | `LAR01` … `LAR06` |
| `node` | Express/Nest/Next-style Node/TS web handler risks | `NODE01` … `NODE06` |
| `python` | Django/Flask/FastAPI-style Python web risks | `PY01` … `PY06` |

Examples:

```sh
# Default OWASP-only flat report
target/release/ai-security-review . "$(git rev-parse HEAD)" fixtures/policy.txt

# Auto stack detection
export AI_REVIEW_SKILLS=auto
target/release/ai-security-review ../HKAGE "$COMMIT" web/src/app/Http/Controllers/Foo.php

# Broader explicit review
export AI_REVIEW_SKILLS='owasp,secrets,asvs,laravel'
```

Multi-skill reports nest results under `skills.<id>.coverage` / `findings`.
Combine with `AI_REVIEW_MODELS` for per-skill consensus.

Shared finding triage lives in [`src/skills/common.md`](src/skills/common.md).
The CLI still makes a single tool-free model request per selected model.
