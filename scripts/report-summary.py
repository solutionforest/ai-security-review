#!/usr/bin/env python3
"""Build a small workflow-friendly summary from a review.json report.

Writes summary.json and optionally publishes GitHub Actions outputs / step
summary so later jobs can gate without re-parsing the full model report.

Examples:
  python3 scripts/report-summary.py review.json
  python3 scripts/report-summary.py review.json --out summary.json --github-output
"""

from __future__ import annotations

import argparse
import json
import os
import sys
from pathlib import Path
from typing import Any


def iter_findings(report: dict[str, Any]) -> list[dict[str, Any]]:
    findings: list[dict[str, Any]] = []
    if isinstance(report.get("findings"), list):
        findings.extend(item for item in report["findings"] if isinstance(item, dict))
    skills = report.get("skills")
    if isinstance(skills, dict):
        for payload in skills.values():
            if isinstance(payload, dict) and isinstance(payload.get("findings"), list):
                findings.extend(
                    item for item in payload["findings"] if isinstance(item, dict)
                )
    per_model = report.get("per_model")
    if isinstance(per_model, list):
        for entry in per_model:
            if not isinstance(entry, dict):
                continue
            findings.extend(iter_findings(entry))
    return findings


def consensus_findings(report: dict[str, Any]) -> list[dict[str, Any]]:
    consensus = report.get("consensus")
    if not isinstance(consensus, dict):
        return []
    if isinstance(consensus.get("findings"), list):
        return [item for item in consensus["findings"] if isinstance(item, dict)]
    skills = consensus.get("skills")
    if not isinstance(skills, dict):
        return []
    out: list[dict[str, Any]] = []
    for payload in skills.values():
        if isinstance(payload, dict) and isinstance(payload.get("findings"), list):
            out.extend(item for item in payload["findings"] if isinstance(item, dict))
    return out


def critic_reviews(report: dict[str, Any]) -> list[dict[str, Any]]:
    critic = report.get("critic")
    if not isinstance(critic, dict):
        return []
    reviews = critic.get("reviews")
    if not isinstance(reviews, list):
        return []
    return [item for item in reviews if isinstance(item, dict)]


def build_summary(report: dict[str, Any]) -> dict[str, Any]:
    findings = iter_findings(report)
    consensus = consensus_findings(report)
    critic = critic_reviews(report)

    def status_count(status: str) -> int:
        return sum(1 for item in findings if item.get("status") == status)

    high = sum(1 for item in consensus if item.get("confidence") == "high")
    medium = sum(1 for item in consensus if item.get("confidence") == "medium")
    low = sum(1 for item in consensus if item.get("confidence") == "low")

    critic_counts = {
        "sound": 0,
        "overstated": 0,
        "unsafe_to_report": 0,
        "refuted": 0,
    }
    for item in critic:
        verdict = str(item.get("verdict") or "")
        if verdict in critic_counts:
            critic_counts[verdict] += 1

    models = report.get("models")
    if not isinstance(models, list):
        model = report.get("model")
        models = [model] if isinstance(model, str) else []

    skills = report.get("selected_skills")
    if not isinstance(skills, list):
        skills = ["owasp"] if "coverage" in report else []

    finding_count = len(findings)
    # Prefer consensus high when multi-model; otherwise source_supported.
    actionable = high if consensus else status_count("source_supported")

    return {
        "reviewed_commit": report.get("reviewed_commit"),
        "reviewed_paths": report.get("reviewed_paths") or [],
        "models": models,
        "selected_skills": skills,
        "finding_count": finding_count,
        "source_supported_count": status_count("source_supported"),
        "needs_validation_count": status_count("needs_validation"),
        "consensus_high_count": high,
        "consensus_medium_count": medium,
        "consensus_low_count": low,
        "critic_status": (
            report.get("critic", {}).get("status")
            if isinstance(report.get("critic"), dict)
            else None
        ),
        "critic_counts": critic_counts,
        "actionable_count": actionable,
        "has_findings": finding_count > 0,
        "has_actionable": actionable > 0,
    }


def write_github_output(summary: dict[str, Any]) -> None:
    path = os.environ.get("GITHUB_OUTPUT")
    if not path:
        raise SystemExit("GITHUB_OUTPUT is not set; omit --github-output outside Actions")
    flat = {
        "reviewed_commit": summary.get("reviewed_commit") or "",
        "finding_count": summary["finding_count"],
        "source_supported_count": summary["source_supported_count"],
        "needs_validation_count": summary["needs_validation_count"],
        "consensus_high_count": summary["consensus_high_count"],
        "actionable_count": summary["actionable_count"],
        "has_findings": str(summary["has_findings"]).lower(),
        "has_actionable": str(summary["has_actionable"]).lower(),
        "models": ",".join(str(item) for item in summary["models"]),
        "selected_skills": ",".join(str(item) for item in summary["selected_skills"]),
        "summary_json": json.dumps(summary, separators=(",", ":")),
    }
    with open(path, "a", encoding="utf-8") as handle:
        for key, value in flat.items():
            # Multiline-safe delimiter for summary_json.
            if key == "summary_json":
                handle.write(f"{key}<<EOF\n{value}\nEOF\n")
            else:
                handle.write(f"{key}={value}\n")


def write_step_summary(summary: dict[str, Any]) -> None:
    path = os.environ.get("GITHUB_STEP_SUMMARY")
    if not path:
        return
    lines = [
        "## AI security review summary",
        "",
        f"- commit: `{summary.get('reviewed_commit')}`",
        f"- models: {', '.join(summary['models']) or '(none)'}",
        f"- skills: {', '.join(summary['selected_skills']) or '(none)'}",
        f"- findings: **{summary['finding_count']}** "
        f"(source_supported={summary['source_supported_count']}, "
        f"needs_validation={summary['needs_validation_count']})",
        f"- actionable: **{summary['actionable_count']}**",
    ]
    if summary.get("consensus_high_count") or summary.get("consensus_medium_count"):
        lines.append(
            f"- consensus: high={summary['consensus_high_count']}, "
            f"medium={summary['consensus_medium_count']}, "
            f"low={summary['consensus_low_count']}"
        )
    if summary.get("critic_status"):
        counts = summary["critic_counts"]
        lines.append(
            f"- critic: {summary['critic_status']} "
            f"(sound={counts['sound']}, overstated={counts['overstated']}, "
            f"unsafe_to_report={counts['unsafe_to_report']}, refuted={counts['refuted']})"
        )
    lines.append("")
    with open(path, "a", encoding="utf-8") as handle:
        handle.write("\n".join(lines))


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("report", type=Path, help="Path to review.json")
    parser.add_argument(
        "--out",
        type=Path,
        default=Path("summary.json"),
        help="Write compact summary JSON (default: summary.json)",
    )
    parser.add_argument(
        "--github-output",
        action="store_true",
        help="Append job outputs to $GITHUB_OUTPUT",
    )
    parser.add_argument(
        "--step-summary",
        action="store_true",
        help="Append a markdown block to $GITHUB_STEP_SUMMARY",
    )
    parser.add_argument(
        "--fail-on-actionable",
        action="store_true",
        help="Exit 2 when actionable_count > 0 (gate later steps)",
    )
    args = parser.parse_args()

    report = json.loads(args.report.read_text(encoding="utf-8"))
    if not isinstance(report, dict):
        raise SystemExit("review report must be a JSON object")
    summary = build_summary(report)
    args.out.write_text(json.dumps(summary, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(summary, indent=2))

    if args.github_output:
        write_github_output(summary)
    if args.step_summary:
        write_step_summary(summary)
    if args.fail_on_actionable and summary["actionable_count"] > 0:
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
