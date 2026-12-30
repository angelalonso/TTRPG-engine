#!/usr/bin/env bash
# EXPERIENCE.txt phase runner.
#
# Usage:
#   rl/experience/run.sh --phase first_steps
#   rl/experience/run.sh --all --timesteps 100000 --episodes 20
#   rl/experience/run.sh --phase first_steps --dry-run
#
# Phases: first_steps, wanting_more, professional,
#         struggling_and_pushing, getting_serious, final_steps
#
# Setup once:
#   python3 -m venv .venv
#   . .venv/bin/activate
#   pip install -r rl/requirements.txt
#   cargo build --release --manifest-path src-tauri/Cargo.toml --bin rl_env
set -euo pipefail
cd "$(dirname "$0")/../.."
PYTHON="${PYTHON:-.venv/bin/python}"
exec "$PYTHON" rl/run_phase.py "$@"
