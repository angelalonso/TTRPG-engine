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
    {'straight_in': 201.1, 'corner_radius': 68.3, 'corner_deg': 98.1, 'corner_dir': 1, 'line': {'h': 11.0, 's_ti': 136.15800000000002, 's_apex': 261.9093585532678, 's_steer_peak': 274.55068866789907, 's_exit': 388.04107414089964, 'steer_max': 0.05370981113102342, 'steer_ramp': 30.0, 'unwind_shape': 1.1, 'unwind_power': 0.7980210621068268, 'unwind_end': 393.41507414089966, 's_finish': 410.04107414089964, 'brake_dist': 19.75, 's_brake': 116.40800000000002, 'finish_time': 10.900000000000121}},
    {'straight_in': 208.9, 'corner_radius': 66.7, 'corner_deg': 171.6, 'corner_dir': -1, 'line': {'h': 11.0, 's_ti': 158.882, 's_apex': 312.77805961591, 's_steer_peak': 332.1353364943363, 's_exit': 478.66549926136537, 'steer_max': 0.07592650631342422, 'steer_ramp': 30.0, 'unwind_shape': 1.1, 'unwind_power': 1.0432669822391878, 'unwind_end': 481.0034992613654, 's_finish': 500.66549926136537, 'brake_dist': 38.5, 's_brake': 120.382, 'finish_time': 15.000000000000325}},
    {'straight_in': 174.5, 'corner_radius': 77.8, 'corner_deg': 110.2, 'corner_dir': 1, 'line': {'h': 11.0, 's_ti': 110.648, 's_apex': 252.31116232098822, 's_steer_peak': 278.4377564387662, 's_exit': 394.13685061728506, 'steer_max': 0.05795929014415858, 'steer_ramp': 30.0, 'unwind_shape': 1.1, 'unwind_power': 1.045474908494232, 'unwind_end': 399.59685061728504, 's_finish': 416.13685061728506, 'brake_dist': 13.84375, 's_brake': 96.80425, 'finish_time': 11.100000000000131}},
    {'straight_in': 202.4, 'corner_radius': 47.1, 'corner_deg': 146.4, 'corner_dir': -1, 'line': {'h': 11.0, 's_ti': 154.571, 's_apex': 264.9810283143333, 's_steer_peak': 260.13099861997244, 's_exit': 392.7481313737178, 'steer_max': 0.18871125328240465, 'steer_ramp': 30.0, 'unwind_shape': 1.1, 'unwind_power': 2.012745563291109, 'unwind_end': 394.9181313737178, 's_finish': 414.7481313737178, 'brake_dist': 31.09375, 's_brake': 123.47725, 'finish_time': 11.816666666666833}},
    {'straight_in': 186.7, 'corner_radius': 81.1, 'corner_deg': 111.7, 'corner_dir': 1, 'line': {'h': 11.0, 's_ti': 122.68599999999999, 's_apex': 268.91569616527215, 's_steer_peak': 300.17347141887655, 's_exit': 414.8071080101387, 'steer_max': 0.056322407134715216, 'steer_ramp': 30.0, 'unwind_shape': 1.1, 'unwind_power': 1.0459423892001718, 'unwind_end': 420.4051080101387, 's_finish': 436.8071080101387, 'brake_dist': 12.53125, 's_brake': 110.15474999999999, 'finish_time': 11.550000000000153}},
    {'straight_in': 172.8, 'corner_radius': 46.3, 'corner_deg': 143.3, 'corner_dir': -1, 'line': {'h': 11.0, 's_ti': 124.98300000000002, 's_apex': 233.0154439527652, 's_steer_peak': 227.7002730346269, 's_exit': 358.5989306783946, 'steer_max': 0.18200167363883965, 'steer_ramp': 30.0, 'unwind_shape': 1.1, 'unwind_power': 1.9634463658823693, 'unwind_end': 360.8449306783946, 's_finish': 380.5989306783946, 'brake_dist': 32.125, 's_brake': 92.85800000000002, 'finish_time': 11.050000000000129}},
    {'straight_in': 183.8, 'corner_radius': 60.1, 'corner_deg': 129.4, 'corner_dir': 1, 'line': {'h': 11.0, 's_ti': 126.26600000000002, 's_apex': 254.3812685396249, 's_steer_peak': 261.2629422222383, 's_exit': 389.5332087300478, 'steer_max': 0.08246121178870419, 'steer_ramp': 30.0, 'unwind_shape': 1.1, 'unwind_power': 1.1873358610760714, 'unwind_end': 393.1632087300478, 's_finish': 411.5332087300478, 'brake_dist': 25.5625, 's_brake': 100.70350000000002, 'finish_time': 11.516666666666818}},
    {'straight_in': 234.9, 'corner_radius': 74.0, 'corner_deg': 97.0, 'corner_dir': -1, 'line': {'h': 11.0, 's_ti': 168.94, 's_apex': 300.04546152823957, 's_steer_peak': 318.58686211704617, 's_exit': 430.179733708153, 'steer_max': 0.05144294172423984, 'steer_ramp': 30.0, 'unwind_shape': 1.1, 'unwind_power': 0.8184603229721129, 'unwind_end': 435.93973370815297, 's_finish': 452.179733708153, 'brake_dist': 15.53125, 's_brake': 153.40875, 'finish_time': 11.666666666666826}},
    {'straight_in': 163.8, 'corner_radius': 50.8, 'corner_deg': 103.1, 'corner_dir': 1, 'line': {'h': 11.0, 's_ti': 104.38800000000002, 's_apex': 211.33386066382337, 's_steer_peak': 210.01753836851748, 's_exit': 325.2112705073526, 'steer_max': 0.0630444351256567, 'steer_ramp': 30.0, 'unwind_shape': 1.1, 'unwind_power': 0.8116712288786169, 'unwind_end': 329.33527050735256, 's_finish': 347.2112705073526, 'brake_dist': 35.21875, 's_brake': 69.16925000000002, 'finish_time': 10.133333333333416}},
    {'straight_in': 169.4, 'corner_radius': 70.3, 'corner_deg': 114.6, 'corner_dir': -1, 'line': {'h': 11.0, 's_ti': 107.47800000000001, 's_apex': 242.5173855317468, 's_steer_peak': 259.6859100960281, 's_exit': 380.01035679182075, 'steer_max': 0.06366536578073231, 'steer_ramp': 30.0, 'unwind_shape': 1.1, 'unwind_power': 1.0362405137230286, 'unwind_end': 384.84435679182076, 's_finish': 402.01035679182075, 'brake_dist': 19.375, 's_brake': 88.10300000000001, 'finish_time': 11.000000000000126}},
    {'straight_in': 164.3, 'corner_radius': 80.2, 'corner_deg': 150.4, 'corner_dir': 1, 'line': {'h': 11.0, 's_ti': 108.15200000000002, 's_apex': 273.771965532258, 's_steer_peak': 314.0660697685545, 's_exit': 444.8230106389576, 'steer_max': 0.06432228484120979, 'steer_ramp': 30.0, 'unwind_shape': 1.1, 'unwind_power': 1.1933552371211922, 'unwind_end': 448.8190106389576, 's_finish': 466.8230106389576, 'brake_dist': 25.5625, 's_brake': 82.58950000000002, 'finish_time': 13.483333333333583}},
    {'straight_in': 175.7, 'corner_radius': 85.9, 'corner_deg': 162.0, 'corner_dir': -1, 'line': {'h': 11.0, 's_ti': 121.07399999999998, 's_apex': 301.99579458549397, 's_steer_peak': 358.1731355232339, 's_exit': 488.57652804902693, 'steer_max': 0.06002720043827819, 'steer_ramp': 30.0, 'unwind_shape': 1.1, 'unwind_power': 1.1913776870405814, 'unwind_end': 492.45052804902696, 's_finish': 510.57652804902693, 'brake_dist': 27.4375, 's_brake': 93.63649999999998, 'finish_time': 14.933333333333655}},
    {'straight_in': 186.3, 'corner_radius': 57.5, 'corner_deg': 154.1, 'corner_dir': 1, 'line': {'h': 11.0, 's_ti': 134.07, 's_apex': 266.71761608196556, 's_steer_peak': 271.7437170870884, 's_exit': 410.94926169608755, 'steer_max': 0.158494396898107, 'steer_ramp': 30.0, 'unwind_shape': 1.1, 'unwind_power': 1.9492781365737035, 'unwind_end': 413.43526169608754, 's_finish': 432.94926169608755, 'brake_dist': 20.78125, 's_brake': 113.28875, 'finish_time': 12.116666666666848}},
    {'straight_in': 182.1, 'corner_radius': 51.5, 'corner_deg': 120.5, 'corner_dir': -1, 'line': {'h': 11.0, 's_ti': 125.61500000000001, 's_apex': 238.4216004289318, 's_steer_peak': 237.39264811340325, 's_exit': 360.4107700556381, 'steer_max': 0.08418316995687379, 'steer_ramp': 30.0, 'unwind_shape': 1.1, 'unwind_power': 1.129076732925129, 'unwind_end': 363.8807700556381, 's_finish': 382.4107700556381, 'brake_dist': 31.1875, 's_brake': 94.42750000000001, 'finish_time': 10.883333333333454}},
    {'straight_in': 218.3, 'corner_radius': 56.9, 'corner_deg': 111.9, 'corner_dir': 1, 'line': {'h': 11.0, 's_ti': 157.714, 's_apex': 276.08605733506124, 's_steer_peak': 279.2309523784886, 's_exit': 399.42703333665617, 'steer_max': 0.07206530675824385, 'steer_ramp': 30.0, 'unwind_shape': 1.1, 'unwind_power': 1.0053520957314945, 'unwind_end': 403.56503333665614, 's_finish': 421.42703333665617, 'brake_dist': 25.5625, 's_brake': 132.1515, 'finish_time': 11.433333333333481}},
    {'straight_in': 205.1, 'corner_radius': 87.8, 'corner_deg': 103.1, 'corner_dir': -1, 'line': {'h': 11.0, 's_ti': 138.428, 's_apex': 287.25497965125373, 's_steer_peak': 325.89941815643965, 's_exit': 433.0903454831803, 'steer_max': 0.051769741699865396, 'steer_ramp': 30.0, 'unwind_shape': 1.1, 'unwind_power': 1.0639478241780163, 'unwind_end': 439.43434548318027, 's_finish': 455.0903454831803, 'brake_dist': 4.0, 's_brake': 134.428, 'finish_time': 11.533333333333486}},
    {'straight_in': 200.9, 'corner_radius': 68.8, 'corner_deg': 171.8, 'corner_dir': 1, 'line': {'h': 11.0, 's_ti': 150.62800000000001, 's_apex': 308.1734650306418, 's_steer_peak': 331.196000987218, 's_exit': 477.1951250589266, 'steer_max': 0.07339042057044212, 'steer_ramp': 30.0, 'unwind_shape': 1.1, 'unwind_power': 1.0315264322540885, 'unwind_end': 479.6511250589266, 's_finish': 499.1951250589266, 'brake_dist': 38.125, 's_brake': 112.50300000000001, 'finish_time': 15.016666666666993}},
    {'straight_in': 240.7, 'corner_radius': 59.6, 'corner_deg': 107.7, 'corner_dir': -1, 'line': {'h': 11.0, 's_ti': 178.896, 's_apex': 298.9562699794995, 's_steer_peak': 304.2441467930233, 's_exit': 422.7312884221144, 'steer_max': 0.0655933331567588, 'steer_ramp': 30.0, 'unwind_shape': 1.1, 'unwind_power': 0.9301746811576055, 'unwind_end': 427.1992884221144, 's_finish': 444.7312884221144, 'brake_dist': 24.71875, 's_brake': 154.17725, 'finish_time': 11.883333333333503}},
    {'straight_in': 188.7, 'corner_radius': 85.9, 'corner_deg': 110.9, 'corner_dir': 1, 'line': {'h': 11.0, 's_ti': 123.854, 's_apex': 275.15804703414375, 's_steer_peak': 313.61525141683114, 's_exit': 424.96547506566105, 'steer_max': 0.05496614560606193, 'steer_ramp': 30.0, 'unwind_shape': 1.1, 'unwind_power': 1.128806377326824, 'unwind_end': 430.88347506566106, 's_finish': 446.96547506566105, 'brake_dist': 8.21875, 's_brake': 115.63525, 'finish_time': 11.633333333333491}},
    {'straight_in': 201.9, 'corner_radius': 74.6, 'corner_deg': 144.9, 'corner_dir': -1, 'line': {'h': 11.0, 's_ti': 145.436, 's_apex': 300.00427308553446, 's_steer_peak': 328.71863916941595, 's_exit': 460.56206362602785, 'steer_max': 0.0686543255122893, 'steer_ramp': 30.0, 'unwind_shape': 1.1, 'unwind_power': 1.169193138504041, 'unwind_end': 464.44206362602785, 's_finish': 482.56206362602785, 'brake_dist': 25.84375, 's_brake': 119.59225, 'finish_time': 13.56666666666692}},
    {'straight_in': 177.3, 'corner_radius': 56.0, 'corner_deg': 160.5, 'corner_dir': 1, 'line': {'h': 11.0, 's_ti': 126.56, 's_apex': 258.8725004480102, 's_steer_peak': 262.3236446977337, 's_exit': 404.17019316925035, 'steer_max': 0.17373869764290858, 'steer_ramp': 30.0, 'unwind_shape': 1.1, 'unwind_power': 2.010180977573911, 'unwind_end': 406.31019316925034, 's_finish': 426.17019316925035, 'brake_dist': 22.75, 's_brake': 103.81, 'finish_time': 12.150000000000183}},
    {'straight_in': 244.0, 'corner_radius': 58.0, 'corner_deg': 105.5, 'corner_dir': -1, 'line': {'h': 11.0, 's_ti': 181.98000000000002, 's_apex': 299.53428240335717, 's_steer_peak': 303.3789634928204, 's_exit': 420.796696929533, 'steer_max': 0.06504570446705131, 'steer_ramp': 30.0, 'unwind_shape': 1.1, 'unwind_power': 0.9087429681561318, 'unwind_end': 425.256696929533, 's_finish': 442.796696929533, 'brake_dist': 25.375, 's_brake': 156.60500000000002, 'finish_time': 11.816666666666833}},
    {'straight_in': 231.1, 'corner_radius': 59.3, 'corner_deg': 112.5, 'corner_dir': 1, 'line': {'h': 11.0, 's_ti': 170.298, 's_apex': 291.64634441630926, 's_steer_peak': 296.89757544164684, 's_exit': 417.5352777236717, 'steer_max': 0.07160177754210442, 'steer_ramp': 30.0, 'unwind_shape': 1.1, 'unwind_power': 1.0436748259605009, 'unwind_end': 421.7932777236717, 's_finish': 439.5352777236717, 'brake_dist': 23.96875, 's_brake': 146.32925, 'finish_time': 11.800000000000166}},
    {'straight_in': 202.7, 'corner_radius': 64.4, 'corner_deg': 167.2, 'corner_dir': -1, 'line': {'h': 11.0, 's_ti': 152.12399999999997, 's_apex': 300.42436377659436, 's_steer_peak': 315.6092264557267, 's_exit': 460.631468801143, 'steer_max': 0.07951212019492941, 'steer_ramp': 30.0, 'unwind_shape': 1.1, 'unwind_power': 1.0815099202379057, 'unwind_end': 463.007468801143, 's_finish': 482.631468801143, 'brake_dist': 37.28125, 's_brake': 114.84274999999997, 'finish_time': 14.36666666666696}},
    {'straight_in': 234.2, 'corner_radius': 49.8, 'corner_deg': 131.9, 'corner_dir': 1, 'line': {'h': 11.0, 's_ti': 181.338, 's_apex': 293.81490408242195, 's_steer_peak': 291.36152149133767, 's_exit': 418.8440463123499, 'steer_max': 0.09459884226088311, 'steer_ramp': 30.0, 'unwind_shape': 1.1, 'unwind_power': 1.2166579538206221, 'unwind_end': 421.7560463123499, 's_finish': 440.8440463123499, 'brake_dist': 35.03125, 's_brake': 146.30675, 'finish_time': 12.400000000000196}},
    {'straight_in': 179.8, 'corner_radius': 56.4, 'corner_deg': 137.5, 'corner_dir': -1, 'line': {'h': 11.0, 's_ti': 124.40400000000001, 's_apex': 250.18214741592334, 's_steer_peak': 253.5388344465289, 's_exit': 385.15028349216027, 'steer_max': 0.13545504614993192, 'steer_ramp': 30.0, 'unwind_shape': 1.1, 'unwind_power': 1.750572559885044, 'unwind_end': 388.2342834921603, 's_finish': 407.15028349216027, 'brake_dist': 19.0, 's_brake': 105.40400000000001, 'finish_time': 11.216666666666804}},
    {'straight_in': 243.0, 'corner_radius': 73.2, 'corner_deg': 102.1, 'corner_dir': 1, 'line': {'h': 11.0, 's_ti': 178.172, 's_apex': 310.8293311135183, 's_steer_peak': 329.4041325569126, 's_exit': 443.4410213721506, 'steer_max': 0.055245188305697614, 'steer_ramp': 30.0, 'unwind_shape': 1.1, 'unwind_power': 0.903098499408369, 'unwind_end': 448.9490213721506, 's_finish': 465.4410213721506, 'brake_dist': 16.09375, 's_brake': 162.07825, 'finish_time': 12.050000000000178}},
    {'straight_in': 260.0, 'corner_radius': 57.8, 'corner_deg': 122.7, 'corner_dir': -1, 'line': {'h': 11.0, 's_ti': 201.448, 's_apex': 324.3654948294743, 's_steer_peak': 328.64827583158933, 's_exit': 453.77979774898904, 'steer_max': 0.08353033929640132, 'steer_ramp': 30.0, 'unwind_shape': 1.1, 'unwind_power': 1.190690927881826, 'unwind_end': 457.53979774898903, 's_finish': 475.77979774898904, 'brake_dist': 24.4375, 's_brake': 177.0105, 'finish_time': 12.683333333333543}},
    {'straight_in': 255.4, 'corner_radius': 51.9, 'corner_deg': 147.6, 'corner_dir': 1, 'line': {'h': 11.0, 's_ti': 204.019, 's_apex': 324.9239480787667, 's_steer_peak': 324.02815874775183, 's_exit': 459.09990015147446, 'steer_max': 0.16960994673795748, 'steer_ramp': 30.0, 'unwind_shape': 1.1, 'unwind_power': 1.930517650340477, 'unwind_end': 461.5099001514744, 's_finish': 481.09990015147446, 'brake_dist': 24.625, 's_brake': 179.394, 'finish_time': 13.116666666666898}},
    {'straight_in': 244.8, 'corner_radius': 78.6, 'corner_deg': 103.7, 'corner_dir': -1, 'line': {'h': 11.0, 's_ti': 179.536, 's_apex': 318.7744957834502, 's_steer_peak': 344.4095037453304, 's_exit': 457.0586457374042, 'steer_max': 0.05475928450851002, 'steer_ramp': 30.0, 'unwind_shape': 1.1, 'unwind_power': 0.9786206225997232, 'unwind_end': 462.8266457374042, 's_finish': 479.0586457374042, 'brake_dist': 11.96875, 's_brake': 167.56725, 'finish_time': 12.250000000000188}},
    {'straight_in': 253.4, 'corner_radius': 83.3, 'corner_deg': 116.0, 'corner_dir': 1, 'line': {'h': 11.0, 's_ti': 189.93800000000002, 's_apex': 341.0967909800882, 's_steer_peak': 377.0356105144282, 's_exit': 492.0476749617081, 'steer_max': 0.0579406129707929, 'steer_ramp': 30.0, 'unwind_shape': 1.1, 'unwind_power': 1.1579263394587271, 'unwind_end': 497.6056749617081, 's_finish': 514.047674961708, 'brake_dist': 11.3125, 's_brake': 178.62550000000002, 'finish_time': 13.216666666666903}},
    {'straight_in': 196.0, 'corner_radius': 56.4, 'corner_deg': 149.1, 'corner_dir': -1, 'line': {'h': 11.0, 's_ti': 142.924, 's_apex': 272.31984130701215, 's_steer_peak': 275.95971066165424, 's_exit': 412.76892559040795, 'steer_max': 0.159274220753154, 'steer_ramp': 30.0, 'unwind_shape': 1.1, 'unwind_power': 1.9556931119162528, 'unwind_end': 415.38892559040795, 's_finish': 434.76892559040795, 'brake_dist': 20.21875, 's_brake': 122.70525, 'finish_time': 12.050000000000178}},
    {'straight_in': 224.9, 'corner_radius': 53.7, 'corner_deg': 97.2, 'corner_dir': 1, 'line': {'h': 11.0, 's_ti': 162.017, 's_apex': 272.27194995977436, 's_steer_peak': 272.8094393920103, 's_exit': 385.99990376879686, 'steer_max': 0.05936443698072625, 'steer_ramp': 30.0, 'unwind_shape': 1.1, 'unwind_power': 0.7795347336275987, 'unwind_end': 390.53390376879685, 's_finish': 407.99990376879686, 'brake_dist': 29.03125, 's_brake': 132.98575, 'finish_time': 11.083333333333464}},
    {'straight_in': 193.1, 'corner_radius': 59.3, 'corner_deg': 106.6, 'corner_dir': -1, 'line': {'h': 11.0, 's_ti': 131.118, 's_apex': 250.47102502025396, 's_steer_peak': 255.44685815181828, 's_exit': 373.42889426971914, 'steer_max': 0.06615950209221762, 'steer_ramp': 30.0, 'unwind_shape': 1.1, 'unwind_power': 0.9511572751205952, 'unwind_end': 377.9228942697191, 's_finish': 395.42889426971914, 'brake_dist': 24.15625, 's_brake': 106.96175, 'finish_time': 10.783333333333449}},
    {'straight_in': 229.1, 'corner_radius': 66.7, 'corner_deg': 160.8, 'corner_dir': 1, 'line': {'h': 11.0, 's_ti': 176.922, 's_apex': 326.44027964008353, 's_steer_peak': 344.57926636532216, 's_exit': 486.292845461699, 'steer_max': 0.07665537790675384, 'steer_ramp': 30.0, 'unwind_shape': 1.1, 'unwind_power': 1.098580850988868, 'unwind_end': 489.062845461699, 's_finish': 508.292845461699, 'brake_dist': 34.46875, 's_brake': 142.45325, 'finish_time': 14.70000000000031}},
    {'straight_in': 209.1, 'corner_radius': 54.3, 'corner_deg': 149.1, 'corner_dir': -1, 'line': {'h': 11.0, 's_ti': 156.31799999999998, 's_apex': 282.578145088134, 's_steer_peak': 284.00531675234583, 's_exit': 420.40412516948845, 'steer_max': 0.16421204797342145, 'steer_ramp': 30.0, 'unwind_shape': 1.1, 'unwind_power': 1.9238573074419512, 'unwind_end': 422.8981251694885, 's_finish': 442.40412516948845, 'brake_dist': 21.8125, 's_brake': 134.50549999999998, 'finish_time': 12.250000000000188}},
    {'straight_in': 229.8, 'corner_radius': 53.7, 'corner_deg': 95.4, 'corner_dir': 1, 'line': {'h': 11.0, 's_ti': 166.55700000000002, 's_apex': 276.29469162718595, 's_steer_peak': 276.8222275514175, 's_exit': 389.2128685138191, 'steer_max': 0.057122446067615074, 'steer_ramp': 30.0, 'unwind_shape': 1.1, 'unwind_power': 0.7400139598390896, 'unwind_end': 393.8188685138191, 's_finish': 411.2128685138191, 'brake_dist': 29.6875, 's_brake': 136.86950000000002, 'finish_time': 11.166666666666801}},
    {'straight_in': 234.4, 'corner_radius': 87.9, 'corner_deg': 99.2, 'corner_dir': -1, 'line': {'h': 11.0, 's_ti': 166.93400000000003, 's_apex': 313.53730537455556, 's_steer_peak': 350.8688073137449, 's_exit': 456.5871257202991, 'steer_max': 0.049504250254619166, 'steer_ramp': 30.0, 'unwind_shape': 1.1, 'unwind_power': 1.0003119297730938, 'unwind_end': 463.0931257202991, 's_finish': 478.5871257202991, 'brake_dist': 4.09375, 's_brake': 162.84025000000003, 'finish_time': 11.983333333333508}},
    {'straight_in': 240.1, 'corner_radius': 79.0, 'corner_deg': 98.4, 'corner_dir': 1, 'line': {'h': 11.0, 's_ti': 173.72, 's_apex': 310.6509556611762, 's_steer_peak': 335.47946505732097, 's_exit': 445.7749147330312, 'steer_max': 0.050246751122958795, 'steer_ramp': 30.0, 'unwind_shape': 1.1, 'unwind_power': 0.8474080951879892, 'unwind_end': 451.77891473303123, 's_finish': 467.7749147330312, 'brake_dist': 12.4375, 's_brake': 161.2825, 'finish_time': 11.96666666666684}},
    {'straight_in': 210.2, 'corner_radius': 64.0, 'corner_deg': 113.8, 'corner_dir': -1, 'line': {'h': 11.0, 's_ti': 149.0, 's_apex': 276.3002264422505, 's_steer_peak': 286.21526040858805, 's_exit': 407.315820081251, 'steer_max': 0.0676533457186537, 'steer_ramp': 30.0, 'unwind_shape': 1.1, 'unwind_power': 1.0155926352978322, 'unwind_end': 411.803820081251, 's_finish': 429.315820081251, 'brake_dist': 22.375, 's_brake': 126.625, 'finish_time': 11.583333333333488}},
    {'straight_in': 169.4, 'corner_radius': 68.6, 'corner_deg': 158.5, 'corner_dir': 1, 'line': {'h': 11.0, 's_ti': 116.49600000000001, 's_apex': 268.0811253472697, 's_steer_peak': 288.99393306509484, 's_exit': 429.17139489859545, 'steer_max': 0.07442448081720165, 'steer_ramp': 30.0, 'unwind_shape': 1.1, 'unwind_power': 1.1061747751406998, 'unwind_end': 432.14739489859545, 's_finish': 451.17139489859545, 'brake_dist': 33.15625, 's_brake': 83.33975000000001, 'finish_time': 13.416666666666913}},
    {'straight_in': 205.4, 'corner_radius': 50.6, 'corner_deg': 99.8, 'corner_dir': -1, 'line': {'h': 11.0, 's_ti': 145.486, 's_apex': 251.23125707191787, 's_steer_peak': 249.8386919531942, 's_exit': 363.5370328306112, 'steer_max': 0.0597694243231319, 'steer_ramp': 30.0, 'unwind_shape': 1.1, 'unwind_power': 0.769854213371982, 'unwind_end': 367.78103283061125, 's_finish': 385.5370328306112, 'brake_dist': 36.15625, 's_brake': 109.32974999999999, 'finish_time': 10.966666666666791}},
    {'straight_in': 177.2, 'corner_radius': 47.6, 'corner_deg': 90.4, 'corner_dir': 1, 'line': {'h': 11.0, 's_ti': 117.77599999999998, 's_apex': 216.25315223940873, 's_steer_peak': 213.4893906963121, 's_exit': 322.3022158450168, 'steer_max': 0.0476663787359001, 'steer_ramp': 30.0, 'unwind_shape': 1.1, 'unwind_power': 0.5603824091166281, 'unwind_end': 326.7422158450168, 's_finish': 344.3022158450168, 'brake_dist': 46.1875, 's_brake': 71.58849999999998, 'finish_time': 10.666666666666776}},
    {'straight_in': 238.0, 'corner_radius': 89.5, 'corner_deg': 169.9, 'corner_dir': -1, 'line': {'h': 11.0, 's_ti': 184.45, 's_apex': 376.00573213589956, 's_steer_peak': 444.07971346831926, 's_exit': 573.3956387228837, 'steer_max': 0.05743749733148498, 'steer_ramp': 30.0, 'unwind_shape': 1.1, 'unwind_power': 1.1987666455186716, 'unwind_end': 577.1696387228837, 's_finish': 595.3956387228837, 'brake_dist': 28.65625, 's_brake': 155.79375, 'finish_time': 17.10000000000031}},
    {'straight_in': 169.7, 'corner_radius': 63.6, 'corner_deg': 93.0, 'corner_dir': 1, 'line': {'h': 11.0, 's_ti': 104.39599999999999, 's_apex': 223.3810219904195, 's_steer_peak': 231.14412363211096, 's_exit': 342.9327345969606, 'steer_max': 0.05150646166030083, 'steer_ramp': 30.0, 'unwind_shape': 1.1, 'unwind_power': 0.7215389072160047, 'unwind_end': 348.2287345969606, 's_finish': 364.9327345969606, 'brake_dist': 23.40625, 's_brake': 80.98974999999999, 'finish_time': 10.000000000000076}},
    {'straight_in': 179.1, 'corner_radius': 87.4, 'corner_deg': 128.6, 'corner_dir': -1, 'line': {'h': 11.0, 's_ti': 117.58399999999999, 's_apex': 281.1077368642048, 's_steer_peak': 328.5413345060601, 's_exit': 445.26872473885544, 'steer_max': 0.057997739580309585, 'steer_ramp': 30.0, 'unwind_shape': 1.1, 'unwind_power': 1.2695445762292994, 'unwind_end': 450.56872473885545, 's_finish': 467.26872473885544, 'brake_dist': 13.75, 's_brake': 103.83399999999999, 'finish_time': 12.650000000000208}},
    {'straight_in': 237.3, 'corner_radius': 62.3, 'corner_deg': 136.9, 'corner_dir': 1, 'line': {'h': 11.0, 's_ti': 180.95800000000003, 's_apex': 314.7055687467758, 's_steer_peak': 324.54500738939475, 's_exit': 456.15686297456875, 'steer_max': 0.08233180862424587, 'steer_ramp': 30.0, 'unwind_shape': 1.1, 'unwind_power': 1.2097276731944775, 'unwind_end': 459.61886297456874, 's_finish': 478.15686297456875, 'brake_dist': 26.78125, 's_brake': 154.17675000000003, 'finish_time': 13.133333333333566}},
    {'straight_in': 258.8, 'corner_radius': 46.0, 'corner_deg': 153.5, 'corner_dir': -1, 'line': {'h': 11.0, 's_ti': 213.26000000000002, 's_apex': 322.8836032113262, 's_steer_peak': 316.96819368412685, 's_exit': 452.0376984833196, 'steer_max': 0.20662542955237986, 'steer_ramp': 30.0, 'unwind_shape': 1.1, 'unwind_power': 2.064899281391167, 'unwind_end': 453.8576984833196, 's_finish': 474.0376984833196, 'brake_dist': 33.90625, 's_brake': 179.35375000000002, 'finish_time': 13.266666666666906}},
    {'straight_in': 182.8, 'corner_radius': 88.5, 'corner_deg': 165.6, 'corner_dir': 1, 'line': {'h': 11.0, 's_ti': 128.53, 's_apex': 315.8100064047461, 's_steer_peak': 379.62923063163873, 's_exit': 508.588473855281, 'steer_max': 0.05910544866410271, 'steer_ramp': 30.0, 'unwind_shape': 1.1, 'unwind_power': 1.255896881069883, 'unwind_end': 512.474473855281, 's_finish': 530.588473855281, 'brake_dist': 27.0625, 's_brake': 101.4675, 'finish_time': 15.450000000000347}},
    {'straight_in': 215.9, 'corner_radius': 56.2, 'corner_deg': 149.6, 'corner_dir': -1, 'line': {'h': 11.0, 's_ti': 162.952, 's_apex': 292.20423108218233, 's_steer_peak': 295.6379214808805, 's_exit': 432.63890592727364, 'steer_max': 0.15771569800211366, 'steer_ramp': 30.0, 'unwind_shape': 1.1, 'unwind_power': 1.9282631200785734, 'unwind_end': 435.22690592727366, 's_finish': 454.63890592727364, 'brake_dist': 20.5, 's_brake': 142.452, 'finish_time': 12.5000000000002}},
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
        end_off = max(peak_off + 1e-6, end - float(self.line["s_ti"]))
        # a late turn-in shifts the curve later, but the wheel must still be
        # straight before the finish line: compress the unwind tail if needed
        finish_off = float(self.line["s_finish"]) - ti - 1.0
        if finish_off > peak_off:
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
        else:
            u = max(0.0, min(1.0, (rel - peak_off) / (end_off - peak_off)))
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
