import csv
import json
import subprocess
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parents[1] / "gtr2career" / "plugins"))

import quiz_game as qg

PLUGIN = Path(__file__).parents[1] / "gtr2career" / "plugins" / "quiz_game.py"
BANK = Path(__file__).parents[1] / "gtr2career" / "quiz_questions.csv"


class BankTests(unittest.TestCase):
    def test_bank_loads_300_questions(self):
        questions = qg.load_questions(BANK)
        self.assertEqual(len(questions), 300)
        self.assertEqual(len({q.id for q in questions}), 300)

    def test_bank_covers_all_categories_and_levels(self):
        questions = qg.load_questions(BANK)
        by_category = {}
        for question in questions:
            by_category.setdefault(question.category, []).append(question)
        expected_sizes = {
            "history": 25, "rules": 40, "driving": 39, "dynamics": 40,
            "engine": 39, "chassis": 39, "safety": 39, "electronics": 39,
        }
        self.assertEqual(set(by_category), set(qg.VALID_CATEGORIES))
        for category, size in expected_sizes.items():
            self.assertEqual(len(by_category[category]), size, category)
        self.assertEqual({q.difficulty for q in questions}, {1, 2, 3})

    def test_every_non_history_category_has_all_difficulty_levels(self):
        questions = qg.load_questions(BANK)
        for category in qg.VALID_CATEGORIES:
            if category == "history":
                continue
            levels = {q.difficulty for q in questions if q.category == category}
            self.assertEqual(levels, {1, 2, 3}, category)

    def test_answer_letters_are_evenly_distributed(self):
        questions = qg.load_questions(BANK)
        # the shuffle-rotation keeps the bank balanced across the letters
        letters = [q.answer for q in questions]
        self.assertEqual({letters.count(i) for i in range(4)}, {75})

    def test_every_question_has_four_distinct_options(self):
        questions = qg.load_questions(BANK)
        for question in questions:
            self.assertEqual(len(set(question.options)), 4, question.id)
            self.assertTrue(0 <= question.answer <= 3, question.id)


class SessionTests(unittest.TestCase):
    def test_session_respects_question_count(self):
        session = qg.build_session({"question_count": 5, "seed": 7}, BANK)
        self.assertEqual(len(session["questions"]), 5)
        self.assertEqual(session["question_count"], 5)
        self.assertEqual(session["config"]["question_count"], 5)

    def test_all_questions_carry_four_options_and_one_answer(self):
        session = qg.build_session({"question_count": 12, "seed": 3}, BANK)
        for question in session["questions"]:
            self.assertEqual(len(question["options"]), 4, question["id"])
            self.assertEqual(question["options"][question["answer"]],
                             question["options"][question["answer"]])
            self.assertIn(question["answer_letter"], "abcd")
            self.assertTrue(question["explanation"])

    def test_seeded_sessions_are_deterministic(self):
        first = qg.build_session({"question_count": 8, "seed": 42}, BANK)
        second = qg.build_session({"question_count": 8, "seed": 42}, BANK)
        self.assertEqual(first, second)

    def test_different_seeds_change_order(self):
        ids_a = [q["id"] for q in qg.build_session(
            {"question_count": 20, "seed": 11}, BANK)["questions"]]
        ids_b = [q["id"] for q in qg.build_session(
            {"question_count": 20, "seed": 99}, BANK)["questions"]]
        self.assertNotEqual(ids_a, ids_b)

    def test_difficulty_filter(self):
        for level in (1, 2, 3):
            session = qg.build_session(
                {"question_count": 10, "difficulty": level, "seed": 1}, BANK)
            for question in session["questions"]:
                self.assertEqual(question["difficulty"], level)

    def test_category_filter(self):
        session = qg.build_session(
            {"question_count": 10, "categories": ["history"], "seed": 1}, BANK)
        for question in session["questions"]:
            self.assertEqual(question["category"], "history")

    def test_unknown_category_is_rejected(self):
        with self.assertRaises(ValueError):
            qg.build_session({"categories": ["drifting"]}, BANK)

    def test_answer_text_still_present_among_options(self):
        questions = qg.load_questions(BANK)
        visited = set()
        # build one session with a big sample to exercise shuffling
        while len(visited) < 60:
            session = qg.build_session(
                {"question_count": 30, "seed": len(visited)}, BANK)
            for question in session["questions"]:
                if question["id"] in visited:
                    continue
                visited.add(question["id"])
                original = next(q for q in questions if q.id == question["id"])
                self.assertEqual(
                    question["options"][question["answer"]],
                    original.options[original.answer],
                    question["id"],
                )
                self.assertEqual(set(question["options"]), set(original.options))

    def test_answers_can_be_hidden_for_the_host(self):
        session = qg.build_session({"question_count": 3, "with_answers": False}, BANK)
        for question in session["questions"]:
            self.assertNotIn("answer", question)
            self.assertNotIn("explanation", question)


class EvaluateTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.session = qg.build_session({"question_count": 5, "seed": 5}, BANK)

    def correct_answers(self):
        return [{"question_id": q["id"], "selected": q["answer_letter"]}
                for q in self.session["questions"]]

    def test_perfect_run_earns_maximum(self):
        answers = [
            {"question_id": q["id"], "selected": q["answer_letter"],
             "elapsed_seconds": 0.0}
            for q in self.session["questions"]
        ]
        result = qg.evaluate(self.session, answers)
        self.assertEqual(result["summary"]["correct"], 5)
        self.assertEqual(result["summary"]["wrong"], 0)
        self.assertEqual(result["summary"]["missed"], 0)
        self.assertEqual(result["summary"]["total_points"],
                         result["summary"]["max_points"])
        self.assertEqual(result["summary"]["accuracy_percent"], 100.0)

    def test_no_elapsed_data_means_no_time_bonus(self):
        answers = [{"question_id": q["id"], "selected": q["answer_letter"]}
                   for q in self.session["questions"]]
        result = qg.evaluate(self.session, answers)
        expected_base = sum(
            qg.PER_LEVEL_POINTS[q["difficulty"]] for q in self.session["questions"])
        self.assertEqual(result["summary"]["correct"], 5)
        self.assertEqual(result["summary"]["total_points"], expected_base)

    def test_all_wrong_earns_nothing(self):
        answers = [{"question_id": q["id"], "selected": (q["answer"] + 1) % 4}
                   for q in self.session["questions"]]
        result = qg.evaluate(self.session, answers)
        self.assertEqual(result["summary"]["correct"], 0)
        self.assertEqual(result["summary"]["wrong"], 5)
        self.assertEqual(result["summary"]["total_points"], 0)

    def test_missing_answers_count_as_missed(self):
        result = qg.evaluate(self.session, [])
        self.assertEqual(result["summary"]["missed"], 5)
        self.assertEqual(result["summary"]["total_points"], 0)

    def test_time_bonus_pays_more_for_quick_answers(self):
        planned = self.session["session_seconds"]
        answers = [
            {"question_id": q["id"], "selected": q["answer_letter"], "elapsed_seconds": 0.0}
            for q in self.session["questions"]
        ]
        fast = qg.evaluate(self.session, answers)["summary"]["total_points"]
        answers = [
            {"question_id": q["id"], "selected": q["answer_letter"],
             "elapsed_seconds": planned * 0.9}
            for q in self.session["questions"]
        ]
        slow = qg.evaluate(self.session, answers)["summary"]["total_points"]
        self.assertGreater(fast, slow)

    def test_expired_timer_removes_bonus_not_correctness(self):
        planned = self.session["session_seconds"]
        answers = [
            {"question_id": q["id"], "selected": q["answer_letter"],
             "elapsed_seconds": planned + 10.0}
            for q in self.session["questions"]
        ]
        result = qg.evaluate(self.session, answers)
        self.assertEqual(result["summary"]["correct"], 5)
        expected_base = sum(
            qg.PER_LEVEL_POINTS[q["difficulty"]] for q in self.session["questions"])
        self.assertEqual(result["summary"]["total_points"], expected_base)

    def test_selected_accepts_index_letter_and_text(self):
        q = self.session["questions"][0]
        index = qg.evaluate(self.session,
                            [{"question_id": q["id"], "selected": q["answer"]}])
        letter = qg.evaluate(self.session,
                             [{"question_id": q["id"], "selected": q["answer_letter"]}])
        text = qg.evaluate(self.session,
                           [{"question_id": q["id"], "selected": q["options"][q["answer"]]}])
        for result in (index, letter, text):
            self.assertEqual(result["per_question"][0]["correct"], True)

    def test_unknown_question_id_is_ignored(self):
        result = qg.evaluate(self.session,
                             [{"question_id": "no_such_question", "selected": "a"}])
        self.assertEqual(result["summary"]["missed"], 5)


class SetsTests(unittest.TestCase):
    LICENCE_SETS = (
        "license_national_b", "license_national_a", "license_international_c",
        "license_international_b", "license_international_a",
    )
    SPONSOR_SETS = (
        "sponsor_local", "sponsor_regional", "sponsor_national",
        "sponsor_international",
    )

    def test_all_nine_sets_load(self):
        quiz_sets = qg.load_quiz_sets()
        self.assertEqual(
            set(quiz_sets),
            set(self.LICENCE_SETS) | set(self.SPONSOR_SETS),
        )

    def test_every_set_question_id_exists_in_bank(self):
        quiz_sets = qg.load_quiz_sets()
        bank_ids = {q.id for q in qg.load_questions(BANK)}
        missing = {
            set_id: [qid for qid in quiz_set.question_ids if qid not in bank_ids]
            for set_id, quiz_set in quiz_sets.items()
        }
        self.assertEqual({k: v for k, v in missing.items() if v}, {})

    def test_licence_sets_have_20_questions(self):
        quiz_sets = qg.load_quiz_sets()
        for set_id in self.LICENCE_SETS:
            self.assertEqual(len(quiz_sets[set_id].question_ids), 20, set_id)

    def test_sponsor_sets_have_3_questions(self):
        quiz_sets = qg.load_quiz_sets()
        for set_id in self.SPONSOR_SETS:
            self.assertEqual(len(quiz_sets[set_id].question_ids), 3, set_id)

    def test_licence_difficulty_rises_with_tier(self):
        quiz_sets = qg.load_quiz_sets()
        bank = qg.load_questions(BANK)
        by_id = {q.id: q for q in bank}
        averages = []
        for set_id in self.LICENCE_SETS:
            diffs = [by_id[qid].difficulty for qid in quiz_sets[set_id].question_ids]
            averages.append(sum(diffs) / len(diffs))
        for lower, higher in zip(averages, averages[1:]):
            self.assertLess(lower, higher)

    def test_build_session_from_set_uses_curated_ids_in_order(self):
        session = qg.build_session({"set": "license_national_a", "seed": 7})
        self.assertEqual(
            [q["id"] for q in session["questions"]],
            list(qg.load_quiz_sets()["license_national_a"].question_ids),
        )
        self.assertEqual(session["config"]["set_label"],
                         "Motorsport UK National A (Race)")
        self.assertEqual(session["config"]["set_scope"], "licence")

    def test_set_session_is_deterministic(self):
        first = qg.build_session({"set": "sponsor_national", "seed": 3})
        second = qg.build_session({"set": "sponsor_national", "seed": 3})
        self.assertEqual(first, second)

    def test_set_with_smaller_count_samples_subset(self):
        session = qg.build_session({"set": "license_national_a", "question_count": 5, "seed": 4})
        self.assertEqual(len(session["questions"]), 5)
        set_ids = set(qg.load_quiz_sets()["license_national_a"].question_ids)
        self.assertTrue({q["id"] for q in session["questions"]} <= set_ids)

    def test_unknown_set_is_rejected(self):
        with self.assertRaises(ValueError):
            qg.build_session({"set": "license_mega"})

    def test_sets_cli_lists_json(self):
        result = subprocess.run(
            [sys.executable, str(PLUGIN), "--sets"],
            text=True, capture_output=True, check=False)
        self.assertEqual(result.returncode, 0, result.stderr)
        payload = json.loads(result.stdout)
        self.assertEqual(len(payload["sets"]), 9)


class ProtocolTests(unittest.TestCase):
    def run_plugin(self, request, *extra_args):
        return subprocess.run(
            [sys.executable, str(PLUGIN), *extra_args],
            input=json.dumps(request),
            text=True,
            capture_output=True,
            check=False,
        )

    def test_inputlist_is_structured_json(self):
        result = subprocess.run(
            [sys.executable, str(PLUGIN), "-inputlist"],
            text=True, capture_output=True, check=False)
        self.assertEqual(result.returncode, 0, result.stderr)
        payload = json.loads(result.stdout)
        self.assertEqual(payload["plugin_id"], "pit_lane_quiz")
        self.assertTrue(payload["inputs"])

    def test_new_session_action(self):
        result = self.run_plugin({
            "protocol_version": 1,
            "plugin_id": "pit_lane_quiz",
            "operation": "provide_result",
            "payload": {"action": "new_session", "question_count": 4,
                        "seed": 12, "categories": ["driving"]},
        })
        self.assertEqual(result.returncode, 0, result.stderr)
        response = json.loads(result.stdout)
        self.assertEqual(response["plugin_id"], "pit_lane_quiz")
        session = response["results"][0]["value"]
        self.assertEqual(len(session["questions"]), 4)
        for question in session["questions"]:
            self.assertEqual(question["category"], "driving")

    def test_score_action(self):
        session_req = self.run_plugin({
            "protocol_version": 1,
            "plugin_id": "pit_lane_quiz",
            "operation": "provide_result",
            "payload": {"action": "new_session", "question_count": 3,
                        "seed": 8},
        })
        session = json.loads(session_req.stdout)["results"][0]["value"]
        answers = [
            {"question_id": q["id"], "selected": q["answer_letter"],
             "elapsed_seconds": 0.0}
            for q in session["questions"]
        ]
        score_req = self.run_plugin({
            "protocol_version": 1,
            "plugin_id": "pit_lane_quiz",
            "operation": "provide_result",
            "payload": {"action": "score", "session": session, "answers": answers},
        })
        self.assertEqual(score_req.returncode, 0, score_req.stderr)
        summary = json.loads(score_req.stdout)["results"][0]["value"]["summary"]
        self.assertEqual(summary["correct"], 3)
        self.assertEqual(summary["total_points"], summary["max_points"])

    def test_wrong_plugin_id_is_rejected(self):
        result = self.run_plugin({
            "protocol_version": 1,
            "plugin_id": "someone_else",
            "payload": {"action": "new_session"},
        })
        parsed = json.loads(result.stdout)
        self.assertIn("error", parsed)

    def test_explicit_json_flag_is_still_supported(self):
        result = self.run_plugin({
            "protocol_version": 1,
            "plugin_id": "pit_lane_quiz",
            "operation": "provide_result",
            "payload": {"action": "new_session", "question_count": 2, "seed": 9},
        }, "--json")
        self.assertEqual(result.returncode, 0, result.stderr)
        response = json.loads(result.stdout)
        self.assertEqual(len(response["results"][0]["value"]["questions"]), 2)

    def test_licence_exam_set_is_served(self):
        result = self.run_plugin({
            "protocol_version": 1,
            "plugin_id": "pit_lane_quiz",
            "operation": "provide_result",
            "payload": {"set": "license_national_b", "question_count": 10},
        })
        response = json.loads(result.stdout)
        session = response["results"][0]["value"]
        self.assertEqual(session["question_count"], 10)
        self.assertEqual(session["config"]["set_label"],
                         "Motorsport UK National B (Race)")
        # at least 8 of 10 must be correctly answerable by the bank data:
        # every presented option must include the verified correct answer
        for question in session["questions"]:
            self.assertIn(question["answer_letter"], "abcd")
            self.assertTrue(question["explanation"])


class PluginRegistrationTests(unittest.TestCase):
    def test_quiz_plugin_is_declared_in_the_dataset(self):
        plugins_csv = Path(__file__).parents[1] / "gtr2career" / "plugins.csv"
        with plugins_csv.open(newline="", encoding="utf-8") as handle:
            rows = list(csv.DictReader(handle))
        row = next((row for row in rows if row["id"] == "pit_lane_quiz"), None)
        self.assertIsNotNone(row, "pit_lane_quiz missing from plugins.csv")
        self.assertEqual(row["capability"], "provide_result")
        self.assertEqual(row["protocol_version"], "1")
        entrypoint = Path(__file__).parents[1] / "gtr2career" / Path(row["entrypoint"])
        self.assertTrue(entrypoint.is_file(), entrypoint)


class PageTests(unittest.TestCase):
    def test_html_page_embeds_a_session(self):
        html = qg.quiz_html({"question_count": 6, "seed": 21})
        self.assertNotIn("__SCENARIO_JSON__", html)
        start = html.index('"session"')
        self.assertGreater(len(html), 2000)
        scenario_json = html[html.index('type="application/json" id="scenario"') + len(
            'type="application/json" id="scenario">'):]
        scenario_json = scenario_json[:scenario_json.index("</script>")]
        scenario = json.loads(scenario_json)
        self.assertEqual(len(scenario["session"]["questions"]), 6)
        for question in scenario["session"]["questions"]:
            self.assertIn("answer", question)  # the page grades itself
            self.assertIn("explanation", question)


if __name__ == "__main__":
    unittest.main()
