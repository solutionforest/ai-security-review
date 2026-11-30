# Contributing

Thanks for helping improve AI Security Review. This project is a **zero-tool**,
source-only advisory reviewer: it reads committed files at an exact Git SHA and
asks an OpenAI-compatible model for a validated JSON report.

Findings are **advisory**. Do not contribute exploit payloads, attack PoCs, or
instructions that help bypass authorization on systems you do not own.

## We especially need help with

| Area | What a useful contribution looks like |
| --- | --- |
| **More skill packs** | New language/framework packs under `src/skills/` (defensive checklists only), plus auto-detect hooks in `src/detect.rs` and a short note in [SKILLS.md](SKILLS.md). (AISVS pack shipped as `aisvs`; more stacks still welcome.) |
| **Better critic logic** | Stronger second-pass rules in `src/skills/critic.md` / validation so weak or overstated findings are refuted without inventing new attack steps |
| **Benchmarks** | Fixtures or runners against **known vulnerable** open codebases (e.g. intentional vuln apps), recorded in `fixtures/bench/` with expected categories — no live exploit scripts |
| **Documentation** | Shorter try-paths, clearer triage guides, translations only where zh-HK (or other) output is missing/malformed |
| **Alternative model adapters** | Better OpenAI-compatible request-shape detection, provider quirks, and docs for gateways beyond the defaults (`AI_REVIEW_REQUEST_SHAPE`, multi-model consensus) |

Pick a [`good first issue`](https://github.com/solutionforest/ai-security-review/labels/good%20first%20issue) or a [`help wanted`](https://github.com/solutionforest/ai-security-review/labels/help%20wanted) issue, or open a proposal issue before a large PR.

## Quick setup

```sh
# Rust 1.100.0 (edition 2024)
rustup toolchain install 1.100.0 --profile minimal --component rustfmt --component clippy

cargo +1.100.0 fmt --all --check
cargo +1.100.0 test --locked
cargo +1.100.0 clippy --locked --all-targets -- -D warnings
python3 scripts/smoke-test.py target/debug/ai-security-review
```

Optional live check (needs a model API key):

```sh
export AI_REVIEW_API_KEY='...'
export AI_REVIEW_BASE_URL='https://api.deepseek.com'   # or your gateway
cargo +1.100.0 build --locked --release --bin ai-security-review
./target/release/ai-security-review . "$(git rev-parse HEAD)" --auto-diff HEAD~1
```

Docker path (no local Rust): see **Try in 5 minutes** in [README.md](README.md).

## How to contribute

1. Open an issue first for larger changes (new skill packs, CLI surface, workflow contracts).
2. Prefer small PRs that keep `cargo test`, `clippy -D warnings`, and `scripts/smoke-test.py` green.
3. Match existing module boundaries (`src/git.rs`, `provider.rs`, `validate.rs`, `report.rs`, `html.rs`, …).
4. Preserve English CLI / validation messages exactly unless the change is intentional and tested.
5. Skill packs must stay **source-only and defensive** — checklist what to look for in committed code; never ship exploit PoCs.

## Good first issues

Look for issues labeled [`good first issue`](https://github.com/solutionforest/ai-security-review/labels/good%20first%20issue).
Typical starter work:

- Docs / README clarity
- Fixture or skill-pack wording (defensive only)
- Unit tests around validation, HTML escaping, or diff parsing
- Small DX improvements to `scripts/smoke-test.py`

## Pull requests

- Target `main`.
- Include a short “why” in the PR body.
- Link related issues.
- CI must pass: Rust checks, smoke test, and (on `main`) Docker image + CodeQL.

## Security / disclosure

If you find a vulnerability **in this reviewer** (for example prompt injection handling or HTML report escaping), open a private security advisory on the GitHub repo or email the maintainers listed on the org profile. Do not file a public issue with a working exploit.
