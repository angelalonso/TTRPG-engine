#!/usr/bin/env python3
"""2D top-down driving physics sandbox.

A bounded area with a car you can drive with the arrow keys. The camera is
fixed on the terrain; the borders of the area are solid walls. The car runs a
real bicycle model:

- tyre slip angles at the front and rear axles, with force saturation at the
  tyre grip limit (``mu * load``) - so the tyres give up smoothly instead of
  snapping;
- tire relaxation: the carcass takes a moment to build force
  (``relax_front``/``relax_rear``), so breakaway is progressive and slides
  are catchable;
- yaw damping, which bleeds yaw rate so a slide decays instead of turning
  into a flat spin;
- combined-slip grip budget (engine on the rear axle, brakes split front/rear):
  using the tyres for acceleration or braking leaves less grip for cornering,
  which is what produces understeer and oversteer;
- longitudinal weight transfer (nose dives under braking, the rear settles
  under power), which is what unloads an axle and lets it slide;
- speed-sensitive steering, aero drag and rolling resistance.

Oversteer / understeer are not scripted: they fall out of whichever axle runs
out of grip first (rear slip angle growing faster => oversteer, front slip
angle growing faster => understeer).

Standalone play opens the HTML5 canvas page in a browser:

    python3 gtr2career/plugins/car_dynamics_sim.py --html --open

Headless driving (for tests / the in-game plugin protocol):

    python3 gtr2career/plugins/car_dynamics_sim.py --simulate throttle=1.0,steer=0.35,duration=8
"""

from __future__ import annotations

import argparse
import json
import math
import sys
import tempfile
import webbrowser
from pathlib import Path
from typing import Any, Dict, List, Optional

PLUGIN_ID = "car_dynamics"
PROTOCOL_VERSION = 1
RESULT_SCHEMA_VERSION = 1

DEFAULT_PARAMS: Dict[str, float] = {
    # vehicle
    "mass": 1200.0,
    "g": 9.81,
    "mu": 1.35,             # tyre-road friction coefficient (sports tyres)
    "cg_height": 0.30,      # metres, for longitudinal weight transfer
    "lf": 1.2,              # distance CG -> front axle
    "lr": 1.4,              # distance CG -> rear axle  (wheelbase = lf + lr)
    "corner_front": 120000.0,  # cornering stiffness per unit of load (N/rad)
    "corner_rear": 150000.0,   # rear plateau slips a bit later than stock
    "inertia": 3300.0,      # yaw moment of inertia (kg*m^2)
    "yaw_damp": 0.45,       # 1/s: bleeds yaw rate so slides are catchable
    "relax_front": 0.06,    # s: tire slip relaxation, front axle
    "relax_rear": 0.11,     # s: tire slip relaxation, rear axle (heavier)
    "traction_cap": 0.85,   # max share of rear grip the engine may consume
    "brake_cap_front": 0.90,  # front brakes may use this share of front grip
    "brake_cap_rear": 0.60,   # rear brakes limited: the rear keeps cornering grip
    "diff_lock": 0.35,      # limited-slip rear differential (0 open, 1 welded)
    "track_width": 1.6,     # metres, axle track (four-tire skid marks)
    # powertrain / brakes
    "engine_accel": 5.5,    # max thrust acceleration (m/s^2)
    "brake_decel": 11.0,    # max braking deceleration (m/s^2)
    "reverse_accel": 3.2,   # reverse capability from standstill
    "drag_coef": 1.5,       # aero drag (N per (m/s)^2)
    "rolling_friction": 0.015,
    "max_steer": 0.55,      # rad
    "steer_speed": 14.0,    # m/s characteristic speed for steer reduction
    # terrain (fixed camera, walls on the borders)
    "area_x": 0.0,
    "area_y": 0.0,
    "area_w": 360.0,
    "area_h": 240.0,
}


class RigidCar:
    """Physics core: body-frame bicycle model with grip saturation."""

    def __init__(self, params: Optional[Dict[str, float]] = None) -> None:
        self.params: Dict[str, float] = {**DEFAULT_PARAMS, **(params or {})}
        self.reset()

    def reset(self, x: Optional[float] = None, y: Optional[float] = None,
              yaw: float = 0.0) -> None:
        p = self.params
        self.x = x if x is not None else p["area_x"] + p["area_w"] * 0.5
        self.y = y if y is not None else p["area_y"] + p["area_h"] * 0.5
        self.yaw = yaw
        self.vx = 0.0          # body frame: forward velocity
        self.vy = 0.0          # body frame: lateral velocity
        self.omega = 0.0       # yaw rate
        self.ax = 0.0
        self.ay = 0.0
        self.front_slip = 0.0
        self.rear_slip = 0.0
        self.front_slip_eff = 0.0   # tire relaxation: what the tires respond to
        self.rear_slip_eff = 0.0
        self.grip_usage = 0.0
        self.reversing = False
        self.was_braking = False

    # ------------------------------------------------------------------ step
    def step(self, throttle: float, brake: float, steer: float,
             handbrake: bool = False, dt: float = 1.0 / 60.0) -> None:
        p = self.params
        throttle = max(0.0, min(1.0, throttle))
        brake = max(0.0, min(1.0, brake))
        steer = max(-1.0, min(1.0, steer))
        dt = min(dt, 1.0 / 20.0)

        g = p["g"]
        m = p["mass"]
        wheelbase = p["lf"] + p["lr"]
        speed = math.hypot(self.vx, self.vy)
        v_ref = max(abs(self.vx), 0.5)

        # speed-sensitive steering: less effective lock at high speed
        delta = steer * p["max_steer"] / (1.0 + (speed / p["steer_speed"]) ** 2)

        # tyre slip angles (body frame)
        alpha_f = math.atan2(self.vy + p["lf"] * self.omega, v_ref) - delta
        alpha_r = math.atan2(self.vy - p["lr"] * self.omega, v_ref)
        # tire relaxation: the carcass needs a moment to build force, so the
        # tires respond to a low-passed slip angle. This makes breakaway
        # progressive instead of instant.
        self.front_slip_eff += (alpha_f - self.front_slip_eff) * min(
            1.0, dt / max(0.005, p["relax_front"]))
        self.rear_slip_eff += (alpha_r - self.rear_slip_eff) * min(
            1.0, dt / max(0.005, p["relax_rear"]))
        slip_f, slip_r = self.front_slip_eff, self.rear_slip_eff

        # longitudinal force demand. Reverse only engages when the driver
        # presses the brake again while already (nearly) stopped - a plain
        # brake hold just brings the car to a stop, it never swings round.
        brake_down = brake > 0.3
        if throttle > 0.05:
            self.reversing = False
        if brake_down and not self.was_braking and abs(self.vx) < 0.6 and not self.reversing:
            self.reversing = True
        self.was_braking = brake_down

        if self.reversing:
            fx = -p["reverse_accel"] * m * brake
        elif abs(self.vx) < 0.6 and brake > 0.0 and throttle <= 0.0:
            fx = 0.0  # already stopped: hold the brake, do not creep
        else:
            fx = p["engine_accel"] * m * throttle - p["brake_decel"] * m * brake
        drag = p["drag_coef"] * speed * speed
        rolling = p["rolling_friction"] * m * g
        if speed > 0.05:
            fx -= (drag + rolling) * (1.0 if self.vx >= 0.0 else -1.0)
        a_x_est = fx / m

        # axle loads, with longitudinal weight transfer
        n_front = m * g * p["lr"] / wheelbase
        n_rear = m * g * p["lf"] / wheelbase
        transfer = a_x_est * m * p["cg_height"] / wheelbase
        n_front -= transfer
        n_rear += transfer
        n_front = max(0.15 * m * g, n_front)
        n_rear = max(0.15 * m * g, n_rear)

        # longitudinal split: engine pushes the rear, braking is biased toward
        # the front so the rear tyres keep lateral grip under braking
        if fx >= 0.0:
            fx_front, fx_rear = 0.0, fx
        else:
            fx_front, fx_rear = fx * 0.68, fx * 0.32
        grip_front = p["mu"] * n_front
        grip_rear = p["mu"] * n_rear if not handbrake else p["mu"] * n_rear * 0.45
        if handbrake:
            fx_rear = 0.0
        # the engine can never claim more than traction_cap of the rear grip:
        # wheelspin must not silently consume the whole rear friction budget
        if fx_rear > p["traction_cap"] * grip_rear:
            fx_rear = p["traction_cap"] * grip_rear
        # brake bias with ABS/EBD-style per-axle caps: the front brakes may use
        # most of the front grip (a saturated front understeers - the stable
        # failure), the rear brakes stay limited so the rear keeps the
        # cornering grip that stops the car spinning mid-corner
        if fx_front < 0.0:
            fx_front = max(fx_front, -p["brake_cap_front"] * grip_front)
        if fx_rear < 0.0:
            fx_rear = max(fx_rear, -p["brake_cap_rear"] * grip_rear)

        # lateral grip remaining after the axle is used longitudinally
        rem_front = math.sqrt(max(0.0, grip_front * grip_front - fx_front * fx_front))
        rem_rear = math.sqrt(max(0.0, grip_rear * grip_rear - fx_rear * fx_rear))
        # tyres need some rolling to build lateral force
        v_factor = 1.0 - math.exp(-speed / 2.0)

        fy_front = -rem_front * math.tanh(
            p["corner_front"] * slip_f / max(rem_front, 1e-6)
        ) * v_factor
        fy_rear = -rem_rear * math.tanh(
            p["corner_rear"] * slip_r / max(rem_rear, 1e-6)
        ) * v_factor

        # body-frame accelerations
        self.ax = (fx + fy_front * math.sin(delta)) / m + self.vy * self.omega
        self.ay = (fy_front * math.cos(delta) + fy_rear) / m - self.vx * self.omega
        angular_accel = (
            fy_front * math.cos(delta) * p["lf"] - fy_rear * p["lr"]
        ) / p["inertia"]
        # yaw damping stands in for tire scrub and aero: without it a slide
        # keeps building yaw rate and becomes a flat spin
        angular_accel -= p["yaw_damp"] * self.omega
        # limited-slip differential: forcing both rear tyres to the same
        # speed while the car yaws scrubs the tyres, which adds stability in
        # proportion to how hard the rear axle is driven
        if fx_rear > 0.0:
            angular_accel -= (
                p["diff_lock"] * (fx_rear / m) * self.omega
                * p["track_width"] / wheelbase
            )

        # integrate (semi-implicit Euler)
        self.vx += self.ax * dt
        self.vy += self.ay * dt
        self.omega += angular_accel * dt
        self.yaw += self.omega * dt
        if self.reversing:
            self.vx = max(self.vx, -7.0)  # cap reverse speed

        cos_yaw, sin_yaw = math.cos(self.yaw), math.sin(self.yaw)
        world_vx = self.vx * cos_yaw - self.vy * sin_yaw
        world_vy = self.vx * sin_yaw + self.vy * cos_yaw
        self.x += world_vx * dt
        self.y += world_vy * dt

        # ---- collision with the area walls (bounce with energy loss) ----
        restitution = 0.25
        hit = False
        if self.x < p["area_x"]:
            self.x = p["area_x"]; world_vx = abs(world_vx) * restitution; hit = True
        elif self.x > p["area_x"] + p["area_w"]:
            self.x = p["area_x"] + p["area_w"]; world_vx = -abs(world_vx) * restitution; hit = True
        if self.y < p["area_y"]:
            self.y = p["area_y"]; world_vy = abs(world_vy) * restitution; hit = True
        elif self.y > p["area_y"] + p["area_h"]:
            self.y = p["area_y"] + p["area_h"]; world_vy = -abs(world_vy) * restitution; hit = True
        if hit:
            # map the reflected world velocity back into the body frame
            self.vx = world_vx * cos_yaw + world_vy * sin_yaw
            self.vy = -world_vx * sin_yaw + world_vy * cos_yaw
            self.omega *= 0.5

        self.front_slip = math.degrees(slip_f)
        self.rear_slip = math.degrees(slip_r)
        # actual tyre utilisation: centripetal (speed * yaw rate) plus
        # longitudinal acceleration over the available grip, not body-frame
        # acceleration (which is ~zero in a steady corner)
        self.grip_usage = min(1.0, math.hypot(
            speed * self.omega / g, self.ax / g) / p["mu"])

    # ---------------------------------------------------------------- report
    def report(self, handbrake: bool = False) -> Dict[str, Any]:
        p = self.params
        speed = math.hypot(self.vx, self.vy)
        speed_kmh = speed * 3.6  # km/h
        # cornering G is centripetal (v*omega); body-frame ay is ~0 in a
        # steady corner, so use the centripetal value for the driving feel
        cornering_g = speed * self.omega / p["g"]
        longitudinal_g = self.ax / p["g"]
        abs_front = abs(self.front_slip)
        abs_rear = abs(self.rear_slip)
        cornering = abs(self.rear_slip) + abs(self.front_slip) > 1.5
        if cornering:
            if abs_rear > abs_front + 0.02:
                handling = "OVERSTEER"
            elif abs_front > abs_rear + 0.02:
                handling = "UNDERSTEER"
            else:
                handling = "NEUTRAL"
        else:
            handling = "STRAIGHT"
        return {
            "x": round(self.x, 2),
            "y": round(self.y, 2),
            "heading_deg": round(math.degrees(self.yaw) % 360.0, 1),
            "speed_kmh": round(speed_kmh, 1),
            "yaw_rate": round(math.degrees(self.omega), 1),
            "lateral_g": round(cornering_g, 2),
            "longitudinal_g": round(longitudinal_g, 2),
            "front_slip_deg": round(self.front_slip, 1),
            "rear_slip_deg": round(self.rear_slip, 1),
            "grip_usage": round(
                min(1.0, math.hypot(cornering_g, longitudinal_g) / p["mu"]), 2
            ),
            "handling": handling,
            "front_skidding": abs(self.front_slip) > 9.0,
            "rear_skidding": abs(self.rear_slip) > 5.0 or handbrake
                or abs(self.omega) > 0.9,
        }

    def scenario(self) -> Dict[str, Any]:
        return {**self.params}


def simulate(params: Optional[Dict[str, float]],
             throttle: float = 1.0, steer: float = 0.0,
             brake: float = 0.0, duration: float = 6.0,
             dt: float = 1.0 / 60.0,
             sample_every: int = 12) -> List[Dict[str, Any]]:
    """Drive a scripted input for ``duration`` seconds and report telemetry."""
    car = RigidCar(params)
    samples: List[Dict[str, Any]] = []
    steps = int(duration / dt)
    handbrake_active = False
    for i in range(steps):
        car.step(throttle, brake, steer,
                 handbrake=handbrake_active,
                 dt=dt)
        if i % sample_every == 0:
            samples.append(car.report(handbrake=handbrake_active))
    samples.append(car.report(handbrake=handbrake_active))
    return samples


# ==========================================================================
# GUI: standalone HTML5 canvas page with a fixed camera and arrow controls
# ==========================================================================

HTML_TEMPLATE_PATH = Path(__file__).resolve().parent / "car_dynamics_page.html"


def minigame_html(params: Optional[Dict[str, float]] = None) -> str:
    scenario = {**DEFAULT_PARAMS, **(params or {})}
    try:
        template = HTML_TEMPLATE_PATH.read_text(encoding="utf-8")
    except OSError as error:
        raise RuntimeError(
            f"Driving page not found at {HTML_TEMPLATE_PATH}: {error}"
        ) from error
    return template.replace("__SCENARIO_JSON__", json.dumps(scenario))


def write_gui_page(params: Optional[Dict[str, float]], output: Optional[Path],
                   open_page: bool) -> int:
    page = minigame_html(params)
    if output is not None:
        output.write_text(page, encoding="utf-8")
        print(f"Wrote driving page to {output.resolve()}", file=sys.stderr)
        if open_page:
            webbrowser.open(output.resolve().as_uri())
        return 0
    if open_page:
        # top-level data: URIs are blocked or truncated by many browsers -
        # write a temp file and open that instead
        handle = tempfile.NamedTemporaryFile(
            prefix="car_dynamics_", suffix=".html", delete=False)
        handle.write(page.encode("utf-8"))
        handle.close()
        print(f"Wrote driving page to {handle.name} (temp file - safe to "
              f"delete)", file=sys.stderr)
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
    params = payload.get("params") or None
    plan = payload.get("plan") or {}
    samples = simulate(
        params,
        throttle=float(plan.get("throttle", 1.0)),
        brake=float(plan.get("brake", 0.0)),
        steer=float(plan.get("steer", 0.0)),
        duration=float(plan.get("duration", 6.0)),
    )
    return {
        "protocol_version": PROTOCOL_VERSION,
        "plugin_id": PLUGIN_ID,
        "result_schema_version": RESULT_SCHEMA_VERSION,
        "results": [
            {"id": "telemetry", "value": samples, "label": "Driving telemetry"},
            {"id": "params", "value": {**DEFAULT_PARAMS, **(params or {})}, "label": "Vehicle/terrain"},
        ],
    }


def main(argv: Optional[List[str]] = None) -> int:
    parser = argparse.ArgumentParser(
        description="2D top-down driving physics sandbox (arrow keys, fixed camera, walls)."
    )
    parser.add_argument("--simulate", metavar="THROTTLE,STEER,DURATION",
                        help="drive scripted inputs and print telemetry as JSON")
    parser.add_argument("--json", action="store_true",
                        help="read one plugin-protocol JSON request on stdin, write JSON response")
    parser.add_argument("--scenario", action="store_true",
                        help="print the vehicle/terrain parameters as JSON and exit")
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
                {"key": "params", "type": "object", "label": "Vehicle/terrain overrides", "required": False},
                {"key": "plan", "type": "object", "label": "throttle/brake/steer/duration", "required": False},
            ],
        }, sys.stdout)
        sys.stdout.write("\n")
        return 0

    if args.scenario:
        json.dump({"params": {**DEFAULT_PARAMS}}, sys.stdout, indent=2)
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

    if args.simulate is not None:
        parts = [part.strip() for part in args.simulate.split(",")]
        try:
            throttle = float(parts[0]) if parts[0] else 1.0
            steer = float(parts[1]) if len(parts) > 1 and parts[1] else 0.0
            duration = float(parts[2]) if len(parts) > 2 and parts[2] else 6.0
        except ValueError as error:
            parser.error(f"invalid --simulate value: {error}")
        samples = simulate(None, throttle=throttle, steer=steer, duration=duration)
        json.dump(samples, sys.stdout, indent=2)
        sys.stdout.write("\n")
        return 0

    parser.print_help()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
