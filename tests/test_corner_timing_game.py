import json
import subprocess
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parents[1] / "gtr2career" / "plugins"))

import corner_timing_game as ctg

DT = 1.0 / 60.0
ROOT = Path(__file__).parents[1]
PINNED = {"straight_in": 220.0, "corner_radius": 60.0, "corner_deg": 100.0}


def drive_until_done(game, max_t: float = 40.0):
    while game.verdict is None and game.t < max_t:
        game.step(DT)
    return game


def run(direction=1, brake_offset=0.0, turn_offset=0.0, power_offset=0.0):
    return drive_until_done(ctg.run_scripted(
        direction=direction, brake_offset=brake_offset,
        turn_offset=turn_offset, power_offset=power_offset))


class CornerTimingGameTest(unittest.TestCase):
    """The three-press corner game: brake, turn, power."""

    def test_perfect_timing_wins(self):
        game = run()
        self.assertEqual(game.verdict, "win")
        self.assertIsNotNone(game.exit_time)
        self.assertLess(game.exit_time, 11.0)

    def test_perfect_timing_traces_out_in_out(self):
        # starts on the outside, dips toward the inside at the apex, returns
        # outside; at the maximum speed the apex rides shallower
        game = run()
        self.assertGreater(game.offset_max, 9.0)
        self.assertLess(game.offset_min, -8.0)

    def test_car_starts_on_the_outside(self):
        # a right corner: the car starts close to the left side of the road;
        # a left corner: close to the right side
        game = ctg.CornerTimingGame(dict(PINNED))
        game.reset(direction=1)
        self.assertLess(game.car.y, -8.0)
        game.reset(direction=-1)
        self.assertGreater(game.car.y, 8.0)

    def test_same_road_every_attempt(self):
        game = ctg.CornerTimingGame(dict(PINNED))
        for _ in range(5):
            game.reset()
            self.assertEqual(game.track["straight_in"], 220.0)
            self.assertEqual(game.track["corner_radius"], 60.0)
            self.assertEqual(game.track["corner_deg"], 100.0)
            self.assertEqual(game.direction, 1)

    def test_braking_too_late_runs_off(self):
        # the calibrated braking point IS the survival edge: any lateness
        # ends the run on the outside grass
        game = run(brake_offset=-4.0)
        self.assertEqual(game.verdict, "off")

    def test_braking_earlier_is_safe_but_slower(self):
        brave = run(brake_offset=0.0)
        safe = run(brake_offset=10.0)
        self.assertEqual(safe.verdict, "win")
        self.assertGreater(safe.exit_time, brave.exit_time)

    def test_late_turn_window_is_forgiving(self):
        # pressing turn later than the calculated point still works: the car
        # just turns in later and exits slower
        for off in (-30.0, -10.0, 0.0):
            self.assertEqual(run(turn_offset=off).verdict, "win", f"turn_offset {off}")

    def test_early_turn_in_fails(self):
        # turning in early at this speed runs the car wide off the outside
        game = run(turn_offset=10.0)
        self.assertEqual(game.verdict, "off")

    def test_power_window_is_forgiving(self):
        for off in (-15.0, 0.0, 15.0, 35.0):
            self.assertEqual(run(power_offset=off).verdict, "win", f"power_offset {off}")

    def test_trail_brake_fades_after_turn_in(self):
        game = ctg.CornerTimingGame(dict(PINNED))
        game.reset(direction=1)
        line = game.line
        while game.phase == "flat":
            if game._path_progress_for(game.car) >= line["s_brake"]:
                game.press()
            game.step(DT)
        while game.phase == "brake":
            if game._path_progress_for(game.car) >= line["s_ti"]:
                game.press()
            game.step(DT)
        # immediately after the turn-in press: full brake, fading out
        samples = []
        for _ in range(int(0.9 / DT)):
            game.step(DT)
            samples.append(game.last_inputs[1])
        self.assertGreater(samples[0], 0.8)
        self.assertLess(samples[-1], samples[0] - 0.25)

    def test_steering_stays_bounded_through_the_corner(self):
        # one smooth steering input through the whole corner, never snapping
        game = ctg.CornerTimingGame(dict(PINNED))
        game.reset(direction=1)
        line = game.line
        samples = []
        while game.verdict is None and game.t < 40:
            prog = game._path_progress_for(game.car)
            if game.phase == "flat" and prog >= line["s_brake_edge"]:
                game.press()
            elif game.phase == "brake" and prog >= line["s_ti"]:
                game.press()
            elif game.phase == "turn" and prog >= line["s_apex"]:
                game.press()
            game.step(DT)
            if game.phase in ("turn", "power"):
                samples.append(game.last_inputs[2])
        self.assertGreater(len(samples), 30)
        self.assertTrue(all(-1.0 <= s <= 1.0 for s in samples))
        self.assertLess(max(samples), 0.9)   # smooth, not snapping to the lock

    def test_press_restarts_after_the_lockout(self):
        game = run()
        self.assertEqual(game.phase, "done")
        game.press()
        self.assertEqual(game.phase, "done")
        for _ in range(int(0.6 / DT)):
            game.step(DT)
        game.press()
        self.assertEqual(game.phase, "flat")
        self.assertIsNone(game.verdict)

    def test_state_reports_track_and_timing(self):
        game = run()
        s = game.state()
        self.assertEqual(s["straight_in"], 220.0)
        self.assertEqual(s["corner_deg"], 100.0)
        self.assertEqual(s["direction"], 1)
        self.assertAlmostEqual(s["perfect"]["s_ti"], game.line["s_ti"], places=1)
        self.assertIn("s_brake", s["perfect"])

    def test_html_page_generation(self):
        page = ctg.minigame_html()
        self.assertNotIn("__SCENARIO_JSON__", page)
        self.assertIn("CORNER ATTACK", page)
        blob = page.split('<script type="application/json" id="scenario">')[1]
        scenario = json.loads(blob.split("</script>")[0])
        self.assertEqual(scenario["game"]["road_width"], 24.0)
        self.assertEqual(scenario["game"]["corner_deg"], 100.0)
        self.assertEqual(scenario["game"]["corner_dir"], 1.0)
        self.assertEqual(scenario["game"]["straight_out"], 220.0)

    def test_cli_scripted_run(self):
        out = subprocess.run(
            [sys.executable, "gtr2career/plugins/corner_timing_game.py", "--scripted"],
            capture_output=True, text=True, cwd=ROOT, check=True)
        data = json.loads(out.stdout)
        self.assertEqual(data["verdict"], "win")

    def test_cli_plugin_protocol(self):
        request = {"protocol_version": 1, "plugin_id": "corner_timing",
                   "payload": {"plan": {}}}
        out = subprocess.run(
            [sys.executable, "gtr2career/plugins/corner_timing_game.py", "--json"],
            input=json.dumps(request), capture_output=True, text=True, cwd=ROOT, check=True)
        data = json.loads(out.stdout)
        self.assertEqual(next(r for r in data["results"] if r["id"] == "attempt")["value"]["verdict"],
                         "win")


if __name__ == "__main__":
    unittest.main()
