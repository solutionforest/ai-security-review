#!/usr/bin/env bash
# Cron wrapper for scripts/update-skills.py
#
# Install example (weekly Monday 03:15, apply + log):
#   15 3 * * 1 /path/to/ai-security-review/scripts/update-skills-cron.sh --apply
#
# Drift check only (exit 2 when an apply would change files):
#   15 3 * * 1 /path/to/ai-security-review/scripts/update-skills-cron.sh --check

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

LOG_DIR="${AI_REVIEW_SKILLS_LOG_DIR:-$ROOT/tmp-skills-update}"
mkdir -p "$LOG_DIR"
STAMP="$(date -u +%Y%m%dT%H%M%SZ)"
LOG_FILE="$LOG_DIR/update-skills-$STAMP.log"

export PATH="/usr/local/bin:/opt/homebrew/bin:/usr/bin:/bin:${PATH:-}"

set +e
{
  echo "cwd=$ROOT"
  echo "args=$*"
  python3 "$ROOT/scripts/update-skills.py" "$@"
} 2>&1 | tee "$LOG_FILE"
status=${PIPESTATUS[0]}
set -e

# Keep the newest 30 logs (portable: no GNU xargs -r).
while IFS= read -r old_log; do
  rm -f "$old_log"
done < <(ls -1t "$LOG_DIR"/update-skills-*.log 2>/dev/null | tail -n +31 || true)

exit "$status"
