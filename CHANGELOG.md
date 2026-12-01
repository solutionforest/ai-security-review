# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.3.0] - 2026-12-01

GHCR: `ghcr.io/solutionforest/ai-security-review:v0.3.0` (also `:<full-sha>` and `:latest`).

### Added
- [`src/skills/upstream-agentic-behaviors.md`](src/skills/upstream-agentic-behaviors.md) documenting [ThreatDefence/agentic-attack-detections](https://github.com/ThreatDefence/agentic-attack-detections/) as a complementary **runtime** layer (do not import rules/IOCs).
- Bench fixture `fixtures/bench/vuln_mcp_agent.ts` for MCP/agent + `llm-app` stack detection.
- README pairing row for runtime agentic detections alongside CodeQL / AI review.

### Changed
- `aisvs` skill text: deeper `AISVS-AGENT` / `AISVS-MCP` / `AISVS-ACCESS` / `AISVS-OUTPUT` guidance (allowlists, HITL, auto-approve, broad MCP tool servers, model API egress, OOB URL sinks) without new category IDs.
- `llm` skill text: `LLM05` / `LLM06` notes for model-driven fetch and unbounded tool/shell agency.

## [0.2.0] - 2026-12-01

GHCR: `ghcr.io/solutionforest/ai-security-review:v0.2.0` (also `:<full-sha>` and `:latest`).

### Added
- MIT `LICENSE`, `CONTRIBUTING.md`, and a top-of-README **Try in 5 minutes** Docker path with HTML report screenshot (`docs/images/html-report.png`).
- Explicit help-wanted calls for skill packs, critic logic, benchmarks, docs, and model adapters.
- Pinned overview issue [#12](https://github.com/solutionforest/ai-security-review/issues/12) linking good-first-issue workstreams.
- `aisvs` skill pack (compact [OWASP AISVS 1.01](https://github.com/OWASP/AISVS)-inspired categories `AISVS-INPUT` … `AISVS-SUPPLY`).
- [SKILLS.md](SKILLS.md) **Source of truth** table plus per-pack `Source:` lines.
- Expanded [AGENTS.md](AGENTS.md) for AI/human contributors.
- README **Future ideas (not started)** notes for specialized critic/router models and held-out eval gyms.
- `--auto-tree` CLI mode + workflow `scope: tree` for a risk-ranked whole-tree pass (capped at 20 files / 64 KiB).
- CodeQL baseline workflow (`.github/workflows/codeql.yml`) for Rust + GitHub Actions.
- Self-audit workflow (`.github/workflows/ai-security-review.yml`).
- Reusable GitHub Actions workflow (`.github/workflows/review.yml`) powered by the prebuilt GHCR Docker image.
- Native Rust self-contained offline HTML report viewer (`src/html.rs`).
- Sample HTML fixture (`docs/examples/mock-report.html`).

### Changed
- README now leads with a **Required: AI API key** section.
- README clarifies that AI review is **not** complete alone and should be paired with CodeQL / host scanners / humans.
- GHCR image CI publishes multi-arch `linux/amd64` + `linux/arm64` manifests, plus `:latest`, `:<sha>`, and `v*` tags.
- Reusable review workflow accepts optional `docker_platform`.
- Auto skill selection caps at **3 packs** (`owasp` + `secrets` + one framework/`llm`/`asvs` pack).
- Multi-skill runs execute one flat single-skill completion per pack and assemble `skills` client-side.

### Fixed
- Removed real private LAN gateway IPs from public docs/scripts.
- Numbered source payloads (`   1| ...`) for reviewer and critic, plus critic `LINE MISMATCH` axis.
- `--auto-tree` skips common test/spec/e2e/fixture paths across ecosystems.
- Review and critic parsers unwrap outer markdown JSON fences for `system_plain` fallback.
- Pin reusable workflow examples to a full commit SHA (CodeQL `actions/unpinned-tag`).
- `src/git.rs` passes `-c safe.directory=*`, `-c core.fsmonitor=false`, and `--no-ext-diff` for Docker/runner checkouts.

## [0.1.0] - 2026-11-29

Initial public CLI and workflow surface (previously noted as “v2” / same-day snapshot in informal changelog entries).

### Added
- Native Rust subcommands `summary` / `sarif` / HTML helpers.
- Parallel multi-model execution and cross-model critic.
- Skill packs including `owasp`, `secrets`, `asvs`, `controls`, `llm`, `diff`, `laravel`, `node`, `python`, `graphql`.
- `--auto-diff` changed-file selection with 64 KiB / 20-file budget.
- Fixture/bench suite and synthetic smoke test.

### Changed
- Modular crate layout (`types`, `git`, `provider`, `validate`, `report`, `skills`, `detect`).
- Partial-failure tolerance via `AI_REVIEW_ALLOW_PARTIAL`.

[Unreleased]: https://github.com/solutionforest/ai-security-review/compare/v0.3.0...HEAD
[0.3.0]: https://github.com/solutionforest/ai-security-review/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/solutionforest/ai-security-review/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/solutionforest/ai-security-review/releases/tag/v0.1.0
