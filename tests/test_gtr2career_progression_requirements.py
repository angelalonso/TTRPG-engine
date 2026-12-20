import csv
import unittest
from pathlib import Path


DATASET = Path(__file__).resolve().parents[1] / "gtr2career"


def rows(filename):
    with (DATASET / filename).open(encoding="utf-8", newline="") as handle:
        return list(csv.DictReader(handle))


class Gtr2CareerProgressionRequirementTests(unittest.TestCase):
    def test_configured_references_and_assets_are_resolvable(self):
        objects = {row["id"]: row for row in rows("objects.csv")}
        quests = {row["id"]: row for row in rows("quests.csv")}

        for row in objects.values():
            with self.subTest(kind="object", id=row["id"]):
                if row["image_path"]:
                    self.assertTrue((DATASET / row["image_path"]).is_file())
                if row["description_html"]:
                    self.assertTrue((DATASET / row["description_html"]).is_file())
                for required_id in filter(None, row["requires_object_ids"].split(";")):
                    self.assertIn(required_id, objects)

        for row in rows("events.csv"):
            with self.subTest(kind="event", id=row["id"]):
                self.assertIn(row["quest_id"], quests | {"": None})
                if row["image_path"]:
                    self.assertTrue((DATASET / row["image_path"]).is_file())
                if row["description_html"]:
                    self.assertTrue((DATASET / row["description_html"]).is_file())
                for required_id in filter(None, row["required_object_ids"].split(";")):
                    self.assertIn(required_id, objects)
                if row["required_license_id"]:
                    self.assertIn(row["required_license_id"], objects)

        for row in rows("sponsors.csv"):
            with self.subTest(kind="sponsor", id=row["id"]):
                if row["required_license_id"]:
                    self.assertIn(row["required_license_id"], objects)
                if row["target_championship_id"]:
                    self.assertIn(row["target_championship_id"], quests)
                if row["target_car_object_id"]:
                    self.assertIn(row["target_car_object_id"], objects)
                if row["feeder_championship_id"]:
                    self.assertIn(row["feeder_championship_id"], quests)
                if row["feeder_car_object_id"]:
                    self.assertIn(row["feeder_car_object_id"], objects)
                for item in filter(
                    None, row["feeder_position_car_object_ids"].split(";")
                ):
                    _, _, car_id = item.partition(":")
                    self.assertTrue(car_id)
                    self.assertIn(car_id, objects)

    def test_licences_form_a_staged_chain_without_skipping_levels(self):
        licences = {
            row["id"]: row for row in rows("objects.csv") if row["type"] == "license"
        }
        for row in licences.values():
            with self.subTest(id=row["id"]):
                previous = row["license_previous_id"]
                if previous:
                    self.assertIn(previous, licences)
                    self.assertLess(
                        int(licences[previous]["license_level"]),
                        int(row["license_level"]),
                    )

    def test_each_championship_has_a_calendar_and_explicit_entry_gate(self):
        events = rows("events.csv")
        for quest in rows("quests.csv"):
            quest_events = [event for event in events if event["quest_id"] == quest["id"]]
            with self.subTest(id=quest["id"]):
                self.assertTrue(quest_events)
                self.assertTrue(all(int(event["day_of_year"]) > 0 for event in quest_events))
                if quest["level"] != "1" or quest["id"] != "amateur_championship":
                    self.assertTrue(quest["required_license_id"])

    def test_sponsor_activities_reference_real_campaign_content(self):
        objects = {row["id"] for row in rows("objects.csv")}
        quests = {row["id"] for row in rows("quests.csv")}
        sponsor_events = [row for row in rows("events.csv") if row["type"] == "sponsor"]
        self.assertTrue(sponsor_events)
        for row in sponsor_events:
            with self.subTest(id=row["id"]):
                self.assertIn(row["sponsor_quest_id"], quests)
                self.assertIn(row["sponsor_object_id"], objects)
                for object_id in filter(None, row["sponsor_equipment_ids"].split(";")):
                    self.assertIn(object_id, objects)

    def test_professional_sponsor_activities_require_manager_progression(self):
        events = {row["id"]: row for row in rows("events.csv")}
        self.assertEqual(events["act_sponsor_fia_ngt"]["required_license_id"], "license_international_c")
        self.assertEqual(events["act_sponsor_fia_ngt"]["required_object_ids"], "manager_international")
        self.assertEqual(events["act_sponsor_fia_gt"]["required_license_id"], "license_international_c")
        self.assertEqual(events["act_sponsor_fia_gt"]["required_object_ids"], "manager_international")
        self.assertEqual(events["act_sponsor_porsche_cup"]["required_object_ids"], "manager_national_uk")
        self.assertEqual(events["act_sponsor_btcc"]["required_object_ids"], "manager_national_uk")
        self.assertEqual(events["act_sponsor_hot_hatch_club"]["required_object_ids"], "manager_regional")

    def test_manager_pages_distinguish_signing_fee_from_monthly_retainer(self):
        expected = {
            "manager_regional.html": "£750 per month",
            "manager_national_uk.html": "£1,500 per month",
            "manager_international.html": "£2,250 per month",
        }
        for filename, retainer in expected.items():
            with self.subTest(filename=filename):
                html = (DATASET / "html" / filename).read_text(encoding="utf-8")
                self.assertIn("SIGNING FEE", html)
                self.assertIn("MONTHLY RETAINER", html)
                self.assertIn(retainer, html)
                self.assertNotIn(">Permanent<", html)

    def test_event_csv_rows_have_no_unmapped_columns(self):
        with (DATASET / "events.csv").open(encoding="utf-8", newline="") as handle:
            reader = csv.reader(handle)
            width = len(next(reader))
            for line_number, row in enumerate(reader, start=2):
                self.assertEqual(len(row), width, f"events.csv line {line_number}")


if __name__ == "__main__":
    unittest.main()
