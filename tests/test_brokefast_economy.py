import csv
import unittest
from pathlib import Path


ROOT = Path(__file__).parents[1]


class Gtr2CareerEconomyTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        with (ROOT / "brokefast" / "events.csv").open(newline="", encoding="utf-8") as handle:
            cls.events = {row["id"]: row for row in csv.DictReader(handle)}

    def test_market_flipping_no_longer_pays_easy_mode_profit(self):
        action = self.events["market_flipping"]
        self.assertEqual(action["entry_fee"], "5000")
        self.assertEqual(action["payout"], "6000")
        self.assertLessEqual(
            float(action["payout"]) - float(action["entry_fee"]),
            1000,
        )

    def test_fia_sponsor_payouts_remain_above_market_shortcut(self):
        self.assertGreater(float(self.events["act_sponsor_fia_ngt"]["payout"]), 6000)
        self.assertGreater(float(self.events["act_sponsor_fia_gt"]["payout"]), 6000)

    def test_crypto_trade_has_negative_expected_return(self):
        action = self.events["high_risk_crypto_trade"]
        expected_net = (
            float(action["success_rate"]) * float(action["payout"])
            - float(action["entry_fee"])
        )
        self.assertLess(expected_net, 0)

    def test_higher_tier_sponsors_require_manager_levels(self):
        self.assertEqual(self.events["act_sponsor_fia_ngt"]["required_object_ids"], "manager_international")
        self.assertEqual(self.events["act_sponsor_fia_gt"]["required_object_ids"], "manager_international")

    def test_national_sponsor_retainers_cover_baseline_professional_costs(self):
        with (ROOT / "brokefast" / "sponsors.csv").open(
            newline="", encoding="utf-8"
        ) as handle:
            sponsors = {
                row["id"]: row
                for row in csv.DictReader(handle)
                if row["tier"] == "national"
            }

        for sponsor_id, sponsor in sponsors.items():
            with self.subTest(sponsor_id=sponsor_id):
                self.assertGreaterEqual(float(sponsor["monthly_payment"]), 1700)

    def test_loans_have_bounded_repayment_obligations(self):
        with (ROOT / "brokefast" / "obligations.csv").open(newline="", encoding="utf-8") as handle:
            obligations = {row["event_id"]: row for row in csv.DictReader(handle)}
        for event_id in ("act_bank_loan", "act_personal_loan"):
            self.assertGreater(float(obligations[event_id]["amount"]), 0)
            self.assertGreater(int(obligations[event_id]["interval"]), 0)
            self.assertGreater(int(obligations[event_id]["max_payments"]), 0)

    def test_promotion_vehicle_bundle_prices_match_runway_balance_targets(self):
        with (ROOT / "brokefast" / "objects.csv").open(
            newline="", encoding="utf-8"
        ) as handle:
            objects = {row["id"]: row for row in csv.DictReader(handle)}

        expected_prices = {
            # the Caterham 320 is the cheaper step-up (40000) and the Radical
            # SR3 RS the costlier one (45000) - promotion priority follows the
            # same order
            "radical_sr3_rs": "45000",
            "porsche_cup_996": "60000",
            "tvr_tuscan_t400r": "170000",
            "motorhome": "90000",
        }
        for object_id, expected_price in expected_prices.items():
            with self.subTest(object_id=object_id):
                self.assertEqual(objects[object_id]["price"], expected_price)


if __name__ == "__main__":
    unittest.main()
