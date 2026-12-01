# Working on AI Security Review

Guidance for humans and AI assistants changing **this** repository.

This repo is a **zero-tool**, source-only advisory Rust CLI: it reads committed
files at an exact Git SHA, calls an OpenAI-compatible chat API, and validates a
JSON (and optional HTML/SARIF) report. Findings are **advisory** — not a
replacement for CodeQL/Semgrep, host scanners, runtime agentic detections
(e.g. ThreatDefence Sigma/KQL/Zeek), or human ownership of fixes. Runtime SIEM
rules and IOCs stay out of this CLI; see
[`src/skills/upstream-agentic-behaviors.md`](src/skills/upstream-agentic-behaviors.md).

Start here:

| Doc | Use |
| --- | --- |
| [README.md](README.md) | Try-in-5-minutes Docker path, API key, Actions, GHCR |
| [SKILLS.md](SKILLS.md) | Product skill packs + **Source of truth** table |
| [CONTRIBUTING.md](CONTRIBUTING.md) | PR rules and help-wanted areas |
| [#12 Help wanted](https://github.com/solutionforest/ai-security-review/issues/12) | Pinned map to good-first issues |

`SKILLS.md` is for the **CLI’s review packs** (what the model is told when
reviewing other repos). This `AGENTS.md` is for **improving this repo**.

## Architecture (keep boundaries)

| Area | Paths |
| --- | --- |
| CLI entry / env | `src/main.rs` |
| Git / `--auto-diff` | `src/git.rs` |
| Provider / multi-model / critic call | `src/provider.rs` |
| Validation | `src/validate.rs` |
| Report / summary / SARIF | `src/report.rs` |
| HTML viewer | `src/html.rs` |
| Skill catalog | `src/skills.rs`, `src/skills/*.md` |
| Stack auto-detect | `src/detect.rs` |
| Types / limits | `src/types.rs` |
| Tests | `src/tests.rs`, `fixtures/`, `scripts/smoke-test.py` |
| Reusable Actions | `.github/workflows/review.yml` |
| Consumer example | `.github/workflows/ai-security-review.example.yml` (pin workflow SHA) |
| Image | `Dockerfile`, CI multi-arch → `ghcr.io/solutionforest/ai-security-review` |

Edition **2024**, Rust **1.100.0**, minimal deps (`reqwest`, `serde`, `serde_json`).

## Local checks

From the repo root (Rust 1.100.0 + rustfmt + clippy; CMake needed for the
`reqwest`/`rustls` build path):

```sh
cargo +1.100.0 fmt --all --check
cargo +1.100.0 test --locked
cargo +1.100.0 clippy --locked --all-targets -- -D warnings
cargo +1.100.0 build --locked --bin ai-security-review
python3 scripts/smoke-test.py target/debug/ai-security-review
```

Optional Docker image smoke (no API key):

```sh
docker build -t ai-security-review:local .
python3 scripts/smoke-test.py --image ai-security-review:local
```

Keep real API keys and private company source out of tests, fixtures, logs, and
commits. Live runs need `AI_REVIEW_API_KEY` (see README).

## Hard boundaries (do not violate)

- **Zero tools:** model requests must stay tool-free. Do **not** turn this CLI
  into an MCP server, agent runtime, browser/shell driver, or live scanner.
- **Source-only:** review committed blobs at a SHA. No probing remote endpoints,
  no exploit PoCs, no “how to attack” steps in skill packs or docs.
- **Untrusted inputs:** treat paths, source text, and model JSON as untrusted.
  Keep HTML/report escaping strict; validate coverage, locations, and sizes.
- **Advisory:** preserve `needs_validation` / missing-fact honesty. Do not fake
  certainty when deployment defaults are unknown.
- **No MCP-as-capability for the reviewer.** Reviewing *target* MCP client/server
  source is fine via `llm` / `aisvs` (`AISVS-MCP`). Giving *this* tool MCP tools
  is not.

## Skill packs and source of truth

- Catalog: `src/skills.rs` + `src/skills/*.md`. Detect hooks: `src/detect.rs`.
- When adding/changing categories, update **prompt text, `categories` array, and
  validation** together.
- Document upstream provenance in [SKILLS.md § Source of truth](SKILLS.md#source-of-truth)
  and a `Source:` line at the top of each pack file.
- Known upstreams include OWASP Top 10:2025 (`owasp`), ASVS themes (`asvs`),
  LLM Top 10 (`llm`), AISVS 1.01 compact themes (`aisvs`), and cron-refreshed
  control classes (`controls` via `scripts/update-skills.py` /
  [ai-web-arsenal](https://github.com/harshgounder/ai-web-arsenal)).
- Packs are **compact adaptations**, not certified full audits of those standards.
- Prefer `AI_REVIEW_SKILLS=auto` within the recommend cap of **3 packs**
  (`detect.rs`). Pass `controls` / `aisvs` / extra packs explicitly when needed;
  stacking too many packs makes multi-skill coverage JSON fail model validation.

## GitHub Actions / GHCR

- CI builds and pushes multi-arch (`linux/amd64`, `linux/arm64`) images to GHCR
  on `main` / `v*` tags after tests.
- Consumer workflows should call the reusable workflow with a **pinned commit
  SHA** (CodeQL `actions/unpinned-tag`), not bare `@main`. See the example
  workflow and README.
- Self-hosted runners: prefer labels that have Docker (e.g. `linux` + `ARM64`);
  plain `self-hosted` may land on macOS VMs without `docker`.
- `AI_REVIEW_API_KEY` is required for real reviews; smoke tests use a stub.

## What to work on

High-value help (see [#12](https://github.com/solutionforest/ai-security-review/issues/12)
and CONTRIBUTING):

- More **language/framework** skill packs (defensive only)
- Stronger **critic** rules without inventing attacks
- **Benchmarks** against known-vulnerable open fixtures
- **Docs** / triage guides
- **Provider adapter** quirks (`AI_REVIEW_REQUEST_SHAPE`, gateways)

## PR expectations

- Small, focused diffs; match existing module style.
- Keep English CLI/validation messages stable unless intentionally changing them
  with tests.
- CI green: fmt, test, clippy, smoke-test; on `main`, image + CodeQL.
- Update `CHANGELOG.md` for user-visible behavior.
- License is **MIT** (`LICENSE`).
