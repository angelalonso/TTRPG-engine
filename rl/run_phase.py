#!/usr/bin/env python3
"""Train and evaluate one EXPERIENCE.txt career phase.

The script wraps the existing masked-PPO training/evaluation tools. It does not
change the game engine; it selects the phase goal, model path, output folder,
limits, and an initial too-easy/too-hard classification.
"""

from __future__ import annotations

import argparse
import json
import shlex
import subprocess
import sys
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
CONFIG_PATH = ROOT / "rl" / "experience_phases.json"
DEFAULT_BINARY = ROOT / "src-tauri" / "target" / "release" / "rl_env"


def load_phases() -> dict[str, dict[str, Any]]:
    data = json.loads(CONFIG_PATH.read_text(encoding="utf-8"))
    return {phase["id"]: phase for phase in data["phases"]}


def command_text(command: list[str]) -> str:
    return shlex.join(command)


def run(command: list[str], *, dry_run: bool) -> None:
    print(f"\n$ {command_text(command)}", flush=True)
    if dry_run:
        return
    subprocess.run(command, cwd=ROOT, check=True)


def classify(summary: dict[str, Any], phase: dict[str, Any]) -> str:
    successes = int(summary.get("goal_reached") or 0)
    episodes = max(1, int(summary.get("episodes") or 1))
    success_rate = successes / episodes
    median = summary.get("successful_median_days")
    if successes == 0:
        return "too_hard_no_success"
    if (
        success_rate >= 0.8
        and isinstance(median, (int, float))
        and median <= float(phase["easy_days"])
    ):
        return "too_easy"
    if (
        success_rate < 0.25
        or not isinstance(median, (int, float))
        or median > float(phase["hard_days"])
    ):
        return "too_hard"
    return "balanced"


def run_phase(
    phase: dict[str, Any],
    *,
    python_executable: str,
    binary: Path,
    dataset: str,
    timesteps: int,
    episodes: int,
    seed: int,
    resume: str | None,
    skip_train: bool,
    dry_run: bool,
) -> dict[str, Any]:
    phase_id = phase["id"]
    model = ROOT / "rl" / "models" / "experience" / phase_id
    output_dir = ROOT / "rl" / "data" / "experience" / phase_id
    evaluation = output_dir / "evaluation.json"
    report = output_dir / "phase_report.json"
    common = [
        "--dataset", dataset,
        "--goal", phase["goal"],
        "--max-days", str(phase["max_days"]),
        "--max-steps", str(phase["max_steps"]),
        "--binary", str(binary),
    ]
    if not skip_train:
        train = [
            python_executable, str(ROOT / "rl" / "train.py"),
            *common,
            "--timesteps", str(timesteps),
            "--seed", str(seed),
            "--output", str(model),
            "--gamma", "0.999",
            "--ent-coef", "0.01",
            "--progress",
        ]
        if resume:
            train.extend(["--resume", resume])
        run(train, dry_run=dry_run)
    evaluate = [
        python_executable, str(ROOT / "rl" / "playtest.py"),
        *common,
        "--model", str(model),
        "--episodes", str(episodes),
        "--seed", str(seed + 10000),
        "--output", str(evaluation),
        "--quiet",
    ]
    run(evaluate, dry_run=dry_run)
    if dry_run:
        return {"id": phase_id, "classification": "dry_run", "phase": phase}
    data = json.loads(evaluation.read_text(encoding="utf-8"))
    summary = data["summary"]
    classification = classify(summary, phase)
    result = {
        "id": phase_id,
        "title": phase["title"],
        "description": phase["description"],
        "goal": phase["goal"],
        "classification": classification,
        "thresholds": {
            "easy_days": phase["easy_days"],
            "hard_days": phase["hard_days"],
            "max_days": phase["max_days"],
        },
        "summary": summary,
        "model": str(model),
        "evaluation": str(evaluation),
    }
    output_dir.mkdir(parents=True, exist_ok=True)
    report.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    print(
        f"[{phase_id}] {classification}: success_rate={summary.get('success_rate', 0):.1%} "
        f"successful_median_days={summary.get('successful_median_days')} "
        f"report={report}",
        flush=True,
    )
    return result


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--phase", help="Phase id, or omit with --all")
    parser.add_argument("--all", action="store_true", help="Run every phase in order")
    parser.add_argument("--timesteps", type=int, default=100_000)
    parser.add_argument("--episodes", type=int, default=20)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--dataset", default="gtr2career")
    parser.add_argument("--binary", default=str(DEFAULT_BINARY))
    parser.add_argument("--python", default=sys.executable)
    parser.add_argument("--resume", help="Resume this model for the selected phase")
    parser.add_argument("--skip-train", action="store_true", help="Only evaluate an existing phase model")
    parser.add_argument("--dry-run", action="store_true", help="Print commands without running them")
    args = parser.parse_args()

    phases = load_phases()
    if args.all:
        selected = list(phases.values())
    else:
        if not args.phase:
            parser.error("choose --phase <id> or --all")
        if args.phase not in phases:
            parser.error(f"unknown phase '{args.phase}'; choose: {', '.join(phases)}")
        selected = [phases[args.phase]]
    if not args.dry_run and not args.skip_train and not Path(args.binary).is_file():
        parser.error(
            f"RL binary not found: {args.binary}. Build it with "
            "`cargo build --release --manifest-path src-tauri/Cargo.toml --bin rl_env`."
        )
    results = [
        run_phase(
            phase,
            python_executable=args.python,
            binary=Path(args.binary),
            dataset=args.dataset,
            timesteps=args.timesteps,
            episodes=args.episodes,
            seed=args.seed,
            resume=args.resume,
            skip_train=args.skip_train,
            dry_run=args.dry_run,
        )
        for phase in selected
    ]
    if not args.dry_run:
        summary_path = ROOT / "rl" / "data" / "experience" / "summary.json"
        summary_path.parent.mkdir(parents=True, exist_ok=True)
        summary_path.write_text(json.dumps(results, indent=2) + "\n", encoding="utf-8")
        print(f"\n[experience] summary={summary_path}", flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
