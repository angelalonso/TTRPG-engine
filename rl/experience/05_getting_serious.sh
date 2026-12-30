#!/usr/bin/env bash
set -euo pipefail
cd "/usr/bin/../.."
PYTHON="${PYTHON:-.venv/bin/python}"
exec "$PYTHON" rl/run_phase.py --phase getting_serious "$@"
