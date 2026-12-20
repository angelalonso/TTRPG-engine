import unittest
from pathlib import Path
import sys

ROOT = Path(__file__).parents[1]
sys.path.insert(0, str(ROOT / "gtr2career" / "plugins"))

from sponsor_market import (
    SponsorMarket,
    sponsor_feeder_allowed,
    sponsor_supplied_car,
)


class SponsorMarketTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.market = SponsorMarket(str(ROOT / "gtr2career"))

    def test_visibility_calculates_from_event_data(self):
        event = self.market.events["hh300_championship_round_1"]
        self.assertEqual(str(event.get("visibility", "")).strip(), "")
        self.assertGreater(self.market.event_visibility("hh300_championship_round_1"), 0)
        self.assertGreater(self.market.championship_visibility("hot_hatch_300_championship"), 0)
        self.assertGreater(
            self.market.championship_opportunity("hot_hatch_300_championship").fair_value,
            0,
        )

    def test_sponsor_budget_fit(self):
        sponsor = next(row for row in self.market.sponsors if row["id"] == "regional_roadstone")
        self.assertEqual(self.market.sponsor_budget(sponsor), 10000)
        self.assertEqual(self.market.available_sponsor_budget(sponsor), 9000)
        self.assertEqual(self.market.manager_commission, 0.1)
        self.assertEqual(self.market.budget_fit(11000, 10000), "full")
        self.assertEqual(self.market.budget_fit(6000, 10000), "partial")
        self.assertEqual(self.market.budget_fit(1000, 10000), "insufficient")

    def test_sponsor_budgets_include_manager_commission_without_reducing_player_budget(self):
        expected_net = {
            "regional_roadstone": 9000,
            "national_fuels": 75000,
            "porsche_ngt_programme": 165000,
            "porsche_gt_programme": 256000,
        }
        for sponsor in self.market.sponsors:
            with self.subTest(sponsor_id=sponsor["id"]):
                gross = self.market.sponsor_budget(sponsor)
                net = self.market.available_sponsor_budget(sponsor)
                self.assertGreaterEqual(gross, net)
                self.assertGreater(gross, 0)
                if sponsor["id"] in expected_net:
                    self.assertEqual(net, expected_net[sponsor["id"]])

    def test_championship_cost_uses_net_assets(self):
        cup = self.market.championship_cost("porsche_cup_championship")
        self.assertEqual(cup["car_id"], "porsche_cup_996")
        self.assertEqual(cup["car_cost"], 15000.0)
        self.assertEqual(cup["trailer_id"], "enclosed_trailer")
        self.assertEqual(cup["trailer_cost"], 6250.0)
        self.assertEqual(cup["gear_cost"], 1140.0)
        self.assertFalse(cup["gear_included"])
        self.assertEqual(cup["season_cost"], 46620.0)

        ngt = self.market.championship_cost("fia_n_gt_championship", "porsche_911_rsr")
        self.assertEqual(ngt["car_cost"], 48750.0)
        self.assertEqual(ngt["trailer_cost"], 22500.0)
        self.assertGreater(ngt["gear_cost"], 0.0)

    def test_porsche_ngt_feeder_placement_selects_supplied_car(self):
        sponsor = next(
            row for row in self.market.sponsors if row["id"] == "porsche_ngt_programme"
        )
        win = [{
            "championship_id": "porsche_cup_championship",
            "car_object_id": "porsche_cup_996",
            "position": 1,
            "win": True,
            "source": "championship",
        }]
        third = [{
            **win[0],
            "position": 3,
            "win": False,
        }]
        sixth = [{
            **win[0],
            "position": 6,
            "win": False,
        }]
        wrong_car = [{
            **win[0],
            "car_object_id": "porsche_911_rsr",
        }]
        self.assertTrue(sponsor_feeder_allowed(sponsor, win))
        self.assertEqual(sponsor_supplied_car(sponsor, win), "porsche_911_rsr")
        self.assertTrue(sponsor_feeder_allowed(sponsor, third))
        self.assertEqual(sponsor_supplied_car(sponsor, third), "porsche_911_rs")
        self.assertFalse(sponsor_feeder_allowed(sponsor, sixth))
        self.assertEqual(sponsor_supplied_car(sponsor, sixth), "")
        self.assertFalse(sponsor_feeder_allowed(sponsor, wrong_car))
        self.assertEqual(sponsor_supplied_car(sponsor, wrong_car), "")

    def test_porsche_gt_requires_winning_ngt_in_rsr(self):
        sponsor = next(
            row for row in self.market.sponsors if row["id"] == "porsche_gt_programme"
        )
        win = [{
            "championship_id": "fia_n_gt_championship",
            "car_object_id": "porsche_911_rsr",
            "position": 1,
            "win": True,
            "source": "championship",
        }]
        second = [{
            **win[0],
            "position": 2,
            "win": False,
        }]
        self.assertTrue(sponsor_feeder_allowed(sponsor, win))
        self.assertEqual(sponsor_supplied_car(sponsor, win), "porsche_911_gt2_993")
        self.assertFalse(sponsor_feeder_allowed(sponsor, second))
        self.assertEqual(sponsor_supplied_car(sponsor, second), "")

    def test_best_bundle_stays_within_budget(self):
        opportunities = self.market.bundle_opportunities(
            ["hot_hatch_200_championship", "hot_hatch_300_championship"]
        )
        bundle = self.market.best_bundle(12000, opportunities)
        self.assertTrue(bundle["items"])
        self.assertLessEqual(bundle["cost"], 12000)
        self.assertGreater(bundle["visibility"], 0)


if __name__ == "__main__":
    unittest.main()
