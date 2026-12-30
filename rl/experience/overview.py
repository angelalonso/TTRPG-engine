#!/usr/bin/env python3
"""Interactive overview of the EXPERIENCE.txt RL validation phases.

Run without parameters:

    rl/experience/overview.sh        # or: python3 rl/experience/overview.py

It shows every phase (goal, budgets, difficulty thresholds), the planned
baseline/training/evaluation steps, and the default settings. Nothing runs
until the user confirms each step; every prompt has a default that plain
Enter accepts. Use --dry-run to print the plan without executing anything.
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "rl"))

import run_phase as runner  # noqa: E402

DEFAULT_TIMESTEPS = 100_000
DEFAULT_EPISODES = 20
DATASET = "gtr2career"


def confirm(prompt: str, default: bool = True) -> bool:
    suffix = "[Y/n]" if default else "[y/N]"
    try:
        answer = input(f"{prompt} {suffix}: ").strip().lower()
    except EOFError:
        print("\n[overview] no input available; stopping.")
        raise SystemExit(1)
    if not answer:
        return default
    return answer in {"y", "yes"}


def prompt_value(prompt: str, default: Any, cast) -> Any:
    try:
        answer = input(f"{prompt} [{default}]: ").strip()
    except EOFError:
        print("\n[overview] no input available; stopping.")
        raise SystemExit(1)
    if not answer:
        return default
    try:
        return cast(answer)
    except (TypeError, ValueError):
        print(f"[overview] '{answer}' is not valid; keeping default {default}.")
        return default


def print_overview(phases: dict[str, dict[str, Any]]) -> None:
    print("EXPERIENCE.txt validation phases")
    print("=" * 78)
    for phase in phases.values():
        print(
            f"\n[{phase['id']}] {phase['title']}\n"
            f"  goal      : {phase['goal']}\n"
            f"  {phase['description']}\n"
            f"  budgets   : max_days={phase['max_days']} max_steps={phase['max_steps']}\n"
            f"  difficulty: too_easy if median <= {phase['easy_days']} days · "
            f"too_hard if median > {phase['hard_days']} days or success < 25%"
        )
    print("=" * 78)


def environment(binary: Path) -> tuple[str, bool]:
    venv_python = ROOT / ".venv" / "bin" / "python"
    python = str(venv_python) if venv_python.is_file() else sys.executable
    if not venv_python.is_file():
        print("[overview] note: .venv/bin/python not found; using the current interpreter.")
        print("           Run `make playtest-prepare` for the full ML stack.")
    ready = True
    if not binary.is_file():
        ready = False
        print(f"[overview] the RL simulator binary is missing: {binary}")
        print("           Build it with `make rl-build` (or `make playtest-prepare`).")
    else:
        print(f"[overview] simulator: {binary}")
    print(
        "[overview] dataset changes (prices, budgets, costs) invalidate trained\n"
        "           models: retrain after every balance tweak before comparing."
    )
    return python, ready


def run_baseline(
    phase: dict[str, Any],
    *,
    python: str,
    binary: Path,
    episodes: int,
    seed: int,
) -> None:
    phase_id = phase["id"]
    output = ROOT / "rl" / "data" / "experience" / phase_id / "baseline.json"
    output.parent.mkdir(parents=True, exist_ok=True)
    command = [
        python,
        str(ROOT / "rl" / "playtest.py"),
        "--dataset", DATASET,
        "--goal", phase["goal"],
        "--max-days", str(phase["max_days"]),
        "--max-steps", str(phase["max_steps"]),
        "--binary", str(binary),
        "--mode", "random",
        "--episodes", str(episodes),
        "--seed", str(seed + 20_000),
        "--output", str(output),
        "--quiet",
    ]
    print(f"[{phase_id}] random baseline: {episodes} untrained episode(s)...")
    result = subprocess.run(command)
    if result.returncode != 0 or not output.is_file():
        print(f"[{phase_id}] baseline failed; see the output above.")
        return
    summary = json.loads(output.read_text(encoding="utf-8")).get("summary", {})
    successes = int(summary.get("goal_reached") or 0)
    rate = successes / max(1, int(summary.get("episodes") or episodes))
    print(f"[{phase_id}] baseline success rate: {rate:.1%}")
    if successes > 0:
        print(
            f"[{phase_id}] WARNING: an untrained player already reaches the goal — "
            "the phase looks too easy."
        )


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--dry-run",
        action="store_true",
        help="Print the plan and commands without running anything.",
    )
    args = parser.parse_args()

    phases = runner.load_phases()
    if not phases:
        print("[overview] no phases found in rl/experience_phases.json")
        return 1

    print_overview(phases)
    binary = Path(runner.DEFAULT_BINARY)
    python, ready = environment(binary)

    print(
        "\nPer phase the plan is: random baseline (untrained luck check) → "
        "train PPO → evaluate on held-out seeds → classification\n"
        "(too_easy / balanced / too_hard). Optional but recommended before "
        "training: play the phase manually with the goal shown above."
    )
    if args.dry_run:
        for phase in phases.values():
            print(f"\n[dry-run] would validate [{phase['id']}] goal={phase['goal']}")
        print("[dry-run] nothing was executed.")
        return 0

    if not confirm("Continue with these defaults?", default=True):
        print("[overview] stopped before running anything.")
        return 0
    timesteps = prompt_value("Training timesteps per phase", DEFAULT_TIMESTEPS, int)
    episodes = prompt_value("Evaluation episodes per phase", DEFAULT_EPISODES, int)
    if not ready and not confirm(
        "The simulator binary is missing; phases would fail. Continue anyway?", default=False
    ):
        return 1

    phase_prompt = ", ".join(phases)
    phase_answer = prompt_value(
        f"Phase to validate [{phase_prompt}] (all = every phase in order)",
        "all",
        str,
    ).strip().lower()
    if phase_answer in {"all", ""}:
        selected = list(phases.values())
    elif phase_answer in phases:
        selected = [phases[phase_answer]]
    else:
        print(f"[overview] unknown phase '{phase_answer}'; stopping.")
        return 1

    results = []
    for phase in selected:
        print()
        if not confirm(
            f"Validate '{phase['id']}' (goal: {phase['goal']})?", default=True
        ):
            print(f"[{phase['id']}] skipped.")
            continue
        if confirm("Run the random baseline first?", default=True):
            run_baseline(
                phase,
                python=python,
                binary=binary,
                episodes=episodes,
                seed=1,
            )
        print(f"[{phase['id']}] training ({timesteps} timesteps) and evaluating ({episodes} episodes)...")
        result = runner.run_phase(
            phase,
            python_executable=python,
            binary=binary,
            dataset=DATASET,
            timesteps=timesteps,
            episodes=episodes,
            seed=1,
            resume=None,
            skip_train=False,
            dry_run=False,
        )
        results.append(result)
        classification = result["classification"]
        if classification == "too_easy":
            print(f"[{phase['id']}] TOO EASY: raise a cost or lower the reward, then rerun.")
        elif classification in {"too_hard", "too_hard_no_success"}:
            print(f"[{phase['id']}] TOO HARD: verify a manual route, then soften the balance knob.")
        else:
            print(f"[{phase['id']}] BALANCED: doable, and not trivially easy.")

    if results:
        summary_path = ROOT / "rl" / "data" / "experience" / "overview-summary.json"
        summary_path.parent.mkdir(parents=True, exist_ok=True)
        summary_path.write_text(json.dumps(results, indent=2) + "\n", encoding="utf-8")
        print(f"\n[overview] summary={summary_path}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
