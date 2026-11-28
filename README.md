# AI Security Review

> **Experimental** — Automated tests pass. Live model checks on a private
> gateway are working for several providers. Treat findings as **advisory** and
> verify them before acting.

A Rust CLI for advisory source-code review. It reads selected files at an exact
Git commit, sends their text to an OpenAI-compatible chat API, and validates a
JSON report against paths, line numbers, and skill-pack categories (OWASP Web
Top 10:2025 plus secrets/ASVS/Laravel/Node/Python/LLM/diff packs). The CLI gives
the model **zero tools** and treats reviewed code as data only.

![Sample CLI report](docs/images/sample-report-terminal.png)

## Why use this

Security review still needs humans. This tool helps when you need:

- **Fast first pass** on changed files before or during PR review
- **Consistent OWASP / secrets / framework checklists** instead of ad-hoc prompts
- **Validated JSON** (coverage IDs, line bounds, `needs_validation` facts) so bad
  model output fails closed instead of looking like a real report
- **Multi-model consensus** so one chatty model does not dominate triage
- **Private gateway support** (including LAN HTTP) without giving the model shell,
  browser, or exploit tools

It is **not** a replacement for SAST, dependency scanning, pen-tests, or owning
the fix. It is a structured assistant for source-only review.

## How good is it today

On an intentional vulnerable PHP sample (`SQL injection`, missing authz,
hardcoded key, weak password) reviewed with `owasp,secrets,asvs`:

| Model | Result | Findings | Latency | Notes |
| --- | --- | --- | --- | --- |
| `deepseek-flash` | OK | 15 | ~9s | Best default: fast + core issues hit |
| `deepseek-v4-pro` | OK | 12 | ~15s | Strong second vote for consensus |
| `google/gemini-3.8-flash` | OK | 12 | ~29s | Solid alternate |
| `openai/gpt-5.6-sol` | OK* | 6–8 | ~25s | Needs `request_shape=auto` (`user_json`) on some New API gateways |
| `openai/gpt-5.6-luna` | OK* | 7 | ~20s | Same gateway workaround as sol |
| `moonshotai/kimi-k3` | OK | 18 | ~78s | Most findings; slower / noisier |
| `xiaomi/mimo-v2.6-pro` | OK | 17 | ~143s | Thorough but slow |
| `z-ai/glm-5.3-flash` | Fail often | — | high | Coverage/JSON issues under current schema |
| `qwen/qwen3.8-max` | Fail often | — | — | Invalid JSON for multi-skill schema |

\*After automatic request-shape fallback.

![Findings by model](docs/images/model-findings.png)

![Speed vs findings](docs/images/model-speed-vs-findings.png)

**Practical recommendation**

```sh
export AI_REVIEW_MODELS='deepseek-flash,deepseek-v4-pro'
export AI_REVIEW_SKILLS=auto
export AI_REVIEW_REQUEST_SHAPE=auto
```

Use `kimi-k3` or `mimo-v2.6-pro` only when you want a slower, broader second pass.
More findings ≠ better — triage `source_supported` first, then
`needs_validation`.

## How to check the result

![How to check results](docs/images/how-to-check-results.png)

1. Run the CLI (or download the Actions artifact `review.json`).
2. Confirm `reviewed_commit` and `reviewed_paths` match what you intended.
3. If present, read `stack` (detected languages/frameworks) and `selected_skills`.
4. For a single model:
   - `coverage` / `skills.*.coverage` — every category should be labeled
   - `findings[]` — check `category`, `path`, `line`, `status`, `evidence`
5. For multi-model consensus:
   - start with `consensus.findings` where `confidence` is `high`
   - treat `low` / disputed coverage as leads, not proof
6. If `AI_REVIEW_CRITIC=1`, read `critic.reviews`:
   - `refuted` / `unsafe_to_report` → park or drop
   - `overstated` → downgrade severity / dig for the missing fact
   - `sound` → still verify in source before shipping a fix
7. Verify each finding in the real source before changing production code.

Empty `findings` can still be a valid report (for example a docs-only fixture).

## After review: result demo (mock)

Illustrative output only — not a live run. Full fixtures:
[`docs/examples/mock-review.json`](docs/examples/mock-review.json),
[`docs/examples/mock-summary.json`](docs/examples/mock-summary.json), and
[`docs/examples/mock-review.sarif`](docs/examples/mock-review.sarif).

![Mock review.json and summary.json](docs/images/mock-review-result.jpg)

After the CLI finishes, you typically have:

1. **`review.json`** — validated model report (skills, findings, `unique_findings`, optional `critic`)
2. **`summary.json`** — compact counts for Actions job outputs / later steps
3. **`review.sarif`** — SARIF 2.1.0 for GitHub Code Scanning / PR annotations
4. **`report.html`** — self-contained offline HTML viewer (filters, KPIs, critic verdicts, coverage matrix)

All four come from the single Rust binary (no Python needed in workflows):

```sh
AI_REVIEW_HTML_OUT=report.html ./target/release/ai-security-review ../my-app "$COMMIT" app/Http/Controllers/ProfileController.php > review.json
# or build summary + SARIF + HTML afterwards:
./target/release/ai-security-review summary review.json --out summary.json --sarif review.sarif --html report.html
```

**`summary.json` (mock)**

```json
{
  "reviewed_commit": "a1b2c3d4e5f60718293a4b5c6d7e8f9012345678",
  "models": ["deepseek-flash"],
  "failed_model_count": 0,
  "selected_skills": ["owasp", "secrets", "controls", "laravel"],
  "finding_count": 4,
  "unique_finding_count": 2,
  "source_supported_count": 3,
  "needs_validation_count": 1,
  "critic_status": "ok",
  "critic_counts": {
    "sound": 3,
    "overstated": 1,
    "unsafe_to_report": 0,
    "refuted": 0
  },
  "actionable_count": 1,
  "has_findings": true,
  "has_actionable": true
}
```

**`review.json` excerpt (mock)**

```json
{
  "model": "deepseek-flash",
  "reviewed_commit": "a1b2c3d4e5f60718293a4b5c6d7e8f9012345678",
  "reviewed_paths": ["app/Http/Controllers/ProfileController.php"],
  "selected_skills": ["owasp", "secrets", "controls", "laravel"],
  "stack": {
    "languages": ["php"],
    "frameworks": ["laravel"],
    "auto": true
  },
  "skills": {
    "owasp": {
      "findings": [
        {
          "category": "A01:2025",
          "path": "app/Http/Controllers/ProfileController.php",
          "line": 42,
          "status": "source_supported",
          "evidence": "show() loads a user by request id with no authorize() or policy call.",
          "impact": "A caller who can hit this route may read another principal's profile.",
          "remediation": "Authorize the target user before returning it.",
          "missing_fact": null
        },
        {
          "category": "A05:2025",
          "path": "app/Http/Controllers/ProfileController.php",
          "line": 58,
          "status": "needs_validation",
          "evidence": "whereRaw concatenates a request filter; parameterization is not visible.",
          "impact": "Possible SQL injection if the value is attacker-controlled.",
          "remediation": "Use bound parameters or query builder where().",
          "missing_fact": "Whether $filter is validated before whereRaw."
        }
      ]
    }
  },
  "critic": {
    "status": "ok",
    "reviews": [
      {
        "category": "A01:2025",
        "line": 42,
        "verdict": "sound",
        "note": "No authorization call is visible beside the id-based fetch."
      },
      {
        "category": "A05:2025",
        "line": 58,
        "verdict": "overstated",
        "severity_adjust": "lower",
        "note": "Impact depends on an unseen sanitizer."
      }
    ]
  }
}
```

Triage tip: start with `source_supported` + critic `sound`, then chase `needs_validation` /
`overstated`. In GitHub Actions, download the `ai-security-review` artifact or read
`needs.review.outputs.has_actionable`.

## Quick start (local)

```sh
cargo +1.100.0 build --locked --release --bin ai-security-review
export AI_REVIEW_API_KEY='...'
export AI_REVIEW_BASE_URL='http://172.16.1.162:7899/v1'   # or https provider
export AI_REVIEW_SKILLS=auto
export AI_REVIEW_CRITIC=1   # optional second pass that tries to break weak findings
./target/release/ai-security-review ../my-app "$COMMIT" path/to/File.php > review.json
```

Offline checks (no API key):

```sh
cargo +1.100.0 test --locked
python3 scripts/smoke-test.py target/debug/ai-security-review
```

See [SKILLS.md](SKILLS.md) for skill packs, auto detection, optional critic, and
the cron skill-refresh script (`scripts/update-skills-cron.sh`).

## GitHub-hosted CI and Docker images

GitHub Actions runs Rust checks and a synthetic end-to-end review on pull
requests and pushes to `main`. The smoke test uses a local stub for the model
API and needs no API key. After the tests pass on `main`, Actions builds and
smoke-tests a Linux Docker image, then pushes it to
`ghcr.io/solutionforest/ai-security-review:<commit-sha>`. Download access
depends on the GHCR package visibility and permissions.

### Build and run the Rust reviewer

On Linux with Docker, build the image and run the Rust CLI inside it:

```sh
docker build -t ai-security-review:local .
docker run --rm ai-security-review:local --help
```

Docker compiles the CLI in a Rust build stage. The final image runs the compiled
binary directly. To use the Rust binary without Docker, see
[Run locally or review a separate repo](#run-locally-or-review-a-separate-repo).

### Optional end-to-end smoke test

The smoke-test helper uses Python 3 on the host to start a mock model API and
verify the Rust CLI's JSON report. It uses synthetic source and needs no API
key. This is the only step here that requires Python.

```sh
python3 scripts/smoke-test.py --image ai-security-review:local
```

The public workflow uses only synthetic source and a local stub. Run model
reviews that use real company source or provider credentials from a separate
private automation repo.

## 1. Prepare a Linux runner for private reviews

1. Provision a dedicated, disposable Linux VM. Use an unprivileged account for
   the runner. Give the VM access to GitHub Actions, the Rust toolchain and crate
   sources needed by the build, and the selected model endpoint. Use the
   [GitHub runner network requirements](https://docs.github.com/en/actions/reference/runners/self-hosted-runners#communication)
   to configure outbound access, including access for artifact upload.
2. Install Git, a C compiler, CMake, CA certificates, and
   [rustup](https://rustup.rs/) under the runner account. On Ubuntu, the
   system prerequisites can be installed with
   `sudo apt-get install git build-essential cmake ca-certificates`.
   From the runner account, install and verify the toolchain:

   ```sh
   rustup toolchain install 1.100.0 --profile minimal
   cargo +1.100.0 --version
   ```

3. In your private automation repo, open **Settings → Actions → Runners →
   New self-hosted runner**. Select **Linux** and the VM's architecture.
   Run the download and checksum commands GitHub provides on the VM.
   Run its generated `./config.sh` command with
   `--labels ai-review --ephemeral` appended. The generated token registers
   the runner with GitHub. Keep it private and use it only on the VM.
4. From the runner directory, start `./run.sh` as the runner account and
   leave it running until the job picks it up. Verify GitHub shows the runner
   as **Idle** with the `self-hosted`, `linux`, and `ai-review` labels.
   An ephemeral runner takes one job and deregisters. Destroy the VM after the
   run and register a fresh one for the next job.
   [GitHub registration](https://docs.github.com/en/actions/how-tos/manage-runners/self-hosted-runners/add-runners) ·
   [Ephemeral runners](https://docs.github.com/en/actions/reference/runners/self-hosted-runners#ephemeral-runners-for-autoscaling)

For an organization-managed runner, use a dedicated runner group restricted
to your private automation repo. Restrict its workflow access to the protected
review workflow where available, and use the group along with the
`ai-review` label in `runs-on`.
[Runner group access](https://docs.github.com/en/enterprise-cloud@latest/actions/how-tos/manage-runners/self-hosted-runners/manage-access)

## 2. Set the provider and API secret

1. In your private automation repo, open **Settings → Environments → New
   environment** and name it `security-review`.
2. Under **Deployment branches and tags**, choose **Selected branches and
   tags** and add a **Branch** rule for `main`. Protect `main` with your
   usual pull request review rules.
3. Under **Environment secrets**, select **Add secret**. Set the name to
   `AI_REVIEW_API_KEY` and paste the provider API key as the value. This is the
   model API credential. GitHub's runner registration token is used in step 1
   above. Keep the API key out of source, YAML, command arguments, and logs.
4. For a non-default provider, add `AI_REVIEW_BASE_URL` and `AI_REVIEW_MODEL`
   under **Environment variables**. Confirm the hostname and model together
   before using a provider key. Private repository environments require a
   [GitHub plan that supports them](https://docs.github.com/en/actions/reference/workflows-and-actions/deployments-and-environments#environment-secrets).
   [GitHub environment setup](https://docs.github.com/en/actions/how-tos/deploy/configure-and-manage-deployments/manage-environments)

| Setting | Default | Value |
| --- | --- | --- |
| `AI_REVIEW_API_KEY` | Required | Bearer token. The CLI also accepts `DEEPSEEK_API_KEY` as a legacy fallback. The workflow below uses the primary name. |
| `AI_REVIEW_BASE_URL` | `https://api.deepseek.com` | Base URL, for example `https://llm.internal.example/v1` or `http://172.16.1.162:7899/v1`. The CLI appends `/chat/completions`. Use HTTPS, or HTTP on loopback / RFC1918 private IPs. |
| `AI_REVIEW_MODEL` | `deepseek-flash` | Exact model ID accepted by the endpoint. Ignored when `AI_REVIEW_MODELS` is set. |
| `AI_REVIEW_MODELS` | unset | Comma-separated model IDs (max 5). Runs all models **in parallel** and emits a consensus report with `per_model`, `consensus`, and `unique_findings`. |
| `AI_REVIEW_SKILLS` | `owasp` | Comma-separated packs (`owasp`, `secrets`, `asvs`, `controls`, `llm`, `diff`, `laravel`, `node`, `python`, `graphql`) or `auto` to detect language/framework and attach matching packs. Single `owasp` keeps the flat report shape. |
| `AI_REVIEW_CRITIC` | unset | Set `1`/`true` for a source-only second pass that tries to break weak findings (`critic` block in the report). Automatically uses the 2nd model in `AI_REVIEW_MODELS` for cross-model critique. |
| `AI_REVIEW_CRITIC_MODEL` | unset | Optional explicit model ID for the critic pass (overrides the default 2nd-model cross-critic). |
| `AI_REVIEW_ALLOW_PARTIAL` | unset | Set `1`/`true` in multi-model mode to return results from surviving models (with `failed_models`) instead of failing the whole run if one provider errors. |
| `AI_REVIEW_HTML_OUT` | unset | Optional output path to write a self-contained offline HTML report automatically after review completes. |
| `AI_REVIEW_MAX_TOKENS` | `16384` | Completion budget. Raise for reasoning models that otherwise finish with `length`. |
| `AI_REVIEW_TIMEOUT_SECS` | `180` | Per-request HTTP timeout. |
| `AI_REVIEW_REQUEST_SHAPE` | `auto` | `auto` tries `system_json` → `user_json` → `system_plain` when a shape is rejected or returns unusable JSON. Force with `system_json`, `user_json`, or `system_plain`. |

The endpoint must support JSON object mode via
`response_format: {"type": "json_object"}`.
[DeepSeek JSON output](https://api-docs.deepseek.com/guides/json_mode/)

Report validation rejects findings whose category is marked `not_applicable`,
requires `missing_fact` only for `needs_validation`, and accepts a complete JSON
review even when the provider reports `finish_reason=length`.

## 3. Add and run the manual workflow

Copy the example into `.github/workflows/ai-security-review.yml` in your
private automation repo and merge it to that repo's default branch. This example assumes the default branch is
`main` and the runner uses the labels from step 1. It builds the reviewer
without the API key and then gives the key only to the fixture step. Keep the
manual trigger for the initial pilot.
[Manual workflow runs](https://docs.github.com/en/actions/how-tos/manage-workflow-runs/manually-run-a-workflow)

A fuller copy with job outputs + a follow-up triage job lives at
[`.github/workflows/ai-security-review.example.yml`](.github/workflows/ai-security-review.example.yml).

```yaml
name: AI Security Review
on: workflow_dispatch

permissions:
  contents: read

jobs:
  review:
    if: github.ref == 'refs/heads/main'
    runs-on: [self-hosted, linux, ai-review]
    environment: security-review
    timeout-minutes: 40
    outputs:
      finding_count: ${{ steps.summary.outputs.finding_count }}
      actionable_count: ${{ steps.summary.outputs.actionable_count }}
      has_actionable: ${{ steps.summary.outputs.has_actionable }}
      reviewed_commit: ${{ steps.summary.outputs.reviewed_commit }}
    steps:
      - name: Check out the reviewer
        uses: actions/checkout@9c091bb21b7c1c1d1991bb908d89e4e9dddfe3e0 # v7.0.0
        with:
          repository: solutionforest/ai-security-review
          ref: main
          persist-credentials: false
      - name: Build the reviewer
        run: cargo +1.100.0 build --locked --release --bin ai-security-review
      - name: Review the synthetic fixture
        env:
          AI_REVIEW_API_KEY: ${{ secrets.AI_REVIEW_API_KEY }}
          AI_REVIEW_BASE_URL: ${{ vars.AI_REVIEW_BASE_URL }}
          AI_REVIEW_MODEL: ${{ vars.AI_REVIEW_MODEL }}
          AI_REVIEW_MODELS: ${{ vars.AI_REVIEW_MODELS }}
          AI_REVIEW_MAX_TOKENS: ${{ vars.AI_REVIEW_MAX_TOKENS }}
        run: |
          target/release/ai-security-review . "$(git rev-parse HEAD)" fixtures/policy.txt > review.json
      - name: Build workflow summary, SARIF, and HTML
        id: summary
        run: |
          target/release/ai-security-review summary review.json \
            --out summary.json \
            --sarif review.sarif \
            --html report.html \
            --github-output \
            --step-summary
      - name: Upload the report
        uses: actions/upload-artifact@bbbca2ddaa5d8feaa63e36b76fdaad77386f024f # v7.0.0
        with:
          name: ai-security-review
          path: |
            review.json
            summary.json
            review.sarif
            report.html
          if-no-files-found: error
          retention-days: 3

  triage:
    needs: review
    runs-on: ubuntu-latest
    if: needs.review.outputs.has_actionable == 'true'
    steps:
      - uses: actions/download-artifact@v7
        with:
          name: ai-security-review
          path: reports
      - run: |
          echo "actionable=${{ needs.review.outputs.actionable_count }}"
          cat reports/summary.json
```

### What later jobs get

| Artifact / output | Use |
| --- | --- |
| `review.json` | Full validated model report (coverage, findings, `unique_findings`, consensus, critic) |
| `summary.json` | Compact deduplicated counts for gating / dashboards |
| `review.sarif` | SARIF 2.1.0 for GitHub Code Scanning / PR annotations |
| `report.html` | Self-contained offline HTML viewer with filters, critic verdicts, and coverage matrix |
| `needs.review.outputs.*` | `finding_count`, `unique_finding_count`, `actionable_count`, `has_actionable`, `reviewed_commit` without downloading |

On GitHub, select **Actions → AI Security Review → Run workflow**, choose
`main`, and open the run. Download **ai-security-review** under **Artifacts**.
For a single model, check that `review.json` records the reviewed commit, the
model, the fixture path, and coverage entries for all ten OWASP categories. For
`AI_REVIEW_MODELS`, check `per_model` and `consensus` instead. A valid report can
contain an empty findings list. Keep the report private and triage any findings
before acting on them.

If the workflow stays queued, check that a fresh runner is online and matches
all labels. If the review step reports a missing key, check the secret name and
environment branch rule. HTTP 401 usually means the model credential needs
checking. HTTP 404 can indicate an incorrect base URL or model ID. For an
invalid report, verify the provider supports JSON object mode and retry with the
synthetic fixture.

## Run locally or review a separate repo

Build from a trusted reviewer checkout with
`cargo +1.100.0 build --locked --release --bin ai-security-review`.

Offline synthetic checks (no API key):

```sh
cargo +1.100.0 test --locked
python3 scripts/smoke-test.py target/debug/ai-security-review
```

Live local gateway check (fixture + optional consensus / skills):

```sh
export AI_REVIEW_API_KEY='...'
export AI_REVIEW_BASE_URL='http://172.16.1.162:7899/v1'
python3 scripts/local-live-test.py \
  --models deepseek-flash,deepseek-v4-pro \
  --skills auto
```

Manual single-model or consensus runs from the reviewer checkout:

```sh
target/release/ai-security-review . "$(git rev-parse HEAD)" fixtures/policy.txt > review.json

export AI_REVIEW_MODELS='deepseek-flash,deepseek-v4-pro'
export AI_REVIEW_SKILLS=auto
target/release/ai-security-review . "$(git rev-parse HEAD)" fixtures/policy.txt > consensus.json
```

For real source, pass a separate local Git checkout, the full commit SHA, and
1–20 explicit UTF-8 paths relative to that repo. The total limit is 64 KiB. Review
target files as data. Build and run the reviewer from its trusted checkout.

```sh
target/release/ai-security-review ../my-app "$TARGET_COMMIT" src/routes.rs src/auth.rs > review.json
```

To let the CLI pick changed source between two commits (risk-ranked, still capped
at 20 files / 64 KiB):

```sh
target/release/ai-security-review ../my-app "$TARGET_COMMIT" --auto-diff "$BASE_COMMIT" > review.json
```

For the next stage after the fixture, choose one private pilot repo and a small
set of source files approved for the model. If Actions needs to fetch another
private repo, give that checkout narrowly scoped read access. The automatically
issued `GITHUB_TOKEN` is scoped to the workflow's repository.
[GitHub token scope](https://docs.github.com/en/actions/concepts/security/github_token)

See [SKILLS.md](SKILLS.md) for additional review guidance and [AGENTS.md](AGENTS.md)
for maintainer and coding-agent instructions.
