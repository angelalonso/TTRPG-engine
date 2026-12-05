import re
import sys
import unittest
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))

from format_html import format_html_document  # noqa: E402


class HtmlFormattingTests(unittest.TestCase):
    def test_dataset_html_is_human_readable_and_idempotent(self):
        paths = sorted((ROOT / "gtr2career" / "html").rglob("*.html"))
        self.assertGreater(len(paths), 400)
        for path in paths:
            with self.subTest(filename=path.relative_to(ROOT).as_posix()):
                source = path.read_text(encoding="utf-8")
                self.assertEqual(format_html_document(source), source)

    def test_no_minified_element_runs_outside_raw_blocks(self):
        paths = sorted((ROOT / "gtr2career" / "html").rglob("*.html"))
        for path in paths:
            with self.subTest(filename=path.relative_to(ROOT).as_posix()):
                source = path.read_text(encoding="utf-8")
                source = re.sub(
                    r"<(script|style|pre|textarea)\b.*?</\1>",
                    "",
                    source,
                    flags=re.S | re.I,
                )
                for line in source.splitlines():
                    opening_tags = len(re.findall(r"<[a-zA-Z][^>]*>", line))
                    # A leaf element may keep its short text between its opening
                    # and closing tag on one line; two openings means minified HTML.
                    self.assertLessEqual(opening_tags, 1, line)

    def test_embedded_rust_html_templates_are_formatted(self):
        source = (ROOT / "src-tauri" / "src" / "lib.rs").read_text(encoding="utf-8")
        templates = re.findall(
            r'const DEFAULT_[A-Z_]+_HTML_TEMPLATE: &str = r#"(.*?)"#;',
            source,
            flags=re.S,
        )
        self.assertGreaterEqual(len(templates), 5)
        for template in templates:
            self.assertEqual(
                format_html_document(template).rstrip("\n"),
                template.rstrip("\n"),
            )


if __name__ == "__main__":
    unittest.main()
