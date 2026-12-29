#!/usr/bin/env python3
"""Pit Lane Quiz: a timed four-answer knowledge mini-game for race engineers,
mechanics and drivers.

Standalone play opens a themed HTML5 page in the browser (question, four
answers, per-question countdown timer, scoring and explanations):

    python3 gtr2career/plugins/quiz_game.py --html --open

Headless use follows the same form as the other plugins under
``gtr2career/plugins/``:

* ``--json``      one plugin-protocol JSON request on stdin, one response,
                  for the later engine integration (``new_session`` /
                  ``score`` actions);
* ``--session``   print the JSON of a generated quiz session for inspection;
* ``-inputlist``  print the structured input list understood by the plugin.

Questions come from ``gtr2career/quiz_questions.csv`` (category, difficulty,
question, four options, correct answer, explanation).  A session is a
step-up random sample of the bank: options are re-shuffled per question, the
per-question timer is fixed, and scoring rewards a correct answer plus a
fraction of a difficulty-based time bonus for answering quickly.
"""

from __future__ import annotations

import argparse
import csv
import json
import random
import sys
import tempfile
import webbrowser
from dataclasses import dataclass
from pathlib import Path
from typing import Any, Dict, List, Optional, Sequence, Tuple


PLUGIN_ID = "pit_lane_quiz"
PROTOCOL_VERSION = 1
RESULT_SCHEMA_VERSION = 1

DEFAULT_QUESTION_COUNT = 10
DEFAULT_SESSION_SECONDS = 20  # per-question countdown
DEFAULT_DIFFICULTY = 0        # 0 = any level, otherwise 1..3
DEFAULT_WITH_ANSWERS = True

# difficulty -> base points for a correct answer
PER_LEVEL_POINTS = {1: 100, 2: 200, 3: 300}
# difficulty -> maximum time bonus for answering instantly
TIME_BONUS_MAX: Dict[int, int] = {1: 50, 2: 100, 3: 150}

VALID_CATEGORIES = (
    "history", "rules", "driving", "dynamics",
    "engine", "chassis", "safety", "electronics",
)
# Accept friendlier spellings from callers; value is the canonical category.
CATEGORY_ALIASES: Dict[str, str] = {
    "all": "__all__",
    "mechanics": "chassis",
    "chassis_mechanics": "chassis",
    "car_dynamics": "dynamics",
    "aero": "dynamics",
    "aerodynamics": "dynamics",
    "engine_powertrain": "engine",
    "powertrain": "engine",
    "flags": "rules",
    "racecraft": "rules",
    "strategy": "rules",
    "racing_rules": "rules",
    "driver": "driving",
    "driving_technique": "driving",
    "technique": "driving",
    "electronics_data": "electronics",
    "electrical": "electronics",
    "data": "electronics",
    "telemetry": "electronics",
}

CSV_FILENAME = "quiz_questions.csv"
QUIZ_SETS_FILENAME = "quiz_sets.csv"
HTML_TEMPLATE_PATH = Path(__file__).resolve().parent / "quiz_page.html"


@dataclass(frozen=True)
class Question:
    """One question row loaded from the quiz question bank CSV."""

    id: str
    category: str
    difficulty: int
    text: str
    options: Tuple[str, str, str, str]
    answer: int           # index (0..3) of the correct option
    explanation: str

    @classmethod
    def from_row(cls, row: Dict[str, str]) -> "Question":
        answer_letter = row.get("answer", "").strip().lower()
        if answer_letter not in "abcd":
            raise ValueError(f"question {row.get('id', '?')}: bad answer letter {answer_letter!r}")
        try:
            difficulty = int(str(row.get("difficulty", "0") or "0").strip())
        except (TypeError, ValueError) as error:
            raise ValueError(
                f"question {row.get('id', '?')}: bad difficulty {row.get('difficulty')!r}"
            ) from error
        if difficulty not in PER_LEVEL_POINTS:
            raise ValueError(
                f"question {row.get('id', '?')}: unsupported difficulty {difficulty}"
            )
        options = tuple(row.get(f"option_{letter}", "").strip() for letter in "abcd")
        if any(not option for option in options):
            raise ValueError(f"question {row.get('id', '?')}: empty option")
        if len(set(options)) != 4:
            raise ValueError(f"question {row.get('id', '?')}: duplicate options")
        return cls(
            id=row.get("id", "").strip(),
            category=row.get("category", "").strip().lower(),
            difficulty=difficulty,
            text=row.get("question", "").strip(),
            options=options,
            answer="abcd".index(answer_letter),
            explanation=row.get("explanation", "").strip(),
        )


def default_questions_path() -> Path:
    """The question bank lives next to the plugin's parent directory."""
    return Path(__file__).resolve().parents[1] / CSV_FILENAME


def load_questions(path: Optional[str | Path] = None) -> List[Question]:
    file_path = Path(path) if path else default_questions_path()
    if not file_path.is_file():
        raise ValueError(f"question bank not found: {file_path}")
    try:
        with file_path.open(newline="", encoding="utf-8") as handle:
            rows = list(csv.DictReader(handle))
    except (OSError, csv.Error) as error:
        raise ValueError(f"could not read question bank {file_path}: {error}") from error
    if not rows:
        raise ValueError(f"question bank is empty: {file_path}")
    return [Question.from_row(row) for row in rows]


@dataclass(frozen=True)
class QuizSet:
    """A prepared, curated question set (licence exam or sponsor pitch)."""

    set_id: str
    scope: str
    label: str
    level: int
    question_ids: Tuple[str, ...]
    description: str


def default_quiz_sets_path() -> Path:
    """The sets file lives next to the question bank."""
    return Path(__file__).resolve().parents[1] / QUIZ_SETS_FILENAME


def load_quiz_sets(path: Optional[str | Path] = None) -> Dict[str, QuizSet]:
    file_path = Path(path) if path else default_quiz_sets_path()
    if not file_path.is_file():
        raise ValueError(f"quiz sets not found: {file_path}")
    try:
        with file_path.open(newline="", encoding="utf-8") as handle:
            rows = list(csv.DictReader(handle))
    except (OSError, csv.Error) as error:
        raise ValueError(f"could not read quiz sets {file_path}: {error}") from error
    sets: Dict[str, QuizSet] = {}
    for row in rows:
        set_id = row.get("set_id", "").strip()
        if not set_id:
            continue
        ids = tuple(
            value.strip() for value in row.get("question_ids", "").split(";")
            if value.strip()
        )
        sets[set_id] = QuizSet(
            set_id=set_id,
            scope=row.get("scope", "").strip().lower() or "licence",
            label=row.get("label", set_id).strip(),
            level=int(row.get("level", "0") or 0),
            question_ids=ids,
            description=row.get("description", "").strip(),
        )
    if not sets:
        raise ValueError(f"quiz sets file is empty: {file_path}")
    return sets


def normalize_categories(categories: Any) -> Optional[Sequence[str]]:
    """Return a canonical category filter, or None for 'all'."""
    if categories is None:
        return None
    raw: List[str] = []
    if isinstance(categories, str):
        raw = [part for part in categories.replace(";", ",").split(",") if part.strip()]
    elif isinstance(categories, (list, tuple)):
        for item in categories:
            if isinstance(item, (list, tuple)):
                raw.extend(str(part).strip() for part in item if str(part).strip())
            else:
                raw.append(str(item).strip())
    if not raw:
        return None
    canonical: List[str] = []
    for name in raw:
        key = name.lower().replace("-", "_").replace(" ", "_")
        resolved = CATEGORY_ALIASES.get(key, key)
        if resolved == "__all__":
            return None
        if resolved not in VALID_CATEGORIES:
            raise ValueError(
                f"unknown quiz category {name!r}; expected one of "
                f"{', '.join(VALID_CATEGORIES)}"
            )
        if resolved not in canonical:
            canonical.append(resolved)
    return tuple(canonical)


def normalize_config(config: Optional[Dict[str, Any]]) -> Dict[str, Any]:
    conf = dict(config) if config else {}
    set_id = conf.get("set")
    if set_id is not None:
        set_id = str(set_id).strip()
        if not set_id:
            raise ValueError("set must not be empty")
    difficulty_raw = conf.get("difficulty", DEFAULT_DIFFICULTY)
    if isinstance(difficulty_raw, bool):
        difficulty_raw = int(difficulty_raw)
    if isinstance(difficulty_raw, str):
        lowered = difficulty_raw.strip().lower()
        if lowered in ("", "all", "any"):
            difficulty = 0
        else:
            try:
                difficulty = int(lowered)
            except ValueError as error:
                raise ValueError(f"invalid difficulty {difficulty_raw!r}") from error
    else:
        difficulty = int(difficulty_raw or 0)
    if difficulty < 0 or difficulty > 3:
        raise ValueError("difficulty must be 0 (all), 1, 2 or 3")
    try:
        # In set mode the curated set length is used unless a count is given.
        if set_id and conf.get("question_count") is None:
            question_count: Optional[int] = None
        else:
            question_count = int(conf.get("question_count", DEFAULT_QUESTION_COUNT))
    except (TypeError, ValueError) as error:
        raise ValueError(f"invalid question_count {conf.get('question_count')!r}") from error
    if question_count is not None and question_count <= 0:
        raise ValueError("question_count must be positive")
    try:
        session_seconds = float(conf.get("session_seconds", DEFAULT_SESSION_SECONDS))
    except (TypeError, ValueError) as error:
        raise ValueError(f"invalid session_seconds {conf.get('session_seconds')!r}") from error
    if session_seconds <= 0:
        raise ValueError("session_seconds must be positive")
    seed = conf.get("seed")
    if seed is not None:
        try:
            seed = int(seed)
        except (TypeError, ValueError):
            seed = str(seed)
    with_answers = conf.get("with_answers", DEFAULT_WITH_ANSWERS)
    if isinstance(with_answers, str):
        with_answers = with_answers.strip().lower() not in ("0", "false", "no", "off")
    questions_path = conf.get("questions_path")
    sets_path = conf.get("sets_path")
    return {
        "set": set_id,
        "question_count": question_count,
        "difficulty": difficulty,
        "categories": normalize_categories(conf.get("categories")),
        "session_seconds": session_seconds,
        "seed": seed,
        "with_answers": bool(with_answers),
        "questions_path": questions_path,
        "sets_path": sets_path,
    }


def filter_questions(
    questions: Sequence[Question],
    difficulty: int,
    categories: Optional[Sequence[str]],
) -> List[Question]:
    filtered = [
        question
        for question in questions
        if (difficulty == 0 or question.difficulty == difficulty)
        and (categories is None or question.category in categories)
    ]
    if not filtered:
        if categories is not None and difficulty != 0:
            detail = f"for difficulty {difficulty} and categories {', '.join(categories)}"
        elif categories is not None:
            detail = f"for categories {', '.join(categories)}"
        elif difficulty != 0:
            detail = f"for difficulty {difficulty}"
        else:
            detail = "in this question bank"
        raise ValueError(f"no questions match the session settings {detail}")
    return filtered


def _question_dict(question: Question, answer_index: int,
                   options: Sequence[str], with_answers: bool) -> Dict[str, Any]:
    payload: Dict[str, Any] = {
        "id": question.id,
        "category": question.category,
        "difficulty": question.difficulty,
        "question": question.text,
        "options": list(options),
    }
    if with_answers:
        payload["answer"] = answer_index
        payload["answer_letter"] = "abcd"[answer_index]
        payload["explanation"] = question.explanation
    return payload


def build_session(config: Optional[Dict[str, Any]] = None,
                  questions_path: Optional[str | Path] = None) -> Dict[str, Any]:
    """Create one quiz session from the question bank.

    Without ``set`` the session is a seeded sample filtered by difficulty and
    category.  With ``set`` (a quiz set id) the curated question list from
    ``quiz_sets.csv`` is used in order; an explicit ``question_count`` samples
    a smaller seeded subset.  Deterministic for a given seed: the sample, the
    question order and the per-question option shuffle always come out the
    same.
    """
    conf = normalize_config(config)
    questions = load_questions(questions_path or conf.get("questions_path"))
    rng = random.Random(conf["seed"])

    set_meta: Optional[Dict[str, Any]] = None
    if conf["set"]:
        quiz_sets = load_quiz_sets(conf.get("sets_path"))
        quiz_set = quiz_sets.get(conf["set"])
        if quiz_set is None:
            raise ValueError(
                f"unknown quiz set {conf['set']!r}; available sets: "
                f"{', '.join(sorted(quiz_sets))}"
            )
        by_id = {question.id: question for question in questions}
        selected = [by_id[question_id] for question_id in quiz_set.question_ids
                    if question_id in by_id]
        # tolerate a curated set that has aged against the bank
        if not selected:
            raise ValueError(f"quiz set {conf['set']!r} has no questions available")
        if conf["question_count"] is None or conf["question_count"] >= len(selected):
            sampled = selected
        else:
            sampled = rng.sample(selected, conf["question_count"])
        set_meta = {
            "set": quiz_set.set_id,
            "set_label": quiz_set.label,
            "set_scope": quiz_set.scope,
            "set_level": quiz_set.level,
        }
    else:
        candidates = filter_questions(questions, conf["difficulty"], conf["categories"])
        count = min(conf["question_count"] or len(candidates), len(candidates))
        sampled = rng.sample(candidates, count)

    session_questions: List[Dict[str, Any]] = []
    max_points = 0
    for question in sampled:
        options = list(question.options)
        rng.shuffle(options)
        answer_index = options.index(question.options[question.answer])
        session_questions.append(
            _question_dict(question, answer_index, options, conf["with_answers"])
        )
        max_points += PER_LEVEL_POINTS[question.difficulty] + TIME_BONUS_MAX[question.difficulty]

    session_config: Dict[str, Any] = {
        "question_count": len(sampled),
        "difficulty": conf["difficulty"],
        "categories": list(conf["categories"]) if conf["categories"] else [],
        "session_seconds": conf["session_seconds"],
        "seed": conf["seed"],
        "with_answers": conf["with_answers"],
    }
    if set_meta:
        session_config.update(set_meta)

    return {
        "session_id": _session_id(conf["seed"]),
        "config": session_config,
        "question_count": len(sampled),
        "session_seconds": conf["session_seconds"],
        "points": {
            "per_level": dict(PER_LEVEL_POINTS),
            "time_bonus_max": dict(TIME_BONUS_MAX),
        },
        "max_points": max_points,
        "questions": session_questions,
    }


def _session_id(seed: Any) -> str:
    if seed is None:
        return "random"
    if isinstance(seed, int):
        return f"seed_{seed}"
    import hashlib
    return "seed_" + hashlib.sha256(str(seed).encode("utf-8")).hexdigest()[:12]


def _selected_index(selected: Any, options: Sequence[str] = ()) -> Optional[int]:
    if selected is None:
        return None
    if isinstance(selected, bool):
        return int(selected)
    if isinstance(selected, (int, float)) and not isinstance(selected, bool):
        value = int(selected)
        if 0 <= value <= 3:
            return value
        return None
    text = str(selected).strip().lower()
    if text in ("a", "1", "answer a", "option a"):
        return 0
    if text in ("b", "2", "answer b", "option b"):
        return 1
    if text in ("c", "3", "answer c", "option c"):
        return 2
    if text in ("d", "4", "answer d", "option d"):
        return 3
    for index, option in enumerate(options):
        if option.strip().lower() == text:
            return index
    return None


def evaluate(session: Dict[str, Any],
             answers: Sequence[Dict[str, Any]]) -> Dict[str, Any]:
    """Score a finished session against the submitted answers.

    Each answer entry: ``{"question_id": ..., "selected": "b" | 2 | text,
    "elapsed_seconds": 12.5}``.  ``elapsed_seconds`` is optional; when given
    a correct answer earns a bonus that shrinks as the clock runs down.
    Missing or unknown question IDs are scored as missed.
    """
    questions = list(session.get("questions", []))
    by_id: Dict[str, Dict[str, Any]] = {
        question["id"]: question for question in questions
    }
    per_level = {int(k): int(v) for k, v in session["points"]["per_level"].items()}
    time_bonus_max = {
        int(k): int(v) for k, v in session["points"]["time_bonus_max"].items()
    }
    planned = float(session.get("session_seconds", DEFAULT_SESSION_SECONDS))

    detail: List[Dict[str, Any]] = []
    total = 0
    max_total = 0
    correct = wrong = missed = 0
    answered = 0
    entries = list(answers or [])

    for question in questions:
        difficulty = int(question["difficulty"])
        max_base = per_level[difficulty]
        max_bonus = time_bonus_max[difficulty]
        max_total += max_base + max_bonus

        entry = next(
            (item for item in entries
             if str(item.get("question_id", "")) == question["id"]),
            None,
        )
        correct_answer: Optional[int] = question.get("answer")
        is_correct = False
        selected: Optional[int] = None
        elapsed: Optional[float] = None
        timed_out = False
        if entry is not None:
            selected = _selected_index(entry.get("selected"), question.get("options", []))
            elapsed_raw = entry.get("elapsed_seconds")
            if elapsed_raw is not None:
                try:
                    elapsed = max(0.0, float(elapsed_raw))
                except (TypeError, ValueError):
                    elapsed = None
            if elapsed is not None and elapsed >= planned:
                timed_out = True

        if entry is not None and selected is not None and correct_answer is not None:
            answered += 1
            is_correct = selected == correct_answer
            if is_correct:
                correct += 1
            else:
                wrong += 1
        else:
            missed += 1

        earned = 0
        if is_correct:
            earned = max_base
            if elapsed is not None:
                fraction = 1.0 - (elapsed / planned) if planned > 0 else 0.0
                earned += round(max(0.0, min(1.0, fraction)) * max_bonus)
        total += earned

        detail.append({
            "question_id": question["id"],
            "category": question.get("category", ""),
            "difficulty": difficulty,
            "selected": selected,
            "elapsed_seconds": elapsed,
            "timed_out": timed_out,
            "correct": is_correct,
            "earned_points": earned,
            "max_points": max_base + max_bonus,
        })
        if correct_answer is not None:
            options = question.get("options", [])
            detail[-1]["correct_answer_letter"] = "abcd"[correct_answer]
            detail[-1]["correct_option_text"] = options[correct_answer] if options else ""
        if question.get("explanation"):
            detail[-1]["explanation"] = question["explanation"]

    accuracy = (correct / answered * 100.0) if answered else 0.0
    return {
        "status": "OK",
        "session_id": session.get("session_id", ""),
        "question_count": len(questions),
        "summary": {
            "correct": correct,
            "wrong": wrong,
            "missed": missed,
            "answered": answered,
            "total_points": total,
            "max_points": max_total,
            "accuracy_percent": round(accuracy, 1),
        },
        "per_question": detail,
    }


def quiz_html(config: Optional[Dict[str, Any]] = None) -> str:
    """Build the standalone browser page with one session embedded."""
    session = build_session(dict(config or {}, with_answers=True))
    scenario = {"session": session}
    try:
        template = HTML_TEMPLATE_PATH.read_text(encoding="utf-8")
    except OSError as error:
        raise RuntimeError(
            f"Quiz page template not found at {HTML_TEMPLATE_PATH}: {error}"
        ) from error
    return template.replace("__SCENARIO_JSON__", json.dumps(scenario))


def write_gui_page(config: Optional[Dict[str, Any]], output: Optional[Path],
                   open_page: bool) -> int:
    page = quiz_html(config)
    if output is not None:
        output.write_text(page, encoding="utf-8")
        print(f"Wrote quiz page to {output.resolve()}", file=sys.stderr)
        if open_page:
            webbrowser.open(output.resolve().as_uri())
        return 0
    if open_page:
        # top-level data: URIs are blocked or truncated by many browsers -
        # write a temp file and open that instead
        handle = tempfile.NamedTemporaryFile(
            prefix="pit_lane_quiz_", suffix=".html", delete=False)
        handle.write(page.encode("utf-8"))
        handle.close()
        print(f"Wrote quiz page to {handle.name} (temp file - "
              f"safe to delete)", file=sys.stderr)
        webbrowser.open(Path(handle.name).as_uri())
        return 0
    sys.stdout.write(page)
    return 0


# --------------------------------------------------------------------------
# CLI / plugin protocol (mirrors corner_timing_game)
# --------------------------------------------------------------------------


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
    action = str(payload.get("action", payload.get("operation", "new_session"))).strip()
    if action in ("new_session", "provide_result", "start", "begin"):
        value = build_session(payload.get("config") if payload.get("config") else payload)
        result = {"id": "session", "value": value, "label": "Quiz session"}
    elif action in ("score", "evaluate"):
        session = payload.get("session")
        answers = payload.get("answers")
        if not isinstance(session, dict):
            raise ValueError("score requires a session object")
        if not isinstance(answers, list):
            raise ValueError("score requires an answers list")
        value = evaluate(session, answers)
        result = {"id": "score", "value": value, "label": "Quiz score"}
    else:
        raise ValueError(f"unknown quiz action: {action}")
    return {
        "protocol_version": PROTOCOL_VERSION,
        "plugin_id": PLUGIN_ID,
        "result_schema_version": RESULT_SCHEMA_VERSION,
        "results": [result],
    }


def parser() -> argparse.ArgumentParser:
    argument_parser = argparse.ArgumentParser(
        description="Pit Lane Quiz: timed four-answer racing knowledge game."
    )
    argument_parser.add_argument("--json", action="store_true",
                                 help="read one plugin-protocol JSON request on stdin, "
                                      "write one JSON response on stdout")
    argument_parser.add_argument("--session", action="store_true",
                                 help="print a generated quiz session as JSON and exit")
    argument_parser.add_argument("--sets", action="store_true",
                                 help="list the prepared question sets as JSON and exit")
    argument_parser.add_argument("--set", default=None,
                                 help="use a prepared question set by id instead of a random filter "
                                      "(see --sets)")
    argument_parser.add_argument("--html", action="store_true",
                                 help="generate the GUI page with the session embedded")
    argument_parser.add_argument("--output", default=None,
                                 help="write the GUI page to this file instead of stdout")
    argument_parser.add_argument("--open", action="store_true",
                                 help="open the generated GUI page in the default browser")
    argument_parser.add_argument("--questions", type=int, default=DEFAULT_QUESTION_COUNT,
                                 help=f"number of questions per session (default {DEFAULT_QUESTION_COUNT})")
    argument_parser.add_argument("--difficulty", type=int, default=DEFAULT_DIFFICULTY,
                                 choices=(0, 1, 2, 3),
                                 help="0 = any level, otherwise 1..3 (default 0)")
    argument_parser.add_argument("--category", action="append", default=[],
                                 help="only use this category (repeatable; "
                                      f"one of {', '.join(VALID_CATEGORIES)})")
    argument_parser.add_argument("--seconds", type=float, default=DEFAULT_SESSION_SECONDS,
                                 help=f"per-question countdown in seconds (default {DEFAULT_SESSION_SECONDS})")
    argument_parser.add_argument("--seed", type=int, default=None,
                                 help="random seed for a reproducible session")
    argument_parser.add_argument("--questions-file", default=None,
                                 help="override the question bank CSV path")
    argument_parser.add_argument("-inputlist", "--inputlist", action="store_true",
                                 help="print the structured input list understood by the plugin")
    return argument_parser


def _cli_config(args: argparse.Namespace) -> Dict[str, Any]:
    config: Dict[str, Any] = {
        "question_count": args.questions,
        "difficulty": args.difficulty,
        "categories": list(args.category),
        "session_seconds": args.seconds,
        "seed": args.seed,
    }
    if args.set:
        config["set"] = args.set
    if args.questions_file:
        config["questions_path"] = args.questions_file
    return config


def run_json_protocol() -> int:
    """One plugin-protocol JSON request on stdin, one response on stdout."""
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


def main(argv: Optional[Sequence[str]] = None) -> int:
    args = parser().parse_args(argv)

    if args.inputlist:
        json.dump({
            "plugin_id": PLUGIN_ID,
            "inputs": [
                {"key": "action", "type": "string",
                 "label": "new_session | score", "required": True},
                {"key": "set", "type": "string",
                 "label": "Prepared set id (licence or sponsor exam)", "required": False},
                {"key": "question_count", "type": "integer",
                 "label": "Questions per session", "required": False},
                {"key": "difficulty", "type": "integer",
                 "label": "0 (all), 1, 2 or 3", "required": False},
                {"key": "categories", "type": "array",
                 "label": "Category filter", "required": False},
                {"key": "session_seconds", "type": "number",
                 "label": "Seconds per question", "required": False},
                {"key": "seed", "type": "integer",
                 "label": "Reproducible session seed", "required": False},
            ],
        }, sys.stdout)
        sys.stdout.write("\n")
        return 0

    if args.sets:
        try:
            quiz_sets = load_quiz_sets(None)
        except ValueError as error:
            json.dump({"error": str(error)}, sys.stdout)
            sys.stdout.write("\n")
            return 1
        json.dump({
            "sets": [
                {
                    "set_id": quiz_set.set_id,
                    "scope": quiz_set.scope,
                    "label": quiz_set.label,
                    "level": quiz_set.level,
                    "question_count": len(quiz_set.question_ids),
                    "description": quiz_set.description,
                }
                for quiz_set in quiz_sets.values()
            ]
        }, sys.stdout, indent=2)
        sys.stdout.write("\n")
        return 0

    if args.json:
        return run_json_protocol()

    if not (args.session or args.html) and not sys.stdin.isatty():
        # The game engine spawns plugins without flags and streams one JSON
        # request on stdin (the same contract as race_results.py).
        return run_json_protocol()

    if args.session:
        json.dump(build_session(_cli_config(args)), sys.stdout, indent=2)
        sys.stdout.write("\n")
        return 0

    if args.html:
        return write_gui_page(_cli_config(args),
                              Path(args.output) if args.output else None,
                              args.open)

    parser().print_help()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
