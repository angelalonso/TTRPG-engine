#!/usr/bin/env python3
"""Human-readable HTML formatting shared by dataset generators and tools.

The project keeps generated and authored HTML readable by placing one element
per line.  This module intentionally avoids minified output: attributes stay
on their element line, leaf elements keep short text inline, and every nested
element gets its own indented line.
"""

from __future__ import annotations

import argparse
from html import escape
from pathlib import Path
from typing import Iterable

from bs4 import BeautifulSoup, Comment, Doctype, NavigableString, Tag


VOID_ELEMENTS = {
    "area",
    "base",
    "br",
    "col",
    "embed",
    "hr",
    "img",
    "input",
    "link",
    "meta",
    "param",
    "source",
    "track",
    "wbr",
}
RAW_TEXT_ELEMENTS = {"script", "style", "pre", "textarea"}


def _escape_text(value: str) -> str:
    return value.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")


def _escape_attribute(value: str) -> str:
    return (
        value.replace("&", "&amp;")
        .replace('"', "&quot;")
        .replace("<", "&lt;")
        .replace(">", "&gt;")
    )


def _serialize_attributes(tag: Tag) -> str:
    parts: list[str] = []
    for key, value in tag.attrs.items():
        if value is None:
            parts.append(key)
        elif isinstance(value, (list, tuple)):
            parts.append(f'{key}="{_escape_attribute(" ".join(str(item) for item in value))}"')
        else:
            parts.append(f'{key}="{_escape_attribute(str(value))}"')
    return (" " + " ".join(parts)) if parts else ""


def _has_tag_child(tag: Tag) -> bool:
    return any(isinstance(child, Tag) for child in tag.children)


def _inline_text(tag: Tag) -> str | None:
    if _has_tag_child(tag):
        return None
    text = "".join(str(child) for child in tag.children).strip()
    return text


def _emit_node(node: object, depth: int, indent: str, lines: list[str]) -> None:
    prefix = indent * depth
    if isinstance(node, Doctype):
        lines.append("<!doctype html>")
        return
    if isinstance(node, Comment):
        lines.append(f"{prefix}<!--{node}-->")
        return
    if isinstance(node, NavigableString):
        text = str(node).strip()
        if text:
            lines.append(f"{prefix}{_escape_text(text)}")
        return
    if not isinstance(node, Tag):
        return

    name = node.name.lower() if node.name else ""
    attributes = _serialize_attributes(node)
    if name in VOID_ELEMENTS:
        lines.append(f"{prefix}<{name}{attributes}>")
        return

    if name in RAW_TEXT_ELEMENTS:
        raw = node.decode_contents()
        lines.append(f"{prefix}<{name}{attributes}>{raw}</{name}>")
        return

    inline = _inline_text(node)
    if inline is not None:
        if inline:
            lines.append(f"{prefix}<{name}{attributes}>{_escape_text(inline)}</{name}>")
        else:
            lines.append(f"{prefix}<{name}{attributes}></{name}>")
        return

    lines.append(f"{prefix}<{name}{attributes}>")
    for child in node.children:
        _emit_node(child, depth + 1, indent, lines)
    lines.append(f"{prefix}</{name}>")


def format_html_document(source: str, indent: str = "  ") -> str:
    """Return a readable document with one element per line."""
    soup = BeautifulSoup(source, "html.parser")
    lines: list[str] = []
    for node in soup.contents:
        if isinstance(node, NavigableString) and not str(node).strip():
            continue
        _emit_node(node, 0, indent, lines)
    return "\n".join(lines) + "\n"


def format_html_fragment(source: str, indent: str = "  ") -> str:
    """Format an HTML fragment, preserving every element on its own line."""
    return format_html_document(source, indent)


def format_files(paths: Iterable[Path]) -> int:
    changed = 0
    for path in paths:
        original = path.read_text(encoding="utf-8")
        formatted = format_html_document(original)
        if formatted != original:
            path.write_text(formatted, encoding="utf-8")
            changed += 1
    return changed


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "paths",
        nargs="*",
        type=Path,
        help="HTML files or directories. Defaults to gtr2career/html.",
    )
    args = parser.parse_args()
    roots = args.paths or [Path("gtr2career/html")]
    paths: list[Path] = []
    for root in roots:
        if root.is_dir():
            paths.extend(sorted(root.rglob("*.html")))
        else:
            paths.append(root)
    changed = format_files(paths)
    print(f"Formatted {changed} of {len(paths)} HTML files.")


if __name__ == "__main__":
    main()
