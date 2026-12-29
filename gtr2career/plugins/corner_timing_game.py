#!/usr/bin/env python3
"""Corner timing mini-game: brake, turn, power - three presses, one corner.

A rhythm driving game built on the car-dynamics physics (reuses the
``car_dynamics_sim`` bicycle model). The car blasts down a straight at a
fixed approach speed toward a corner, then another straight of the same
length. Two tuned corners alternate attempt by attempt (the original pinned
righthander and a longer lefthander; both lines come from a physics-based
line formula plus a calibration pass, so further corners slot into the same
pool). The car starts at speed hugging the OUTSIDE of the road (a right
corner means the car starts on the left side). You cannot steer freely; one
button (space / enter) does everything, once per phase:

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
    "car_half_width": 1.47,  # car body half-width (matches the drawn car):
                             # the car is only out of track once no part of
                             # its body is over the asphalt or the kerb
    "car_half_len": 3.22,    # car body half-length (matches the drawn car),
                             # nose to tail around the body centre
    "kerb_width": 1.2,       # kerb ("piano") strip beyond the asphalt edge:
                             # parts of the car on it still count as on track
    "straight_in": None,     # approach straight length (metres); None =
                             # alternate through the corner pool below
    "straight_in_min": 160.0,
    "straight_in_max": 260.0,
    "corner_radius": None,   # corner arc radius (metres)
    "corner_radius_min": 45.0,
    "corner_radius_max": 90.0,
    "corner_deg": None,      # corner angle (degrees)
    "corner_deg_min": 90.0,
    "corner_deg_max": 180.0,
    "corner_dir": 1.0,       # +1 turns right, -1 turns left (used when the
                             # dims are pinned without the corner pool)
    # the two tuned corners the game alternates between: the original pinned
    # righthander and a longer, lefthander (both with precomputed lines)
    "corner_pool": [
        {"straight_in": 220.0, "corner_radius": 60.0, "corner_deg": 100.0,
         "corner_dir": 1.0},
        {"straight_in": 220.0, "corner_radius": 75.0, "corner_deg": 130.0,
         "corner_dir": -1.0},
    ],
    "straight_out": 220.0,   # exit straight length (same as the approach)
    "approach_kmh": 170.0,   # cruise speed on the approach straight
    "start_margin": 1.0,     # car centre starts this far inside the road edge
    "apex_tolerance": 0.8,   # how close the perfect apex must kiss the inside
    "steer_ramp": 30.0,      # steering ramp length in metres (in and out)
    "trail_seconds": 1.2,    # brake fade time after the turn-in press
    "finish_line_dist": 135.0,  # finish line: this far past the arc end, so
                                # the perfect line has long enough straight to
                                # run out to the outside exit kerb (+12) and
                                # straighten before the verdict shows
    "grass_mu": 0.5,         # grip multiplier on grass: 50% less grip
    "grass_rolling": 0.10,   # rolling resistance on grass (asphalt: 0.015)
    "max_duration": 35.0,    # failsafe timeout for one attempt
    "random_examples": True,  # pick one of the 50 tuned examples each try
    # the game mode the plugin instance runs (set by the host before the
    # start; the page shows exactly this one mode). Levels are numbered 0-5:
    # level 0 is the easiest - ten tries on ONE corner, any finish passes,
    # and the game ends once the corner is cleared; level 5 the hardest -
    # one try, within 0.4 s of the machine's best time. "endurance" chains
    # twenty corners with a single try each; "free" is practice.
    "mode": 0,
    "levels": [
        {"level": 0, "cone_dist": 0.3, "tries": 10, "time_diff": None,
         "single": True},
        {"level": 1, "cone_dist": 0.3, "tries": 5, "time_diff": None},
        {"level": 2, "cone_dist": 2.5, "tries": 3, "time_diff": 3.0},
        {"level": 3, "cone_dist": 4.5, "tries": 2, "time_diff": 1.5},
        {"level": 4, "cone_dist": 7.0, "tries": 2, "time_diff": 0.8},
        {"level": 5, "cone_dist": 9.5, "tries": 1, "time_diff": 0.4},
    ],
    # assists are off in the configured game unless the host passes them
    "allow_autopilot": False,
    "allow_debug": False,
    # endurance: one try per corner, twenty corners, going out ends the run
    "endurance": {"name": "ENDURANCE", "corners": 20, "cone_dist": 4.5},
    # exit steering-stop: once the car is effectively on the exit straight,
    # aligned with it and gripping (stable), the wheel stops turning and the
    # car runs straight out; kept steering would arc it off the inside edge
    # of the straight. Only exit oversteer keeps the wheel working (to catch
    # the slide), and the release is eased over a short straight stretch so
    # the car finishes aligning smoothly instead of snapping straight.
    "exit_align_deg": 0.5,   # yaw error to the exit straight that counts as aligned
    "exit_stop_len": 12.0,   # straight-line distance (m) to unwind the wheel
}


PINNED_LINE: Dict[str, Any] = {
    'h': 11.0,
    's_ti': 185.99999999999997,
    's_apex': 272.3598775598299,
    's_steer_peak': 210.18076571675238,
    's_exit': 402.71975511965977,
    'steer_max': 0.0636,
    'steer_ramp': 30.0,
    'unwind_shape': 0.4,
    'unwind_power': 0.6,
    'unwind_end': 458.71975511965977,
    's_finish': 459.7197551196598,
    'brake_dist': 37.28125,
    's_brake': 148.71874999999997,
    'finish_time': 12.65,
    # per-line exit-release tuning: the wheel straightens once the car is
    # aligned to within 0.5 deg and eases out over 12 m (the long release
    # lets this corner ride the outside kerb)
    'exit_align_deg': 0.5,
    'exit_stop_len': 12.0,
}

# the second example corner: a longer, lefthand corner. Its line was
# calibrated with the same structure (formula geometry + per-knob solves);
# the later apex and shorter exit release fit its longer arc.
SECOND_LINE: Dict[str, Any] = {
    'h': 11.0,
    's_ti': 192.0,
    's_apex': 332.3,
    's_steer_peak': 250.9,
    's_exit': 510.2,
    'steer_max': 0.0524,
    'steer_ramp': 30.0,
    'unwind_shape': 0.4,
    'unwind_power': 0.3,
    'unwind_end': 524.2,
    's_finish': 525.2,
    'brake_dist': 32.0,
    's_brake': 160.0,
    'finish_time': 14.72,
    'exit_align_deg': 0.9,
    'exit_stop_len': 8.0,
}

EXAMPLE_CORNERS: List[Dict[str, Any]] = [
    {'straight_in': 170.4, 'corner_radius': 48.5, 'corner_deg': 152.2, 'corner_dir': -1, 'line': {'h': 11.0, 's_ti': 139.1935, 's_apex': 270.6851, 's_steer_peak': 208.0425, 's_exit': 385.7138, 'steer_max': 0.107031, 'steer_ramp': 30.0, 'unwind_shape': 0.4, 'unwind_power': 0.7124999999999999, 'unwind_end': 433.235, 's_finish': 434.235, 'brake_dist': 40.9497, 's_brake': 98.2438, 'finish_time': 13.1, 'exit_align_deg': 0.9, 'exit_stop_len': 5.0, 'steer_hold': 0.0}},
    {'straight_in': 177.8, 'corner_radius': 64.1, 'corner_deg': 148.2, 'corner_dir': -1, 'line': {'h': 11.0, 's_ti': 150.336, 's_apex': 303.3214, 's_steer_peak': 227.5834, 's_exit': 462.1037, 'steer_max': 0.066816, 'steer_ramp': 30.0, 'unwind_shape': 0.4, 'unwind_power': 0.440625, 'unwind_end': 477.5996, 's_finish': 478.5996, 'brake_dist': 36.0388, 's_brake': 114.2972, 'finish_time': 14.15, 'exit_align_deg': 0.9, 'exit_stop_len': 5.0, 'steer_hold': 0.0}},
    {'straight_in': 173.8, 'corner_radius': 49.5, 'corner_deg': 108.1, 'corner_dir': -1, 'line': {'h': 11.0, 's_ti': 137.3687, 's_apex': 224.5304, 's_steer_peak': 165.0687, 's_exit': 330.2169, 'steer_max': 0.071064, 'steer_ramp': 30.0, 'unwind_shape': 0.4, 'unwind_power': 0.53125, 'unwind_end': 401.1917, 's_finish': 402.1917, 'brake_dist': 40.6349, 's_brake': 96.7338, 'finish_time': 11.666667, 'exit_align_deg': 0.9, 'exit_stop_len': 5.0, 'steer_hold': 0.0}},
    {'straight_in': 193.5, 'corner_radius': 63.5, 'corner_deg': 145.0, 'corner_dir': 1, 'line': {'h': 11.0, 's_ti': 165.892, 's_apex': 312.4189, 's_steer_peak': 237.6902, 's_exit': 468.8558, 'steer_max': 0.067949, 'steer_ramp': 30.0, 'unwind_shape': 0.4, 'unwind_power': 0.440625, 'unwind_end': 488.2012, 's_finish': 489.2012, 'brake_dist': 36.2276, 's_brake': 129.6644, 'finish_time': 14.3, 'exit_align_deg': 0.9, 'exit_stop_len': 5.0, 'steer_hold': 0.0}},
    {'straight_in': 214.7, 'corner_radius': 80.8, 'corner_deg': 111.2, 'corner_dir': 1, 'line': {'h': 11.0, 's_ti': 187.1028, 's_apex': 302.4758, 's_steer_peak': 225.4374, 's_exit': 487.9849, 'steer_max': 0.051877, 'steer_ramp': 30.0, 'unwind_shape': 0.4, 'unwind_power': 0.440625, 'unwind_end': 505.5171, 's_finish': 506.5171, 'brake_dist': 30.7815, 's_brake': 156.3212, 'finish_time': 13.85, 'exit_align_deg': 0.9, 'exit_stop_len': 5.0, 'steer_hold': 0.0}},
    {'straight_in': 242.3, 'corner_radius': 81.9, 'corner_deg': 118.0, 'corner_dir': 1, 'line': {'h': 11.0, 's_ti': 215.0132, 's_apex': 342.8286, 's_steer_peak': 261.538, 's_exit': 536.4876, 'steer_max': 0.050886, 'steer_ramp': 30.0, 'unwind_shape': 0.4, 'unwind_power': 0.37265624999999997, 'unwind_end': 547.4876, 's_finish': 548.4876, 'brake_dist': 30.4352, 's_brake': 184.578, 'finish_time': 14.9, 'exit_align_deg': 0.9, 'exit_stop_len': 5.0, 'steer_hold': 0.0}},
    {'straight_in': 209.4, 'corner_radius': 89.4, 'corner_deg': 137.0, 'corner_dir': -1, 'line': {'h': 11.0, 's_ti': 188.0055, 's_apex': 358.4651, 's_steer_peak': 265.1669, 's_exit': 584.1334, 'steer_max': 0.049045, 'steer_ramp': 30.0, 'unwind_shape': 0.4, 'unwind_power': 0.39531249999999996, 'unwind_end': 595.1334, 's_finish': 596.1334, 'brake_dist': 28.0742, 's_brake': 159.9313, 'finish_time': 16.6, 'exit_align_deg': 0.9, 'exit_stop_len': 5.0, 'steer_hold': 0.0}},
    {'straight_in': 173.0, 'corner_radius': 87.5, 'corner_deg': 134.7, 'corner_dir': -1, 'line': {'h': 11.0, 's_ti': 151.1497, 's_apex': 313.9243, 's_steer_peak': 223.0852, 's_exit': 533.1786, 'steer_max': 0.049753, 'steer_ramp': 30.0, 'unwind_shape': 0.4, 'unwind_power': 0.39531249999999996, 'unwind_end': 544.1786, 's_finish': 545.1786, 'brake_dist': 28.6723, 's_brake': 122.4774, 'finish_time': 15.416667, 'exit_align_deg': 0.9, 'exit_stop_len': 5.0, 'steer_hold': 0.0}},
    {'straight_in': 241.4, 'corner_radius': 55.8, 'corner_deg': 122.1, 'corner_dir': 1, 'line': {'h': 11.0, 's_ti': 206.7468, 's_apex': 314.872, 's_steer_peak': 248.1732, 's_exit': 442.9118, 'steer_max': 0.065117, 'steer_ramp': 30.0, 'unwind_shape': 0.4, 'unwind_power': 0.37265624999999997, 'unwind_end': 494.3124, 's_finish': 495.3124, 'brake_dist': 38.6516, 's_brake': 168.0952, 'finish_time': 13.916667, 'exit_align_deg': 0.9, 'exit_stop_len': 5.0, 'steer_hold': 0.0}},
    {'straight_in': 207.6, 'corner_radius': 54.5, 'corner_deg': 139.6, 'corner_dir': -1, 'line': {'h': 11.0, 's_ti': 177.8329, 's_apex': 302.0389, 's_steer_peak': 235.5639, 's_exit': 432.1338, 'steer_max': 0.086641, 'steer_ramp': 30.0, 'unwind_shape': 0.4, 'unwind_power': 0.621875, 'unwind_end': 474.3881, 's_finish': 475.3881, 'brake_dist': 39.0609, 's_brake': 138.772, 'finish_time': 13.8, 'exit_align_deg': 0.9, 'exit_stop_len': 5.0, 'steer_hold': 0.0}},
    {'straight_in': 193.7, 'corner_radius': 53.3, 'corner_deg': 99.2, 'corner_dir': -1, 'line': {'h': 11.0, 's_ti': 158.3412, 's_apex': 239.8409, 's_steer_peak': 181.1611, 's_exit': 349.4105, 'steer_max': 0.069648, 'steer_ramp': 30.0, 'unwind_shape': 0.4, 'unwind_power': 0.64453125, 'unwind_end': 419.9818, 's_finish': 420.9818, 'brake_dist': 39.4387, 's_brake': 118.9026, 'finish_time': 11.833333, 'exit_align_deg': 0.9, 'exit_stop_len': 5.0, 'steer_hold': 0.0}},
    {'straight_in': 217.0, 'corner_radius': 78.1, 'corner_deg': 146.1, 'corner_dir': -1, 'line': {'h': 11.0, 's_ti': 192.8946, 's_apex': 365.5388, 's_steer_peak': 278.3765, 's_exit': 563.3182, 'steer_max': 0.052302, 'steer_ramp': 30.0, 'unwind_shape': 0.4, 'unwind_power': 0.35283203124999996, 'unwind_end': 574.3182, 's_finish': 575.3182, 'brake_dist': 31.6315, 's_brake': 161.2631, 'finish_time': 16.45, 'exit_align_deg': 0.9, 'exit_stop_len': 5.0, 'steer_hold': 0.0}},
    {'straight_in': 187.4, 'corner_radius': 86.2, 'corner_deg': 94.0, 'corner_dir': -1, 'line': {'h': 11.0, 's_ti': 156.6337, 's_apex': 258.1103, 's_steer_peak': 185.0471, 's_exit': 434.8039, 'steer_max': 0.04947, 'steer_ramp': 30.0, 'unwind_shape': 0.4, 'unwind_power': 0.53125, 'unwind_end': 462.8205, 's_finish': 463.8205, 'brake_dist': 29.0816, 's_brake': 127.5521, 'finish_time': 12.45, 'exit_align_deg': 0.9, 'exit_stop_len': 5.0, 'steer_hold': 0.0}},
    {'straight_in': 193.6, 'corner_radius': 61.4, 'corner_deg': 100.9, 'corner_dir': -1, 'line': {'h': 11.0, 's_ti': 160.5273, 's_apex': 248.1829, 's_steer_peak': 185.439, 's_exit': 378.368, 'steer_max': 0.062002, 'steer_ramp': 30.0, 'unwind_shape': 0.4, 'unwind_power': 0.53125, 'unwind_end': 435.7277, 's_finish': 436.7277, 'brake_dist': 36.8887, 's_brake': 123.6386, 'finish_time': 12.15, 'exit_align_deg': 0.9, 'exit_stop_len': 5.0, 'steer_hold': 0.0}},
    {'straight_in': 233.8, 'corner_radius': 73.5, 'corner_deg': 116.2, 'corner_dir': 1, 'line': {'h': 11.0, 's_ti': 204.1424, 's_apex': 321.2107, 's_steer_peak': 245.7719, 's_exit': 491.9838, 'steer_max': 0.053364, 'steer_ramp': 30.0, 'unwind_shape': 0.4, 'unwind_power': 0.37265624999999997, 'unwind_end': 516.8633, 's_finish': 517.8633, 'brake_dist': 33.0796, 's_brake': 171.0628, 'finish_time': 14.216667, 'exit_align_deg': 0.9, 'exit_stop_len': 5.0, 'steer_hold': 0.0}},
    {'straight_in': 186.8, 'corner_radius': 62.5, 'corner_deg': 126.4, 'corner_dir': -1, 'line': {'h': 11.0, 's_ti': 158.9521, 's_apex': 275.1542, 's_steer_peak': 205.8048, 's_exit': 422.753, 'steer_max': 0.070215, 'steer_ramp': 30.0, 'unwind_shape': 0.4, 'unwind_power': 0.53125, 'unwind_end': 458.681, 's_finish': 459.681, 'brake_dist': 36.5425, 's_brake': 122.4097, 'finish_time': 13.233333, 'exit_align_deg': 0.9, 'exit_stop_len': 5.0, 'steer_hold': 0.0}},
    {'straight_in': 207.8, 'corner_radius': 82.0, 'corner_deg': 137.0, 'corner_dir': -1, 'line': {'h': 11.0, 's_ti': 184.6302, 's_apex': 344.5263, 's_steer_peak': 257.0099, 's_exit': 549.7992, 'steer_max': 0.051594, 'steer_ramp': 30.0, 'unwind_shape': 0.4, 'unwind_power': 0.37265624999999997, 'unwind_end': 560.7992, 's_finish': 561.7992, 'brake_dist': 30.4038, 's_brake': 154.2265, 'finish_time': 15.85, 'exit_align_deg': 0.9, 'exit_stop_len': 5.0, 'steer_hold': 0.0}},
    {'straight_in': 188.2, 'corner_radius': 89.0, 'corner_deg': 100.8, 'corner_dir': -1, 'line': {'h': 11.0, 's_ti': 162.9171, 's_apex': 267.1566, 's_steer_peak': 192.4933, 's_exit': 462.6143, 'steer_max': 0.050532, 'steer_ramp': 30.0, 'unwind_shape': 0.4, 'unwind_power': 0.53125, 'unwind_end': 478.777, 's_finish': 479.777, 'brake_dist': 28.2001, 's_brake': 134.717, 'finish_time': 12.916667, 'exit_align_deg': 0.9, 'exit_stop_len': 5.0, 'steer_hold': 0.0}},
    {'straight_in': 232.7, 'corner_radius': 86.6, 'corner_deg': 147.4, 'corner_dir': 1, 'line': {'h': 11.0, 's_ti': 210.6338, 's_apex': 400.4152, 's_steer_peak': 305.7522, 's_exit': 622.5541, 'steer_max': 0.049187, 'steer_ramp': 30.0, 'unwind_shape': 0.4, 'unwind_power': 0.37265624999999997, 'unwind_end': 633.5541, 's_finish': 634.5541, 'brake_dist': 28.9557, 's_brake': 181.6781, 'finish_time': 17.8, 'exit_align_deg': 0.9, 'exit_stop_len': 5.0, 'steer_hold': 0.0}},
    {'straight_in': 182.9, 'corner_radius': 76.0, 'corner_deg': 120.3, 'corner_dir': 1, 'line': {'h': 11.0, 's_ti': 153.948, 's_apex': 279.9623, 's_steer_peak': 201.1698, 's_exit': 459.9043, 'steer_max': 0.052302, 'steer_ramp': 30.0, 'unwind_shape': 0.4, 'unwind_power': 0.35283203124999996, 'unwind_end': 476.472, 's_finish': 477.472, 'brake_dist': 32.2926, 's_brake': 121.6554, 'finish_time': 13.483333, 'exit_align_deg': 0.9, 'exit_stop_len': 5.0, 'steer_hold': 0.0}},
    {'straight_in': 214.4, 'corner_radius': 52.4, 'corner_deg': 119.0, 'corner_dir': -1, 'line': {'h': 11.0, 's_ti': 178.7872, 's_apex': 279.8442, 's_steer_peak': 216.0435, 's_exit': 397.7317, 'steer_max': 0.069365, 'steer_ramp': 30.0, 'unwind_shape': 0.4, 'unwind_power': 0.39531249999999996, 'unwind_end': 457.2318, 's_finish': 458.2318, 'brake_dist': 39.722, 's_brake': 139.0652, 'finish_time': 13.033333, 'exit_align_deg': 0.9, 'exit_stop_len': 5.0, 'steer_hold': 0.0}},
    {'straight_in': 231.4, 'corner_radius': 57.3, 'corner_deg': 106.1, 'corner_dir': 1, 'line': {'h': 11.0, 's_ti': 197.1702, 's_apex': 287.9059, 's_steer_peak': 225.1591, 's_exit': 411.6444, 'steer_max': 0.064834, 'steer_ramp': 30.0, 'unwind_shape': 0.4, 'unwind_power': 0.53125, 'unwind_end': 471.5078, 's_finish': 472.5078, 'brake_dist': 38.1794, 's_brake': 158.9907, 'finish_time': 13.033333, 'exit_align_deg': 0.9, 'exit_stop_len': 5.0, 'steer_hold': 0.0}},
    {'straight_in': 238.7, 'corner_radius': 51.5, 'corner_deg': 110.1, 'corner_dir': 1, 'line': {'h': 11.0, 's_ti': 202.8332, 's_apex': 293.5122, 's_steer_peak': 232.4973, 's_exit': 405.1208, 'steer_max': 0.069648, 'steer_ramp': 30.0, 'unwind_shape': 0.4, 'unwind_power': 0.4859375, 'unwind_end': 471.6628, 's_finish': 472.6628, 'brake_dist': 40.0053, 's_brake': 162.8279, 'finish_time': 13.2, 'exit_align_deg': 0.9, 'exit_stop_len': 5.0, 'steer_hold': 0.0}},
    {'straight_in': 162.3, 'corner_radius': 52.3, 'corner_deg': 90.6, 'corner_dir': -1, 'line': {'h': 11.0, 's_ti': 120.2436, 's_apex': 203.6502, 's_steer_peak': 143.5974, 's_exit': 301.586, 'steer_max': 0.056055, 'steer_ramp': 30.0, 'unwind_shape': 0.4, 'unwind_power': 0.440625, 'unwind_end': 379.0003, 's_finish': 380.0003, 'brake_dist': 39.7535, 's_brake': 80.4901, 'finish_time': 10.883333, 'exit_align_deg': 0.9, 'exit_stop_len': 5.0, 'steer_hold': 0.0}},
    {'straight_in': 239.3, 'corner_radius': 73.1, 'corner_deg': 127.5, 'corner_dir': 1, 'line': {'h': 11.0, 's_ti': 213.9951, 's_apex': 344.4927, 's_steer_peak': 267.2816, 's_exit': 520.9444, 'steer_max': 0.056621, 'steer_ramp': 30.0, 'unwind_shape': 0.4, 'unwind_power': 0.39531249999999996, 'unwind_end': 535.969, 's_finish': 536.969, 'brake_dist': 33.2055, 's_brake': 180.7896, 'finish_time': 14.933333, 'exit_align_deg': 0.9, 'exit_stop_len': 5.0, 'steer_hold': 0.0}},
    {'straight_in': 257.1, 'corner_radius': 77.5, 'corner_deg': 117.8, 'corner_dir': 1, 'line': {'h': 11.0, 's_ti': 228.5714, 's_apex': 351.8966, 's_steer_peak': 273.3466, 's_exit': 534.0532, 'steer_max': 0.052231, 'steer_ramp': 30.0, 'unwind_shape': 0.4, 'unwind_power': 0.37265624999999997, 'unwind_end': 550.4398, 's_finish': 551.4398, 'brake_dist': 31.8204, 's_brake': 196.751, 'finish_time': 15.0, 'exit_align_deg': 0.9, 'exit_stop_len': 5.0, 'steer_hold': 0.0}},
    {'straight_in': 242.5, 'corner_radius': 62.8, 'corner_deg': 100.6, 'corner_dir': 1, 'line': {'h': 11.0, 's_ti': 209.8225, 's_apex': 297.985, 's_steer_peak': 234.7548, 's_exit': 431.2662, 'steer_max': 0.061719, 'steer_ramp': 30.0, 'unwind_shape': 0.4, 'unwind_power': 0.55390625, 'unwind_end': 486.7643, 's_finish': 487.7643, 'brake_dist': 36.448, 's_brake': 173.3745, 'finish_time': 13.233333, 'exit_align_deg': 0.9, 'exit_stop_len': 5.0, 'steer_hold': 0.0}},
    {'straight_in': 210.5, 'corner_radius': 81.7, 'corner_deg': 154.0, 'corner_dir': 1, 'line': {'h': 11.0, 's_ti': 187.2583, 's_apex': 383.5399, 's_steer_peak': 291.6801, 's_exit': 593.4453, 'steer_max': 0.050709, 'steer_ramp': 30.0, 'unwind_shape': 0.4, 'unwind_power': 0.361328125, 'unwind_end': 604.4453, 's_finish': 605.4453, 'brake_dist': 30.4982, 's_brake': 156.7601, 'finish_time': 17.366667, 'exit_align_deg': 0.9, 'exit_stop_len': 5.0, 'steer_hold': 0.0}},
    {'straight_in': 171.0, 'corner_radius': 67.6, 'corner_deg': 132.8, 'corner_dir': -1, 'line': {'h': 11.0, 's_ti': 144.3756, 's_apex': 276.7506, 's_steer_peak': 201.7028, 's_exit': 440.7684, 'steer_max': 0.063418, 'steer_ramp': 30.0, 'unwind_shape': 0.4, 'unwind_power': 0.440625, 'unwind_end': 461.6831, 's_finish': 462.6831, 'brake_dist': 34.937, 's_brake': 109.4387, 'finish_time': 13.45, 'exit_align_deg': 0.9, 'exit_stop_len': 5.0, 'steer_hold': 0.0}},
    {'straight_in': 251.1, 'corner_radius': 84.2, 'corner_deg': 91.7, 'corner_dir': -1, 'line': {'h': 11.0, 's_ti': 219.6676, 's_apex': 318.4797, 's_steer_peak': 247.335, 's_exit': 486.5287, 'steer_max': 0.050178, 'steer_ramp': 30.0, 'unwind_shape': 0.4, 'unwind_power': 0.53125, 'unwind_end': 519.8593, 's_finish': 520.8593, 'brake_dist': 29.7112, 's_brake': 189.9564, 'finish_time': 13.65, 'exit_align_deg': 0.9, 'exit_stop_len': 5.0, 'steer_hold': 0.0}},
    {'straight_in': 180.8, 'corner_radius': 50.1, 'corner_deg': 120.2, 'corner_dir': -1, 'line': {'h': 11.0, 's_ti': 144.538, 's_apex': 244.6753, 's_steer_peak': 182.0161, 's_exit': 357.0539, 'steer_max': 0.07248, 'steer_ramp': 30.0, 'unwind_shape': 0.4, 'unwind_power': 0.440625, 'unwind_end': 419.9041, 's_finish': 420.9041, 'brake_dist': 40.446, 's_brake': 104.092, 'finish_time': 12.283333, 'exit_align_deg': 0.9, 'exit_stop_len': 5.0, 'steer_hold': 0.0}},
    {'straight_in': 170.2, 'corner_radius': 63.5, 'corner_deg': 99.2, 'corner_dir': 1, 'line': {'h': 11.0, 's_ti': 137.72, 's_apex': 225.1709, 's_steer_peak': 162.2063, 's_exit': 358.5813, 'steer_max': 0.060869, 'steer_ramp': 30.0, 'unwind_shape': 0.4, 'unwind_power': 0.55390625, 'unwind_end': 414.1418, 's_finish': 415.1418, 'brake_dist': 36.2276, 's_brake': 101.4924, 'finish_time': 11.683333, 'exit_align_deg': 0.9, 'exit_stop_len': 5.0, 'steer_hold': 0.0}},
    {'straight_in': 221.7, 'corner_radius': 67.2, 'corner_deg': 148.0, 'corner_dir': 1, 'line': {'h': 11.0, 's_ti': 194.9797, 's_apex': 352.9291, 's_steer_peak': 274.5862, 's_exit': 520.434, 'steer_max': 0.061152, 'steer_ramp': 30.0, 'unwind_shape': 0.4, 'unwind_power': 0.37265624999999997, 'unwind_end': 531.434, 's_finish': 532.434, 'brake_dist': 35.0629, 's_brake': 159.9168, 'finish_time': 15.333333, 'exit_align_deg': 0.9, 'exit_stop_len': 5.0, 'steer_hold': 0.0}},
    {'straight_in': 256.8, 'corner_radius': 89.6, 'corner_deg': 106.0, 'corner_dir': 1, 'line': {'h': 11.0, 's_ti': 231.6865, 's_apex': 344.9867, 's_steer_peak': 266.5829, 's_exit': 547.4242, 'steer_max': 0.050249, 'steer_ramp': 30.0, 'unwind_shape': 0.4, 'unwind_power': 0.4859375, 'unwind_end': 558.4242, 's_finish': 559.4242, 'brake_dist': 28.0113, 's_brake': 203.6752, 'finish_time': 14.783333, 'exit_align_deg': 0.9, 'exit_stop_len': 5.0, 'steer_hold': 0.0}},
    {'straight_in': 228.6, 'corner_radius': 83.3, 'corner_deg': 102.1, 'corner_dir': -1, 'line': {'h': 11.0, 's_ti': 201.7084, 's_apex': 304.482, 's_steer_peak': 231.4922, 's_exit': 487.7624, 'steer_max': 0.051948, 'steer_ramp': 30.0, 'unwind_shape': 0.4, 'unwind_power': 0.53125, 'unwind_end': 511.039, 's_finish': 512.039, 'brake_dist': 29.9945, 's_brake': 171.7138, 'finish_time': 13.666667, 'exit_align_deg': 0.9, 'exit_stop_len': 5.0, 'steer_hold': 0.0}},
    {'straight_in': 167.6, 'corner_radius': 53.8, 'corner_deg': 94.7, 'corner_dir': -1, 'line': {'h': 11.0, 's_ti': 126.0431, 's_apex': 212.061, 's_steer_peak': 150.1282, 's_exit': 317.7758, 'steer_max': 0.056338, 'steer_ramp': 30.0, 'unwind_shape': 0.4, 'unwind_power': 0.440625, 'unwind_end': 390.5221, 's_finish': 391.5221, 'brake_dist': 39.2813, 's_brake': 86.7619, 'finish_time': 11.2, 'exit_align_deg': 0.9, 'exit_stop_len': 5.0, 'steer_hold': 0.0}},
    {'straight_in': 203.8, 'corner_radius': 82.6, 'corner_deg': 91.7, 'corner_dir': 1, 'line': {'h': 11.0, 's_ti': 171.8347, 's_apex': 269.8993, 's_steer_peak': 199.2928, 's_exit': 434.4913, 'steer_max': 0.050391, 'steer_ramp': 30.0, 'unwind_shape': 0.4, 'unwind_power': 0.53125, 'unwind_end': 469.9986, 's_finish': 470.9986, 'brake_dist': 30.2149, 's_brake': 141.6199, 'finish_time': 12.616667, 'exit_align_deg': 0.9, 'exit_stop_len': 5.0, 'steer_hold': 0.0}},
    {'straight_in': 215.5, 'corner_radius': 59.5, 'corner_deg': 103.0, 'corner_dir': -1, 'line': {'h': 11.0, 's_ti': 181.8911, 's_apex': 270.6927, 's_steer_peak': 207.9987, 's_exit': 397.7947, 'steer_max': 0.063701, 'steer_ramp': 30.0, 'unwind_shape': 0.4, 'unwind_power': 0.53125, 'unwind_end': 456.4625, 's_finish': 457.4625, 'brake_dist': 37.4869, 's_brake': 144.4042, 'finish_time': 12.666667, 'exit_align_deg': 0.9, 'exit_stop_len': 5.0, 'steer_hold': 0.0}},
    {'straight_in': 216.9, 'corner_radius': 56.0, 'corner_deg': 146.9, 'corner_dir': -1, 'line': {'h': 11.0, 's_ti': 187.4928, 's_apex': 324.6025, 's_steer_peak': 255.8922, 's_exit': 460.29, 'steer_max': 0.083242, 'steer_ramp': 30.0, 'unwind_shape': 0.4, 'unwind_power': 0.5765625, 'unwind_end': 494.4778, 's_finish': 495.4778, 'brake_dist': 38.5887, 's_brake': 148.9041, 'finish_time': 14.383333, 'exit_align_deg': 0.9, 'exit_stop_len': 5.0, 'steer_hold': 0.0}},
    {'straight_in': 170.1, 'corner_radius': 64.9, 'corner_deg': 145.6, 'corner_dir': 1, 'line': {'h': 11.0, 's_ti': 142.8279, 's_apex': 292.6714, 's_steer_peak': 216.6708, 's_exit': 453.1769, 'steer_max': 0.065684, 'steer_ramp': 30.0, 'unwind_shape': 0.4, 'unwind_power': 0.440625, 'unwind_end': 469.0238, 's_finish': 470.0238, 'brake_dist': 35.7869, 's_brake': 107.041, 'finish_time': 13.916667, 'exit_align_deg': 0.9, 'exit_stop_len': 5.0, 'steer_hold': 0.0}},
    {'straight_in': 186.3, 'corner_radius': 82.2, 'corner_deg': 148.7, 'corner_dir': -1, 'line': {'h': 11.0, 's_ti': 163.1782, 's_apex': 348.377, 's_steer_peak': 257.1234, 's_exit': 558.4667, 'steer_max': 0.050532, 'steer_ramp': 30.0, 'unwind_shape': 0.4, 'unwind_power': 0.3556640625, 'unwind_end': 569.4667, 's_finish': 570.4667, 'brake_dist': 30.3408, 's_brake': 132.8374, 'finish_time': 16.45, 'exit_align_deg': 0.9, 'exit_stop_len': 5.0, 'steer_hold': 0.0}},
    {'straight_in': 190.7, 'corner_radius': 77.6, 'corner_deg': 93.9, 'corner_dir': 1, 'line': {'h': 11.0, 's_ti': 157.0695, 's_apex': 254.2879, 's_steer_peak': 184.2907, 's_exit': 411.7664, 'steer_max': 0.051382, 'steer_ramp': 30.0, 'unwind_shape': 0.4, 'unwind_power': 0.4859375, 'unwind_end': 451.8759, 's_finish': 452.8759, 'brake_dist': 31.7889, 's_brake': 125.2806, 'finish_time': 12.283333, 'exit_align_deg': 0.9, 'exit_stop_len': 5.0, 'steer_hold': 0.0}},
    {'straight_in': 251.2, 'corner_radius': 79.9, 'corner_deg': 91.2, 'corner_dir': 1, 'line': {'h': 11.0, 's_ti': 218.3355, 's_apex': 314.79, 's_steer_peak': 245.3428, 's_exit': 472.6827, 'steer_max': 0.051099, 'steer_ramp': 30.0, 'unwind_shape': 0.4, 'unwind_power': 0.53125, 'unwind_end': 512.38, 's_finish': 513.38, 'brake_dist': 31.0649, 's_brake': 187.2707, 'finish_time': 13.533333, 'exit_align_deg': 0.9, 'exit_stop_len': 5.0, 'steer_hold': 0.0}},
    {'straight_in': 215.8, 'corner_radius': 49.7, 'corner_deg': 150.7, 'corner_dir': 1, 'line': {'h': 11.0, 's_ti': 184.8814, 's_apex': 316.5078, 's_steer_peak': 252.8796, 's_exit': 434.8308, 'steer_max': 0.103633, 'steer_ramp': 30.0, 'unwind_shape': 0.4, 'unwind_power': 0.7124999999999999, 'unwind_end': 480.5215, 's_finish': 481.5215, 'brake_dist': 40.572, 's_brake': 144.3094, 'finish_time': 14.083333, 'exit_align_deg': 0.9, 'exit_stop_len': 5.0, 'steer_hold': 0.0}},
    {'straight_in': 192.4, 'corner_radius': 84.7, 'corner_deg': 151.7, 'corner_dir': -1, 'line': {'h': 11.0, 's_ti': 169.878, 's_apex': 366.3638, 's_steer_peak': 272.2995, 's_exit': 584.3205, 'steer_max': 0.04947, 'steer_ramp': 30.0, 'unwind_shape': 0.4, 'unwind_power': 0.361328125, 'unwind_end': 595.3205, 's_finish': 596.3205, 'brake_dist': 29.5538, 's_brake': 140.3242, 'finish_time': 17.116667, 'exit_align_deg': 0.9, 'exit_stop_len': 5.0, 'steer_hold': 0.0}},
    {'straight_in': 182.1, 'corner_radius': 89.4, 'corner_deg': 104.3, 'corner_dir': 1, 'line': {'h': 11.0, 's_ti': 156.93, 's_apex': 267.2031, 's_steer_peak': 190.0193, 's_exit': 467.3897, 'steer_max': 0.050461, 'steer_ramp': 30.0, 'unwind_shape': 0.4, 'unwind_power': 0.4859375, 'unwind_end': 478.8418, 's_finish': 479.8418, 'brake_dist': 28.0742, 's_brake': 128.8558, 'finish_time': 13.033333, 'exit_align_deg': 0.9, 'exit_stop_len': 5.0, 'steer_hold': 0.0}},
    {'straight_in': 256.1, 'corner_radius': 52.4, 'corner_deg': 123.7, 'corner_dir': 1, 'line': {'h': 11.0, 's_ti': 220.4872, 's_apex': 326.9647, 's_steer_peak': 262.0773, 's_exit': 446.6725, 'steer_max': 0.069648, 'steer_ramp': 30.0, 'unwind_shape': 0.4, 'unwind_power': 0.39531249999999996, 'unwind_end': 503.2301, 's_finish': 504.2301, 'brake_dist': 39.722, 's_brake': 180.7652, 'finish_time': 14.116667, 'exit_align_deg': 0.9, 'exit_stop_len': 5.0, 'steer_hold': 0.0}},
    {'straight_in': 187.6, 'corner_radius': 80.4, 'corner_deg': 104.1, 'corner_dir': -1, 'line': {'h': 11.0, 's_ti': 159.8899, 's_apex': 263.8331, 's_steer_peak': 190.9828, 's_exit': 442.0915, 'steer_max': 0.052585, 'steer_ramp': 30.0, 'unwind_shape': 0.4, 'unwind_power': 0.4859375, 'unwind_end': 467.6778, 's_finish': 468.6778, 'brake_dist': 30.9075, 's_brake': 128.9824, 'finish_time': 12.833333, 'exit_align_deg': 0.9, 'exit_stop_len': 5.0, 'steer_hold': 0.0}},
    {'straight_in': 243.2, 'corner_radius': 50.4, 'corner_deg': 101.5, 'corner_dir': 1, 'line': {'h': 11.0, 's_ti': 207.0227, 's_apex': 288.5563, 's_steer_peak': 230.4229, 's_exit': 393.0165, 'steer_max': 0.069648, 'steer_ramp': 30.0, 'unwind_shape': 0.4, 'unwind_power': 0.5765625, 'unwind_end': 466.4841, 's_finish': 467.4841, 'brake_dist': 40.3516, 's_brake': 166.6711, 'finish_time': 12.9, 'exit_align_deg': 0.9, 'exit_stop_len': 5.0, 'steer_hold': 0.0}},
    {'straight_in': 191.9, 'corner_radius': 66.0, 'corner_deg': 99.1, 'corner_dir': 1, 'line': {'h': 11.0, 's_ti': 160.1256, 's_apex': 248.9775, 's_steer_peak': 185.0042, 's_exit': 388.0909, 'steer_max': 0.059453, 'steer_ramp': 30.0, 'unwind_shape': 0.4, 'unwind_power': 0.55390625, 'unwind_end': 440.055, 's_finish': 441.055, 'brake_dist': 35.4406, 's_brake': 124.685, 'finish_time': 12.2, 'exit_align_deg': 0.9, 'exit_stop_len': 5.0, 'steer_hold': 0.0}},
]


_PRECOMPUTED_CAR_PARAMS = dict(CAR_PARAMS)
_PRECOMPUTED_PARAM_KEYS = (
    "road_width", "car_half_width", "car_half_len", "approach_kmh",
    "start_margin", "apex_tolerance", "steer_ramp", "trail_seconds",
    "finish_line_dist", "grass_mu", "grass_rolling", "max_duration",
    "straight_out", "exit_align_deg", "exit_stop_len", "kerb_width",
)
_PRECOMPUTED_LINES: Dict[Tuple[int, float, float, float], Dict[str, Any]] = {}
for _example in EXAMPLE_CORNERS:
    _PRECOMPUTED_LINES[(
        int(_example["corner_dir"]),
        round(float(_example["straight_in"]), 4),
        round(float(_example["corner_radius"]), 4),
        round(float(_example["corner_deg"]), 4),
    )] = _example["line"]
for _pinned_dir in (-1, 1):
    _PRECOMPUTED_LINES[(_pinned_dir, 220.0, 60.0, 100.0)] = PINNED_LINE
for _second_dir in (-1, 1):
    _PRECOMPUTED_LINES[(_second_dir, 220.0, 75.0, 130.0)] = SECOND_LINE

# the playable corner pool: the two hand-tuned corners first, then the 50
# batch-calibrated examples - every one of them has a verified perfect line
DEFAULT_PARAMS["corner_pool"] = (
    [
        {"straight_in": 220.0, "corner_radius": 60.0, "corner_deg": 100.0,
         "corner_dir": 1.0},
        {"straight_in": 220.0, "corner_radius": 75.0, "corner_deg": 130.0,
         "corner_dir": -1.0},
    ]
    + [{"straight_in": float(e["straight_in"]),
        "corner_radius": float(e["corner_radius"]),
        "corner_deg": float(e["corner_deg"]),
        "corner_dir": float(e["corner_dir"])} for e in EXAMPLE_CORNERS]
)


def _precomputed_compatible(p: Dict[str, Any]) -> bool:
    """Whether the precomputed example lines match these game params."""
    if dict(CAR_PARAMS) != _PRECOMPUTED_CAR_PARAMS:
        return False
    return all(p.get(key) == DEFAULT_PARAMS[key]
               for key in _PRECOMPUTED_PARAM_KEYS)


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
        self._pool_idx = 0
        self.reset()

    # ------------------------------------------------------------- setup
    def reset(self, direction: Optional[int] = None,
              advance_pool: bool = False) -> None:
        p = self.params
        pool = p.get("corner_pool")
        if (pool and not p.get("straight_in") and not p.get("corner_radius")
                and not p.get("corner_deg")):
            # alternate through the tuned corner pool: each new attempt shows
            # the next corner in the list, wrapping around
            if advance_pool:
                self._pool_idx += 1
            entry = pool[self._pool_idx % len(pool)]
            d = int(entry["corner_dir"])
            straight_in = float(entry["straight_in"])
            radius = float(entry["corner_radius"])
            deg = float(entry["corner_deg"])
        else:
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
        arc_end = straight_in + arc_len
        # physics-based line geometry that generalises to any corner
        # (direction, radius, angle): the apex speed comes from the grip
        # circle over the apex path radius, the braking/trailing distances
        # from shedding the approach speed down to it, and the slowest point
        # (the power press) drifts past the arc middle on long corners
        apex_tol = float(p["apex_tolerance"])
        r_apex = radius - (h - apex_tol)
        v_apex = math.sqrt(CAR_PARAMS["mu"] * CAR_PARAMS["g"] * r_apex)
        v0 = float(p["approach_kmh"]) / 3.6
        a_eff = 6.1   # effective deceleration including the trail-brake fade
        d_brake = max(30.0, (v0 * v0 - v_apex * v_apex) / (2.0 * a_eff))
        apex_frac = 0.5 + 0.32 * min(1.0, max(0.0, (deg - 100.0)) / 60.0)
        lead = max(10.0, 0.26 * d_brake)
        s_ti = max(straight_in - lead, straight_in * 0.35)
        s_apex = straight_in + apex_frac * arc_len
        s_exit = arc_end + 1.7 * (A / 2.0) * r_apex
        self.line = {
            "h": h,
            "s_ti": s_ti,
            "s_apex": s_apex,
            # steering reaches its peak on the way to the apex, then unwinds
            # all the way out onto the exit straight
            "s_steer_peak": s_ti + (0.28 + 0.875 * (apex_frac - 0.5))
                            * (s_apex - s_ti),
            "s_exit": s_exit,
            "steer_max": 0.06,   # wheel-angle peak (rad), calibrated below
            "steer_ramp": 30.0,  # steering ramp length in metres
            # the steering unwinds past its peak as (1 - u^shape)^power;
            # both the exponent and the peak are calibrated so the car is
            # straight on the exit straight
            "unwind_shape": 0.4,
            "unwind_power": 0.45,
            "unwind_end": s_exit + 12.0,
        }
        # the finish line: down the exit straight, a few car lengths past
        # the old point, so the verdict only appears after a straight run
        self.line["s_finish"] = max(arc_end + float(p["finish_line_dist"]),
                                    s_exit + 12.0)
        self.car = RigidCar({"area_x": -1e5, "area_y": -1e5,
                             "area_w": 2e5, "area_h": 2e5})
        sx, sy = self._line_point(0.0)
        self.car.reset(x=sx, y=sy, yaw=0.0)
        self.car.vx = float(p["approach_kmh"]) / 3.6
        # the perfect timing and steering, calculated in advance.  The
        # pinned road and the generated examples use stored calibrated lines
        # when the rest of the scenario matches; custom roads calibrate live.
        geom_key = (d, round(straight_in, 4), round(radius, 4), round(deg, 4))
        precomputed = (_PRECOMPUTED_LINES.get(geom_key)
                       if _precomputed_compatible(p) else None)
        if precomputed is not None:
            self.line = dict(precomputed)
        else:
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
        """The wheel-angle bump, speed-compensated and anchored to the actual
        turn-in press: the instant the turn button is pressed the wheel jumps
        straight to 10% of full steering lock, then increases smoothly to its
        peak, and unwinds to zero by the exit straight.  Measuring the bump
        from the turn-in press (not from a fixed point on the track) means
        pressing early turns the car early and pressing late turns it late."""
        ti = float(self.turn_in_s)
        peak = float(self.line["s_steer_peak"])
        end = float(self.line["unwind_end"])
        peak_off = max(1e-6, peak - float(self.line["s_ti"]))
        # an optional hold at full peak lock (per-line): tight corners need
        # the wheel held while the car rotates at the grip limit
        hold = max(0.0, float(self.line.get("steer_hold", 0.0)))
        end_off = max(peak_off + hold + 1e-6, end - float(self.line["s_ti"]))
        # a late turn-in shifts the curve later, but the wheel must still be
        # straight before the finish line: compress the unwind tail if needed
        finish_off = float(self.line["s_finish"]) - ti - 1.0
        if finish_off > peak_off + hold:
            end_off = min(end_off, finish_off)
        rel = s - ti
        if rel >= end_off:
            return 0.0
        rel = max(0.0, rel)
        delta_max = float(self.line["steer_max"])
        v = math.hypot(car.vx, car.vy)
        vs = float(CAR_PARAMS["steer_speed"])
        max_steer = float(CAR_PARAMS["max_steer"])
        speed_factor = (1.0 + (v / vs) ** 2) / max_steer
        peak_input = delta_max * speed_factor
        if rel <= peak_off:
            u = max(0.0, min(1.0, rel / peak_off))
            start_lock = 0.10 * max_steer * speed_factor
            base = min(peak_input, start_lock)
            command = base + max(0.0, peak_input - base) * u
        elif rel <= peak_off + hold:
            command = peak_input
        else:
            span = max(1e-6, end_off - peak_off - hold)
            u = max(0.0, min(1.0, (rel - peak_off - hold) / span))
            shape = float(self.line.get("unwind_shape", 1.1))
            power = float(self.line.get("unwind_power", 0.45))
            command = peak_input * max(0.0, 1.0 - u ** shape) ** power
        return self.direction * max(-1.0, min(1.0, command))

    def _calibrate(self) -> None:
        """Calculate the perfect timing and steering for this track.

        The geometry of the line is derived from the corner (radius, angle)
        and the steering peak is an independent point along the road.  The
        calibration then solves three remaining knobs on the exact live code
        path: the steering peak angle (kisses the apex), the unwind exponent
        (zero yaw on the exit straight) and the braking distance (back out to
        the outside edge without leaving the road).  A continuation solver
        with a robust bracketing fallback follows the line as braking moves
        later (smaller brake distance) and keeps the fastest feasible line at
        the lower edge of the first feasible window.  A coarse scan with an
        adaptive midpoint bracket also catches narrow feasible windows.
        """
        p = self.params
        line = self.line
        h = line["h"]
        half = float(p["road_width"]) / 2.0
        target = -(h - float(p["apex_tolerance"]))
        dive_limit = -(h + 0.5)
        kiss_window = 0.45
        exit_margin = h - 2.0
        apex_tol = 0.025
        yaw_tol = 0.12
        cache: Dict[Tuple[float, float, float], Dict[str, Any]] = {}

        def probe_raw(st: float, r: float, bd: float) -> Dict[str, Any]:
            key = (round(st, 6), round(r, 5), round(bd, 4))
            if key in cache:
                return cache[key]
            line["steer_max"] = st
            line["unwind_power"] = r
            self._reset_maneuver(bd)
            deepest, finish_t, survived, exit_off, final_off, _ = (
                self._run_maneuver())
            metrics = getattr(self, "_maneuver_metrics", {}) or {}
            yaw = self.direction * math.degrees(
                wrap_angle(self.car.yaw - self.exit_yaw))
            exit_yaw = metrics.get("exit_yaw")
            if exit_yaw is not None:
                exit_yaw *= self.direction
            arc_min = metrics.get("min_arc_offset")
            if arc_min is None:
                arc_min = deepest
            res = {
                "verdict": self.verdict,
                "finish": finish_t,
                "survived": survived,
                "deep": deepest,
                "arc_min": arc_min,
                "exit": exit_off,
                "final": final_off,
                "exit_yaw": exit_yaw,
                "yaw": yaw,
                "slip": metrics.get("max_slip", 0.0),
                "beta": metrics.get("max_beta", 0.0),
                "grip": metrics.get("max_grip", 0.0),
                "steer": st,
                "r": r,
                "brake_dist": bd,
            }
            cache[key] = res
            return res

        def feasible(res: Dict[str, Any]) -> bool:
            return (
                res["verdict"] == "win"
                and res["finish"] is not None
                and math.isfinite(res["finish"])
                and target - kiss_window <= res["deep"] <= target + kiss_window
                and res["deep"] >= dive_limit
                and res["exit"] is not None
                and exit_margin <= res["exit"] <= half
                and res["final"] is not None
                and exit_margin <= res["final"] <= half
                and abs(res["yaw"]) <= 1.5
                and res["exit_yaw"] is not None
                and abs(res["exit_yaw"]) <= 4.0
                and res["slip"] <= 10.0
                and res["beta"] <= 6.0
                and res["grip"] >= 0.99
            )

        def solve_st_at_r(bd: float, r: float, guess: float = 0.09
                          ) -> Tuple[Optional[float], Dict[str, Any]]:
            st = max(0.018, min(0.32, guess))
            res = probe_raw(st, r, bd)
            f = res["arc_min"] - target
            best = (abs(f), st, res)
            if abs(f) <= apex_tol:
                return st, res
            if f > 0:  # too wide -> more steering
                lo, flo = st, f
                hi = st
                for _ in range(5):
                    hi = min(0.34, hi * 1.4 + 0.004)
                    res = probe_raw(hi, r, bd)
                    f = res["arc_min"] - target
                    if abs(f) < best[0]:
                        best = (abs(f), hi, res)
                    if f <= 0 or hi >= 0.34:
                        break
                    lo, flo = hi, f
                fhi = f
                if f > 0 and hi >= 0.34:
                    return None, res
            else:  # too deep -> less steering
                hi, fhi = st, f
                lo = st
                for _ in range(5):
                    lo = max(0.010, lo * 0.55 - 0.001)
                    res = probe_raw(lo, r, bd)
                    f = res["arc_min"] - target
                    if abs(f) < best[0]:
                        best = (abs(f), lo, res)
                    if f >= 0 or lo <= 0.010:
                        break
                    hi, fhi = lo, f
                flo = f
                if f < 0 and lo <= 0.010:
                    return None, res
            if abs(flo) <= apex_tol:
                return lo, probe_raw(lo, r, bd)
            if abs(fhi) <= apex_tol:
                return hi, probe_raw(hi, r, bd)
            for _ in range(8):
                if flo * fhi < 0 and abs(fhi - flo) > 1e-9:
                    cand = (lo * fhi - hi * flo) / (fhi - flo)
                    if not (lo + 0.12 * (hi - lo) < cand
                            < hi - 0.12 * (hi - lo)):
                        cand = 0.5 * (lo + hi)
                else:
                    cand = 0.5 * (lo + hi)
                res = probe_raw(cand, r, bd)
                f = res["arc_min"] - target
                if abs(f) < best[0]:
                    best = (abs(f), cand, res)
                if abs(f) <= apex_tol:
                    return cand, res
                if f > 0:
                    lo, flo = cand, f
                else:
                    hi, fhi = cand, f
                if hi - lo < 0.0004:
                    break
            return best[1], best[2]

        def residuals(st: float, r: float, bd: float
                      ) -> Tuple[List[float], Dict[str, Any]]:
            res = probe_raw(st, r, bd)
            return [res["arc_min"] - target, res["yaw"]], res

        def newton(bd: float, st0: float, r0: float
                   ) -> Tuple[float, float, Dict[str, Any], bool]:
            st = max(0.018, min(0.34, st0))
            r = max(0.06, min(5.2, r0))
            F, res = residuals(st, r, bd)
            for _ in range(9):
                if abs(F[0]) <= apex_tol and abs(F[1]) <= yaw_tol:
                    return st, r, res, True
                hst = 0.0025
                hr = max(0.012, r * 0.025)
                if st + hst > 0.35:
                    hst = -hst
                if r + hr > 5.3:
                    hr = -hr
                Fs, _ = residuals(st + hst, r, bd)
                Fr, _ = residuals(st, r + hr, bd)
                J00 = (Fs[0] - F[0]) / hst
                J10 = (Fs[1] - F[1]) / hst
                J01 = (Fr[0] - F[0]) / hr
                J11 = (Fr[1] - F[1]) / hr
                det = J00 * J11 - J01 * J10
                if abs(det) < 1e-13:
                    break
                dst = (-F[0] * J11 + F[1] * J01) / det
                dr = (-F[1] * J00 + F[0] * J10) / det
                scale = 1.0
                if abs(dst) > 0.035:
                    scale = min(scale, 0.035 / abs(dst))
                if abs(dr) > max(0.8, r * 0.6):
                    scale = min(scale, max(0.8, r * 0.6) / abs(dr))
                norm0 = (F[0] / apex_tol) ** 2 + (F[1] / yaw_tol) ** 2
                accepted = False
                for ls in range(6):
                    sc = scale * (0.5 ** ls)
                    ns = max(0.015, min(0.34, st + dst * sc))
                    nr = max(0.055, min(5.4, r + dr * sc))
                    if abs(ns - st) < 1e-8 and abs(nr - r) < 1e-8:
                        continue
                    nF, nres = residuals(ns, nr, bd)
                    nnorm = ((nF[0] / apex_tol) ** 2
                             + (nF[1] / yaw_tol) ** 2)
                    if (nnorm < norm0 * (1.0 - 1e-5)
                            or (abs(nF[0]) <= apex_tol
                                and abs(nF[1]) <= yaw_tol)):
                        st, r, F, res = ns, nr, nF, nres
                        accepted = True
                        break
                if not accepted:
                    break
            return st, r, res, (abs(F[0]) <= apex_tol * 1.5
                                and abs(F[1]) <= yaw_tol * 1.5)

        def nested_yaw(bd: float, r_guess: float = 1.0, st_guess: float = 0.09
                       ) -> Tuple[Optional[float], float, Dict[str, Any], bool]:
            def yaw_at(r: float, stg: float):
                st, res0 = solve_st_at_r(bd, r, stg)
                if st is None:
                    return res0, None
                return dict(res0, steer=st, r=r, brake_dist=bd), st
            r = max(0.08, min(5.0, r_guess))
            res, st = yaw_at(r, st_guess)
            if st is None:
                return None, r, res, False
            best = (abs(res["yaw"]), r, res, st)
            if abs(res["yaw"]) <= 0.25:
                return res["steer"], r, res, True
            if res["yaw"] > 0:
                lo, flo = r, res["yaw"]
                hi = r
                for _ in range(6):
                    hi = min(5.2, hi * 1.45 + 0.08)
                    res2, st2 = yaw_at(hi, st)
                    if st2 is None:
                        break
                    res, st = res2, st2
                    if abs(res["yaw"]) < best[0]:
                        best = (abs(res["yaw"]), hi, res, st)
                    if res["yaw"] <= 0 or hi >= 5.2:
                        break
                    lo, flo = hi, res["yaw"]
                fhi = res["yaw"] if st is not None else None
                if st is None or fhi > 0:
                    return best[3], best[1], best[2], False
            else:
                hi, fhi = r, res["yaw"]
                lo = r
                for _ in range(6):
                    lo = max(0.055, lo * 0.55)
                    res2, st2 = yaw_at(lo, st)
                    if st2 is None:
                        break
                    res, st = res2, st2
                    if abs(res["yaw"]) < best[0]:
                        best = (abs(res["yaw"]), lo, res, st)
                    if res["yaw"] >= 0 or lo <= 0.055:
                        break
                    hi, fhi = lo, res["yaw"]
                flo = res["yaw"] if st is not None else None
                if st is None or flo < 0:
                    return best[3], best[1], best[2], False
            if abs(flo) <= 0.25 or abs(fhi) <= 0.25:
                return best[3], best[1], best[2], True
            if flo * fhi < 0:
                for _ in range(9):
                    if abs(fhi - flo) > 1e-9:
                        cand = (lo * fhi - hi * flo) / (fhi - flo)
                        if not (lo + 0.10 * (hi - lo) < cand
                                < hi - 0.10 * (hi - lo)):
                            cand = 0.5 * (lo + hi)
                    else:
                        cand = 0.5 * (lo + hi)
                    res2, st2 = yaw_at(cand, best[3])
                    if st2 is None:
                        cand = 0.5 * (lo + hi)
                        res2, st2 = yaw_at(cand, best[3])
                        if st2 is None:
                            break
                    res, st = res2, st2
                    if abs(res["yaw"]) < best[0]:
                        best = (abs(res["yaw"]), cand, res, st)
                    if abs(res["yaw"]) <= 0.25:
                        return res["steer"], cand, res, True
                    if res["yaw"] > 0:
                        lo, flo = cand, res["yaw"]
                    else:
                        hi, fhi = cand, res["yaw"]
                    if hi - lo < 0.005:
                        break
            return best[3], best[1], best[2], best[0] <= 0.3

        def solve_bd(bd: float, prev: Optional[Tuple[float, float]] = None
                     ) -> Tuple[float, float, Dict[str, Any], bool]:
            if prev is not None:
                st, r, res, ok = newton(bd, prev[0], prev[1])
                if ok:
                    return st, r, res, True
            st0, res0 = solve_st_at_r(bd, 1.0, 0.09)
            if st0 is not None:
                st, r, res, ok = newton(bd, st0, 1.0)
                if ok:
                    return st, r, res, True
            st, r, res, ok = nested_yaw(bd, 1.0, 0.09)
            if st is None or res is None:
                if res is None:
                    res = probe_raw(0.33, r, bd)
                return (0.33 if st is None else st), r, res, False
            return st, r, res, ok

        def assess(res: Dict[str, Any], solved: bool) -> str:
            if not solved:
                return "invalid"
            if feasible(res):
                return "feasible"
            if res["verdict"] != "win" or res["exit"] is None:
                return "high"
            if res["exit"] < exit_margin:
                return "low_exit"
            if res["exit"] > half:
                return "high_exit"
            if res["final"] is None or res["final"] < exit_margin:
                return "low_final"
            if res["final"] > half:
                return "high_final"
            if res["slip"] > 10.0 or res["beta"] > 6.0 or res["grip"] < 0.99:
                return "low_slip"
            return "other"

        def refine_edge(low: Dict[str, Any], high: Dict[str, Any]
                        ) -> Dict[str, Any]:
            for _ in range(8):
                if high["bd"] - low["bd"] <= 0.12:
                    break
                mid_bd = 0.5 * (low["bd"] + high["bd"])
                seed = (low["st"], low["r"]) if low.get("solved") else (
                    high["st"], high["r"])
                mst, mr, mres, msolved = solve_bd(mid_bd, seed)
                kind = assess(mres, msolved)
                mid = {"bd": mid_bd, "st": mst, "r": mr, "res": mres,
                       "solved": msolved, "kind": kind}
                if kind == "feasible":
                    high = mid
                else:
                    low = mid
            return high

        result: Optional[Dict[str, Any]] = None
        prev_pt: Optional[Dict[str, Any]] = None
        prev: Optional[Tuple[float, float]] = None
        grid: List[float] = []
        bd = 1.0
        while bd <= 67.0 + 1e-9:
            grid.append(round(bd, 4))
            bd += 3.0
        for bd in grid:
            st, r, res, solved = solve_bd(bd, prev)
            kind = assess(res, solved)
            cur_pt = {"bd": bd, "st": st, "r": r, "res": res,
                      "solved": solved, "kind": kind}
            if kind == "feasible":
                if prev_pt is not None:
                    result = refine_edge(prev_pt, cur_pt)
                else:
                    result = cur_pt
                break
            if (prev_pt is not None and prev_pt["solved"] and solved):
                pk, ck = prev_pt["kind"], kind
                pe, ce = prev_pt["res"]["exit"], res["exit"]
                potential = False
                if pk != "feasible" and ck != "feasible":
                    if pk == "low_exit" and (
                            ck in ("high_exit", "high")
                            or (ce is not None and ce > half)):
                        potential = True
                    if pk in ("low_final", "low_slip", "other") and \
                            ck in ("high", "high_exit"):
                        if pe is not None and pe < half:
                            potential = True
                    if pk in ("high", "high_exit") and \
                            ck in ("low_exit", "low_final"):
                        potential = True
                    if pk == "low_slip" and ce is not None and \
                            exit_margin <= ce <= half:
                        potential = True
                if potential:
                    low_pt, high_pt = prev_pt, cur_pt
                    for _ in range(9):
                        if high_pt["bd"] - low_pt["bd"] <= 0.15:
                            break
                        mid_bd = 0.5 * (low_pt["bd"] + high_pt["bd"])
                        seed = (low_pt["st"], low_pt["r"])
                        mst, mr, mres, msolved = solve_bd(mid_bd, seed)
                        mkind = assess(mres, msolved)
                        mid = {"bd": mid_bd, "st": mst, "r": mr, "res": mres,
                               "solved": msolved, "kind": mkind}
                        if mkind == "feasible":
                            result = refine_edge(low_pt, mid)
                            break
                        if mkind in ("low_exit", "low_final", "low_slip",
                                     "invalid"):
                            low_pt = mid
                        else:
                            high_pt = mid
                    if result is not None:
                        break
            prev = (st, r) if solved else None
            prev_pt = cur_pt

        if result is None:
            # least-bad fallback if no fully feasible candidate was found
            def penalty(v: Dict[str, Any]) -> float:
                sc = 0.0 if v["verdict"] == "win" else 1000.0
                sc += 10.0 * abs(v["arc_min"] - target)
                sc += 5.0 * abs(v["yaw"])
                if v["exit"] is None:
                    sc += 500.0
                else:
                    sc += 10.0 * max(0.0, exit_margin - v["exit"])
                    sc += 10.0 * max(0.0, v["exit"] - half)
                if v["final"] is not None:
                    sc += 10.0 * max(0.0, exit_margin - v["final"])
                    sc += 10.0 * max(0.0, v["final"] - half)
                if v["exit_yaw"] is not None:
                    sc += 3.0 * max(0.0, abs(v["exit_yaw"]) - 4.0)
                sc += max(0.0, v["slip"] - 10.0)
                if not math.isfinite(v["finish"]):
                    sc += 500.0
                return sc
            if cache:
                best_res = min(cache.values(), key=lambda v: (
                    penalty(v), v["finish"] if math.isfinite(v["finish"])
                    else 1e9))
                result = {"bd": best_res["brake_dist"],
                          "st": best_res["steer"], "r": best_res["r"],
                          "res": best_res, "solved": True,
                          "kind": "fallback"}
            else:
                result = {"bd": max(6.0, min(30.0, line["s_ti"] * 0.15)),
                          "st": line.get("steer_max", 0.058),
                          "r": line.get("unwind_power", 0.45),
                          "res": probe_raw(line.get("steer_max", 0.058),
                                           line.get("unwind_power", 0.45),
                                           max(6.0, min(30.0,
                                               line["s_ti"] * 0.15))),
                          "solved": False, "kind": "fallback"}

        best_bd = result["bd"]
        best_res = result["res"]
        line["brake_dist"] = best_bd
        line["steer_max"] = result["st"]
        line["unwind_power"] = result["r"]
        line["s_brake"] = max(10.0, line["s_ti"] - best_bd)
        line["finish_time"] = best_res["finish"]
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
        self.turn_in_s = float(self.line["s_ti"])
        self.done_at = 0.0
        self.exit_time = None
        self.finish_time = None
        self.min_distance = float("inf")
        self.offset_min = 0.0
        self.offset_max = 0.0
        self.last_inputs = (0.0, 0.0, 0.0)
        # exit steering-stop bookkeeping: where the wheel started unwinding
        # on the exit straight, and how far that release has progressed
        self._exit_stop_s = None
        self._exit_stop_factor = 1.0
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
        min_arc_offset: Optional[float] = None
        survived = True
        exit_off: Optional[float] = None
        final_off: Optional[float] = None
        trace: List[Tuple[float, float]] = []
        max_grip = 0.0
        max_corner_grip = 0.0
        max_slip = 0.0
        max_beta = 0.0
        exit_yaw: Optional[float] = None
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
                min_arc_offset = (off if min_arc_offset is None
                                  else min(min_arc_offset, off))
            max_grip = max(max_grip, self.car.grip_usage)
            if self.phase in ("turn", "power"):
                max_corner_grip = max(max_corner_grip, self.car.grip_usage)
            max_slip = max(max_slip, abs(self.car.front_slip),
                           abs(self.car.rear_slip))
            beta = abs(math.degrees(math.atan2(
                self.car.vy, max(abs(self.car.vx), 0.5))))
            max_beta = max(max_beta, beta)
            if exit_off is None and s_now >= self.line["s_exit"]:
                exit_off = off
                exit_yaw = math.degrees(wrap_angle(self.car.yaw - self.exit_yaw))
            final_off = off
            if self.car_off_track():
                survived = False
            if self.phase == "done":
                break
        finish_t = (self.finish_time if (survived and self.finish_time is not None)
                    else float("inf"))
        self._maneuver_metrics = {
            "max_grip": max_grip,
            "max_corner_grip": max_corner_grip,
            "max_slip": max_slip,
            "max_beta": max_beta,
            "exit_yaw": exit_yaw,
            "min_arc_offset": min_arc_offset,
        }
        return deepest, finish_t, survived, exit_off, final_off, trace

    # ------------------------------------------------------------- input
    def press(self) -> None:
        if self.phase == "ready":
            self.reset()
            return
        if self.phase == "done":
            if self.t - self.done_at >= 0.5:
                # the next attempt shows the next corner of the pool
                self.reset(advance_pool=True)
            return
        if self.phase == "brake":
            # anchor the steering curve to the moment the player actually
            # asks the car to turn in, wherever the car is on the road
            self.turn_in_s = self._path_progress_for(self.car)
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
        on_surface = self.car_on_track()  # grip while any part is on
        # the car is only "out of track" once no part of its body is left on
        # the asphalt or the kerb strip - with any corner still on the rim of
        # the track it is still racing (and can ride the kerbs / the outside
        # line rather than being thrown off)
        fully_off = self.car_off_track()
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
            # ... unless the corner is done: once the car is effectively on
            # the exit straight, aligned with it and gripping, the wheel
            # stops turning (see _exit_stop_steer)
            steer = self._exit_stop_steer(steer, car, progress)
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

    def _exit_stop_steer(self, steer: float, car, progress: float) -> float:
        """Exit steering-stop: once the car is effectively on the exit
        straight, aligned with it and gripping (stable), the wheel stops
        turning so the car runs straight out.  Keeping the wheel turned past
        that point would arc the car off the inside edge of the straight -
        no real driver would do that.  The release is eased over a short
        straight stretch (``exit_stop_len`` metres) so the car finishes
        aligning smoothly instead of snapping the wheel straight.

        The only reason to keep steering on the way out is exit oversteer
        (the rear has lost grip and is sliding out): while the car is
        oversteering the wheel stays as the rehearsed curve commands (and the
        release pauses), so it can catch the slide; the straightening only
        resumes once the car is stable again."""
        p = self.params
        arc_end = (float(self.track["straight_in"])
                   + float(self.track["corner_radius"])
                   * math.radians(float(self.track["corner_deg"])))
        if progress < arc_end - 2.0:
            # not out of the corner yet: the wheel is still working
            return steer
        yaw_err = abs(wrap_angle(car.yaw - self.exit_yaw))
        beta = abs(math.degrees(math.atan2(car.vy, max(abs(car.vx), 0.5))))
        rs = abs(car.rear_slip)
        fs = abs(car.front_slip)
        oversteer = (rs > 6.0 and rs > fs + 1.0) or abs(car.omega) > 1.30 or beta > 7.0
        if oversteer:
            # exit oversteer: keep the wheel as scripted (the release is
            # paused, so any straightening already done is held)
            return steer * self._exit_stop_factor
        # the release tuning is per-line (each rehearsed line carries its
        # own); the game params are the fallback
        align_deg = float(self.line.get("exit_align_deg",
                                        p["exit_align_deg"]))
        if self._exit_stop_s is None:
            if yaw_err <= math.radians(align_deg):
                # aligned with the straight and gripping: start straightening
                self._exit_stop_s = progress
            else:
                # still turning through the exit: not aligned yet
                return steer
        stop_len = float(self.line.get("exit_stop_len",
                                       p["exit_stop_len"]))
        keep = max(0.0, 1.0 - (progress - self._exit_stop_s) / stop_len)
        self._exit_stop_factor = min(self._exit_stop_factor, keep)
        return steer * self._exit_stop_factor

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
    def road_distance_at(self, x: float, y: float) -> float:
        """Distance from a point to the road centreline (the wheels use this)."""
        p = self.params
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

    def road_distance(self, car=None) -> float:
        """Distance from a car centre to the road centreline."""
        car = car if car is not None else self.car
        return self.road_distance_at(car.x, car.y)

    def body_corners(self, car=None) -> List[Tuple[float, float]]:
        """World positions of the four corners of the car body (the drawn
        car's footprint): ``car_half_width`` / ``car_half_len`` each side of
        the body centre, rotated by the car heading.  The off test uses these
        so no drawn part of the car is over the track when the verdict
        fires."""
        car = car if car is not None else self.car
        hw = float(self.params["car_half_width"])
        hl = float(self.params["car_half_len"])
        c, s = math.cos(car.yaw), math.sin(car.yaw)
        return [
            (car.x + c * hl - s * hw, car.y + s * hl + c * hw),  # front-left
            (car.x + c * hl + s * hw, car.y + s * hl - c * hw),  # front-right
            (car.x - c * hl - s * hw, car.y - s * hl + c * hw),  # rear-left
            (car.x - c * hl + s * hw, car.y - s * hl - c * hw),  # rear-right
        ]

    def car_on_track(self) -> bool:
        """True while any part of the car body is still on the track (asphalt
        or the kerb / "piano" strip along the edge)."""
        track_half = (float(self.params["road_width"]) / 2.0
                      + float(self.params["kerb_width"]))
        return any(self.road_distance_at(x, y) <= track_half
                   for x, y in self.body_corners())

    def car_off_track(self) -> bool:
        """True once every part of the car body has left the asphalt and the
        kerb strip - the car is only out of track then."""
        return not self.car_on_track()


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
        # the outside entry kerb runs along the whole first straight, right
        # up to the point where the inside kerb begins at the corner entry;
        # the inside kerb spans the whole arc; the outside exit kerb runs on
        # 1-2 car lengths past the finish line.
        # "a cm or two on the screen": at the corner camera zoom (~11 px/m,
        # 37.8 px/cm) 5 m is about 1.4 screen cm.
        kerb_extra = 5.0
        kerb_past_finish = 8.0
        return [
            {"side": "outside", "s0": s_brake, "s1": arc_start},
            {"side": "inside", "s0": arc_start, "s1": arc_end},
            {"side": "outside", "s0": line["s_exit"] - 20.0 - kerb_extra,
             "s1": line["s_finish"] + kerb_past_finish},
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
    game_params = {**DEFAULT_PARAMS, **(params or {})}
    scenario: Dict[str, Any] = {
        "car": {**CAR_PARAMS},
        "game": game_params,
    }
    if _precomputed_compatible(game_params):
        # every tuned corner in the pool ships its precomputed line, keyed by
        # the geometry so the page can pick the right one per attempt
        lines = []
        for entry in game_params.get("corner_pool") or []:
            key = (int(entry["corner_dir"]),
                   round(float(entry["straight_in"]), 4),
                   round(float(entry["corner_radius"]), 4),
                   round(float(entry["corner_deg"]), 4))
            line = _PRECOMPUTED_LINES.get(key)
            if line is not None:
                lines.append({**entry, "line": dict(line)})
        if lines:
            scenario["precomputed_lines"] = lines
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
    params = dict(payload.get("params") or {})
    if payload.get("mode"):
        params["mode"] = payload["mode"]
    game = run_scripted(
        direction=int(plan.get("direction", 1)),
        brake_offset=float(plan.get("brake_offset", 0.0)),
        turn_offset=float(plan.get("turn_offset", 0.0)),
        power_offset=float(plan.get("power_offset", 0.0)),
        straight_in=float(plan.get("straight_in", 220.0)),
        corner_radius=float(plan.get("corner_radius", 60.0)),
        corner_deg=float(plan.get("corner_deg", 100.0)),
        params=params or None,
    )
    return {
        "protocol_version": PROTOCOL_VERSION,
        "plugin_id": PLUGIN_ID,
        "result_schema_version": RESULT_SCHEMA_VERSION,
        "results": [
            {"id": "attempt", "value": game.state(), "label": "Scripted attempt"},
            {"id": "params", "value": {**DEFAULT_PARAMS, **params},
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
    parser.add_argument("--mode", default=None,
                        help="game mode for the GUI page: free | rookie | "
                             "amateur | pro | ace | legend | endurance")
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
                {"key": "mode", "type": "integer",
                 "label": "0 (easiest, 10 tries on one corner) .. 5 (hardest) "
                          "| endurance | free", "required": False},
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
        params = {"mode": args.mode} if args.mode else None
        return write_gui_page(params, Path(args.output) if args.output else None, args.open)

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
