"""Run the CLI with the synthetic fixture and a local model API stub."""

import argparse
from http.server import BaseHTTPRequestHandler, HTTPServer
import json
import os
from pathlib import Path
import subprocess
from threading import Thread


ROOT = Path(__file__).resolve().parents[1]
FIXTURE = "fixtures/policy.txt"
MODEL = "synthetic-smoke-test"
SECOND_MODEL = "synthetic-smoke-test-b"
CATEGORIES = {f"A{index:02}:2025" for index in range(1, 11)}
SECRET_CATEGORIES = {f"SEC0{index}" for index in range(1, 6)}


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
            or model not in {MODEL, SECOND_MODEL}
            or body.get("response_format") != {"type": "json_object"}
            or "tools" in body
            or "OWASP Web Application Top 10:2025" not in prompt
            or "Identify the trust boundary" not in prompt
            or "Use needs_validation when a specific missing fact" not in prompt
            or "Prefer this over not_applicable when unsure" not in prompt
            or list(json.loads(body["messages"][1]["content"])) != [FIXTURE]
        ):
            self.send_error(400, "Unexpected synthetic review request")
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

        payload = json.dumps({
            "choices": [{"finish_reason": finish_reason, "message": {"content": json.dumps(report)}}]
        }).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(payload)))
        self.end_headers()
        self.wfile.write(payload)


def run_review(command_prefix, settings, args, timeout=45):
    env = {**os.environ, **settings}
    # Ignore leftover live-test overrides from the developer shell.
    for key in (
        "AI_REVIEW_MODELS",
        "AI_REVIEW_SKILLS",
        "AI_REVIEW_REQUEST_SHAPE",
        "AI_REVIEW_MAX_TOKENS",
        "AI_REVIEW_TIMEOUT_SECS",
        "AI_REVIEW_MODEL",
    ):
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
    if result.returncode:
        raise SystemExit(result.stderr.strip() or f"Reviewer exited {result.returncode}")
    return json.loads(result.stdout)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("binary", nargs="?", type=Path)
    group.add_argument("--image")
    args = parser.parse_args()
    sha = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()

    with HTTPServer(("127.0.0.1", 0), MockModelAPI) as server:
        base_settings = {
            "AI_REVIEW_API_KEY": "synthetic-token",
            "AI_REVIEW_BASE_URL": f"http://127.0.0.1:{server.server_port}/v1",
        }
        worker = Thread(target=server.serve_forever)
        worker.start()
        try:
            if args.image:
                image = args.image

                def prefix_for(extra_env):
                    command = [
                        "docker", "run", "--rm", "--network", "host",
                        "--user", f"{os.getuid()}:{os.getgid()}",
                        "--volume", f"{ROOT}:/work:ro",
                    ]
                    for key, value in {**base_settings, **extra_env}.items():
                        command.extend(["--env", f"{key}={value}"])
                    command.append(image)
                    return command
            else:
                binary = str(args.binary.resolve())

                def prefix_for(_extra_env):
                    return [binary]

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

            multi = run_review(
                prefix_for({"AI_REVIEW_MODELS": f"{MODEL},{SECOND_MODEL}"}),
                {**base_settings, "AI_REVIEW_MODELS": f"{MODEL},{SECOND_MODEL}"},
                [".", sha, FIXTURE],
            )
            if (
                multi.get("models") != [MODEL, SECOND_MODEL]
                or multi["reviewed_commit"] != sha
                or multi["reviewed_paths"] != [FIXTURE]
                or "consensus" not in multi
                or multi["consensus"]["coverage"]["A02:2025"]["agreement"] != "disputed"
                or multi["consensus"]["findings"][0]["confidence"] != "low"
            ):
                raise SystemExit("Unexpected synthetic multi-model consensus report")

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
        finally:
            server.shutdown()
            worker.join()

    print("Synthetic review passed")


if __name__ == "__main__":
    main()
