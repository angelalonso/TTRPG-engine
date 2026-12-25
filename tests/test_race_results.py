import os
import shutil
import sys
import tempfile
import time
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parents[1] / "gtr2career" / "plugins"))

import race_results


ROOT = Path(__file__).parents[1]


class RaceResultsTests(unittest.TestCase):
    def test_parses_gtr2_track_and_all_slot_telemetry(self):
        text = (ROOT / "raceresults_2.txt").read_text(encoding="utf-8", errors="replace")
        parsed_race = race_results._parse_gtr2_race(text)
        parsed = race_results._parse_gtr2_results(text)

        self.assertEqual(
            parsed_race["track_id"],
            r"GAMEDATA\LOCATIONS\WatkinsGlen\Long\GlenLong.TRK",
        )
        self.assertEqual(len(parsed_race["racers"]), 24)
        self.assertEqual(parsed[0], {"name": "AngelAlonso", "position": 1})
        self.assertEqual(parsed_race["racers"][0]["Vehicle"], "Radical SR3 RS")
        self.assertEqual(parsed_race["racers"][0]["VehicleNumber"], "11004")
        self.assertEqual(parsed_race["racers"][-1]["RaceTime"], "DNF")

    def test_autodetect_selects_newest_file_and_extracts_player(self):
        with tempfile.TemporaryDirectory() as temporary:
            directory = Path(temporary)
            first = directory / "older.txt"
            latest = directory / "latest.txt"
            shutil.copyfile(ROOT / "raceresults.txt", first)
            shutil.copyfile(ROOT / "raceresults_2.txt", latest)
            now = time.time()
            os.utime(first, (now - 10, now - 10))
            os.utime(latest, (now, now))

            response = race_results.autodetect_result({
                "results_directory": str(directory),
                "player_name": "AngelAlonso",
            })

            self.assertEqual(response["player_position"], 1)
            self.assertEqual(response["detected_file"], str(latest))
            self.assertEqual(response["track_id"], r"GAMEDATA\LOCATIONS\WatkinsGlen\Long\GlenLong.TRK")
            self.assertEqual(len(response["racers"]), 24)
            self.assertEqual(response["competitors"][0]["name"], "Juan Manuel Fangio")
            self.assertEqual(response["racers"][0]["Driver"], "AngelAlonso")

    def test_game_directory_can_supply_results_directory(self):
        with tempfile.TemporaryDirectory() as temporary:
            game_directory = Path(temporary)
            results_directory = game_directory / "UserData" / "Log" / "Results"
            results_directory.mkdir(parents=True)
            shutil.copyfile(ROOT / "raceresults.txt", results_directory / "race.txt")

            response = race_results.autodetect_result({
                "game_directory": str(game_directory),
                "player_name": "AngelAlonso",
            })

            self.assertEqual(response["player_position"], 6)

    def test_selected_result_file_overrides_autodetection_temporarily(self):
        with tempfile.TemporaryDirectory() as temporary:
            selected = Path(temporary) / "selected.txt"
            shutil.copyfile(ROOT / "raceresults_2.txt", selected)

            response = race_results.autodetect_result({
                "results_directory": str(Path(temporary) / "does-not-exist"),
                "results_file": str(selected),
                "player_name": "AngelAlonso",
            })

            self.assertEqual(response["detected_file"], str(selected))
            self.assertEqual(response["player_position"], 1)

    def test_null_result_file_uses_autodetection(self):
        with tempfile.TemporaryDirectory() as temporary:
            result_file = Path(temporary) / "latest.txt"
            shutil.copyfile(ROOT / "raceresults.txt", result_file)

            response = race_results.autodetect_result({
                "results_directory": temporary,
                "results_file": None,
                "player_name": "AngelAlonso",
            })

            self.assertEqual(response["detected_file"], str(result_file))
            self.assertEqual(response["player_position"], 6)

    def test_unclassified_file_returns_import_error_for_review(self):
        with tempfile.TemporaryDirectory() as temporary:
            selected = Path(temporary) / "invalid.txt"
            selected.write_text("This is not a GTR2 result file.\n", encoding="utf-8")

            response = race_results.process({
                "autodetect": True,
                "results_file": str(selected),
                "player_name": "AngelAlonso",
                "event": {"id": "race_test", "quest_id": ""},
            })

            self.assertEqual(response["racers"], [])
            self.assertEqual(response["player_position"], 0)
            self.assertIn("No classified results found", response["import_error"])

    def test_autodetect_skips_newer_non_result_text_files(self):
        with tempfile.TemporaryDirectory() as temporary:
            directory = Path(temporary)
            valid = directory / "raceresults.txt"
            invalid = directory / "GUI_requirements_new.txt"
            shutil.copyfile(ROOT / "raceresults.txt", valid)
            invalid.write_text("This is documentation, not a race result.\n", encoding="utf-8")
            now = time.time()
            os.utime(valid, (now - 10, now - 10))
            os.utime(invalid, (now, now))

            response = race_results.autodetect_result({
                "results_directory": str(directory),
                "player_name": "AngelAlonso",
            })

            self.assertEqual(response["detected_file"], str(valid))
            self.assertEqual(response["player_position"], 6)

    def test_explicit_dnf_is_accepted_without_a_classified_position(self):
        response = race_results.process({
            "result": "failure",
            "player_position": 0,
            "competitors": [{"name": "Other Driver", "position": 1}],
            "event": {"id": "race_test", "quest_id": "championship"},
        })

        self.assertEqual(response["result"], "failure")
        self.assertEqual(response["player_position"], 0)

    def test_standings_include_missed_round_as_zero_point_non_finish(self):
        events = [
            {
                "id": "round_1",
                "quest_id": "championship",
                "position_rewards": "1:100;2:60;3:40",
            },
            {
                "id": "round_2",
                "quest_id": "championship",
                "position_rewards": "1:100;2:60;3:40",
            },
            {
                "id": "other_round",
                "quest_id": "other_championship",
                "position_rewards": "1:100;2:60;3:40",
            },
        ]
        results = [
            {
                "event_id": "round_1",
                "player_position": 2,
                "competitors": [{"name": "Rival", "position": 1}],
            },
            {
                "event_id": "other_round",
                "player_position": 1,
                "competitors": [{"name": "Outsider", "position": 2}],
            },
        ]
        table = race_results.standings(events, results, events[1], 0, [], [])
        self.assertEqual(
            table,
            [
                {"name": "Rival", "points": 2},
                {"name": "You", "points": 1},
            ],
        )
        all_missed = race_results.standings([events[0]], [], events[0], 0, [], [])
        self.assertEqual(all_missed, [{"name": "You", "points": 0}])

    def test_duplicate_positions_are_rejected_before_save(self):
        with self.assertRaisesRegex(ValueError, "already assigned"):
            race_results.process({
                "result": "success",
                "player_position": 1,
                "competitors": [{"name": "Other Driver", "position": 1}],
                "event": {"id": "race_test", "quest_id": "championship"},
            })


if __name__ == "__main__":
    unittest.main()
