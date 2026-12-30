import json
import subprocess
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parents[1] / "gtr2career" / "plugins"))

import car_dynamics_sim as cds

DT = 1.0 / 60.0
BIG = {
    "area_x": -50000.0,
    "area_y": -50000.0,
    "area_w": 100000.0,
    "area_h": 100000.0,
}


def drive(params, seconds, throttle=1.0, brake=0.0, steer=0.0, handbrake=False,
          start=None):
    car = cds.RigidCar({**DEFAULT_AREA(), **(params or {})})
    if start:
        car.reset(x=start[0], y=start[1], yaw=start[2])
    steps = int(seconds / DT)
    for _ in range(steps):
        car.step(throttle, brake, steer, handbrake=handbrake, dt=DT)
    return car


def DEFAULT_AREA():
    # default bounded terrain (walls), unless a test overrides with BIG
    return {}


class DriveTestBase(unittest.TestCase):
    def make(self, params=None):
        return cds.RigidCar({**BIG, **(params or {})})


class CarDynamicsTests(DriveTestBase):
    def test_acceleration_increases_forward_speed_and_position(self):
        car = self.make()
        x0 = car.x
        for _ in range(int(3.0 / DT)):
            car.step(1.0, 0.0, 0.0, dt=DT)
        report = car.report()
        self.assertGreater(report["speed_kmh"], 20.0)
        self.assertGreater(car.x - x0, 12.0)

    def test_braking_reduces_speed_and_stops(self):
        car = self.make()
        for _ in range(int(6.0 / DT)):
            car.step(0.5, 0.0, 0.0, dt=DT)
        before = car.report()["speed_kmh"]
        for _ in range(int(6.0 / DT)):
            car.step(0.0, 1.0, 0.0, dt=DT)
        self.assertGreater(before, 30.0)
        self.assertLess(car.report()["speed_kmh"], 5.0)

    def test_reverse_from_standstill_moves_backwards(self):
        car = self.make()
        x0 = car.x
        for _ in range(int(2.0 / DT)):
            car.step(0.0, 1.0, 0.0, dt=DT)
        self.assertLess(car.x - x0, -4.0)

    def test_steering_produces_yaw_and_cornering_g(self):
        car = self.make()
        for _ in range(int(4.0 / DT)):
            car.step(0.5, 0.0, 0.0, dt=DT)
        yaw0 = car.yaw
        max_g = 0.0
        for _ in range(int(4.0 / DT)):
            car.step(0.35, 0.0, 0.4, dt=DT)
            max_g = max(max_g, car.report()["lateral_g"])
        self.assertGreater(abs((car.yaw - yaw0) % (2 * 3.14159)), 0.3)
        self.assertGreater(max_g, 0.2)

    def test_cornering_g_is_bounded_by_grip(self):
        car = self.make()
        max_g = 0.0
        for _ in range(int(15.0 / DT)):
            car.step(0.5, 0.0, 0.5, dt=DT)
            max_g = max(max_g, car.report()["lateral_g"])
        # tyres cap cornering at roughly mu*g (mu = 1.35 for the sports kit)
        self.assertLess(max_g, 1.45)
        self.assertGreater(max_g, 0.5)

    def test_steady_cruise_steering_tends_to_understeer(self):
        car = self.make()
        for _ in range(int(12.0 / DT)):
            car.step(0.35, 0.0, 0.35, dt=DT)
        report = car.report()
        self.assertGreater(abs(report["front_slip_deg"]), abs(report["rear_slip_deg"]))
        self.assertEqual(report["handling"], "UNDERSTEER")

    def test_handbrake_slides_the_rear(self):
        car = self.make()
        for _ in range(int(7.0 / DT)):
            car.step(0.4, 0.0, 0.4, dt=DT)
        max_rear_slip = 0.0
        for _ in range(int(4.0 / DT)):
            car.step(0.2, 0.0, 0.5, dt=DT, handbrake=True)
            max_rear_slip = max(max_rear_slip, abs(car.report()["rear_slip_deg"]))
        self.assertGreater(max_rear_slip, 30.0)

    def test_walls_keep_the_car_inside_and_steal_energy(self):
        car = cds.RigidCar()  # default bounded area
        top_speed = 0.0
        fast_count = 0
        inside = True
        for _ in range(int(30.0 / DT)):
            car.step(1.0, 0.0, 0.0, dt=DT)
            speed = car.report()["speed_kmh"]
            top_speed = max(top_speed, speed)
            if speed > 60.0:
                fast_count += 1
            if not (0.0 - 0.01 <= car.x <= 360.0 + 0.01
                    and 0.0 - 0.01 <= car.y <= 240.0 + 0.01):
                inside = False
        self.assertTrue(inside)
        self.assertGreater(top_speed, 60.0)
        # bouncing around the walls bleeds the energy away
        self.assertLess(car.report()["speed_kmh"], 12.0)

    def test_report_contains_expected_fields(self):
        report = cds.RigidCar({**BIG}).report()
        for field in ("x", "y", "speed_kmh", "yaw_rate", "lateral_g",
                      "longitudinal_g", "front_slip_deg", "rear_slip_deg",
                      "grip_usage", "handling"):
            self.assertIn(field, report)

    def test_top_speed_is_limited_by_drag(self):
        car = self.make()
        for _ in range(int(40.0 / DT)):
            car.step(1.0, 0.0, 0.0, dt=DT)
        self.assertLess(car.report()["speed_kmh"], 300.0)
        self.assertGreater(car.report()["speed_kmh"], 150.0)


class CarDynamicsProtocolTests(unittest.TestCase):
    def test_plugin_protocol_generates_telemetry(self):
        response = cds.response_for({
            "protocol_version": 1,
            "plugin_id": "car_dynamics",
            "payload": {"plan": {"throttle": 1.0, "steer": 0.4, "duration": 5.0}},
        })
        self.assertEqual(response["plugin_id"], "car_dynamics")
        telemetry = response["results"][0]["value"]
        self.assertGreater(len(telemetry), 10)
        self.assertGreater(telemetry[-1]["speed_kmh"], 0.0)

    def test_protocol_rejects_wrong_plugin_id(self):
        with self.assertRaises(ValueError):
            cds.response_for({"protocol_version": 1, "plugin_id": "other", "payload": {}})

    def test_simulate_cli_without_gui_prints_json(self):
        result = json.loads(subprocess.check_output(
            [sys.executable,
             str(Path(__file__).parents[1] / "gtr2career" / "plugins" / "car_dynamics_sim.py"),
             "--simulate", "1.0,0.35,6"],
            text=True,
        ))
        self.assertIsInstance(result, list)
        self.assertGreater(len(result), 5)

    def test_scenario_cli_prints_params(self):
        result = json.loads(subprocess.check_output(
            [sys.executable,
             str(Path(__file__).parents[1] / "gtr2career" / "plugins" / "car_dynamics_sim.py"),
             "--scenario"],
            text=True,
        ))
        self.assertIn("mu", result["params"])
        self.assertIn("area_w", result["params"])


if __name__ == "__main__":
    unittest.main()
