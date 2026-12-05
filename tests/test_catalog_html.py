import csv
from html.parser import HTMLParser
from pathlib import Path
import unittest


DATASET = Path(__file__).resolve().parents[1] / "gtr2career"
APP = Path(__file__).resolve().parents[1] / "src" / "App.tsx"
EVENT_HTML_PREFIXES = (
    "amateur_",
    "british_gto",
    "caterham_championship",
    "fia_gt_championship",
    "fia_ngt_championship",
    "fiesta_st_cup",
    "ford_fiesta_st150_club",
    "ford_fiesta_st150_national",
    "formula_ford_championship",
    "hh200_championship",
    "hh300_championship",
    "hhcup200",
    "honda_civic_championship",
    "porsche_cup_championship",
    "radical_championship",
    "race_",
    "trackday_",
    "uk_club_multiclass",
    "uk_formula_ford_championship",
    "uk_hhcup200_championship",
    "uk_hot_hatch_club",
)


class Tags(HTMLParser):
    def __init__(self, html):
        super().__init__()
        self.tags = []
        self.feed(html)

    def handle_starttag(self, tag, attrs):
        self.tags.append((tag, dict(attrs)))


def rows(filename):
    with (DATASET / filename).open(encoding="utf-8", newline="") as handle:
        return list(csv.DictReader(handle))


class CatalogHtmlTests(unittest.TestCase):
    def test_targeted_event_html_uses_position_rewards_for_charisma(self):
        files = sorted(
            path
            for path in (DATASET / "html").glob("*.html")
            if path.name.startswith(EVENT_HTML_PREFIXES)
        )
        self.assertGreaterEqual(len(files), 199)
        for path in files:
            with self.subTest(filename=path.name):
                html = path.read_text(encoding="utf-8")
                self.assertNotIn("REWARD POOL", html)
                self.assertNotIn("CHARISMA", html)
                if "POSITION REWARDS" not in html:
                    continue
                entry = html.index('class="catalog-label">ENTRY')
                rewards = html.index('class="catalog-label">POSITION REWARDS')
                self.assertGreater(rewards, entry)
                first_position = html[rewards:].find("1st")
                self.assertGreater(first_position, 0)
                first_line = html[rewards + first_position :].splitlines()[0]
                self.assertIn("Charisma", first_line)

    def test_market_html_details_expose_buy_action_and_disabled_state(self):
        source = APP.read_text(encoding="utf-8")
        market = source.split("const renderDealer", 1)[1].split("const renderEvents", 1)[0]
        detail_blocks = market.split("setSelectedDetail({")[1:]
        self.assertGreaterEqual(len(detail_blocks), 2)
        self.assertTrue(any("footer: detailFooter" in block for block in detail_blocks))
        self.assertIn("const buyButton", market)
        self.assertIn("disabled={unavailable && !canSwitchInsurance}", market)
        self.assertIn("Buy", market)

    def test_each_championship_has_a_live_planning_slot_on_the_right(self):
        for row in rows("quests.csv"):
            with self.subTest(id=row["id"]):
                html = (DATASET / row["description_html"]).read_text(encoding="utf-8")
                right = html.split("<aside", 1)[1].split("</aside>", 1)[0]
                slots = [attrs for _, attrs in Tags(right).tags if attrs.get("data-engine-slot") == "quest-plan"]
                self.assertEqual(len(slots), 1)
                self.assertEqual(slots[0]["data-quest-id"], row["id"])

    def test_cars_and_race_gear_start_with_picture_not_duplicate_title(self):
        objects = [
            row for row in rows("objects.csv")
            if row["type"] == "vehicle" or row["description_html"].startswith("./html/gear_")
        ]
        self.assertGreater(len(objects), 20)
        for row in objects:
            with self.subTest(id=row["id"]):
                html = (DATASET / row["description_html"]).read_text(encoding="utf-8")
                left = html.split("<main", 1)[1].split("</main>", 1)[0]
                tags = Tags(left).tags
                self.assertFalse(any(tag in ("h1", "header") for tag, _ in tags))
                self.assertFalse(any("header" in attrs.get("class", "").split() for _, attrs in tags))
                if row["type"] == "vehicle":
                    body = html.split("<body", 1)[1].split(">", 1)[0]
                    self.assertIn("vehicle-page", body)
                    right = html.split("<aside", 1)[1].split("</aside>", 1)[0]
                    self.assertIn('class="catalog-image"', left)
                    self.assertIn('class="catalog-stats"', right)
                    self.assertIn('class="catalog-details"', right)
                    self.assertNotIn('class="catalog-details"', left)
                else:
                    right = html.split("<aside", 1)[1].split("</aside>", 1)[0]
                    self.assertIn('class="catalog-image"', left)
                    self.assertIn('class="catalog-details"', right)

    def test_equipment_trailers_insurance_and_companions_keep_specs_on_the_right(self):
        for row in rows("objects.csv"):
            is_race_gear = row["description_html"].startswith("./html/gear_")
            if not (is_race_gear or row["type"] in {"trailer", "insurance", "companion", "license"}):
                continue
            with self.subTest(id=row["id"]):
                html = (DATASET / row["description_html"]).read_text(encoding="utf-8")
                left = html.split("<main", 1)[1].split("</main>", 1)[0]
                right = html.split("<aside", 1)[1].split("</aside>", 1)[0]
                self.assertIn('class="catalog-image"', left)
                self.assertNotIn('class="catalog-details"', left)
                self.assertIn('class="catalog-details"', right)

    def test_events_and_championships_have_images_and_organizer(self):
        entries = [
            (row, False) for row in rows("events.csv") if int(row["day_of_year"]) > 0
        ] + [
            (row, True) for row in rows("quests.csv") if row["type"] == "championship"
        ]
        self.assertGreater(len(entries), 100)
        for row, championship in entries:
            with self.subTest(id=row["id"]):
                self.assertTrue((DATASET / row["image_path"]).is_file())
                html = (DATASET / row["description_html"]).read_text(encoding="utf-8")
                left = html.split("<main", 1)[1].split("</main>", 1)[0]
                right = html.split("<aside", 1)[1].split("</aside>", 1)[0]
                images = [attrs for tag, attrs in Tags(right).tags if tag == "img"]
                organizer = row["organizer_image_path"].removeprefix("./img/")
                self.assertIn(f"../img/{organizer}", [image["src"] for image in images])
                self.assertLess(left.index('class="catalog-image"'), left.index('class="catalog-details"'))
                if not championship:
                    self.assertIn('class="catalog-card silver"', html)
                    self.assertIn('class="catalog-side silver"', html)
                    self.assertIn("EVENT DETAILS", left)
                    self.assertNotIn("MAINTENANCE", left)

    def test_championship_events_use_their_track_map_when_available(self):
        track_images = {
            "Anglesey": "../img/anglesey.png",
            "Brands Hatch Indy": "../img/brands_hatch.png",
            "Brands Hatch": "../img/brands_hatch.png",
            "Cadwell Park": "../img/cadwell_park.png",
            "Castle Combe": "../img/castle_combe.png",
            "Croft": "../img/croft.png",
            "Donington National": "../img/donington.png",
            "Donington Park": "../img/donington.png",
            "Mallory Park": "../img/mallory_park.png",
            "Oulton Park": "../img/oulton_park.png",
            "Pembrey": "../img/pembrey.png",
            "Silverstone": "../img/silverstone.png",
            "Snetterton": "../img/snetterton.png",
            "Thruxton": "../img/thruxton.png",
        }
        for row in rows("events.csv"):
            if "championship" not in row["tags"]:
                continue
            track = next(
                (name for name in track_images if name in row["name"]),
                None,
            )
            if track is None:
                continue
            with self.subTest(id=row["id"]):
                html = (DATASET / row["description_html"]).read_text(encoding="utf-8")
                left = html.split("<main", 1)[1].split("</main>", 1)[0]
                image = next(attrs for tag, attrs in Tags(left).tags if tag == "img")
                self.assertEqual(image["src"], track_images[track])


if __name__ == "__main__":
    unittest.main()
