#!/usr/bin/env python3
"""Corner timing mini-game: brake, turn, power - three presses, one corner.

A rhythm driving game built on the car-dynamics physics (reuses the
``car_dynamics_sim`` bicycle model). The car blasts down a straight at a
fixed approach speed toward a 100 degree right-hand corner, then another
straight of the same length - the same road every attempt while the driving
model is being tuned (the randomiser is still there, just pinned off). The
car starts at speed hugging the OUTSIDE of the road (a right corner means
the car starts on the left side). You cannot steer freely; one button
(space / enter) does everything, once per phase:

1. first press  - brake, in a straight line, along the outside;
2. second press - turn in immediately (no delay) while trail braking: the
   brake pressure fades out progressively until the apex;
3. third press  - stop braking, feed the power in, still turning but
   unwinding more and more towards the exit.

The steering itself is one precomputed, speed-compensated wheel-angle curve
(a slow ramp in, held through the apex, a slow ramp out) - the perfect
timing is calculated in advance for every generated track (a simulation
bisects both the steering peak and the braking point) so that a perfect run
traces the classic racing line: outside -> inside apex -> outside, at the
maximum speed the tyres allow. The calibration runs several simulations
and keeps the line with the fastest start-to-finish time. The run ends when
the whole car leaves the asphalt (verdict "off"), when it crosses the
finish line a couple of seconds down the exit straight (verdict "win"), or
on a timeout. The score is the start-to-finish time. Kerbs ("pianos") mark
the road border where the racing line hugs it: outside at the entry,
inside at the apex and outside again on the exit.

Standalone play opens the HTML5 canvas page in a browser:

    python3 gtr2career/plugins/corner_timing_game.py --html --open

Headless run with scripted press offsets (for tests / calibration):

    python3 gtr2career/plugins/corner_timing_game.py --scripted direction=1
"""

from __future__ import annotations

import argparse
import json
import math
import random
import sys
import tempfile
import webbrowser
from pathlib import Path
from typing import Any, Dict, List, Optional, Tuple

from car_dynamics_sim import DEFAULT_PARAMS as CAR_PARAMS
from car_dynamics_sim import RigidCar

PLUGIN_ID = "corner_timing"
PROTOCOL_VERSION = 1
RESULT_SCHEMA_VERSION = 1

# game / track parameters (vehicle parameters come from car_dynamics_sim)
# The track is pinned for now (the same road every attempt) so the driving
# model can be tuned on it; unpinning a value (setting it to None) re-enables
# the randomiser for that dimension.
DEFAULT_PARAMS: Dict[str, Any] = {
    "road_width": 24.0,      # metres of asphalt
    "car_half_width": 0.9,   # the run ends once the whole car is off the road
    "straight_in": 220.0,    # approach straight length (metres)
    "straight_in_min": 160.0,
    "straight_in_max": 260.0,
    "corner_radius": 60.0,   # corner arc radius (metres)
    "corner_radius_min": 45.0,
    "corner_radius_max": 90.0,
    "corner_deg": 100.0,     # corner angle (degrees)
    "corner_deg_min": 90.0,
    "corner_deg_max": 180.0,
    "corner_dir": 1.0,       # +1 turns right, -1 turns left
    "straight_out": 220.0,   # exit straight length (same as the approach)
    "approach_kmh": 170.0,   # cruise speed on the approach straight
    "start_margin": 1.0,     # car centre starts this far inside the road edge
    "apex_tolerance": 0.8,   # how close the perfect apex must kiss the inside
    "steer_ramp": 30.0,      # steering ramp length in metres (in and out)
    "trail_seconds": 1.2,    # brake fade time after the turn-in press
    "finish_line_dist": 92.0,  # finish line: this far past the arc end
                               # (~5-6 car lengths past the old 60 m point)
    "grass_mu": 0.5,         # grip multiplier on grass: 50% less grip
    "grass_rolling": 0.10,   # rolling resistance on grass (asphalt: 0.015)
    "max_duration": 35.0,    # failsafe timeout for one attempt
}


def wrap_angle(a: float) -> float:
    return (a + math.pi) % (2.0 * math.pi) - math.pi


def segment_distance(px: float, py: float, ax: float, ay: float,
                     bx: float, by: float) -> float:
    """Distance from a point to a segment."""
    abx, aby = bx - ax, by - ay
    ab2 = abx * abx + aby * aby
    if ab2 <= 1e-9:
        return math.hypot(px - ax, py - ay)
    t = ((px - ax) * abx + (py - ay) * aby) / ab2
    t = max(0.0, min(1.0, t))
    return math.hypot(px - (ax + abx * t), py - (ay + aby * t))


class CornerTimingGame:
    """One straight, one corner, one straight. Three timed presses."""

    PHASE_FLOW = {"flat": "brake", "brake": "turn", "turn": "power"}
    # calibrated racing lines, keyed by track + game parameters (the
    # calibration is deterministic, so an identical road reuses its line)
    _line_cache: Dict[Any, Dict[str, Any]] = {}

    def __init__(self, params: Optional[Dict[str, Any]] = None) -> None:
        self.params = {**DEFAULT_PARAMS, **(params or {})}
        self.rng = random.Random()
        self.reset()

    # ------------------------------------------------------------- setup
    def reset(self, direction: Optional[int] = None) -> None:
        p = self.params
        if direction in (-1, 1):
            d = int(direction)
        elif p.get("corner_dir") in (-1, 1):
            d = int(p["corner_dir"])
        else:
            d = self.rng.choice((-1, 1))
        straight_in = float(p["straight_in"]) if p.get("straight_in") else self.rng.uniform(
            float(p["straight_in_min"]), float(p["straight_in_max"]))
        radius = float(p["corner_radius"]) if p.get("corner_radius") else self.rng.uniform(
            float(p["corner_radius_min"]), float(p["corner_radius_max"]))
        deg = float(p["corner_deg"]) if p.get("corner_deg") else self.rng.uniform(
            float(p["corner_deg_min"]), float(p["corner_deg_max"]))
        self.track = {"direction": d, "straight_in": straight_in,
                      "corner_radius": radius, "corner_deg": deg}
        A = math.radians(deg)
        # the arc spans from the entry point (L1, 0) - at angle -d*90 deg
        # from the corner centre - through the corner angle; the exit point
        # and heading follow for any corner angle
        theta_end = d * (A - math.pi / 2)
        self.center = (straight_in, d * radius)
        self.exit_point = (straight_in + radius * math.cos(theta_end),
                           d * radius + radius * math.sin(theta_end))
        self.exit_yaw = d * A
        self.exit_dir = (math.cos(d * A), math.sin(d * A))
        self.base_mu = float(CAR_PARAMS["mu"])
        self.base_rolling = float(CAR_PARAMS["rolling_friction"])
        # the racing line: outside -> apex (inside) -> outside. The car
        # starts on the outside: a right corner (d +1) begins on the left
        # side of the road, a left corner on the right side.
        half = float(p["road_width"]) / 2.0
        h = half - float(p["start_margin"])
        arc_len = radius * A
        lead = 0.55 * arc_len
        s_exit = straight_in + arc_len + lead
        s_ti = max(straight_in - lead, straight_in * 0.35)
        s_apex = straight_in + arc_len / 2.0
        self.line = {
            "h": h,
            "s_ti": s_ti,
            "s_apex": s_apex,
            # the steering reaches full lock halfway between turn-in and
            # the apex, then unwinds all the way to the exit straight
            "s_steer_peak": s_ti + 0.5 * (s_apex - s_ti),
            "s_exit": s_exit,
            "steer_max": 0.06,   # wheel-angle peak (rad), calibrated below
            "steer_ramp": 30.0,  # steering ramp length in metres
            # the steering unwinds past its peak as (1 - u^shape)^power;
            # both the exponent and the peak are calibrated so the car is
            # straight on the exit straight
            "unwind_shape": 1.1,
            "unwind_power": 0.45,
            "unwind_end": s_exit + 12.0,
        }
        # the finish line: down the exit straight, a few car lengths past
        # the old point, so the verdict only appears after a straight run
        arc_end = straight_in + arc_len
        self.line["s_finish"] = max(arc_end + float(p["finish_line_dist"]),
                                    s_exit + 12.0)
        self.car = RigidCar({"area_x": -1e5, "area_y": -1e5,
                             "area_w": 2e5, "area_h": 2e5})
        sx, sy = self._line_point(0.0)
        self.car.reset(x=sx, y=sy, yaw=0.0)
        self.car.vx = float(p["approach_kmh"]) / 3.6
        # the perfect timing and steering, calculated in advance
        key = (d, straight_in, radius, deg,
               tuple(sorted((k, v) for k, v in p.items()
                            if isinstance(v, (int, float, str, bool)) or v is None)),
               tuple(sorted(CAR_PARAMS.items())))
        cached = self._line_cache.get(key)
        if cached is not None:
            self.line = dict(cached)
        else:
            self._calibrate()
            self._line_cache[key] = dict(self.line)
        self._reset_maneuver(self.line["brake_dist"])

    @property
    def direction(self) -> int:
        return self.track["direction"]

    # -------------------------------------------------------- calibration
    def _steer_at(self, s: float, car) -> float:
        """The wheel-angle bump, speed-compensated: it starts immediately at
        5% of full steering lock on the turning line, increases smoothly to
        its peak halfway to the apex, then unwinds to zero by the exit
        straight. Starting at 5% of lock (not 5% of the speed-reduced input,
        which is almost no wheel angle at 160 km/h) makes the car visibly
        turn in right at the line."""
        ti = self.line["s_ti"]
        peak = self.line["s_steer_peak"]
        end = self.line["unwind_end"]
        delta_max = self.line["steer_max"]
        if s <= ti or s >= end:
            return 0.0
        v = math.hypot(car.vx, car.vy)
        vs = float(CAR_PARAMS["steer_speed"])
        max_steer = float(CAR_PARAMS["max_steer"])
        speed_factor = (1.0 + (v / vs) ** 2) / max_steer
        peak_input = delta_max * speed_factor
        if s <= peak:
            u = (s - ti) / max(1e-6, peak - ti)
            start_lock = 0.05 * max_steer * speed_factor
            base = min(peak_input, start_lock)
            command = base + max(0.0, peak_input - base) * min(1.0, u)
        else:
            u = max(0.0, min(1.0, (s - peak) / max(1e-6, end - peak)))
            shape = float(self.line.get("unwind_shape", 1.1))
            power = float(self.line.get("unwind_power", 0.45))
            command = peak_input * max(0.0, 1.0 - u ** shape) ** power
        return self.direction * max(-1.0, min(1.0, command))

    def _calibrate(self) -> None:
        """Calculate the perfect timing and steering for this track.

        The calibration drives the game itself (the exact live code path)
        and runs several simulations to find the fastest start-to-finish
        line. For any braking point two nested 1-D solves are used:

        * the steering peak is solved so the line kisses the inside at the
          apex (close to the target, never diving past the inside edge);
        * the unwind exponent is solved so the car is straight at the finish
          (zero yaw error relative to the exit straight).

        The braking point is then moved later while the line remains
        feasible (survives, kisses the apex, finishes on the outside of the
        exit straight near the road edge, straight and without sliding) and
        finally the fastest feasible candidate among all evaluated braking
        points is kept. Warm starts make the nested secant solves cheap.
        """
        p = self.params
        line = self.line
        h = line["h"]
        target = -(h - float(p["apex_tolerance"]))  # deepest inside excursion
        dive_limit = -(h + 0.5)
        kiss_window = 0.45
        half = float(p["road_width"]) / 2.0
        exit_margin = h - 2.0  # must push back out near the outside edge
        v0 = float(p["approach_kmh"]) / 3.6
        stall_bound = min(80.0, 0.5 * v0 * v0 / 11.5, line["s_ti"] - 15.0)

        state = {
            "slope_apex": -1200.0,
            "r": float(line.get("unwind_power", 0.45)),
            "slope_yaw": -60.0,
            "steer": float(line.get("steer_max", 0.058)),
        }

        def probe(brake_dist: float, steer: float, r: float) -> Dict[str, Any]:
            line["steer_max"] = steer
            line["unwind_power"] = r
            self._reset_maneuver(brake_dist)
            deepest, finish_t, survived, exit_off, final_off, _ = (
                self._run_maneuver())
            metrics = getattr(self, "_maneuver_metrics", {}) or {}
            yaw = self.direction * math.degrees(
                wrap_angle(self.car.yaw - self.exit_yaw))
            exit_yaw = metrics.get("exit_yaw")
            if exit_yaw is not None:
                exit_yaw *= self.direction
            return {
                "verdict": self.verdict,
                "finish": finish_t,
                "survived": survived,
                "deepest": deepest,
                "exit_off": exit_off,
                "final_off": final_off,
                "exit_yaw": exit_yaw,
                "yaw": yaw,
                "slip": metrics.get("max_slip", 0.0),
                "beta": metrics.get("max_beta", 0.0),
                "grip": metrics.get("max_grip", 0.0),
                "steer": steer,
                "r": r,
                "brake_dist": brake_dist,
            }

        def apex_solve(brake_dist: float, r: float, st_guess: float,
                       iters: int = 5, tol: float = 0.10
                       ) -> Tuple[float, Dict[str, Any]]:
            lo, hi = 0.025, 0.16
            steer = min(max(st_guess, lo + 1e-4), hi - 1e-4)
            prev_steer: Optional[float] = None
            prev_err: Optional[float] = None
            best_steer, best_err = steer, float("inf")
            best: Optional[Dict[str, Any]] = None
            for _ in range(iters):
                res = probe(brake_dist, steer, r)
                err = res["deepest"] - target  # > 0 too wide, < 0 too deep
                if abs(err) < best_err:
                    best_err, best_steer, best = abs(err), steer, res
                if abs(err) <= tol:
                    if prev_err is not None and abs(steer - (prev_steer or 0.0)) > 1e-7:
                        slope = (err - prev_err) / (steer - (prev_steer or 0.0))
                        if slope < 0:
                            state["slope_apex"] = slope
                    best = res
                    return steer, res
                if err > 0:
                    lo = max(lo, steer)
                else:
                    hi = min(hi, steer)
                nxt: Optional[float] = None
                if (prev_err is not None and prev_steer is not None
                        and abs(err - prev_err) > 1e-9
                        and abs(steer - prev_steer) > 1e-9):
                    slope = (err - prev_err) / (steer - prev_steer)
                    if abs(slope) > 1e-9:
                        if slope < 0:
                            state["slope_apex"] = slope
                        nxt = steer - err / slope
                elif abs(state["slope_apex"]) > 1e-9:
                    nxt = steer - err / state["slope_apex"]
                if nxt is None or not (lo + 1e-4 < nxt < hi - 1e-4):
                    nxt = 0.5 * (lo + hi)
                prev_steer, prev_err = steer, err
                steer = nxt
            assert best is not None
            return best_steer, best

        def yaw_solve(brake_dist: float) -> Dict[str, Any]:
            r = state["r"]
            st_guess = state["steer"]
            best: Optional[Dict[str, Any]] = None
            prev: Optional[Dict[str, Any]] = None
            for _ in range(4):
                steer, res = apex_solve(brake_dist, r, st_guess)
                res = dict(res)
                res["steer"] = steer
                res["r"] = r
                res["brake_dist"] = brake_dist
                if best is None or abs(res["yaw"]) < abs(best["yaw"]):
                    best = res
                if abs(res["yaw"]) <= 0.35:
                    break
                if (prev is not None and abs(res["yaw"] - prev["yaw"]) > 1e-9
                        and abs(r - prev["r"]) > 1e-9):
                    slope = (res["yaw"] - prev["yaw"]) / (r - prev["r"])
                    if slope < 0:
                        state["slope_yaw"] = slope
                if abs(state["slope_yaw"]) <= 1e-9:
                    break
                r_next = max(0.08, min(1.3, r - res["yaw"] / state["slope_yaw"]))
                if abs(r_next - r) < 1e-6:
                    break
                prev = res
                r = r_next
                st_guess = steer
            assert best is not None
            state["r"] = best["r"]
            state["steer"] = best["steer"]
            line["steer_max"] = best["steer"]
            line["unwind_power"] = best["r"]
            return best

        def feasible(res: Dict[str, Any]) -> bool:
            return (
                res["verdict"] == "win"
                and res["finish"] is not None
                and math.isfinite(res["finish"])
                and target - kiss_window <= res["deepest"] <= target + kiss_window
                and res["deepest"] >= dive_limit
                and res["exit_off"] is not None
                and exit_margin <= res["exit_off"] <= half
                and res["final_off"] is not None
                and exit_margin <= res["final_off"] <= half
                and abs(res["yaw"]) <= 1.5
                and res["exit_yaw"] is not None
                and abs(res["exit_yaw"]) <= 4.0
                and res["slip"] <= 10.0
                and res["beta"] <= 6.0
            )

        solved: Dict[float, Dict[str, Any]] = {}

        def solve_at(brake_dist: float) -> Dict[str, Any]:
            key = round(brake_dist, 3)
            if key not in solved:
                solved[key] = yaw_solve(brake_dist)
            return solved[key]

        # pass A: find a feasible anchor braking point
        bd = max(6.0, min(30.0, 0.30 * stall_bound))
        res = solve_at(bd)
        for _ in range(6):
            if feasible(res):
                break
            too_wide = (res["final_off"] is not None
                        and (res["final_off"] > half
                             or (res["exit_off"] is not None
                                 and res["exit_off"] > half)))
            if too_wide:
                bd = max(4.0, bd * 0.6)
            else:
                bd = min(stall_bound, bd * 1.5)
            res = solve_at(bd)

        # pass B: move the braking point later (smaller brake distance is
        # later braking here) until the exit-line constraint is violated
        hi_bd, hi_res = bd, res
        lo_bd: Optional[float] = None
        lo_res: Optional[Dict[str, Any]] = None
        step = 0.55
        for _ in range(3):
            bdn = max(4.0, hi_bd * step)
            if abs(bdn - hi_bd) < 0.5:
                break
            rn = solve_at(bdn)
            if feasible(rn):
                hi_bd, hi_res = bdn, rn
                step = 0.7
            else:
                lo_bd, lo_res = bdn, rn
                break

        # pass C: refine the edge of feasibility on the exit offset
        if lo_bd is not None and lo_res is not None:
            for _ in range(5):
                if hi_bd - lo_bd <= 0.25:
                    break
                cand = 0.5 * (lo_bd + hi_bd)
                lo_exit, hi_exit = lo_res["exit_off"], hi_res["exit_off"]
                if (lo_exit is not None and hi_exit is not None
                        and abs(hi_exit - lo_exit) > 1e-6):
                    guess = lo_bd + (exit_margin - lo_exit) * (
                        hi_bd - lo_bd) / (hi_exit - lo_exit)
                    if lo_bd + 0.08 < guess < hi_bd - 0.08:
                        cand = guess
                rm = solve_at(cand)
                if feasible(rm):
                    hi_bd, hi_res = cand, rm
                else:
                    lo_bd, lo_res = cand, rm

        # pass D: keep the fastest feasible start-to-finish line among all
        # braking points evaluated during calibration
        candidates = [(v["finish"], v["brake_dist"], v)
                      for v in solved.values() if feasible(v)]
        if candidates:
            _, best_bd, best = min(candidates, key=lambda c: (c[0], c[1]))
        else:
            # fall back to the least-bad candidate if nothing met every
            # constraint (can happen on an unusual random track)
            def penalty(v: Dict[str, Any]) -> float:
                sc = 0.0 if v["verdict"] == "win" else 1000.0
                sc += 10.0 * abs(v["deepest"] - target)
                sc += 5.0 * abs(v["yaw"])
                if v["exit_off"] is None:
                    sc += 500.0
                else:
                    sc += 10.0 * max(0.0, exit_margin - v["exit_off"])
                    sc += 10.0 * max(0.0, v["exit_off"] - half)
                if v["final_off"] is not None:
                    sc += 10.0 * max(0.0, exit_margin - v["final_off"])
                    sc += 10.0 * max(0.0, v["final_off"] - half)
                if v["exit_yaw"] is not None:
                    sc += 3.0 * max(0.0, abs(v["exit_yaw"]) - 4.0)
                sc += max(0.0, v["slip"] - 10.0)
                if not math.isfinite(v["finish"]):
                    sc += 500.0
                return sc
            best = min(solved.values(),
                       key=lambda v: (penalty(v),
                                      v["finish"] if math.isfinite(v["finish"]) else 1e9))
            best_bd = best["brake_dist"]
        line["brake_dist"] = best_bd
        line["steer_max"] = best["steer"]
        line["unwind_power"] = best["r"]
        line["s_brake"] = max(10.0, line["s_ti"] - best_bd)
        line["finish_time"] = best["finish"]
        # restore the ready state at the final braking point
        self._reset_maneuver(best_bd)

    def _reset_maneuver(self, brake_dist: float) -> None:
        """Reset the car to the start of the maneuver for a calibration run."""
        p = self.params
        self.car = RigidCar({"area_x": -1e5, "area_y": -1e5,
                             "area_w": 2e5, "area_h": 2e5})
        sx, sy = self._line_point(0.0)
        self.car.reset(x=sx, y=sy, yaw=0.0)
        self.car.vx = float(p["approach_kmh"]) / 3.6
        self.car.params["mu"] = self.base_mu
        self.car.params["rolling_friction"] = self.base_rolling
        self.phase = "flat"
        self.verdict = None
        self.reason = ""
        self.t = 0.0
        self.phase_t = 0.0
        self.done_at = 0.0
        self.exit_time = None
        self.finish_time = None
        self.min_distance = float("inf")
        self.offset_min = 0.0
        self.offset_max = 0.0
        self.last_inputs = (0.0, 0.0, 0.0)
        self.line["brake_dist"] = brake_dist
        self.line["s_brake"] = max(10.0, self.line["s_ti"] - brake_dist)

    def _run_maneuver(self, record: bool = False
                      ) -> Tuple[float, float, bool, Optional[float],
                                 Optional[float], List[Tuple[float, float]]]:
        """Drive the game itself through the maneuver with the autopilot
        presses at the precomputed points - the exact live code path.

        Returns (deepest inside excursion during the corner arc, finish-line
        time, survived, signed offset when crossing the exit, signed offset
        at the end, the (progress, steer) trace)."""
        dt = 1.0 / 60.0
        deepest = 0.0
        survived = True
        exit_off: Optional[float] = None
        final_off: Optional[float] = None
        trace: List[Tuple[float, float]] = []
        max_grip = 0.0
        max_slip = 0.0
        max_beta = 0.0
        exit_yaw: Optional[float] = None
        half = float(self.params["road_width"]) / 2.0
        off_limit = half + float(self.params["car_half_width"])
        arc_len = (float(self.track["corner_radius"])
                   * math.radians(float(self.track["corner_deg"])))
        arc_start = float(self.track["straight_in"])
        arc_end = arc_start + arc_len
        while self.verdict is None and self.t < float(self.params["max_duration"]) + 1.0:
            progress = self._path_progress_for(self.car)
            if self.phase == "flat" and progress >= self.line["s_brake"]:
                self.press()
            elif self.phase == "brake" and progress >= self.line["s_ti"]:
                self.press()
            elif self.phase == "turn" and progress >= self.line["s_apex"]:
                self.press()
            self.step(dt)
            if record and self.phase in ("turn", "power"):
                trace.append((progress, self.last_inputs[2]))
            off = self._signed_offset_for(self.car)
            s_now = self._path_progress_for(self.car)
            if arc_start <= s_now <= arc_end:
                deepest = min(deepest, off)
            max_grip = max(max_grip, self.car.grip_usage)
            max_slip = max(max_slip, abs(self.car.front_slip),
                           abs(self.car.rear_slip))
            beta = abs(math.degrees(math.atan2(
                self.car.vy, max(abs(self.car.vx), 0.5))))
            max_beta = max(max_beta, beta)
            if exit_off is None and s_now >= self.line["s_exit"]:
                exit_off = off
                exit_yaw = math.degrees(wrap_angle(self.car.yaw - self.exit_yaw))
            final_off = off
            if self.road_distance(self.car) > off_limit:
                survived = False
            if self.phase == "done":
                break
        finish_t = (self.finish_time if (survived and self.finish_time is not None)
                    else float("inf"))
        self._maneuver_metrics = {
            "max_grip": max_grip,
            "max_slip": max_slip,
            "max_beta": max_beta,
            "exit_yaw": exit_yaw,
        }
        return deepest, finish_t, survived, exit_off, final_off, trace

    # ------------------------------------------------------------- input
    def press(self) -> None:
        if self.phase == "ready":
            self.reset()
            return
        if self.phase == "done":
            if self.t - self.done_at >= 0.5:
                self.reset()
            return
        self.phase = self.PHASE_FLOW[self.phase]
        self.phase_t = 0.0

    # -------------------------------------------------------- simulation
    def step(self, dt: float) -> None:
        p = self.params
        dt = min(dt, 1.0 / 20.0)
        self.t += dt  # the clock also runs while done: the press lockout
        self.phase_t += dt
        if self.phase in ("ready", "done"):
            return
        progress = self._path_progress_for(self.car)
        throttle, brake, steer = self._driver_inputs(
            self.car, self.phase, progress, self.phase_t, dt)
        self.last_inputs = (throttle, brake, steer)
        self.car.step(throttle, brake, steer, dt=dt)

        dist = self.road_distance()
        self.min_distance = min(self.min_distance, dist)
        half = float(p["road_width"]) / 2.0
        on_surface = dist <= half
        fully_off = dist > half + float(p["car_half_width"])
        # grass: 50% less grip and much higher rolling resistance
        self.car.params["mu"] = self.base_mu * (
            1.0 if on_surface else float(p["grass_mu"]))
        self.car.params["rolling_friction"] = (
            self.base_rolling if on_surface else float(p["grass_rolling"]))
        signed = self._signed_offset_for(self.car)
        self.offset_min = min(self.offset_min, signed)
        self.offset_max = max(self.offset_max, signed)

        if fully_off:
            self._finish("off", "off the road - into the grass")
            return
        if self.exit_time is None and self.past_arc_end():
            self.exit_time = self.t
        if self.finish_time is None and progress >= self.line["s_finish"]:
            # the finish line: crossed after a couple of seconds of straight
            # driving past the corner exit - only now does the verdict show
            self.finish_time = self.t
            self._finish("win", "clean exit")
            return
        if self.t > float(p["max_duration"]):
            self._finish("off", "ran out of time")

    def _driver_inputs(self, car, phase: str, progress: float,
                       phase_t: float, dt: float) -> Tuple[float, float, float]:
        """Throttle / brake / steer for the current phase."""
        throttle, brake, steer = 0.0, 0.0, 0.0
        if phase == "flat":
            throttle = self._cruise_for(car)
        elif phase == "brake":
            brake = 1.0
        elif phase in ("turn", "power"):
            # one constant wheel-angle through the corner (speed-compensated):
            # a slow ramp in at the turn-in, held through the apex, a slow
            # ramp out to the exit - the same rehearsed curve every run
            steer = self._steer_at(progress, car)
            if phase == "power":
                # feed the power in as the wheel unwinds: full throttle at
                # full steering would overload the front tyres and push wide
                throttle = max(0.0, min(1.0, 1.1 - abs(steer) * 1.5))
            else:
                # trail braking: full brake at the turn-in press, released
                # quickly at first (freeing front lateral grip so the car
                # turns immediately) then tapering off over trail_seconds
                u = max(0.0, min(1.0, phase_t / float(self.params["trail_seconds"])))
                brake = max(0.0, min(1.0, 1.0 - math.sqrt(u)))
        return throttle, brake, steer

    def _cruise_for(self, car) -> float:
        """Hold the approach speed exactly (feed-forward + proportional)."""
        cp = self.car.params
        v_target = float(self.params["approach_kmh"]) / 3.6
        vx = car.vx
        drag = cp["drag_coef"] * vx * vx + cp["rolling_friction"] * cp["mass"] * cp["g"]
        return max(0.0, min(1.0, (v_target - vx) * 2.0
                            + drag / (cp["mass"] * cp["engine_accel"])))

    # --------------------------------------------------- track & line geometry
    def _path_progress_for(self, car) -> float:
        """Arc-length position of a car along the road centreline."""
        A = math.radians(float(self.track["corner_deg"]))
        L1, R = float(self.track["straight_in"]), float(self.track["corner_radius"])
        arc_len = R * A
        x, y = car.x, car.y
        d = self.direction
        t_in = max(0.0, min(1.0, x / L1))
        theta_start = -d * math.pi / 2
        theta_end = d * (A - math.pi / 2)
        lo, hi = min(theta_start, theta_end), max(theta_start, theta_end)
        ang = wrap_angle(math.atan2(y - d * R, x - L1))
        rel = max(lo, min(hi, ang))
        arc_dist = (abs(math.hypot(x - L1, y - d * R) - R) if lo <= ang <= hi
                    else min(math.hypot(x - L1, y),
                             math.hypot(x - self.exit_point[0],
                                        y - self.exit_point[1])))
        s_out = max(0.0, (x - self.exit_point[0]) * self.exit_dir[0]
                    + (y - self.exit_point[1]) * self.exit_dir[1])
        cands = [
            (math.hypot(x - L1 * t_in, y), L1 * t_in),
            (arc_dist, L1 + R * abs(rel - theta_start)),
            (math.hypot(x - (self.exit_point[0] + self.exit_dir[0] * s_out),
                        y - (self.exit_point[1] + self.exit_dir[1] * s_out)),
             L1 + arc_len + s_out),
        ]
        return min(cands, key=lambda c: c[0])[1]

    def _path_point(self, s: float) -> Tuple[float, float]:
        """Point on the road centreline at arc length ``s`` from the start."""
        p = self.params
        d = self.direction
        A = math.radians(float(self.track["corner_deg"]))
        L1, R = float(self.track["straight_in"]), float(self.track["corner_radius"])
        arc_len = R * A
        out_len = float(p["straight_out"]) + 80.0
        if s <= 0.0:
            return (max(s, -40.0), 0.0)
        if s <= L1:
            return (s, 0.0)
        if s <= L1 + arc_len:
            theta = -d * math.pi / 2 + d * (s - L1) / R
            return (L1 + R * math.cos(theta), d * R + R * math.sin(theta))
        rest = min(s, L1 + arc_len + out_len) - (L1 + arc_len)
        return (self.exit_point[0] + self.exit_dir[0] * rest,
                self.exit_point[1] + self.exit_dir[1] * rest)

    def out_normal(self, s: float) -> Tuple[float, float]:
        """Unit normal pointing away from the corner (towards the outside)."""
        d = self.direction
        L1 = float(self.track["straight_in"])
        A = math.radians(float(self.track["corner_deg"]))
        arc_len = float(self.track["corner_radius"]) * A
        if s <= L1:
            return (0.0, -float(d))
        if s <= L1 + arc_len:
            px, py = self._path_point(s)
            vx, vy = px - self.center[0], py - self.center[1]
            n = math.hypot(vx, vy) or 1.0
            return (vx / n, vy / n)
        return (math.sin(A), -d * math.cos(A))

    def _signed_offset_for(self, car) -> float:
        """Lateral offset from the centreline: + outside, - inside."""
        s = self._path_progress_for(car)
        px, py = self._path_point(s)
        nx, ny = self.out_normal(s)
        return (car.x - px) * nx + (car.y - py) * ny

    def _line_point(self, s: float) -> Tuple[float, float]:
        """The car's start point on the outside of the road."""
        px, py = self._path_point(s)
        nx, ny = self.out_normal(s)
        h = float(self.params["road_width"]) / 2.0 - float(self.params["start_margin"])
        return (px + nx * h, py + ny * h)

    def past_arc_end(self) -> bool:
        """The car has rounded the corner onto the exit straight."""
        arc_len = (float(self.track["corner_radius"])
                   * math.radians(float(self.track["corner_deg"])))
        if self._path_progress_for(self.car) < float(self.track["straight_in"]) + arc_len - 1.0:
            return False
        x = self.car.x - self.exit_point[0]
        y = self.car.y - self.exit_point[1]
        return x * self.exit_dir[0] + y * self.exit_dir[1] > 0.0

    # ---------------------------------------------------------- geometry
    def road_distance(self, car=None) -> float:
        """Distance from a car centre to the road centreline."""
        p = self.params
        car = car if car is not None else self.car
        x, y = car.x, car.y
        d = self.direction
        A = math.radians(float(self.track["corner_deg"]))
        L1, R = float(self.track["straight_in"]), float(self.track["corner_radius"])
        ex, ey = self.exit_point
        # run-off extensions at both ends keep the road open-ended
        d_in = segment_distance(x, y, -40.0, 0.0, L1, 0.0)
        ddx, ddy = math.cos(d * A), math.sin(d * A)
        out_len = float(p["straight_out"]) + 80.0
        d_out = segment_distance(x, y, ex, ey, ex + ddx * out_len, ey + ddy * out_len)
        r = math.hypot(x - self.center[0], y - self.center[1])
        theta_start = -d * math.pi / 2
        theta_end = d * (A - math.pi / 2)
        lo, hi = min(theta_start, theta_end), max(theta_start, theta_end)
        rel = wrap_angle(math.atan2(y - self.center[1], x - self.center[0]))
        if lo <= rel <= hi:
            d_arc = abs(r - R)
        else:
            d_arc = min(math.hypot(x - L1, y), math.hypot(x - ex, y - ey))
        return min(d_in, d_arc, d_out)

    def kerb_zones(self) -> List[Dict[str, Any]]:
        """Kerb ("piano") strips along the road border where the line runs
        close to it: outside at entry, inside at the apex, outside at exit.

        Each zone is a dict with ``side`` ("outside" or "inside") and the
        arc-length span ``s0`` .. ``s1`` along the road.
        """
        line = self.line
        s_brake = max(0.0, line["s_brake"] - 10.0)
        arc_len = (float(self.track["corner_radius"])
                   * math.radians(float(self.track["corner_deg"])))
        arc_start = float(self.track["straight_in"])
        arc_end = arc_start + arc_len
        # the outside kerbs reach a tiny visual amount into the corner past
        # the turn-in and exit points; the inside kerb spans the whole arc.
        # "a cm or two on the screen": at the corner camera zoom (~11 px/m,
        # 37.8 px/cm) 5 m is about 1.4 screen cm.
        kerb_extra = 5.0
        return [
            {"side": "outside", "s0": s_brake,
             "s1": line["s_ti"] + kerb_extra},
            {"side": "inside", "s0": arc_start, "s1": arc_end},
            {"side": "outside", "s0": line["s_exit"] - 20.0 - kerb_extra,
             "s1": line["s_finish"]},
        ]

    # -------------------------------------------------------------- misc
    def _finish(self, verdict: str, reason: str) -> None:
        self.phase = "done"
        self.verdict = verdict
        self.reason = reason
        self.done_at = self.t

    def state(self) -> Dict[str, Any]:
        car = self.car
        return {
            "phase": self.phase,
            "verdict": self.verdict,
            "reason": self.reason,
            "direction": self.direction,
            "straight_in": round(self.track["straight_in"], 1),
            "corner_radius": round(self.track["corner_radius"], 1),
            "corner_deg": round(self.track["corner_deg"], 1),
            "perfect": {
                "s_brake": round(self.line["s_brake"], 1),
                "s_ti": round(self.line["s_ti"], 1),
                "s_apex": round(self.line["s_apex"], 1),
                "brake_dist": round(self.line["brake_dist"], 1),
                "steer_max": round(self.line["steer_max"], 3),
                "s_exit": round(self.line["s_exit"], 1),
                "s_finish": round(self.line["s_finish"], 1),
                "finish_time": round(self.line["finish_time"], 3),
            },
            "kerbs": [{k: (round(v, 1) if isinstance(v, float) else v)
                       for k, v in zone.items()} for zone in self.kerb_zones()],
            "time": round(self.t, 3),
            "exit_time": None if self.exit_time is None else round(self.exit_time, 3),
            "finish_time": None if self.finish_time is None else round(self.finish_time, 3),
            "min_road_distance": round(self.min_distance, 2),
            "offset_min": round(self.offset_min, 2),
            "offset_max": round(self.offset_max, 2),
            "brake_input": round(self.last_inputs[1], 2),
            "speed_kmh": round(math.hypot(car.vx, car.vy) * 3.6, 1),
            "x": round(car.x, 2),
            "y": round(car.y, 2),
        }


def run_scripted(direction: int = 1, brake_offset: float = 0.0,
                 turn_offset: float = 0.0, power_offset: float = 0.0,
                 straight_in: float = 220.0, corner_radius: float = 60.0,
                 corner_deg: float = 100.0,
                 params: Optional[Dict[str, Any]] = None,
                 dt: float = 1.0 / 60.0) -> CornerTimingGame:
    """Drive one attempt pressing at the precomputed moments, shifted.

    The offsets are metres of track progress; a positive offset presses
    *earlier* than the calculated perfect timing, a negative one later.
    The track is pinned to the given dimensions so scripted runs are
    reproducible (the interactive game uses the same pinned track).
    """
    game = CornerTimingGame({**(params or {}), "straight_in": straight_in,
                             "corner_radius": corner_radius, "corner_deg": corner_deg})
    game.reset(direction=direction)
    perfect = game.line
    while game.verdict is None and game.t < float(game.params["max_duration"]) + 1.0:
        progress = game._path_progress_for(game.car)
        speed = math.hypot(game.car.vx, game.car.vy)
        if game.phase == "flat" and progress >= perfect["s_brake"] - brake_offset:
            game.press()
        elif game.phase == "brake" and (progress >= perfect["s_ti"] - turn_offset
                                        or speed < 3.0):
            game.press()   # over-braked to a stop: turn anyway
        elif game.phase == "turn" and (progress >= perfect["s_apex"] - power_offset
                                       or speed < 1.0):
            game.press()   # stopped mid-corner: get on the power anyway
        game.step(dt)
    return game


# ==========================================================================
# GUI: standalone HTML5 canvas page (chase camera, one-button rhythm game)
# ==========================================================================

HTML_TEMPLATE_PATH = Path(__file__).resolve().parent / "corner_timing_page.html"


def minigame_html(params: Optional[Dict[str, Any]] = None) -> str:
    scenario = {
        "car": {**CAR_PARAMS},
        "game": {**DEFAULT_PARAMS, **(params or {})},
    }
    try:
        template = HTML_TEMPLATE_PATH.read_text(encoding="utf-8")
    except OSError as error:
        raise RuntimeError(
            f"Corner timing page not found at {HTML_TEMPLATE_PATH}: {error}"
        ) from error
    return template.replace("__SCENARIO_JSON__", json.dumps(scenario))


def write_gui_page(params: Optional[Dict[str, Any]], output: Optional[Path],
                   open_page: bool) -> int:
    page = minigame_html(params)
    if output is not None:
        output.write_text(page, encoding="utf-8")
        print(f"Wrote corner timing page to {output.resolve()}", file=sys.stderr)
        if open_page:
            webbrowser.open(output.resolve().as_uri())
        return 0
    if open_page:
        # top-level data: URIs are blocked or truncated by many browsers -
        # write a temp file and open that instead
        handle = tempfile.NamedTemporaryFile(
            prefix="corner_timing_", suffix=".html", delete=False)
        handle.write(page.encode("utf-8"))
        handle.close()
        print(f"Wrote corner timing page to {handle.name} (temp file - "
              f"safe to delete)", file=sys.stderr)
        webbrowser.open(Path(handle.name).as_uri())
        return 0
    sys.stdout.write(page)
    return 0


# ==========================================================================
# CLI / plugin protocol
# ==========================================================================


def response_for(request: Dict[str, Any]) -> Dict[str, Any]:
    if request.get("protocol_version") != PROTOCOL_VERSION:
        raise ValueError("unsupported protocol version")
    if request.get("plugin_id") != PLUGIN_ID:
        raise ValueError(
            f"request belongs to '{request.get('plugin_id')}', expected '{PLUGIN_ID}'"
        )
    payload = request.get("payload")
    if not isinstance(payload, dict):
        raise ValueError("payload must be an object")
    plan = payload.get("plan") or {}
    game = run_scripted(
        direction=int(plan.get("direction", 1)),
        brake_offset=float(plan.get("brake_offset", 0.0)),
        turn_offset=float(plan.get("turn_offset", 0.0)),
        power_offset=float(plan.get("power_offset", 0.0)),
        straight_in=float(plan.get("straight_in", 220.0)),
        corner_radius=float(plan.get("corner_radius", 60.0)),
        corner_deg=float(plan.get("corner_deg", 100.0)),
        params=payload.get("params") or None,
    )
    return {
        "protocol_version": PROTOCOL_VERSION,
        "plugin_id": PLUGIN_ID,
        "result_schema_version": RESULT_SCHEMA_VERSION,
        "results": [
            {"id": "attempt", "value": game.state(), "label": "Scripted attempt"},
            {"id": "params", "value": {**DEFAULT_PARAMS, **(payload.get("params") or {})},
             "label": "Game/track"},
        ],
    }


def main(argv: Optional[List[str]] = None) -> int:
    parser = argparse.ArgumentParser(
        description="Corner timing mini-game (brake, turn, power - one button)."
    )
    parser.add_argument("--scripted", metavar="KEY=VALUE,...", nargs="?",
                        const="", default=None,
                        help="run a scripted attempt (direction, brake_offset, "
                             "turn_offset, power_offset) and print the result")
    parser.add_argument("--json", action="store_true",
                        help="read one plugin-protocol JSON request on stdin, write JSON response")
    parser.add_argument("--scenario", action="store_true",
                        help="print the game/vehicle parameters as JSON and exit")
    parser.add_argument("--html", action="store_true",
                        help="generate the GUI page with the scenario embedded")
    parser.add_argument("--output", default=None,
                        help="write the GUI page to this file instead of stdout")
    parser.add_argument("--open", action="store_true",
                        help="open the generated GUI page in the default browser")
    parser.add_argument("-inputlist", "--inputlist", action="store_true",
                        help="print the structured input list understood by the plugin")
    args = parser.parse_args(argv)

    if args.inputlist:
        json.dump({
            "plugin_id": PLUGIN_ID,
            "inputs": [
                {"key": "params", "type": "object", "label": "Game/track overrides", "required": False},
                {"key": "plan", "type": "object",
                 "label": "direction, brake_offset, turn_offset, power_offset", "required": False},
            ],
        }, sys.stdout)
        sys.stdout.write("\n")
        return 0

    if args.scenario:
        json.dump({"car": {**CAR_PARAMS}, "game": {**DEFAULT_PARAMS}}, sys.stdout, indent=2)
        sys.stdout.write("\n")
        return 0

    if args.json:
        try:
            request = json.load(sys.stdin)
        except json.JSONDecodeError as error:
            json.dump({"error": f"bad request: {error}"}, sys.stdout)
            sys.stdout.write("\n")
            return 1
        try:
            json.dump(response_for(request), sys.stdout)
        except (ValueError, TypeError) as error:
            json.dump({"error": str(error)}, sys.stdout)
        sys.stdout.write("\n")
        return 0

    if args.html:
        return write_gui_page(None, Path(args.output) if args.output else None, args.open)

    if args.scripted is not None:
        plan: Dict[str, Any] = {}
        for part in args.scripted.split(","):
            part = part.strip()
            if not part:
                continue
            key, _, value = part.partition("=")
            try:
                plan[key.strip()] = float(value)
            except ValueError:
                parser.error(f"invalid --scripted entry: {part}")
        game = run_scripted(
            direction=int(plan.get("direction", 1)),
            brake_offset=float(plan.get("brake_offset", 0.0)),
            turn_offset=float(plan.get("turn_offset", 0.0)),
            power_offset=float(plan.get("power_offset", 0.0)),
            straight_in=float(plan["straight_in"]) if "straight_in" in plan else 220.0,
            corner_radius=float(plan["corner_radius"]) if "corner_radius" in plan else 60.0,
            corner_deg=float(plan["corner_deg"]) if "corner_deg" in plan else 100.0,
        )
        json.dump(game.state(), sys.stdout, indent=2)
        sys.stdout.write("\n")
        return 0

    parser.print_help()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
