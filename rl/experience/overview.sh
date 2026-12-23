#!/usr/bin/env bash
# Interactive overview of the EXPERIENCE.txt RL validation phases.
#
# Shows every phase with its goal, budgets and difficulty thresholds, then
# asks for confirmation before running anything. Zero required parameters:
# defaults are offered at every prompt.
#
# Setup once:
#   make playtest-prepare        # .venv + release rl_env build
set -euo pipefail
cd "$(dirname "$0")/../.."
PYTHON="${PYTHON:-.venv/bin/python}"
if [ -x "$PYTHON" ]; then
  exec "$PYTHON" rl/experience/overview.py "$@"
else
  exec python3 rl/experience/overview.py "$@"
fi
