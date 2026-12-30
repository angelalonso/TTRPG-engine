import json
import math
import random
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
                    power_offset=0.0, dims=None):
    """Drive a fresh game with the perfect presses and collect diagnostics."""
    game = ctg.CornerTimingGame({**PINNED, **(dims or {})})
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


def turn_in_response(direction=1):
    """Press at the exact turn-in line and measure the immediate response.

    Returns the actual road-wheel steering as a fraction of full lock on
    the first turn-in step, the peak fraction reached while turning in,
    plus the time to 1 degree of yaw and 0.2 m of lateral movement after
    the turn-in press.
    """
    game = ctg.CornerTimingGame(dict(PINNED))
    game.reset(direction=direction)
    line = game.line
    while game.phase == "flat":
        if game._path_progress_for(game.car) >= line["s_brake"]:
            game.press()
        game.step(DT)
    while game.phase == "brake":
        if game._path_progress_for(game.car) >= line["s_ti"]:
            game.press()
            break
        game.step(DT)
    y0, yaw0, t0 = game.car.y, game.car.yaw, game.t
    lock = None
    peak_lock = 0.0
    events = {}
    while game.phase == "turn" and game.t - t0 < 1.5:
        game.step(DT)
        speed = math.hypot(game.car.vx, game.car.vy)
        raw = game.last_inputs[2]
        current = abs(
            raw / (1.0 + (speed / ctg.CAR_PARAMS["steer_speed"]) ** 2))
        if lock is None:
            lock = raw / (1.0 + (speed / ctg.CAR_PARAMS["steer_speed"]) ** 2)
        peak_lock = max(peak_lock, current)
        dt = game.t - t0
        yaw = abs(ctg.wrap_angle(game.car.yaw - yaw0))
        if "yaw1" not in events and yaw >= math.radians(1.0):
            events["yaw1"] = dt
        if "lat02" not in events and abs(game.car.y - y0) >= 0.2:
            events["lat02"] = dt
    return lock, peak_lock, events


def turn_in_press_response(direction=1, turn_offset=0.0):
    """Press turn-in shifted from the ideal line and record where the car
    actually starts steering and yawing, relative to that press."""
    game = ctg.CornerTimingGame(dict(PINNED))
    game.reset(direction=direction)
    line = game.line
    while game.phase == "flat":
        if game._path_progress_for(game.car) >= line["s_brake"]:
            game.press()
        game.step(DT)
    while game.phase == "brake":
        progress = game._path_progress_for(game.car)
        if progress >= line["s_ti"] - turn_offset:
            press_progress, press_time = progress, game.t
            game.press()
            break
        game.step(DT)
    y0, yaw0 = game.car.y, game.car.yaw
    start_progress = start_time = first_lock = yaw_progress = None
    while game.phase == "turn" and game.t - press_time < 1.0:
        game.step(DT)
        progress = game._path_progress_for(game.car)
        if start_progress is None and abs(game.last_inputs[2]) > 1e-6:
            start_progress, start_time = progress, game.t
            speed = math.hypot(game.car.vx, game.car.vy)
            first_lock = abs(
                game.last_inputs[2]
                / (1.0 + (speed / ctg.CAR_PARAMS["steer_speed"]) ** 2))
        yaw = abs(ctg.wrap_angle(game.car.yaw - yaw0))
        if yaw_progress is None and yaw >= math.radians(0.5):
            yaw_progress = progress
    return {
        "press_progress": press_progress,
        "press_time": press_time,
        "start_progress": start_progress,
        "start_time": start_time,
        "first_lock": first_lock,
        "yaw_progress": yaw_progress,
    }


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

    def test_finish_line_waits_for_a_long_straight_run(self):
        # the finish line is well down the exit straight: the verdict only
        # appears after the perfect line has long left the corner, run out
        # to the outside exit kerb and straightened out
        self.assertAlmostEqual(self.line["s_finish"],
                               ARC_END + ctg.DEFAULT_PARAMS["finish_line_dist"],
                               places=2)
        self.assertGreater(self.line["s_finish"] - self.line["s_exit"], 20.0)
        self.assertGreater(self.line["s_finish"] - ARC_END, 100.0)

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
        self.assertLess(self.line["unwind_end"], self.line["s_finish"])
        # even a late turn-in that still wins winds out before the finish
        late = collect_metrics(turn_offset=-25.0)
        self.assertEqual(late["game"].verdict, "win")
        self.assertEqual(late["steer_samples"][-1], 0.0)

    def test_line_is_at_the_grip_limit_without_sliding(self):
        m = self.metrics
        self.assertGreaterEqual(m["max_grip"], 0.99)
        self.assertLessEqual(m["max_slip"], 10.0)
        self.assertLessEqual(m["max_beta"], 6.0)

    def test_exit_steering_stops_when_aligned_and_stable(self):
        # once the car is effectively on the exit straight, aligned with it
        # and gripping, the wheel stops turning and the car runs straight
        # out instead of being steered off the inside edge of the straight.
        # On the perfect line the stop triggers before the finish:
        for m in (self.metrics,
                  collect_metrics(turn_offset=-25.0)):
            game = m["game"]
            self.assertIsNotNone(game._exit_stop_s)
            self.assertLess(game._exit_stop_s, self.line["s_finish"])
            # the wheel was released to zero and never re-engaged
            self.assertEqual(m["steer_samples"][-1], 0.0)
            # the car finishes straight and on the outside (not hooked into
            # the inside edge of the exit straight)
            self.assertLess(abs(m["yaw"]), 4.0)
            self.assertGreaterEqual(m["final_off"], 8.5)
        # the release eases the wheel out and only starts once the car is
        # aligned to the straight: probing while still turning through the
        # arc leaves the scripted steering untouched
        game = ctg.CornerTimingGame(dict(PINNED))
        game.reset(direction=1)
        line = game.line
        while game.verdict is None and game.t < 30.0:
            progress = game._path_progress_for(game.car)
            if game.phase == "flat" and progress >= line["s_brake"]:
                game.press()
            elif game.phase == "brake" and progress >= line["s_ti"]:
                game.press()
            elif game.phase == "turn" and progress >= line["s_apex"]:
                game.press()
            game.step(DT)
            if (game.phase == "power"
                    and game._path_progress_for(game.car) >= ARC_END - 6.0):
                break
        carry = game._exit_stop_steer(0.4, game.car, ARC_END - 6.0)
        self.assertAlmostEqual(carry, 0.4, delta=0.01)

    def test_exit_oversteer_keeps_the_wheel(self):
        # the only reason to keep steering on the way out is exit oversteer:
        # an aligned car with the rear sliding holds the wheel (release
        # paused) instead of being forced straight
        for direction in (1, -1):
            game = ctg.CornerTimingGame(dict(PINNED))
            game.reset(direction=direction)
            car = game.car
            car.yaw = game.exit_yaw           # aligned with the straight
            car.vx = 120.0 / 3.6
            car.rear_slip = 12.0              # rear sliding out
            car.front_slip = 3.0
            car.omega = 0.0
            kept = game._exit_stop_steer(0.4, car, ARC_END + 10.0)
            self.assertAlmostEqual(abs(kept), 0.4, delta=0.01)
            self.assertIsNone(game._exit_stop_s)
            # once the rear grips again, the same aligned car starts to
            # straighten the wheel
            car.rear_slip = 2.0
            car.omega = 0.1
            started = game._exit_stop_steer(0.4, car, ARC_END + 10.0)
            self.assertIsNotNone(game._exit_stop_s)
            eased = game._exit_stop_steer(0.4, car, ARC_END + 10.0 + 6.0)
            self.assertGreaterEqual(abs(eased), 0.0)
            self.assertLess(abs(eased), 0.4 - 1e-6)

    def test_off_only_when_nothing_of_the_car_is_over_the_track(self):
        # the car is only "out of track" once no part of its body is left on
        # the asphalt or the kerb / "piano" strip: the off test uses the four
        # corners of the drawn car, so the verdict never fires while some
        # part of the car is still over the piano
        for direction in (1, -1):
            game = ctg.CornerTimingGame(dict(PINNED))
            game.reset(direction=direction)
            car = game.car
            car.yaw = game.exit_yaw
            ex, ey = game.exit_point
            dx, dy = game.exit_dir
            # the outward road normal for this direction
            px, py = (-game.direction * dy, game.direction * dx)
            # place the car centre at and beyond the road edge: its inner
            # body corner stays on the asphalt or the piano well past the
            # point the centre has left the edge
            for centre in (10.0, 12.2, 13.0, 14.2):
                car.x = ex + dx * 30.0 + px * centre
                car.y = ey + dy * 30.0 + py * centre
                self.assertTrue(game.car_on_track())
                self.assertFalse(game.car_off_track())
            # once even the inner body corner is past the piano, the whole
            # drawn car has left the track and it is out
            car.x = ex + dx * 30.0 + px * 15.0
            car.y = ey + dy * 30.0 + py * 15.0
            self.assertFalse(game.car_on_track())
            self.assertTrue(game.car_off_track())
        # the racing line rides the kerb on the exit and finishes a win (its
        # outside body edge leaves the asphalt while the inside stays on)
        m = collect_metrics()
        self.assertEqual(m["game"].verdict, "win")
        self.assertGreater(m["game"].offset_max, 11.0)

    def test_calibrated_line_is_fastest_feasible_candidate(self):
        perfect = run().finish_time
        # braking just a touch earlier is slower but still feasible (it can
        # ride further out on the kerb than the perfect line)
        earlier = run(brake_offset=1.0)
        self.assertEqual(earlier.verdict, "win")
        self.assertGreater(earlier.finish_time, perfect + 0.01)
        # braking far too early dives the nose into the inside and runs off
        # the inside edge
        self.assertIsNone(run(brake_offset=15.0).finish_time)
        # moving the braking point later no longer kisses the apex (it dives
        # inside shallowly) and too late runs off the road
        missed = collect_metrics(brake_offset=-15.0)
        self.assertEqual(missed["game"].verdict, "win")
        self.assertGreater(missed["apex"], -7.0)
        self.assertLess(missed["exit_off"], 7.0)
        late = run(brake_offset=-30.0)
        self.assertEqual(late.verdict, "off")

    def test_steering_jumps_to_10_percent_then_increases(self):
        for direction in (1, -1):
            lock, peak_lock, events = turn_in_response(direction)
            # the wheel jumps straight to 10% of full steering lock (not the
            # speed-reduced raw command, which is almost no wheel angle at
            # approach speed) ...
            self.assertAlmostEqual(abs(lock), 0.10, delta=0.005)
            # ... then keeps increasing towards its peak
            self.assertGreater(peak_lock, abs(lock) + 0.005)
            self.assertLess(peak_lock, 0.15)
            # right corner turns right, left corner turns left
            self.assertGreater(lock * direction, 0.0)
            # the car visibly starts turning immediately, not after a
            # noticeable delay: within 0.3 s it has already yawed 1 degree
            # and within 0.5 s it has moved 0.2 m sideways
            self.assertLess(events["yaw1"], 0.30)
            self.assertLess(events["lat02"], 0.50)

    def test_turn_in_responds_to_when_the_button_is_pressed(self):
        # pressing early, on time or late must start the steering at that
        # press, not wait for the fixed ideal turn-in point
        for direction in (1, -1):
            early = turn_in_press_response(direction, turn_offset=10.0)
            perfect = turn_in_press_response(direction, turn_offset=0.0)
            late = turn_in_press_response(direction, turn_offset=-10.0)
            for response, offset in ((early, 10.0), (perfect, 0.0),
                                     (late, -10.0)):
                self.assertAlmostEqual(response["press_progress"],
                                       self.line["s_ti"] - offset, delta=1.0)
                # the wheel jumps immediately on the press (within one
                # physics step), wherever that happens on the road
                self.assertLess(response["start_progress"]
                                - response["press_progress"], 1.5)
                self.assertAlmostEqual(response["first_lock"], 0.10,
                                       delta=0.01)
            # pressing earlier turns the car earlier in track position and
            # time; pressing later turns it later
            self.assertLess(early["start_progress"],
                            perfect["start_progress"])
            self.assertLess(perfect["start_progress"],
                            late["start_progress"])
            self.assertLess(early["start_time"], perfect["start_time"])
            self.assertLess(perfect["start_time"], late["start_time"])
            self.assertLess(early["yaw_progress"], perfect["yaw_progress"])
            self.assertLess(perfect["yaw_progress"], late["yaw_progress"])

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

    def test_corner_pool_picks_a_random_corner(self):
        # the pool is not walked in order: every attempt draws a random corner
        # (verified on a two-corner pool with a fixed seed)
        pool = ctg.DEFAULT_PARAMS["corner_pool"]
        game = ctg.CornerTimingGame({"corner_pool": [pool[0], pool[1]]})
        game.rng = random.Random(20261229)
        seq = []
        for _ in range(12):
            game.reset(advance_pool=True)
            seq.append((game.direction, game.track["straight_in"],
                        game.track["corner_radius"], game.track["corner_deg"]))
        allowed = {(1, 220.0, 60.0, 100.0), (-1, 220.0, 75.0, 130.0)}
        for entry in seq:
            self.assertIn(entry, allowed)
        # both corners show up within the sample
        self.assertEqual(len(set(seq)), 2)

    def test_corner_pool_has_fifty_two_tuned_corners(self):
        # the two hand-tuned corners plus the fifty batch-calibrated
        # examples: every one of them has a registered perfect line
        pool = ctg.DEFAULT_PARAMS["corner_pool"]
        self.assertEqual(len(pool), 52)
        for entry in pool:
            key = (int(entry["corner_dir"]), round(entry["straight_in"], 4),
                   round(entry["corner_radius"], 4), round(entry["corner_deg"], 4))
            self.assertIn(key, ctg._PRECOMPUTED_LINES)
        # spread over directions, radii and angles
        self.assertEqual(sum(1 for e in pool if e["corner_dir"] == 1), 26)
        self.assertEqual(sum(1 for e in pool if e["corner_dir"] == -1), 26)

    def test_second_corner_rides_the_kerb_to_a_win(self):
        # the longer lefthand corner: same line structure with a later apex
        # and its own exit-release tuning, finishing straight on the outside
        # kerb at the grip limit without sliding
        dims = {"corner_radius": 75.0, "corner_deg": 130.0}
        m = collect_metrics(direction=-1, dims=dims)
        self.assertEqual(m["game"].verdict, "win")
        self.assertAlmostEqual(m["game"].finish_time,
                               ctg.SECOND_LINE["finish_time"], delta=0.05)
        self.assertGreater(m["apex"], -10.65)
        self.assertLess(m["apex"], -9.75)
        self.assertGreaterEqual(m["exit_off"], 8.5)
        self.assertLessEqual(m["exit_off"], 12.0)
        self.assertLess(abs(m["exit_yaw"]), 4.0)
        self.assertLess(abs(m["yaw"]), 1.5)
        self.assertEqual(m["steer_samples"][-1], 0.0)
        self.assertGreaterEqual(m["max_grip"], 0.99)
        self.assertLessEqual(m["max_slip"], 10.0)
        self.assertLessEqual(m["max_beta"], 6.0)

    def test_braking_timing_has_real_physics_consequences(self):
        # too late: misses the apex and runs out of road
        late = run(brake_offset=-30.0)
        self.assertEqual(late.verdict, "off")
        # a little late is faster but slides hard, misses the apex and ends
        # up far off the outside exit line
        shallow = collect_metrics(brake_offset=-15.0)
        self.assertEqual(shallow["game"].verdict, "win")
        self.assertLess(shallow["game"].finish_time, self.line["finish_time"])
        self.assertGreater(shallow["apex"], -7.0)
        self.assertLess(shallow["exit_off"], 7.0)
        self.assertGreater(shallow["max_slip"],
                           self.metrics["max_slip"] + 2.0)
        # braking too early dives inside at the same steering lock
        early = run(brake_offset=15.0)
        self.assertEqual(early.verdict, "off")

    def test_turn_timing_has_real_physics_consequences(self):
        # turning in early runs wide off the outside
        self.assertEqual(run(turn_offset=10.0).verdict, "off")
        # turning in too late while still carrying speed then runs wide out
        # of the corner and drifts off the outside of the long straight
        self.assertEqual(run(turn_offset=-12.0).verdict, "off")
        # turning in much later survives but much slower: it misses the apex
        # completely, finishes back on the inside of the wide line and is
        # only still straight because the exit steering stops the wheel once
        # the car is aligned and gripping
        late = collect_metrics(turn_offset=-25.0)
        self.assertEqual(late["game"].verdict, "win")
        self.assertGreater(late["game"].finish_time,
                           self.line["finish_time"] + 1.0)
        self.assertGreater(late["apex"], -2.0)
        self.assertLess(late["final_off"],
                        self.metrics["final_off"] - 1.0)
        self.assertLessEqual(abs(late["exit_yaw"]), 4.0)
        self.assertLessEqual(abs(late["yaw"]), 4.0)
        self.assertEqual(late["steer_samples"][-1], 0.0)

    def test_power_timing_has_real_physics_consequences(self):
        # too much power while still steering pushes the car wide, and over
        # the long straight that wide drift finally runs it off the outside
        self.assertEqual(run(power_offset=30.0).verdict, "off")
        self.assertEqual(run(power_offset=80.0).verdict, "off")
        # feeding power a touch early is faster but pushes the line out wider
        # past the perfect exit, up onto the kerb
        early = collect_metrics(power_offset=5.0)
        self.assertEqual(early["game"].verdict, "win")
        self.assertLessEqual(early["game"].finish_time,
                             self.line["finish_time"])
        self.assertGreater(early["exit_off"], self.metrics["exit_off"] + 0.5)
        # feeding power late keeps trail braking longer: slower and the line
        # stays tucked in (inside of the wide perfect line)
        late = collect_metrics(power_offset=-30.0)
        self.assertEqual(late["game"].verdict, "win")
        self.assertGreater(late["game"].finish_time,
                           self.line["finish_time"] + 0.05)
        self.assertLess(late["exit_off"], self.metrics["exit_off"] - 1.0)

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

    def test_kerb_zones_piano_runs_to_the_inside_kerb(self):
        game = ctg.CornerTimingGame(dict(PINNED))
        game.reset(direction=1)
        zones = game.kerb_zones()
        self.assertEqual([z["side"] for z in zones],
                         ["outside", "inside", "outside"])
        outside_entry, inside, outside_exit = zones
        # the outside entry kerb runs along the whole first straight, right
        # up to the point where the inside kerb begins at the corner entry
        self.assertAlmostEqual(inside["s0"], 220.0, places=3)
        self.assertAlmostEqual(inside["s1"], ARC_END, places=3)
        self.assertAlmostEqual(outside_entry["s0"],
                               max(0.0, self.line["s_brake"] - 10.0),
                               places=3)
        self.assertAlmostEqual(outside_entry["s1"], inside["s0"], places=3)
        # the outside exit kerb keeps its tiny visual overhang past the exit
        # point and runs on 1-2 car lengths beyond the finish line: "a cm or
        # two on screen" (at ~11 px/m, 37.8 px/cm, 5 m is about 1.4 screen cm)
        extra_exit = (self.line["s_exit"] - 20.0) - outside_exit["s0"]
        screen_cm = extra_exit * 10.6 / 37.8
        self.assertGreater(extra_exit, 3.0)
        self.assertLess(extra_exit, 8.0)
        self.assertGreater(screen_cm, 1.0)
        self.assertLess(screen_cm, 2.5)
        self.assertAlmostEqual(outside_exit["s1"],
                               self.line["s_finish"] + 8.0, places=3)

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
        # the corner dims are pool-driven: the game alternates the two tuned
        # corners, and the scenario ships both precomputed lines
        self.assertIsNone(scenario["game"]["corner_deg"])
        pool = scenario["game"]["corner_pool"]
        self.assertEqual(len(pool), 52)
        self.assertEqual(pool[0]["corner_deg"], 100.0)
        self.assertEqual(pool[1]["corner_deg"], 130.0)
        lines = scenario["precomputed_lines"]
        self.assertEqual(len(lines), 52)
        self.assertEqual(lines[0]["line"]["steer_max"], ctg.PINNED_LINE["steer_max"])
        self.assertEqual(lines[1]["line"]["steer_max"], ctg.SECOND_LINE["steer_max"])
        self.assertEqual(scenario["game"]["straight_out"], 220.0)
        self.assertEqual(scenario["game"]["finish_line_dist"], 135.0)
        # kerbs: 2 m stripes 1.2 m wide, cached as world polygons per track
        # layout (built once, replayed per frame), tiny screen overhang,
        # checkered finish band drawn at line.s_finish
        self.assertIn("let kerbStripes = null;", page)
        self.assertIn("const KERB_STRIPE = 2.0;", page)
        self.assertIn("kerbStripes = null;", page)
        self.assertIn("checkered finish line", page)
        self.assertIn("pathPoint(line.s_finish)", page)
        # speed zoom: same view height as before at 100 km/h, zoomed out
        # enough at 170 km/h that the corner ahead is already visible
        self.assertIn("const VIEW_ANCHOR_KMH = 100;", page)
        self.assertIn("const VIEW_START_KMH = 170;", page)
        self.assertIn("const VIEW_START_H = 125;", page)
        self.assertIn("function targetViewH(speed)", page)
        self.assertNotIn('phase === "ready" ? 0 : speed', page)
        # the canvas fills the window/iframe (no scrollbars) and the game
        # view adapts through SCALE
        self.assertIn("function fitCanvas()", page)
        self.assertIn("window.addEventListener('resize', fitCanvas);", page)
        # the brake and turn-in points are marked by track-day cones on the
        # road edge (brake and turn-in outside, apex inside), no painted
        # red/white marker lines across the road any more
        self.assertIn('coneAt(line.s_brake, "outside")', page)
        self.assertIn('coneAt(line.s_ti, "outside")', page)
        self.assertIn('coneAt(line.s_apex, "inside")', page)
        self.assertNotIn("markers painted across the road", page)
        self.assertIn("brake and turn in at the cones", page)
        self.assertIn('id="modeHint"', page)
        # the action prompt lives on the canvas below the car and says what
        # to press next; the old top-left Phase readout is gone
        self.assertIn("function drawActionPrompt", page)
        self.assertIn("Press SPACE to BRAKE", page)
        self.assertIn("Press SPACE to TURN", page)
        self.assertIn("Press SPACE to ACCELERATE", page)
        self.assertNotIn('class="k">Phase<', page)
        # difficulty levels are numbered 0-5 (0 easiest: ten tries on ONE
        # corner, any finish passes, done once cleared) + endurance, and the
        # plugin instance runs exactly the one configured mode (level 0)
        levels = scenario["game"]["levels"]
        self.assertEqual([l["level"] for l in levels], [0, 1, 2, 3, 4, 5])
        self.assertTrue(levels[0]["single"])
        self.assertEqual(levels[0]["tries"], 10)
        self.assertIsNone(levels[0]["time_diff"])   # level 0: any finish passes
        self.assertEqual(levels[-1]["tries"], 1)    # level 5: one try per corner
        self.assertIsNone(levels[-1]["cone_dist"])  # level 5: no cones
        cone_dists = [l["cone_dist"] for l in levels]
        self.assertLessEqual(cone_dists[0], cone_dists[1])
        self.assertLess(cone_dists[1], cone_dists[2])
        self.assertLess(cone_dists[2], cone_dists[3])
        self.assertLess(cone_dists[3], cone_dists[4])
        self.assertEqual(scenario["game"]["endurance"]["corners"], 20)
        self.assertEqual(scenario["game"]["mode"], 0)
        # assists are off unless the host passes them
        self.assertFalse(scenario["game"]["allow_autopilot"])
        self.assertFalse(scenario["game"]["allow_debug"])
        page_assisted = ctg.minigame_html({"mode": 0, "allow_autopilot": True,
                                           "allow_debug": True})
        self.assertIn('"allow_autopilot": true', page_assisted)
        # endurance mode comes from the mode parameter
        page_e = ctg.minigame_html({"mode": "endurance"})
        scenario_e = json.loads(page_e.split(
            '<script type="application/json" id="scenario">')[1].split("</script>")[0])
        self.assertEqual(scenario_e["game"]["mode"], "endurance")
        # mode machinery in the page: the configured mode is applied at load
        # and the mode is not switchable at runtime
        self.assertIn("function initialMode", page)
        self.assertIn("applyMode(initialMode())", page)
        self.assertNotIn('setMode("endurance")', page)
        self.assertNotIn("e.code.startsWith", page)
        # assist keys are gated by the allow params
        self.assertIn("if (G.allow_debug) debugTires", page)
        self.assertIn("if (!G.allow_autopilot) return;", page)
        self.assertIn("RUN OVER", page)
        # the status word replaced the brake/turn-in countdowns
        self.assertNotIn('"Corner in"', page)
        self.assertIn('distEl.textContent = "flat out"', page)
        self.assertIn('distEl.textContent = "braking"', page)
        # the cones sit one car's width beyond the kerb, clear of the surface
        self.assertIn(
            "const coneDist = (cfg && cfg.cone_dist == null)",
            page)
        self.assertIn("if (coneDist !== null)", page)
        # no corner arrows painted on the road any more
        self.assertNotIn("painted chevrons", page)
        # the debug overlay (D) must not reference undefined variables: the
        # turn indicator once threw on vSpeed and froze the whole game loop
        debug_body = page.split("function drawTireDebug")[1].split("\nfunction ")[0]
        self.assertIn("const vSpeed = Math.hypot(car.vx, car.vy);", debug_body)

    def test_cli_scripted_run(self):
        out = subprocess.run(
            [sys.executable, "gtr2career/plugins/corner_timing_game.py", "--scripted"],
            capture_output=True, text=True, cwd=ROOT, check=True)
        data = json.loads(out.stdout)
        self.assertEqual(data["verdict"], "win")

    def test_cli_html_mode_generates_the_minigame_page(self):
        # the Tauri minigames hub embeds the page produced by ``--html --mode``
        out = subprocess.run(
            [sys.executable, "gtr2career/plugins/corner_timing_game.py",
             "--html", "--mode", "0"],
            capture_output=True, text=True, cwd=ROOT, check=True)
        self.assertIn("CORNER ATTACK", out.stdout)
        self.assertNotIn("__SCENARIO_JSON__", out.stdout)
        self.assertIn('"mode": "0"', out.stdout)
        # the page persists its best finish time per level for the hub
        self.assertIn("cornerTimingBest", out.stdout)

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
