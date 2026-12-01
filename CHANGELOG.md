# Changelog

All notable changes to this project are documented in this file.

## Unreleased

### Added
- MIT `LICENSE`, `CONTRIBUTING.md`, and a top-of-README **Try in 5 minutes** Docker path with HTML report screenshot (`docs/images/html-report.png`).
- Explicit help-wanted calls for skill packs, critic logic, benchmarks, docs, and model adapters.
- Pinned overview issue [#12](https://github.com/solutionforest/ai-security-review/issues/12) linking good-first-issue workstreams.
- `aisvs` skill pack (compact [OWASP AISVS 1.01](https://github.com/OWASP/AISVS)-inspired categories `AISVS-INPUT` … `AISVS-SUPPLY`); auto-selected with `llm` when an LLM/agent surface is detected.
- [SKILLS.md](SKILLS.md) **Source of truth** table plus per-pack `Source:` lines documenting upstream standards vs hand-maintained / cron-refreshed packs.
- Expanded [AGENTS.md](AGENTS.md) for AI/human contributors: architecture map, zero-tool / no MCP-server boundary, skill provenance, GHCR/Actions pins, help-wanted links.
- README **Future ideas (not started)** notes possible specialized critic/router models and held-out eval gyms (methodology only; stays zero-tool).
- `--auto-tree` CLI mode + workflow `scope: tree` for a risk-ranked whole-tree pass (still capped at 20 files / 64 KiB; not an unbounded full-repo scan).

### Fixed
- Removed real private LAN gateway IPs from public docs/scripts; use HTTPS defaults or local-only env vars instead.
- Auto skill selection no longer stacks 6 packs (`owasp`+`secrets`+framework+`asvs`+`controls`+`llm`); cap is 3 so models can emit valid multi-skill coverage JSON on tree scans.
- Numbered source payloads (`   1| ...`) sent to both reviewer and critic plus a critic `LINE MISMATCH` axis to prevent off-by-N line-number drift in findings.
- `--auto-tree` skips common test/spec/e2e/fixture paths across ecosystems so the 20-file budget stays on production code.
- Multi-skill runs now execute one flat single-skill completion per pack and assemble `skills` client-side, improving JSON/coverage reliability across smaller models while keeping the output schema unchanged.
- Review and critic parsers unwrap outer markdown code fences (```` ```json ... ``` ````) so `system_plain` fallback succeeds cleanly.

### Fixed
- Pin reusable workflow examples to a full commit SHA (CodeQL `actions/unpinned-tag`).

### Changed
- README now leads with a **Required: AI API key** section so local, Docker, and Actions setups all call out `AI_REVIEW_API_KEY` before any other steps.
- README clarifies that AI review is **not** complete alone and should be paired with CodeQL / host scanners / humans.
- GHCR image CI now publishes multi-arch `linux/amd64` + `linux/arm64` manifests (needed for Apple Silicon / ARM self-hosted runners).
- Reusable review workflow accepts optional `docker_platform` (e.g. `linux/amd64`) for pull/run when the runner arch differs from the image.

### Added
- CodeQL baseline workflow (`.github/workflows/codeql.yml`) for Rust + GitHub Actions — no AI API key required; results go to Security → Code scanning.
- Self-audit workflow (`.github/workflows/ai-security-review.yml`) that calls the reusable Docker review path against this repository.
- Reusable GitHub Actions workflow (`.github/workflows/review.yml`) powered by the prebuilt GHCR Docker image (`ghcr.io/solutionforest/ai-security-review:latest`) — zero Rust, CMake, or Python setup needed on runners.
- CI now publishes `:latest` and `v*` tags alongside `:<commit-sha>` on GHCR.
- Native Rust self-contained offline HTML report viewer (`src/html.rs`): `ai-security-review html REPORT.json --out report.html`, `summary --html report.html`, and `AI_REVIEW_HTML_OUT=report.html` after review runs. Strictly HTML-escapes all untrusted report fields and includes interactive status/critic/search filters.
- Sample HTML fixture (`docs/examples/mock-report.html`).

### Fixed
- `src/git.rs` passes `-c safe.directory=*`, `-c core.fsmonitor=false`, and `--no-ext-diff` so mounted Docker checkouts owned by different runner UIDs work cleanly without dubious-ownership errors or external diff driver execution.

## 2026-11-29 (v2)

### Added
- Native Rust subcommands `ai-security-review summary` (writes `summary.json`, optional `--sarif`, `$GITHUB_OUTPUT`, `$GITHUB_STEP_SUMMARY`, `--fail-on-actionable`) and `ai-security-review sarif` (SARIF 2.1.0 output).
- Parallel multi-model execution via `std::thread::scope`, preserving deterministic model order.
- Cross-model critic selection (`AI_REVIEW_CRITIC_MODEL`, or automatic 2nd model when `AI_REVIEW_MODELS` has ≥2 models), reported via `critic.cross_model`.
- Partial-failure tolerance in multi-model runs via `AI_REVIEW_ALLOW_PARTIAL=1` (emits `failed_models` when ≥1 model succeeds).
- Exact changed line ranges (`changed_lines`) parsed from `git diff -U0` during `--auto-diff` and passed as context to the review prompt.
- Cross-skill unique-location deduplication (`unique_findings`, `unique_finding_count`, and deduplicated `actionable_count` excluding critic-refuted items).
- Synthetic benchmark fixture suite under `fixtures/bench/` (4 vulnerable + 2 clean fixtures + `manifest.json`) verified in `cargo test`.
- Mock SARIF fixture (`docs/examples/mock-review.sarif`).

### Changed
- Refactored monolithic `src/main.rs` into focused Rust modules: `types`, `git`, `provider`, `validate`, `report`, `skills`, `detect`, and `main`.
- Updated `.github/workflows/ai-security-review.example.yml` and `README.md` to use the single Rust binary for summary + SARIF (no Python required in consumer Actions).
- Updated `scripts/smoke-test.py` to use `ThreadingHTTPServer` and cover parallel consensus, cross-model critic, partial failure tolerance, and Rust `summary`/`sarif` subcommands.
- Updated `scripts/local-live-test.py` default models to `deepseek-flash,deepseek-v4-pro`.

### Fixed
- `reviews_from_entry` now rebuilds single non-OWASP skill entries cleanly (previously only matched `["owasp"]`).
- `collect_auto_diff` reads each candidate git blob once instead of twice.
- Critic input caps cleanly at `MAX_FINDINGS` (prioritizing `source_supported`) with `truncated: true` instead of failing on large multi-model outputs.
- `is_http_allowed_host` now accepts IPv6 loopback `[::1]`.

## 2026-11-29

### Added
- Optional second-pass critic (`AI_REVIEW_CRITIC=1`) that tries to break weak findings and attaches a `critic` block to the report.
- `controls` skill pack (`CTL01`–`CTL12`) for defensive control-gap review.
- `graphql` skill pack (`GQL01`–`GQL06`) with auto-detection.
- Cron-friendly upstream skill refresh: `scripts/update-skills.py`, `scripts/update-skills-cron.sh`, and `scripts/crontab.example`.
- Workflow report helper: `scripts/report-summary.py` emits `summary.json`, GitHub Actions job outputs, and step summary text.
- Example consumer workflow: `.github/workflows/ai-security-review.example.yml` (artifact + follow-up triage job).
- Generated human-review notes: `src/skills/upstream-stack-hints.md`.
- After-review mock demo in `README.md` (`docs/examples/mock-*.json` + screenshot).

### Changed
- Stronger source-only triage in `common.md` (pre-emit critic axes, evidence bar, control-class remediations).
- Thicker stack skills: Laravel `LAR07`/`LAR08`, Node `NODE07`/`NODE08`, Python `PY07`/`PY08`.
- Auto skill selection can recommend `controls` / `graphql` (cap raised to 6 recommend / 7 resolve).
- README / SKILLS docs cover critic, skill refresh cron, and workflow report handoff (`review.json` + `summary.json` + job outputs).
