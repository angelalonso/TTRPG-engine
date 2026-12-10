import json
import subprocess
import sys
import unittest
from pathlib import Path


PLUGIN = Path(__file__).parents[1] / "gtr2career" / "plugins" / "sponsor_negotiator.py"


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
        )
        state = json.loads(result.stdout.splitlines()[0])
        self.assertFalse(state["cold_call"])
        self.assertEqual(state["manager_level"], 4)
        self.assertIsNotNone(state["proposal_expires"])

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
            "--championships-won",
            "3",
        )
        first = json.loads(without_trophies.stdout.splitlines()[0])
        second = json.loads(with_trophies.stdout.splitlines()[0])
        self.assertGreater(second["racer_value"], first["racer_value"])
        self.assertGreater(second["sponsor_offer_value"], first["sponsor_offer_value"])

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


if __name__ == "__main__":
    unittest.main()
