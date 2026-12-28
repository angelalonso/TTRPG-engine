import json
import math
import subprocess
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parents[1] / "gtr2career" / "plugins"))

import corner_timing_game as ctg

DT = 1.0 / 60.0
ROOT = Path(__file__).parents[1]
PINNED = {"straight_in": 220.0, "corner_radius": 60.0, "corner_deg": 100.0}
ARC_LEN = 60.0 * math.radians(100.0)
ARC_END = 220.0 + ARC_LEN


def drive_until_done(game, max_t: float = 40.0):
    while game.verdict is None and game.t < max_t:
        game.step(DT)
    return game


def run(direction=1, brake_offset=0.0, turn_offset=0.0, power_offset=0.0):
    return drive_until_done(ctg.run_scripted(
        direction=direction, brake_offset=brake_offset,
        turn_offset=turn_offset, power_offset=power_offset))


def collect_metrics(direction=1, brake_offset=0.0, turn_offset=0.0,
                    power_offset=0.0):
    """Drive a fresh game with the perfect presses and collect diagnostics."""
    game = ctg.CornerTimingGame(dict(PINNED))
    game.reset(direction=direction)
    line = game.line
    arc_start = float(game.track["straight_in"])
    arc_end = arc_start + (float(game.track["corner_radius"])
                           * math.radians(float(game.track["corner_deg"])))
    metrics = {
        "first_turn_steer": None, "max_steer": 0.0,
        "max_grip": 0.0, "max_slip": 0.0, "max_beta": 0.0,
        "exit_off": None, "exit_yaw": None, "final_off": None,
        "yaw": None, "apex": 0.0, "finish_progress": None,
        "steer_samples": [], "game": game,
    }
    while game.verdict is None and game.t < 40.0:
        progress = game._path_progress_for(game.car)
        speed = math.hypot(game.car.vx, game.car.vy)
        if game.phase == "flat" and progress >= line["s_brake"] - brake_offset:
            game.press()
        elif game.phase == "brake" and (progress >= line["s_ti"] - turn_offset
                                        or speed < 3.0):
            game.press()
        elif game.phase == "turn" and (progress >= line["s_apex"] - power_offset
                                       or speed < 1.0):
            game.press()
        game.step(DT)
        if game.phase == "turn" and metrics["first_turn_steer"] is None:
            metrics["first_turn_steer"] = game.last_inputs[2]
        if game.phase in ("turn", "power"):
            steer = game.last_inputs[2]
            metrics["steer_samples"].append(steer)
            metrics["max_steer"] = max(metrics["max_steer"], abs(steer))
            metrics["max_slip"] = max(
                metrics["max_slip"], abs(game.car.front_slip),
                abs(game.car.rear_slip))
            beta = abs(math.degrees(math.atan2(
                game.car.vy, max(abs(game.car.vx), 0.5))))
            metrics["max_beta"] = max(metrics["max_beta"], beta)
            metrics["max_grip"] = max(metrics["max_grip"],
                                      game.car.grip_usage)
        s_now = game._path_progress_for(game.car)
        off = game._signed_offset_for(game.car)
        if arc_start <= s_now <= arc_end:
            metrics["apex"] = min(metrics["apex"], off)
        if metrics["exit_off"] is None and s_now >= line["s_exit"]:
            metrics["exit_off"] = off
            metrics["exit_yaw"] = math.degrees(
                ctg.wrap_angle(game.car.yaw - game.exit_yaw))
        metrics["final_off"] = off
        if game.finish_time is not None:
            metrics["finish_progress"] = s_now
            break
    metrics["yaw"] = math.degrees(
        ctg.wrap_angle(game.car.yaw - game.exit_yaw))
    return metrics


class CornerTimingGameTest(unittest.TestCase):
    """The three-press corner game: brake, turn, power."""

    @classmethod
    def setUpClass(cls):
        cls.game = ctg.CornerTimingGame(dict(PINNED))
        cls.game.reset(direction=1)
        cls.line = dict(cls.game.line)
        cls.metrics = collect_metrics()

    def test_perfect_timing_wins_at_the_finish_line(self):
        game = run()
        self.assertEqual(game.verdict, "win")
        self.assertIsNotNone(game.finish_time)
        self.assertAlmostEqual(game.finish_time, self.line["finish_time"],
                               delta=0.05)
        # the finish line is down the exit straight, over 2 s after the exit
        self.assertGreater(game.finish_time - game.exit_time, 2.0)
        self.assertEqual(self.metrics["finish_progress"] >= self.line["s_finish"],
                         True)

    def test_verdict_waits_for_the_finish_line(self):
        # crossing the exit straight does not end the run: the car keeps
        # driving and the verdict appears only at s_finish
        game = ctg.CornerTimingGame(dict(PINNED))
        game.reset(direction=1)
        line = game.line

        def advance_to(target_s):
            while game.verdict is None and game.t < 40.0:
                progress = game._path_progress_for(game.car)
                if game.phase == "flat" and progress >= line["s_brake"]:
                    game.press()
                elif game.phase == "brake" and progress >= line["s_ti"]:
                    game.press()
                elif game.phase == "turn" and progress >= line["s_apex"]:
                    game.press()
                game.step(DT)
                if game._path_progress_for(game.car) >= target_s:
                    return True
            return False

        self.assertTrue(advance_to(line["s_exit"] + 5.0))
        self.assertIsNone(game.verdict)
        self.assertIsNone(game.finish_time)
        # drive to and across the finish line: the verdict only appears at
        # the line, not before
        advance_to(line["s_finish"] + 5.0)
        self.assertEqual(game.verdict, "win")
        self.assertIsNotNone(game.finish_time)

    def test_finish_line_is_five_to_six_car_lengths_later(self):
        # the old line was 394.3 m; 4 m car length, 5-6 lengths later
        old_finish = 394.3156204354727
        moved = self.line["s_finish"] - old_finish
        car_length = 4.0
        self.assertGreaterEqual(moved / car_length, 5.0)
        self.assertLessEqual(moved / car_length, 6.0)
        self.assertAlmostEqual(self.line["s_finish"],
                               ARC_END + ctg.DEFAULT_PARAMS["finish_line_dist"],
                               places=2)

    def test_perfect_timing_traces_out_in_out(self):
        # starts on the outside, kisses the inside at the apex, returns to
        # the outside and is straight on the exit straight
        m = self.metrics
        self.assertGreater(m["apex"], -10.65)
        self.assertLess(m["apex"], -9.75)
        self.assertGreaterEqual(m["apex"], -(self.line["h"] + 0.5))
        self.assertGreaterEqual(m["exit_off"], 8.5)
        self.assertLessEqual(m["exit_off"], 12.0)
        self.assertGreaterEqual(m["final_off"], 8.5)
        self.assertLessEqual(m["final_off"], 12.0)
        self.assertLess(abs(m["exit_yaw"]), 4.0)
        self.assertLess(abs(m["yaw"]), 1.5)
        # steering has unwound to zero before the finish
        self.assertEqual(self.metrics["steer_samples"][-1], 0.0)

    def test_line_is_at_the_grip_limit_without_sliding(self):
        m = self.metrics
        self.assertGreaterEqual(m["max_grip"], 0.99)
        self.assertLessEqual(m["max_slip"], 10.0)
        self.assertLessEqual(m["max_beta"], 6.0)

    def test_calibrated_line_is_fastest_feasible_candidate(self):
        perfect = run().finish_time
        earlier = run(brake_offset=10.0)
        self.assertEqual(earlier.verdict, "win")
        self.assertGreater(earlier.finish_time, perfect + 0.15)
        # moving the braking point later no longer pushes wide enough to
        # count as the outside exit line (and too late runs off)
        late = run(brake_offset=-20.0)
        self.assertEqual(late.verdict, "off")

    def test_steering_starts_at_5_percent_on_the_turn_line(self):
        first = self.metrics["first_turn_steer"]
        self.assertAlmostEqual(abs(first), 0.05, delta=0.02)
        self.assertLess(abs(first), 0.09)
        # right corner turns right, left corner turns left
        self.assertGreater(first, 0.0)
        neg = collect_metrics(direction=-1)
        self.assertLess(neg["first_turn_steer"], 0.0)

    def test_car_starts_on_the_outside(self):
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

    def test_braking_timing_has_real_physics_consequences(self):
        # too late: misses the apex / runs out of road
        late = run(brake_offset=-20.0)
        self.assertEqual(late.verdict, "off")
        # a little late is faster but exits near the middle, not outside
        shallow = collect_metrics(brake_offset=-8.0)
        self.assertEqual(shallow["exit_off"] < 5.0, True)
        # braking too early dives inside at the same steering lock
        early = run(brake_offset=15.0)
        self.assertEqual(early.verdict, "off")

    def test_turn_timing_has_real_physics_consequences(self):
        # turning in early runs wide off the outside
        self.assertEqual(run(turn_offset=10.0).verdict, "off")
        # turning in very late is still survivable but much slower
        late = run(turn_offset=-40.0)
        self.assertEqual(late.verdict, "win")
        self.assertGreater(late.finish_time, self.line["finish_time"] + 1.5)

    def test_power_timing_has_real_physics_consequences(self):
        # too much power while still steering pushes the car off the road
        self.assertEqual(run(power_offset=30.0).verdict, "off")
        # feeding power late keeps trail braking longer: slower and narrow
        late = collect_metrics(power_offset=-30.0)
        self.assertEqual(late["game"].verdict, "win")
        self.assertGreater(late["game"].finish_time, 11.0)
        self.assertLess(late["exit_off"], self.metrics["exit_off"] - 1.0)
        # feeding power early makes it faster but pushes it wider
        early = collect_metrics(power_offset=15.0)
        self.assertEqual(early["game"].verdict, "win")
        self.assertLess(early["game"].finish_time, self.line["finish_time"])
        self.assertGreater(early["exit_off"], self.metrics["exit_off"] + 0.5)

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
        samples = self.metrics["steer_samples"]
        self.assertGreater(len(samples), 30)
        self.assertTrue(all(-1.0 <= s <= 1.0 for s in samples))
        self.assertLess(self.metrics["max_steer"], 0.9)

    def test_kerb_zones_three_pianos_and_tiny_screen_overhang(self):
        game = ctg.CornerTimingGame(dict(PINNED))
        game.reset(direction=1)
        zones = game.kerb_zones()
        self.assertEqual([z["side"] for z in zones],
                         ["outside", "inside", "outside"])
        outside_entry, inside, outside_exit = zones
        self.assertAlmostEqual(inside["s0"], 220.0, places=3)
        self.assertAlmostEqual(inside["s1"], ARC_END, places=3)
        extra_entry = outside_entry["s1"] - self.line["s_ti"]
        extra_exit = (self.line["s_exit"] - 20.0) - outside_exit["s0"]
        self.assertAlmostEqual(extra_entry, extra_exit, places=3)
        # a cm or two on screen: at the corner scale (~11 px/m,
        # 37.8 px/cm) 3-8 m maps to roughly 1-2 screen centimetres
        self.assertGreater(extra_entry, 3.0)
        self.assertLess(extra_entry, 8.0)
        screen_cm = extra_entry * 10.6 / 37.8
        self.assertGreater(screen_cm, 1.0)
        self.assertLess(screen_cm, 2.5)
        self.assertAlmostEqual(outside_exit["s1"], self.line["s_finish"],
                               places=3)
        self.assertAlmostEqual(outside_entry["s0"],
                               max(0.0, self.line["s_brake"] - 10.0),
                               places=3)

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
        self.assertIn("s_finish", s["perfect"])
        self.assertEqual(len(s["kerbs"]), 3)
        self.assertEqual(s["kerbs"][1]["side"], "inside")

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
        self.assertEqual(scenario["game"]["finish_line_dist"], 92.0)
        # kerbs: 2 m stripes, 1.2 m wide, tiny screen overhang, checkered
        # finish band drawn at line.s_finish
        self.assertIn("const kerbW = 1.2, stripe = 2.0;", page)
        self.assertIn("kerbExtra = 5.0", page)
        self.assertIn("checkered finish line", page)
        self.assertIn("pathPoint(line.s_finish)", page)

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
