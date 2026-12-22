import json
import subprocess
import sys
import unittest
from pathlib import Path


PLUGIN = Path(__file__).parents[1] / "gtr2career" / "plugins" / "sponsor_negotiator.py"
PLUGINS = PLUGIN.parent


class SponsorPluginTests(unittest.TestCase):
    def run_plugin(self, actions, *extra):
        request = "\n".join(json.dumps({"action_id": action}) for action in actions) + "\n"
        return subprocess.run(
            [
                sys.executable,
                str(PLUGIN),
                "--json",
                "--seed",
                "7",
                "--results",
                "80",
                "--exp",
                "20",
                "--license-level",
                "7",
                *extra,
            ],
            input=request,
            text=True,
            capture_output=True,
            check=False,
        )

    def test_protocol_emits_initial_and_terminal_json(self):
        result = self.run_plugin(["logic_rebuttal"] * 8)
        self.assertEqual(result.returncode, 0, result.stderr)
        messages = [json.loads(line) for line in result.stdout.splitlines()]
        self.assertEqual(messages[0]["status"], "ONGOING")
        self.assertIn(messages[-1]["status"], {"SIGNED", "BANNED", "REJECTED"})
        self.assertIn("starting sponsor negotiation", result.stderr)

    def test_invalid_action_is_reported_without_corrupting_state(self):
        result = self.run_plugin(["not_an_option", "charm"])
        messages = [json.loads(line) for line in result.stdout.splitlines()]
        self.assertEqual(messages[1]["status"], "ERROR")
        self.assertEqual(messages[2]["status"], "ONGOING")

    def test_help_is_available(self):
        result = subprocess.run(
            [sys.executable, str(PLUGIN), "--help"],
            text=True,
            capture_output=True,
            check=False,
        )
        self.assertEqual(result.returncode, 0)
        self.assertIn("--agent-level", result.stdout)

    def test_parameter_effect_help_is_available(self):
        result = subprocess.run(
            [sys.executable, str(PLUGIN), "--help-effects"],
            text=True,
            capture_output=True,
            check=False,
        )
        self.assertEqual(result.returncode, 0)
        self.assertIn("Having an agent adds 8 attraction", result.stdout)
        self.assertIn("agent_level * 8", result.stdout)

    def test_local_sponsors_are_tier_filtered_and_cold_calls_are_conservative(self):
        result = self.run_plugin(
            [],
            "--dataset-path",
            str(PLUGIN.parents[1]),
            "--race-tier",
            "local",
            "--scope",
            "race",
        )
        state = json.loads(result.stdout.splitlines()[0])
        self.assertTrue(state["cold_call"])
        self.assertIsNone(state["proposal_expires"])
        self.assertEqual(
            {
                sponsor["tier"]
                for sponsor in state["sponsors"]
                if sponsor["proposal_available"]
            },
            {"local"},
        )
        self.assertLess(
            state["proposal"]["initial_money"],
            state["ideal_proposal"]["initial_money"],
        )

    def test_manager_proposals_expire_and_include_manager_level(self):
        result = self.run_plugin(
            [],
            "--dataset-path",
            str(PLUGIN.parents[1]),
            "--has-agent",
            "--agent-level",
            "4",
            "--approach",
            "proposal",
            "--race-tier",
            "national",
            "--exp",
            "1000",
        )
        state = json.loads(result.stdout.splitlines()[0])
        self.assertFalse(state["cold_call"])
        self.assertEqual(state["manager_level"], 4)
        self.assertIsNotNone(state["proposal_expires"])

    def test_porsche_factory_supplied_car_depends_on_feeder_placement(self):
        base = [
            sys.executable,
            str(PLUGIN),
            "--json",
            "--seed",
            "7",
            "--dataset-path",
            str(PLUGIN.parents[1]),
            "--sponsor",
            "porsche_ngt_programme",
            "--exp",
            "1200",
            "--license-level",
            "7",
            "--race-tier",
            "continental",
            "--scope",
            "championship",
            "--target-id",
            "fia_n_gt_championship",
            "--has-agent",
            "--agent-level",
            "3",
        ]

        def run(position: int, car_id: str = "porsche_cup_996", win: bool = False):
            results = [{
                "championship_id": "porsche_cup_championship",
                "car_object_id": car_id,
                "position": position,
                "win": win,
                "source": "championship",
            }]
            return subprocess.run(
                base + ["--feeder-results", json.dumps(results)],
                text=True,
                capture_output=True,
                check=False,
            )

        winner = run(1, win=True)
        self.assertEqual(winner.returncode, 0, winner.stderr)
        winner_state = json.loads(winner.stdout.splitlines()[0])
        self.assertEqual(winner_state["supplied_car_object_id"], "porsche_911_rsr")
        self.assertTrue(winner_state["ideal_proposal"]["car"])

        fifth = run(5)
        self.assertEqual(fifth.returncode, 0, fifth.stderr)
        fifth_state = json.loads(fifth.stdout.splitlines()[0])
        self.assertEqual(fifth_state["supplied_car_object_id"], "porsche_911_rs")
        self.assertTrue(fifth_state["ideal_proposal"]["car"])

        sixth = run(6)
        self.assertEqual(sixth.returncode, 2)
        self.assertIn("qualifying feeder result", sixth.stdout)

        wrong_car = run(1, car_id="porsche_911_rsr", win=True)
        self.assertEqual(wrong_car.returncode, 2)
        self.assertIn("qualifying feeder result", wrong_car.stdout)

    def test_manager_offer_rendering_prioritizes_next_step_then_coverage(self):
        sys.path.insert(0, str(PLUGINS))
        from manager_advisor import render_offer_list

        html = render_offer_list({
            "manager_offers": [
                {
                    "event_id": "current",
                    "name": "Current Sponsor",
                    "target_name": "Current Championship",
                    "route_rank": 1,
                    "season_cost": 20000,
                    "coverage": 0.99,
                    "sponsor_payouts": "1:10000",
                },
                {
                    "event_id": "next_low",
                    "name": "Next Step Low Coverage",
                    "target_name": "Next Championship",
                    "route_rank": 2,
                    "next_step": True,
                    "next_step_edge_type": "promotion",
                    "next_step_reason": "Move up",
                    "next_step_minimum_position": 5,
                    "season_cost": 30000,
                    "coverage": 0.4,
                    "manager_penalty": 0.2,
                    "effective_coverage": 0.32,
                },
                {
                    "event_id": "next_high",
                    "name": "Next Step High Coverage",
                    "target_name": "Next Championship",
                    "route_rank": 2,
                    "next_step": True,
                    "next_step_edge_type": "promotion",
                    "next_step_reason": "Move up",
                    "next_step_minimum_position": 1,
                    "season_cost": 45000,
                    "coverage": 0.8,
                },
            ]
        })
        self.assertLess(html.index("Next Step High Coverage"), html.index("Next Step Low Coverage"))
        self.assertLess(html.index("Next Step Low Coverage"), html.index("Current Sponsor"))
        self.assertIn("Next step", html)
        self.assertIn("Current championship", html)
        self.assertIn("Package covers 80% of £45,000 estimated season costs", html)
        self.assertIn("Result requirement: Win the championship", html)
        self.assertIn("Result requirement: Finish in the top 5", html)
        self.assertIn(
            "Manager-adjusted coverage: 32% (20% influence reduction)", html
        )

    def test_rejection_identifies_package_limit(self):
        result = self.run_plugin(
            [],
            "--dataset-path",
            str(PLUGIN.parents[1]),
            "--sponsor",
            "local_repairmen",
            "--exp",
            "20",
            "--license-level",
            "7",
            "--scope",
            "year",
            "--approach",
            "proposal",
        )
        state = json.loads(result.stdout.splitlines()[0])
        request = json.dumps(
            {
                "action_id": "counter_proposal",
                "proposal": {
                    **state["proposal"],
                    "initial_money": 1_000_000,
                    "monthly_payment": 1_000_000,
                },
            }
        ) + "\n"
        response = subprocess.run(
            [
                sys.executable,
                str(PLUGIN),
                "--json",
                "--seed",
                "7",
                "--dataset-path",
                str(PLUGIN.parents[1]),
                "--sponsor",
                "local_repairmen",
                "--exp",
                "20",
                "--license-level",
                "7",
                "--scope",
                "year",
                "--approach",
                "proposal",
            ],
            input=request,
            text=True,
            capture_output=True,
            check=False,
        )
        rejected = json.loads(response.stdout.splitlines()[1])
        self.assertEqual(rejected["status"], "REJECTED")
        self.assertIn("exceeds the sponsor limit", rejected["final_log"])
        self.assertIn("package", rejected["final_log"])
        self.assertIn("limit", rejected["final_log"])

    def test_world_sponsors_are_available_to_high_level_manager(self):
        result = self.run_plugin(
            [],
            "--dataset-path",
            str(PLUGIN.parents[1]),
            "--has-agent",
            "--agent-level",
            "5",
            "--exp",
            "850",
            "--race-tier",
            "world",
            "--scope",
            "championship",
            "--target-id",
            "fia_gt_championship",
        )
        state = json.loads(result.stdout.splitlines()[0])
        available_world = [
            sponsor for sponsor in state["sponsors"]
            if sponsor["tier"] == "world" and sponsor["proposal_available"]
        ]
        self.assertTrue(available_world)

    def test_championship_trophies_increase_sponsor_value(self):
        without_trophies = self.run_plugin(
            [],
            "--dataset-path",
            str(PLUGIN.parents[1]),
            "--race-tier",
            "national",
            "--scope",
            "championship",
            "--exp",
            "1000",
            "--has-agent",
            "--agent-level",
            "2",
            "--championships-won",
            "0",
        )
        with_trophies = self.run_plugin(
            [],
            "--dataset-path",
            str(PLUGIN.parents[1]),
            "--race-tier",
            "national",
            "--scope",
            "championship",
            "--exp",
            "1000",
            "--has-agent",
            "--agent-level",
            "2",
            "--championships-won",
            "3",
        )
        first = json.loads(without_trophies.stdout.splitlines()[0])
        second = json.loads(with_trophies.stdout.splitlines()[0])
        self.assertGreater(second["racer_value"], first["racer_value"])
        self.assertGreaterEqual(second["sponsor_offer_value"], first["sponsor_offer_value"])
        self.assertLessEqual(second["sponsor_offer_value"], second["sponsor_budget"])

    def test_manager_commission_comes_from_the_gross_sponsor_budget(self):
        result = self.run_plugin(
            [],
            "--dataset-path",
            str(PLUGIN.parents[1]),
            "--race-tier",
            "national",
            "--scope",
            "championship",
            "--exp",
            "1000",
            "--has-agent",
            "--agent-level",
            "2",
        )
        state = json.loads(result.stdout.splitlines()[0])
        self.assertEqual(state["manager_commission_percent"], 0.1)
        self.assertEqual(state["sponsor_budget_gross"], state["sponsor_budget"])
        self.assertAlmostEqual(
            state["manager_commission"],
            round(state["sponsor_budget"] * state["manager_commission_percent"]),
            delta=1,
            msg="commission remains the configured percentage of the gross package",
        )

    def test_manager_level_is_exposed_for_professional_request(self):
        result = self.run_plugin(
            [],
            "--dataset-path",
            str(PLUGIN.parents[1]),
            "--race-tier",
            "national",
            "--scope",
            "championship",
            "--championships-won",
            "5",
            "--exp",
            "1000",
            "--has-agent",
            "--agent-level",
            "4",
        )
        state = json.loads(result.stdout.splitlines()[0])
        self.assertEqual(state["manager_level"], 4)
        self.assertTrue(state["approaching_sponsors"])

    def test_explicit_sponsor_selection_enforces_race_tier_and_manager(self):
        result = subprocess.run(
            [
                sys.executable, str(PLUGIN), "--json", "--dataset-path",
                str(PLUGIN.parents[1]), "--sponsor", "world_apex",
                "--race-tier", "local", "--exp", "1000", "--license-level", "7",
            ],
            text=True,
            capture_output=True,
            check=False,
        )
        self.assertEqual(result.returncode, 2)
        self.assertIn("not interested in local races", result.stdout)

    def test_counterproposal_keeps_vehicle_and_terms_when_sponsor_accepts(self):
        base = [
            sys.executable, str(PLUGIN), "--json", "--seed", "7",
            "--dataset-path", str(PLUGIN.parents[1]),
            "--sponsor", "national_fuels", "--race-tier", "national",
            "--scope", "year", "--approach", "proposal",
            "--exp", "1000", "--license-level", "7",
            "--has-agent", "--agent-level", "2",
        ]
        initial_result = subprocess.run(
            base, input="", text=True, capture_output=True, check=False
        )
        initial = json.loads(initial_result.stdout.splitlines()[0])
        proposal = {
            **initial["proposal"],
            "car": True,
            "dnf_penalty": 30000,
        }
        request = json.dumps({
            "action_id": "counter_proposal",
            "car_object_id": "btcc_1997_bmw_320i",
            "car_value": 60000,
            "proposal": proposal,
        }) + "\n"
        result = subprocess.run(
            base, input=request, text=True, capture_output=True, check=False
        )
        messages = [json.loads(line) for line in result.stdout.splitlines()]
        signed = messages[-1]
        self.assertEqual(signed["status"], "SIGNED")
        self.assertTrue(signed["proposal"]["car"])
        self.assertEqual(signed["proposal"]["dnf_penalty"], 30000)
        self.assertTrue(signed["agreement"]["car"])
        self.assertEqual(
            signed["agreement"]["car_object_id"], "btcc_1997_bmw_320i"
        )

    def test_counterproposal_below_player_walkaway_is_not_signed(self):
        result = subprocess.run(
            [
                sys.executable, str(PLUGIN), "--json", "--dataset-path",
                str(PLUGIN.parents[1]), "--sponsor", "local_repairmen",
                "--race-tier", "local", "--exp", "100", "--license-level", "7",
            ],
            input=json.dumps({
                "action_id": "counter_proposal",
                "proposal": {
                    "initial_money": 0, "monthly_payment": 0,
                    "maintenance": False, "entry_fees": False, "gear": False,
                    "car": False, "result_bonus": 0, "dnf_penalty": 0,
                },
            }) + "\n",
            text=True,
            capture_output=True,
            check=False,
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        messages = [json.loads(line) for line in result.stdout.splitlines()]
        self.assertEqual(messages[1]["status"], "BELOW_RESERVATION")
        self.assertIn("minimum acceptable value", messages[1]["error"])

    def test_sponsor_counter_preserves_the_player_term_mix(self):
        result = subprocess.run(
            [
                sys.executable, str(PLUGIN), "--json", "--dataset-path",
                str(PLUGIN.parents[1]), "--sponsor", "national_apex_dynamics",
                "--race-tier", "national", "--scope", "championship",
                "--target-id", "porsche_cup_championship",
                "--target-name", "Porsche Cup Championship",
                "--exp", "400", "--license-level", "7",
                "--has-agent", "--agent-level", "2",
                "--seed", "11",
            ],
            input=json.dumps({
                "action_id": "counter_proposal",
                "proposal": {
                    "initial_money": 27000, "monthly_payment": 0,
                    "maintenance": False, "entry_fees": False, "gear": False,
                    "car": False, "result_bonus": 0, "dnf_penalty": 0,
                },
            }) + "\n",
            text=True,
            capture_output=True,
            check=False,
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        messages = [json.loads(line) for line in result.stdout.splitlines()]
        self.assertEqual(messages[0]["sponsor_id"], "national_apex_dynamics")
        self.assertEqual(messages[1]["status"], "ONGOING")
        counter = messages[1]["proposal"]
        # The player asked for cash only: the sponsor's counter keeps the same
        # mix (no car, no support) and scales the cash toward its value.
        self.assertFalse(counter["car"])
        self.assertFalse(counter["maintenance"])
        self.assertFalse(counter["entry_fees"])
        self.assertFalse(counter["gear"])
        self.assertGreater(counter["initial_money"], 0)


if __name__ == "__main__":
    unittest.main()
