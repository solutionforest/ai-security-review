# Security review skills

This repository's Rust CLI embeds source-only skill packs under
[`src/skills/`](src/skills/). Select them at runtime with `AI_REVIEW_SKILLS`.
The default is `owasp`, which keeps the original flat report shape.

## Auto detection

Set `AI_REVIEW_SKILLS=auto` to detect languages/frameworks from the selected
paths and source text, then enable matching packs (capped at 7; auto recommends
up to 6).

```sh
export AI_REVIEW_SKILLS=auto
target/release/ai-security-review ../my-app "$COMMIT" app/Http/Controllers/AuthController.php
```

Detection looks at file extensions and content markers (Laravel/Filament,
Express/Nest/Next, Django/Flask/FastAPI, GraphQL, LLM/RAG clients, and more).
Reports include a `stack` object with `languages`, `frameworks`, and
`recommended_skills`. Web stacks also pull in the defensive `controls` pack.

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
| `controls` | Defensive control-gap classes (object/function authz, binding, tenancy, cache keys, audit) | `CTL01` … `CTL12` |
| `llm` | [OWASP LLM Top 10:2025](https://genai.owasp.org/llmtop10/) for agent/RAG/tool code | `LLM01:2025` … `LLM10:2025` |
| `aisvs` | Compact [OWASP AISVS 1.01](https://github.com/OWASP/AISVS)-inspired pass for AI app source (input, access, output, RAG, agent, MCP, supply) | `AISVS-INPUT` … `AISVS-SUPPLY` |
| `diff` | Change-focused controls for new/changed paths | `DIFF01` … `DIFF05` |
| `laravel` | Laravel/Filament/Livewire mass-assignment, policies, Eloquent, Blade, tenancy | `LAR01` … `LAR08` |
| `node` | Express/Nest/Next-style Node/TS web handler risks (incl. SSR cache / CSRF) | `NODE01` … `NODE08` |
| `python` | Django/Flask/FastAPI-style Python web risks | `PY01` … `PY08` |
| `graphql` | GraphQL schema/resolver authz, filters, complexity, sensitive fields | `GQL01` … `GQL06` |

Examples:

```sh
# Default OWASP-only flat report
target/release/ai-security-review . "$(git rev-parse HEAD)" fixtures/policy.txt

# Auto stack detection
export AI_REVIEW_SKILLS=auto
target/release/ai-security-review ../HKAGE "$COMMIT" web/src/app/Http/Controllers/Foo.php

# Broader explicit review
export AI_REVIEW_SKILLS='owasp,secrets,asvs,controls,laravel'
```

Multi-skill reports nest results under `skills.<id>.coverage` / `findings`.
Combine with `AI_REVIEW_MODELS` for per-skill consensus.

## Critic pass

Shared finding triage and a pre-emit critic checklist live in
[`src/skills/common.md`](src/skills/common.md). Optionally run a second model
request that tries to break weak findings:

```sh
export AI_REVIEW_CRITIC=1
```

When enabled, the report gains a `critic` object:
- `status: ok` with `reviews[]` (`sound` / `overstated` / `unsafe_to_report` /
  `refuted`) aligned to deduped findings
- `status: skipped` when there are no findings
- `status: error` if the critic call fails (primary review still prints)

The critic is source-only and cannot invent new findings. Prefer triage order:
`refuted` / `unsafe_to_report` → drop or park; `overstated` → downgrade; `sound`
→ verify in source.

The CLI still makes tool-free model requests only (review ± optional critic).

## Refresh skills from upstream (cron)

`scripts/update-skills.py` pulls **defensive** upstream feeds (control classes +
stack detect/pitfall hints from [ai-web-arsenal](https://github.com/harshgounder/ai-web-arsenal)),
refreshes `src/skills/controls.md`, and writes
`src/skills/upstream-stack-hints.md` for human review. It does **not** import
scanners, exploit steps, or MCP tool drivers.

```sh
# Dry-run (default): fetch, show what would change
python3 scripts/update-skills.py

# Write updates
python3 scripts/update-skills.py --apply

# Cron/CI drift check (exit 2 if an apply would change files)
python3 scripts/update-skills.py --check
```

Cron wrapper (logs under `tmp-skills-update/`):

```cron
15 3 * * 1 /path/to/ai-security-review/scripts/update-skills-cron.sh --apply
```

Optional env overrides: `AI_REVIEW_SKILLS_COUNTERS_URL`,
`AI_REVIEW_SKILLS_PLAYBOOK_*_URL`, `AI_REVIEW_SKILLS_TIMEOUT`,
`AI_REVIEW_SKILLS_LOG_DIR`.
