"""Direct unit tests for the isolated sponsor negotiation model.

These run without spawning the plugin process or loading a dataset, so the
bargaining formula can be iterated on quickly. The protocol-level behavior is
covered by tests/test_sponsor_plugin.py.
"""

import random
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "gtr2career" / "plugins"))

from sponsor_negotiation_model import (  # noqa: E402
    CoreConfig,
    NegotiationCore,
    fit_factor,
    package_value,
)


def make_core(**overrides) -> NegotiationCore:
    config = CoreConfig(
        benchmark_value=10000.0,
        sponsor_budget=20000.0,
        ideal_terms={
            "scope": "championship",
            "race_tier": "national",
            "initial_money": 2000,
            "monthly_payment": 0,
            "maintenance": False,
            "entry_fees": True,
            "gear": False,
            "car": False,
            "result_bonus": 300,
            "dnf_penalty": 100,
            "evaluation_races": 0,
            "renewal_top_position": 0,
        },
        scope="championship",
        cold_call=False,
        attraction=100.0,
        manager_level=2.0,
        charisma=10.0,
        scope_penalty=0.0,
        results=40.0,
        sponsor_tier="national",
        rng=random.Random(5),
    )
    for key, value in overrides.items():
        setattr(config, key, value)
    return NegotiationCore(config)


class PackageValueTests(unittest.TestCase):
    def test_value_weights(self):
        terms = {
            "initial_money": 1000, "monthly_payment": 100, "result_bonus": 200,
            "dnf_penalty": 150, "gear": False, "car": True, "maintenance": True,
            "entry_fees": False,
        }
        # 1000 + 100*12 + 200*3 + 17000 + 5000 - 150*2
        self.assertEqual(package_value(terms, car_value=17000.0), 1000 + 1200 + 600 + 17000 + 5000 - 300)

    def test_fit_factor_is_clamped(self):
        self.assertEqual(fit_factor(100.0), 1.0)
        self.assertEqual(fit_factor(400.0), 1.3)
        self.assertEqual(fit_factor(0.0), 0.9)
        self.assertEqual(fit_factor(-900.0), 0.8)


class OpeningTests(unittest.TestCase):
    def test_manager_opening_scales_with_fit_and_budget_cap(self):
        core = make_core(attraction=100.0)
        # benchmark 10000 * 0.98 * 1.0
        self.assertEqual(core.sponsor_offer_value, 9800)
        capped = make_core(attraction=100.0, sponsor_budget=5000.0)
        self.assertLessEqual(capped.sponsor_offer_value, 5000)

    def test_cold_call_opens_with_player_request(self):
        core = make_core(cold_call=True, attraction=100.0)
        self.assertEqual(core.player_request_value, 10500)
        self.assertEqual(core.current_terms["car"], False)

    def test_same_seed_reproduces_the_same_opening(self):
        first = make_core()
        second = make_core()
        self.assertEqual(first.sponsor_offer_value, second.sponsor_offer_value)
        self.assertEqual(first.player_reservation, second.player_reservation)


class BargainingTests(unittest.TestCase):
    def test_below_reservation_preserves_the_attempted_terms(self):
        core = make_core()
        outcome = core.apply_counter({
            "initial_money": 0, "monthly_payment": 0, "result_bonus": 0,
            "dnf_penalty": 0, "car": False, "maintenance": False,
            "gear": False, "entry_fees": False,
        })
        self.assertEqual(outcome.status, "below_reservation")
        self.assertIn("below your minimum", outcome.message)
        self.assertIn("initial_money", outcome.attempted_terms)

    def test_over_limit_counter_is_rejected(self):
        core = make_core()
        outcome = core.apply_counter({
            "initial_money": 50000, "monthly_payment": 0, "result_bonus": 0,
            "dnf_penalty": 0, "car": False, "maintenance": False,
            "gear": False, "entry_fees": False,
        })
        self.assertEqual(outcome.status, "rejected")
        self.assertIn("exceeds the sponsor limit", outcome.log)

    def test_cash_only_counter_keeps_the_player_mix(self):
        core = make_core()
        outcome = core.apply_counter({
            "initial_money": 11000, "monthly_payment": 0, "result_bonus": 0,
            "dnf_penalty": 0, "car": False, "maintenance": False,
            "gear": False, "entry_fees": False,
        })
        self.assertEqual(outcome.status, "ongoing")
        self.assertFalse(core.current_terms["car"])
        self.assertFalse(core.current_terms["maintenance"])
        self.assertFalse(core.current_terms["entry_fees"])
        self.assertGreater(core.current_terms["initial_money"], 0)

    def test_walk_away_and_accept_are_terminal(self):
        core = make_core()
        self.assertEqual(core.apply_walk_away().status, "rejected")
        accepted = make_core().apply_accept()
        self.assertEqual(accepted.status, "signed")

    def test_round_limit_rejects_eventually(self):
        core = make_core()
        statuses = []
        for _ in range(8):
            # Just under the sponsor-limit*1.02 rejection line but above the
            # sponsor's capped offer, so no concession can close the gap.
            outcome = core.apply_counter({
                "initial_money": 11150, "monthly_payment": 0, "result_bonus": 0,
                "dnf_penalty": 0, "car": False, "maintenance": False,
                "gear": False, "entry_fees": False,
            })
            statuses.append(outcome.status)
            if outcome.status != "ongoing":
                break
        self.assertEqual(statuses[-1], "rejected")
        self.assertLessEqual(len(statuses), 7)


if __name__ == "__main__":
    unittest.main()
