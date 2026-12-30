#!/usr/bin/env python3
"""Adopt pre-baseline saves into the current dataset revision.

The public dataset baseline is revision 1. This one-time tool rewrites the
dataset revision number stored in SQLite save slots without changing campaign
state. The loader then applies later dataset migrations, including revision 2's
manager-type conversion. It is intended for saves created before the baseline
reset. The original save is preserved as ``<name>.pre-baseline-reset.bak``.
"""

from __future__ import annotations

import argparse
import json
import shutil
import sqlite3
from pathlib import Path


def convert_save(path: Path, baseline: int = 1) -> bool:
    connection = sqlite3.connect(path)
    try:
        row = connection.execute(
            "SELECT payload FROM game_state WHERE id = 1"
        ).fetchone()
        if row is None:
            raise RuntimeError(f"{path} does not contain a game_state payload")
        payload = json.loads(row[0])
        current = int(payload.get("dataset_revision_number") or 0)
        if current == baseline:
            return False
        backup = path.with_name(path.name + ".pre-baseline-reset.bak")
        if not backup.exists():
            shutil.copy2(path, backup)
        payload["dataset_revision_number"] = baseline
        connection.execute(
            "UPDATE game_state SET payload = ? WHERE id = 1",
            (json.dumps(payload, separators=(",", ":")),),
        )
        connection.commit()
        return True
    finally:
        connection.close()


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "dataset",
        nargs="?",
        default="gtr2career",
        help="Dataset folder whose saves should be converted (default: gtr2career)",
    )
    parser.add_argument(
        "--baseline",
        type=int,
        default=1,
        help="Dataset revision to adopt (default: 1)",
    )
    args = parser.parse_args()
    saves = Path(args.dataset) / "saves"
    if not saves.is_dir():
        raise SystemExit(f"No saves folder found at {saves}")
    converted = 0
    for path in sorted(saves.glob("*.db")):
        if convert_save(path, args.baseline):
            print(f"Converted {path}")
            converted += 1
    print(f"Converted {converted} save(s) to dataset revision {args.baseline}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
