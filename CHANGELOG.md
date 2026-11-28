# Changelog

All notable changes to this project are documented in this file.

## Unreleased

### Changed
- README shows an after-review mock result (`docs/examples/mock-*.json` + screenshot).

## 2026-11-29

### Added
- Optional second-pass critic (`AI_REVIEW_CRITIC=1`) that tries to break weak findings and attaches a `critic` block to the report.
- `controls` skill pack (`CTL01`–`CTL12`) for defensive control-gap review.
- `graphql` skill pack (`GQL01`–`GQL06`) with auto-detection.
- Cron-friendly upstream skill refresh: `scripts/update-skills.py`, `scripts/update-skills-cron.sh`, and `scripts/crontab.example`.
- Workflow report helper: `scripts/report-summary.py` emits `summary.json`, GitHub Actions job outputs, and step summary text.
- Example consumer workflow: `.github/workflows/ai-security-review.example.yml` (artifact + follow-up triage job).
- Generated human-review notes: `src/skills/upstream-stack-hints.md`.

### Changed
- Stronger source-only triage in `common.md` (pre-emit critic axes, evidence bar, control-class remediations).
- Thicker stack skills: Laravel `LAR07`/`LAR08`, Node `NODE07`/`NODE08`, Python `PY07`/`PY08`.
- Auto skill selection can recommend `controls` / `graphql` (cap raised to 6 recommend / 7 resolve).
- README / SKILLS docs cover critic, skill refresh cron, and workflow report handoff (`review.json` + `summary.json` + job outputs).
