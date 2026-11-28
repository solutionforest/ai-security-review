"""Run the CLI with the synthetic fixture and a local model API stub."""

import argparse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import subprocess
import tempfile
from threading import Thread


ROOT = Path(__file__).resolve().parents[1]
FIXTURE = "fixtures/policy.txt"
MODEL = "synthetic-smoke-test"
SECOND_MODEL = "synthetic-smoke-test-b"
FLAKY_MODEL = "synthetic-smoke-test-flaky"
CATEGORIES = {f"A{index:02}:2025" for index in range(1, 11)}
SECRET_CATEGORIES = {f"SEC0{index}" for index in range(1, 6)}

CLEAR_ENV_KEYS = (
    "AI_REVIEW_MODELS",
    "AI_REVIEW_SKILLS",
    "AI_REVIEW_REQUEST_SHAPE",
    "AI_REVIEW_MAX_TOKENS",
    "AI_REVIEW_TIMEOUT_SECS",
    "AI_REVIEW_MODEL",
    "AI_REVIEW_CRITIC",
    "AI_REVIEW_CRITIC_MODEL",
    "AI_REVIEW_ALLOW_PARTIAL",
    "AI_REVIEW_HTML_OUT",
)


def owasp_report(findings=None, a02="reviewed"):
    coverage = dict.fromkeys(sorted(CATEGORIES), "reviewed")
    coverage["A02:2025"] = a02
    return {"coverage": coverage, "findings": findings or []}


def secrets_report():
    return {
        "coverage": dict.fromkeys(sorted(SECRET_CATEGORIES), "not_applicable"),
        "findings": [],
    }


class MockModelAPI(BaseHTTPRequestHandler):
    def log_message(self, format, *args):  # noqa: A003
        return

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        prompt = body["messages"][0]["content"]
        model = body.get("model")

        if (
            self.path != "/v1/chat/completions"
            or self.headers.get("Authorization") != "Bearer synthetic-token"
            or body.get("response_format") != {"type": "json_object"}
            or "tools" in body
        ):
            self.send_error(400, "Unexpected synthetic review request")
            return

        if model == FLAKY_MODEL:
            self.send_error(500, "Synthetic upstream failure")
            return

        if model not in {MODEL, SECOND_MODEL}:
            self.send_error(400, f"Unexpected model {model}")
            return

        # Handle critic second-pass requests.
        if "You are a skeptical source-only critic." in prompt:
            payload = json.loads(body["messages"][1]["content"])
            reviews = [
                {
                    "skill": item["skill"],
                    "category": item["category"],
                    "path": item["path"],
                    "line": item["line"],
                    "verdict": "overstated",
                    "severity_adjust": "lower",
                    "missing_evidence": "Upstream auth middleware check.",
                    "note": "Needs runtime context before confirming.",
                }
                for item in payload["findings"]
            ]
            self._send_json({"reviews": reviews}, "stop")
            return

        if (
            "OWASP Web Application Top 10:2025" not in prompt
            or "Identify the trust boundary" not in prompt
            or "Use needs_validation when a specific missing fact" not in prompt
            or "Prefer this over not_applicable when unsure" not in prompt
            or list(json.loads(body["messages"][1]["content"])) != [FIXTURE]
        ):
            self.send_error(400, "Unexpected synthetic review prompt or payload")
            return

        multi_skills = "Selected skill packs: owasp, secrets" in prompt
        if multi_skills and "Skill pack: secrets" not in prompt:
            self.send_error(400, "Missing secrets skill pack text")
            return

        if multi_skills:
            report = {
                "skills": {
                    "owasp": owasp_report(
                        findings=[{
                            "category": "A01:2025",
                            "path": FIXTURE,
                            "line": 2,
                            "status": "needs_validation",
                            "evidence": "Synthetic multi-skill finding.",
                            "impact": "Authorization may depend on unreviewed identity checks.",
                            "remediation": "Confirm the session control before shipping.",
                            "missing_fact": "Whether the session is authenticated server-side.",
                        }] if model == SECOND_MODEL else [],
                        a02="insufficient_evidence" if model == SECOND_MODEL else "reviewed",
                    ),
                    "secrets": secrets_report(),
                }
            }
            finish_reason = "length" if model == SECOND_MODEL else "stop"
        elif model == SECOND_MODEL:
            report = owasp_report(
                findings=[{
                    "category": "A01:2025",
                    "path": FIXTURE,
                    "line": 2,
                    "status": "needs_validation",
                    "evidence": "Synthetic second-model finding.",
                    "impact": "Authorization may depend on unreviewed identity checks.",
                    "remediation": "Confirm the session control before shipping.",
                    "missing_fact": "Whether the session is authenticated server-side.",
                }],
                a02="insufficient_evidence",
            )
            finish_reason = "length"
        else:
            report = owasp_report()
            finish_reason = "stop"

        self._send_json(report, finish_reason)

    def _send_json(self, report, finish_reason):
        payload = json.dumps({
            "choices": [{"finish_reason": finish_reason, "message": {"content": json.dumps(report)}}]
        }).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(payload)))
        self.end_headers()
        self.wfile.write(payload)


def run_cli(command_prefix, settings, args, timeout=45, expected_exit=0):
    env = {**os.environ, **settings}
    for key in CLEAR_ENV_KEYS:
        env.pop(key, None)
    env.update(settings)
    result = subprocess.run(
        command_prefix + args,
        cwd=ROOT,
        env=env,
        capture_output=True,
        text=True,
        timeout=timeout,
    )
    if result.returncode != expected_exit:
        raise SystemExit(
            f"Expected exit {expected_exit}, got {result.returncode}: "
            f"{result.stderr.strip() or result.stdout.strip()}"
        )
    return result.stdout


def run_review(command_prefix, settings, args, timeout=45):
    return json.loads(run_cli(command_prefix, settings, args, timeout=timeout))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("binary", nargs="?", type=Path)
    group.add_argument("--image")
    args = parser.parse_args()
    sha = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()

    with ThreadingHTTPServer(("127.0.0.1", 0), MockModelAPI) as server:
        base_settings = {
            "AI_REVIEW_API_KEY": "synthetic-token",
            "AI_REVIEW_BASE_URL": f"http://127.0.0.1:{server.server_port}/v1",
        }
        worker = Thread(target=server.serve_forever)
        worker.start()
        try:
            if args.image:
                image = args.image

                def prefix_for(extra_env, rw_mount=None):
                    command = [
                        "docker", "run", "--rm", "--network", "host",
                        "--user", f"{os.getuid()}:{os.getgid()}",
                        "--volume", f"{ROOT}:/work:ro",
                    ]
                    if rw_mount is not None:
                        command.extend(["--volume", f"{rw_mount}:{rw_mount}:rw"])
                    for key, value in {**base_settings, **extra_env}.items():
                        command.extend(["--env", f"{key}={value}"])
                    command.append(image)
                    return command
            else:
                binary = str(args.binary.resolve())

                def prefix_for(_extra_env, rw_mount=None):
                    return [binary]

            # 1. Single-model flat OWASP report
            single = run_review(
                prefix_for({"AI_REVIEW_MODEL": MODEL}),
                {**base_settings, "AI_REVIEW_MODEL": MODEL},
                [".", sha, FIXTURE],
            )
            if (
                single["model"] != MODEL
                or single["reviewed_commit"] != sha
                or single["reviewed_paths"] != [FIXTURE]
                or set(single["coverage"]) != CATEGORIES
                or single["findings"] != []
            ):
                raise SystemExit("Unexpected synthetic single-model review report")

            # 2. Parallel multi-model consensus + cross-model critic
            multi = run_review(
                prefix_for({
                    "AI_REVIEW_MODELS": f"{MODEL},{SECOND_MODEL}",
                    "AI_REVIEW_CRITIC": "1",
                }),
                {
                    **base_settings,
                    "AI_REVIEW_MODELS": f"{MODEL},{SECOND_MODEL}",
                    "AI_REVIEW_CRITIC": "1",
                },
                [".", sha, FIXTURE],
            )
            if (
                multi.get("models") != [MODEL, SECOND_MODEL]
                or multi["reviewed_commit"] != sha
                or multi["reviewed_paths"] != [FIXTURE]
                or "consensus" not in multi
                or multi["consensus"]["coverage"]["A02:2025"]["agreement"] != "disputed"
                or multi["consensus"]["findings"][0]["confidence"] != "low"
                or multi["critic"]["status"] != "ok"
                or multi["critic"]["model"] != SECOND_MODEL
                or multi["critic"]["cross_model"] is not True
                or multi["critic"]["reviews"][0]["verdict"] != "overstated"
                or len(multi.get("unique_findings", [])) != 1
            ):
                raise SystemExit("Unexpected synthetic multi-model consensus/critic report")

            # 3. Partial-failure tolerance when one model returns HTTP 500
            partial = run_review(
                prefix_for({
                    "AI_REVIEW_MODELS": f"{MODEL},{FLAKY_MODEL}",
                    "AI_REVIEW_ALLOW_PARTIAL": "1",
                }),
                {
                    **base_settings,
                    "AI_REVIEW_MODELS": f"{MODEL},{FLAKY_MODEL}",
                    "AI_REVIEW_ALLOW_PARTIAL": "1",
                },
                [".", sha, FIXTURE],
            )
            if (
                partial.get("models") != [MODEL]
                or len(partial.get("failed_models", [])) != 1
                or partial["failed_models"][0]["model"] != FLAKY_MODEL
            ):
                raise SystemExit("Unexpected synthetic partial-failure report")

            # 4. Multi-skill review
            skills = run_review(
                prefix_for({
                    "AI_REVIEW_MODEL": MODEL,
                    "AI_REVIEW_SKILLS": "owasp,secrets",
                }),
                {
                    **base_settings,
                    "AI_REVIEW_MODEL": MODEL,
                    "AI_REVIEW_SKILLS": "owasp,secrets",
                },
                [".", sha, FIXTURE],
            )
            if (
                skills.get("selected_skills") != ["owasp", "secrets"]
                or set(skills["skills"]) != {"owasp", "secrets"}
                or set(skills["skills"]["owasp"]["coverage"]) != CATEGORIES
                or set(skills["skills"]["secrets"]["coverage"]) != SECRET_CATEGORIES
            ):
                raise SystemExit("Unexpected synthetic multi-skill review report")

            # 5. Rust summary + SARIF + HTML subcommands (incl. GitHub output & step summary)
            with tempfile.TemporaryDirectory() as td:
                td_path = Path(td)
                report_path = td_path / "review.json"
                summary_path = td_path / "summary.json"
                sarif_path = td_path / "review.sarif"
                html_path = td_path / "report.html"
                standalone_html = td_path / "standalone.html"
                gh_output = td_path / "github_output.txt"
                gh_summary = td_path / "github_step_summary.md"
                report_path.write_text(json.dumps(multi), encoding="utf-8")

                summary_env = {
                    "GITHUB_OUTPUT": str(gh_output),
                    "GITHUB_STEP_SUMMARY": str(gh_summary),
                }
                summary_out = json.loads(
                    run_cli(
                        prefix_for(summary_env, rw_mount=td_path),
                        summary_env,
                        [
                            "summary",
                            str(report_path),
                            "--out",
                            str(summary_path),
                            "--sarif",
                            str(sarif_path),
                            "--html",
                            str(html_path),
                            "--github-output",
                            "--step-summary",
                        ],
                    )
                )
                run_cli(
                    prefix_for({}, rw_mount=td_path),
                    {},
                    ["html", str(report_path), "--out", str(standalone_html)],
                )
                sarif = json.loads(sarif_path.read_text(encoding="utf-8"))
                html_text = html_path.read_text(encoding="utf-8")
                if (
                    summary_out["finding_count"] != 1
                    or summary_out["unique_finding_count"] != 1
                    or summary_out["critic_counts"]["overstated"] != 1
                    or sarif["version"] != "2.1.0"
                    or len(sarif["runs"][0]["results"]) != 1
                    or "<!doctype html>" not in html_text
                    or "AI Security Review" not in html_text
                    or standalone_html.read_text(encoding="utf-8") != html_text
                    or "finding_count=1" not in gh_output.read_text(encoding="utf-8")
                    or "## AI security review summary" not in gh_summary.read_text(encoding="utf-8")
                ):
                    raise SystemExit("Unexpected Rust summary/SARIF/HTML output")
        finally:
            server.shutdown()
            worker.join()

    print("Synthetic review passed")


if __name__ == "__main__":
    main()
