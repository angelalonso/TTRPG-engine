#!/usr/bin/env python3
"""Report or remove dataset images that are not referenced anywhere.

The audit is deliberately conservative:
- scans repository text files for literal asset names;
- keeps every image referenced by dataset CSV paths;
- keeps default `<id>.jpeg` / `thumb_<id>.jpeg` conventions for objects,
  events, and quests;
- keeps GTR2 event pages and bundled application fallback assets;
- keeps `public/img` untouched.

Use ``--delete`` only after reviewing the dry-run list.
"""

from __future__ import annotations

import argparse
import csv
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
TEXT_SUFFIXES = {
    ".csv", ".txt", ".json", ".md", ".html", ".css", ".py", ".rs",
    ".ts", ".tsx", ".yml", ".yaml", ".toml", ".conf", ".ini", ".js",
    ".jsx", ".svg", ".sh",
}
IMAGE_SUFFIXES = {".jpeg", ".jpg", ".png", ".webp", ".gif", ".svg"}
SKIP_PARTS = {".git", "node_modules", "target", ".venv", "dist", "__pycache__", ".cache"}


def table_rows(path: Path) -> list[dict[str, str]]:
    try:
        with path.open(newline="", encoding="utf-8") as handle:
            return list(csv.DictReader(handle))
    except OSError:
        return []


def asset_name(value: str) -> str:
    return Path(value.strip().replace("\\", "/")).name


def referenced_names() -> set[str]:
    names: set[str] = set()
    for path in ROOT.rglob("*"):
        if not path.is_file() or any(part in SKIP_PARTS for part in path.parts):
            continue
        if path.suffix.lower() not in TEXT_SUFFIXES or path.stat().st_size > 3_000_000:
            continue
        try:
            text = path.read_text(encoding="utf-8", errors="ignore")
        except OSError:
            continue
        for match in re.findall(
            r"[A-Za-z0-9_./\\-]+\.(?:jpe?g|png|webp|gif|svg)",
            text,
            flags=re.IGNORECASE,
        ):
            names.add(asset_name(match))

    def keep_pair(base: str) -> None:
        if not base:
            return
        names.add(f"{base}.jpeg")
        names.add(f"thumb_{base}.jpeg")

    objects = table_rows(ROOT / "gtr2career/objects.csv")
    events = table_rows(ROOT / "gtr2career/events.csv")
    quests = table_rows(ROOT / "gtr2career/quests.csv")
    config = table_rows(ROOT / "gtr2career/config.csv")

    for row in objects:
        path = row.get("image_path", "").strip()
        if path:
            names.add(asset_name(path))
        else:
            keep_pair(row.get("id", ""))
        if row.get("id"):
            names.add(f"thumb_{row['id']}.jpeg")
    for rows, table in ((events, "events.csv"), (quests, "quests.csv")):
        for row in rows:
            for key in ("image_path", "organizer_image_path", "logo_image_path"):
                if row.get(key, "").strip():
                    names.add(asset_name(row[key]))
            if row.get("description_html", "").strip():
                names.add(asset_name(row["description_html"]))
            if not row.get("image_path", "").strip():
                keep_pair(row.get("id", ""))
            if row.get("id"):
                names.add(f"thumb_{row['id']}.jpeg")
    for row in events:
        if "race" in [tag.strip() for tag in row.get("tags", "").split(";")]:
            names.add(f"{row.get('id', '')}_gtr2.html")
    for row in config:
        key = row.get("variable", "")
        value = row.get("value", "").strip()
        if value and (key.endswith("_icon") or key == "picture_file"):
            names.add(asset_name(value))

    names.update({
        "race_driver_grey.jpeg", "gtr2career_1.gif", "gtr2career_2.gif",
        "pause.svg", "normal.svg", "fast.svg", "fastest.svg", "save.svg",
        "load.svg", "settings.svg",
    })
    for name in list(names):
        path = Path(name)
        if path.suffix.lower() in {".jpeg", ".jpg", ".png", ".webp"} and not path.name.startswith("thumb_"):
            names.add(f"thumb_{path.stem}.jpeg")
    return names


def unused_images(names: set[str]) -> list[Path]:
    unused = []
    for directory in (ROOT / "gtr2career/img", ROOT / "img"):
        for path in directory.rglob("*"):
            if path.is_file() and path.suffix.lower() in IMAGE_SUFFIXES and path.name not in names:
                unused.append(path)
    return sorted(unused, key=lambda path: path.stat().st_size, reverse=True)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--delete", action="store_true", help="Delete the listed files")
    args = parser.parse_args()
    unused = unused_images(referenced_names())
    total = sum(path.stat().st_size for path in unused)
    print(f"{len(unused)} unused image(s), {total / 1024 / 1024:.1f} MiB")
    for path in unused:
        print(path.relative_to(ROOT))
    if args.delete:
        for path in unused:
            path.unlink()
        print(f"Deleted {len(unused)} image(s).")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
