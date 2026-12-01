#!/usr/bin/env python3
"""Live local gateway check for single-model and consensus reviews.

Examples:
  export AI_REVIEW_API_KEY=sk-...
  export AI_REVIEW_BASE_URL=https://api.deepseek.com   # or your private gateway
  python3 scripts/local-live-test.py

  python3 scripts/local-live-test.py --models deepseek-flash,z-ai/glm-5.3-flash
"""

from __future__ import annotations

import argparse
import json
import os
from pathlib import Path
import subprocess
import sys


ROOT = Path(__file__).resolve().parents[1]
DEFAULT_MODELS = "deepseek-flash,deepseek-v4-pro"
FIXTURE = "fixtures/policy.txt"


def run(cmd: list[str], env: dict[str, str]) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        cmd,
        cwd=ROOT,
        env=env,
        capture_output=True,
        text=True,
        timeout=int(env.get("AI_REVIEW_TIMEOUT_SECS", "180")) * len(
            env.get("AI_REVIEW_MODELS", env.get("AI_REVIEW_MODEL", "x")).split(",")
        )
        + 30,
    )


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--binary",
        type=Path,
        default=ROOT / "target/release/ai-security-review",
    )
    parser.add_argument("--models", default=os.environ.get("AI_REVIEW_MODELS", DEFAULT_MODELS))
    parser.add_argument(
        "--skills",
        default=os.environ.get("AI_REVIEW_SKILLS", "owasp,secrets"),
        help="Comma-separated skill packs (default: owasp,secrets)",
    )
    parser.add_argument(
        "--base-url",
        default=os.environ.get("AI_REVIEW_BASE_URL", "https://api.deepseek.com"),
    )
    parser.add_argument("--out-dir", type=Path, default=ROOT / "tmp-live-reports")
    args = parser.parse_args()

    key = os.environ.get("AI_REVIEW_API_KEY") or os.environ.get("DEEPSEEK_API_KEY")
    if not key:
        print("Set AI_REVIEW_API_KEY (or DEEPSEEK_API_KEY)", file=sys.stderr)
        return 2
    if not args.binary.exists():
        print(f"Missing binary: {args.binary} (build with cargo +1.100.0 build --locked --release)", file=sys.stderr)
        return 2

    sha = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()
    args.out_dir.mkdir(parents=True, exist_ok=True)
    base_env = {
        **os.environ,
        "AI_REVIEW_API_KEY": key,
        "AI_REVIEW_BASE_URL": args.base_url,
        "AI_REVIEW_MAX_TOKENS": os.environ.get("AI_REVIEW_MAX_TOKENS", "16384"),
        "AI_REVIEW_TIMEOUT_SECS": os.environ.get("AI_REVIEW_TIMEOUT_SECS", "180"),
    }

    models = [part.strip() for part in args.models.split(",") if part.strip()]
    if not models:
        print("--models must list at least one model", file=sys.stderr)
        return 2

    skills = [part.strip() for part in args.skills.split(",") if part.strip()]
    if not skills:
        print("--skills must list at least one skill", file=sys.stderr)
        return 2

    # Single-model pass for the first model with selected skills.
    single_env = {
        **base_env,
        "AI_REVIEW_MODEL": models[0],
        "AI_REVIEW_SKILLS": ",".join(skills),
    }
    single_env.pop("AI_REVIEW_MODELS", None)
    print(f"Running single-model review with {models[0]} skills={skills} ...")
    single = run([str(args.binary), ".", sha, FIXTURE], single_env)
    if single.returncode:
        print(single.stderr or single.stdout, file=sys.stderr)
        return single.returncode
    single_path = args.out_dir / f"single-{models[0].replace('/', '_')}.json"
    single_path.write_text(single.stdout)
    single_report = json.loads(single.stdout)
    if "skills" in single_report:
        finding_count = sum(len(block.get("findings", [])) for block in single_report["skills"].values())
    else:
        finding_count = len(single_report.get("findings", []))
    print(f"  wrote {single_path} findings={finding_count}")

    if len(models) == 1:
        print("Live local test passed (single model)")
        return 0

    multi_env = {
        **base_env,
        "AI_REVIEW_MODELS": ",".join(models),
        "AI_REVIEW_SKILLS": ",".join(skills),
    }
    multi_env.pop("AI_REVIEW_MODEL", None)
    print(f"Running consensus review with {models} skills={skills} ...")
    multi = run([str(args.binary), ".", sha, FIXTURE], multi_env)
    if multi.returncode:
        print(multi.stderr or multi.stdout, file=sys.stderr)
        return multi.returncode
    multi_path = args.out_dir / "consensus.json"
    multi_path.write_text(multi.stdout)
    report = json.loads(multi.stdout)
    consensus = report["consensus"]
    if "skills" in consensus:
        disputed = []
        finding_count = 0
        for skill_id, block in consensus["skills"].items():
            disputed.extend(
                f"{skill_id}:{category}"
                for category, entry in block["coverage"].items()
                if entry["agreement"] == "disputed"
            )
            finding_count += len(block.get("findings", []))
    else:
        disputed = [
            category
            for category, entry in consensus["coverage"].items()
            if entry["agreement"] == "disputed"
        ]
        finding_count = len(consensus.get("findings", []))
    print(f"  wrote {multi_path}")
    print(f"  disputed coverage: {disputed or 'none'}")
    print(f"  consensus findings: {finding_count}")
    print("Live local test passed (consensus)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
