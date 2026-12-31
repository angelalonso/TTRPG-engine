"""Isolated sponsor negotiation model — the swap point for realism.

This module is the *formula* side of sponsor negotiation. Everything the rest
of the game sees (JSON protocol, save format, UI) is handled by the *structure*
side in ``sponsor_negotiator.py``, which adapts this model to the plugin
protocol. The two sides are deliberately separated:

STRUCTURE (sponsor_negotiator.py, unchanged interfaces)
    - CLI/JSON-line protocol and the standalone GUI
    - dataset/market loading, sponsor selection, feeder rules
    - term plumbing (selected car, target, expiry)
    - state serialization and agreement building

FORMULA (this module, pure Python, no dataset or I/O access)
    - the package value function (single source of truth for money weights)
    - sponsor fit and the fit factor
    - reservations (walkaway limits), opening positions, leverage
    - the bargaining loop: counter/accept/walk-away and the concession curve

TO MAKE NEGOTIATIONS MORE REALISTIC LATER
    Replace or extend ``NegotiationCore`` below. Its whole contract is:

        core = NegotiationCore(CoreConfig(...))     # built from loaded data
        core.apply_counter(proposal) -> CoreOutcome # one bargaining step
        core.apply_accept()      -> CoreOutcome
        core.apply_walk_away()   -> CoreOutcome
        core.apply_legacy(action_id) -> CoreOutcome

    Outcomes carry a status (ongoing / signed / rejected / banned /
    below_reservation), a log line, and the numbers to serialize. Nothing here
    knows about the protocol, the dataset files, or the host, so the bargaining
    model can grow (multi-issue tradeoffs, personalities, deadlines,
    reputation) without touching the engine, UI, or save format.
"""

from __future__ import annotations

import math
import random
from dataclasses import dataclass, field
from typing import Any

TIER_MULTIPLIER = {
    "local": 1.0,
    "regional": 2.5,
    "national": 5.0,
    "continental": 10.0,
    "world": 25.0,
}

# Supported negotiation actions handled by the core (the legacy pitch actions
# share the same bargaining loop).
CORE_ACTIONS = {
    "counter_proposal",
    "accept_proposal",
    "walk_away",
    "aggressive_pitch",
    "charm",
    "logic_rebuttal",
}


def clamp(value: float, minimum: float, maximum: float) -> float:
    return max(minimum, min(maximum, value))


def money_amount(value: Any) -> int:
    try:
        numeric = float(value)
    except (TypeError, ValueError) as error:
        raise ValueError("money amounts must be numeric") from error
    if not math.isfinite(numeric):
        raise ValueError("money amounts must be finite")
    return max(0, int(math.ceil(numeric / 5.0) * 5))


def package_value(terms: dict[str, Any], car_value: float = 17000.0) -> float:
    """Single source of truth for the £ value of a package.

    Cash + a year of monthly payments + three expected win bonuses + the value
    of supplied support (car, maintenance, gear, entry fees) - two expected DNF
    penalties. The UI, the host, and the model all read the same weights.
    """
    value = terms.get("initial_money", 0) + terms.get("monthly_payment", 0) * 12
    value += terms.get("result_bonus", 0) * 3
    value += car_value if terms.get("car") else 0
    value += 5000 if terms.get("maintenance") else 0
    value += 3000 if terms.get("gear") else 0
    value += 2500 if terms.get("entry_fees") else 0
    value -= terms.get("dnf_penalty", 0) * 2
    return float(value)


def attraction_score(
    *,
    results: float,
    exp: float,
    poles: float,
    podiums: float,
    wins: float,
    championships_won: float,
    race_tier: str,
    manager_level: float,
    has_manager: bool,
    scope_penalty: float,
    charisma: float,
) -> float:
    """How attractive the driver is to sponsors ("fit" percentage)."""
    achievement = poles * 1.0 + podiums * 1.8 + wins * 3.5 + championships_won * 10.0
    return (
        results * 0.55
        + min(exp, 500) * 0.08
        + achievement * TIER_MULTIPLIER.get(race_tier, 1.0)
        + (manager_level * 8 + (8 if has_manager else 0)) * (1 - scope_penalty)
        + min(charisma, 20) * 1.5
    )


def fit_factor(attraction: float) -> float:
    """Fit-scaled multiplier for opening proposals (1.0 at fit 100)."""
    return clamp(1.0 + (attraction - 100.0) / 1000.0, 0.8, 1.3)


def leverage_ratio(
    attraction: float,
    manager_level: float,
    scope_penalty: float,
    charisma: float,
) -> float:
    """Sponsored party's share of an agreement-zone settlement."""
    ratio = 0.5
    ratio += (attraction - 100.0) / 1000.0
    ratio += manager_level * 0.01 * (1 - scope_penalty)
    ratio += min(charisma, 20) * 0.005
    return clamp(ratio, 0.2, 0.8)


def shape_terms_from_ideal(
    ideal: dict[str, Any],
    target: float,
    car_value: float,
) -> dict[str, Any]:
    """Build a package close to ``target`` value using the sponsor's ideal mix."""
    terms = dict(ideal)
    target = max(0.0, target)
    fixed_terms = {
        "initial_money": 0,
        "monthly_payment": 0,
        "result_bonus": 0,
        "dnf_penalty": 0,
    }
    fixed_terms.update(
        {key: ideal[key] for key in ("scope", "race_tier", "car", "entry_fees", "gear", "maintenance")}
    )
    optional_value = (
        ("car", car_value),
        ("maintenance", 5000),
        ("gear", 3000),
        ("entry_fees", 2500),
    )
    for key, contribution in optional_value:
        if fixed_terms[key] and package_value(fixed_terms, car_value) > target:
            fixed_terms[key] = False
    fixed_value = package_value(fixed_terms, car_value)
    numeric_value = package_value(ideal, car_value) - package_value(
        {**ideal, "initial_money": 0, "monthly_payment": 0, "result_bonus": 0, "dnf_penalty": 0},
        car_value,
    )
    ratio = max(0.0, (target - fixed_value) / max(1.0, numeric_value))
    terms.update(fixed_terms)
    for key in ("initial_money", "monthly_payment", "result_bonus", "dnf_penalty"):
        terms[key] = money_amount(ideal[key] * ratio)
    return terms


def scale_terms_toward(
    terms: dict[str, Any],
    target: float,
    car_value: float,
) -> dict[str, Any]:
    """Scale a package's numeric terms toward the target value.

    The term mix is preserved: every numeric field is scaled by the same ratio,
    so a cash-heavy draft stays cash-heavy and a support-heavy draft stays
    support-heavy.
    """
    adjusted = dict(terms)
    current = package_value(adjusted, car_value)
    if current <= 0:
        return shape_terms_from_ideal(adjusted, max(0.0, target), car_value)
    ratio = max(0.0, target / current)
    for key in ("initial_money", "monthly_payment", "result_bonus", "dnf_penalty"):
        adjusted[key] = money_amount(adjusted[key] * ratio)
    if adjusted.get("car") and adjusted.get("dnf_penalty", 0) > car_value / 2:
        adjusted["dnf_penalty"] = money_amount(car_value / 2)
    return adjusted


@dataclass
class CoreConfig:
    """Everything the bargaining model needs, built by the adapter."""

    benchmark_value: float
    sponsor_budget: float
    ideal_terms: dict[str, Any]
    scope: str
    cold_call: bool
    attraction: float
    manager_level: float
    charisma: float
    scope_penalty: float
    results: float
    sponsor_tier: str
    car_value: float = 17000.0
    rng: random.Random = field(default_factory=random.Random)


@dataclass
class CoreOutcome:
    """One bargaining step's result, translated by the adapter."""

    status: str  # ongoing | signed | rejected | banned | below_reservation
    log: str = ""
    multiplier: float = 0.0
    stat_changes: dict[str, int] = field(default_factory=dict)
    attempted_terms: dict[str, Any] = field(default_factory=dict)
    package_value: float = 0.0
    message: str = ""


class NegotiationCore:
    """The simple value-bargaining model. Swap this for realism later.

    Current model, in one place:

    - Sponsor limit:   benchmark * (1 + min(0.25, 0.08 + manager*0.01*(1-pen)))
    - Player minimum:  benchmark * (1 - min(0.25, 0.08 + fit/1000))
    - Openings:        benchmark * (0.98 proposal | 0.78 cold) * fit_factor,
                       request benchmark * (1.15 proposal | 1.05 cold)
    - Counter:         sponsor concedes 10% of benchmark * 0.75^round (± 1.5%
                       noise) toward its limit; > limit*1.02 -> rejected;
                       round >= 6 -> rejected.
    - Counteroffers:   anchored to the player's term mix (scale_terms_toward).
    """

    def __init__(self, config: CoreConfig):
        self.benchmark_value = float(config.benchmark_value)
        self.sponsor_budget = config.sponsor_budget
        self.ideal = dict(config.ideal_terms)
        self.scope = config.scope
        self.cold_call = config.cold_call
        self.attraction = float(config.attraction)
        self.manager_level = float(config.manager_level)
        self.charisma = float(config.charisma)
        self.scope_penalty = float(config.scope_penalty)
        self.results = float(config.results)
        self.sponsor_tier = config.sponsor_tier
        self.car_value = float(config.car_value)
        self.rng = config.rng

        self.sponsor_reservation = money_amount(
            self.benchmark_value
            * (1 + min(0.25, 0.08 + self.manager_level * 0.01 * (1 - self.scope_penalty)))
        )
        self.player_reservation = money_amount(
            self.benchmark_value * (1 - min(0.25, 0.08 + self.attraction / 1000))
        )
        hard_cap = self.sponsor_budget if self.sponsor_budget > 0 else float("inf")
        factor = fit_factor(self.attraction)
        self.sponsor_offer_value = min(
            money_amount(self.benchmark_value * (0.78 if self.cold_call else 0.98) * factor),
            hard_cap,
        )
        self.player_request_value = min(
            money_amount(self.benchmark_value * (1.05 if self.cold_call else 1.15) * factor),
            hard_cap,
        )
        self.ratio = leverage_ratio(self.attraction, self.manager_level, self.scope_penalty, self.charisma)
        self.current_terms = shape_terms_from_ideal(
            self.ideal,
            self.player_request_value if self.cold_call else self.sponsor_offer_value,
            self.car_value,
        )
        self.round = 0
        self.finished = False
        self.objection = "Your recent results must justify this package."
        self.last_log = (
            "You are calling the sponsor without an existing proposal."
            if self.cold_call
            else "The sponsor has approached you with an opening proposal."
        )
        # Compatibility state for the original action buttons.
        self.leverage = 100
        self.skepticism = 50 + (10 if self.cold_call else 0)
        self.max_skepticism = self.skepticism

    # ------------------------------------------------------------------ util

    def set_car_value(self, value: float) -> None:
        self.car_value = max(0.0, float(value))

    def _proposal_value(self, terms: dict[str, Any]) -> float:
        return package_value(terms, self.car_value)

    def _settlement_value(self) -> float:
        return self.player_request_value + self.ratio * (
            self.sponsor_offer_value - self.player_request_value
        )

    def _below_reservation(self, value: float, terms: dict[str, Any]) -> CoreOutcome:
        return CoreOutcome(
            status="below_reservation",
            attempted_terms=dict(terms),
            package_value=money_amount(value),
            message=(
                "The proposed package is below your minimum acceptable value "
                f"(package {money_amount(value)}, "
                f"minimum {money_amount(self.player_reservation)})."
            ),
        )

    def _concede(self) -> None:
        concession = max(1.0, self.benchmark_value * 0.10 * (0.75 ** self.round))
        self.sponsor_offer_value = money_amount(min(
            self.sponsor_reservation,
            self.sponsor_offer_value + concession + self.rng.gauss(0, self.benchmark_value * 0.015),
        ))

    # ---------------------------------------------------------------- steps

    def apply_counter(self, proposal: dict[str, Any]) -> CoreOutcome:
        """Player submitted a package. ``proposal`` is already validated."""
        candidate_terms = dict(self.current_terms)
        candidate_terms.update(proposal)
        if self.scope not in {"year", "career"}:
            candidate_terms["monthly_payment"] = 0
        candidate_value = self._proposal_value(candidate_terms)
        if candidate_value < self.player_reservation:
            return self._below_reservation(candidate_value, candidate_terms)
        requested_terms = dict(candidate_terms)
        self.current_terms = candidate_terms
        self.round += 1
        self.player_request_value = self._proposal_value(self.current_terms)
        if self.player_request_value > self.sponsor_reservation * 1.02:
            package_value = money_amount(self._proposal_value(self.current_terms))
            limit = money_amount(self.sponsor_reservation)
            excess = max(0, package_value - limit)
            return CoreOutcome(
                status="rejected",
                log=(
                    "The requested package exceeds the sponsor limit "
                    f"(package {package_value}, limit {limit}, excess {excess})."
                ),
            )
        if self.sponsor_offer_value >= self.player_request_value:
            return CoreOutcome(
                status="signed",
                log="Both sides accepted the negotiated package.",
                multiplier=1.0,
            )
        self._concede()
        counter_terms = scale_terms_toward(requested_terms, self.sponsor_offer_value, self.car_value)
        if self._proposal_value(counter_terms) > self.sponsor_reservation * 1.02:
            # The requested support mix alone exceeds what the sponsor can
            # reach; fall back to the sponsor's own package mix.
            counter_terms = shape_terms_from_ideal(self.ideal, self.sponsor_offer_value, self.car_value)
        self.current_terms = counter_terms
        if self.sponsor_offer_value >= self.player_request_value:
            # The sponsor met the requested value. Keep the player's explicit
            # package (including a selected vehicle and DNF terms) instead of
            # replacing it with an automatically generated settlement package.
            self.current_terms = requested_terms
            return CoreOutcome(
                status="signed",
                log="The sponsor accepted the negotiated package.",
                multiplier=1.0,
            )
        if self.round >= 6:
            return CoreOutcome(
                status="rejected",
                log="The negotiation reached its limit without agreement.",
            )
        return CoreOutcome(status="ongoing", log="The sponsor countered with a revised package.")

    def apply_accept(self) -> CoreOutcome:
        accepted_terms = dict(self.current_terms)
        accepted_value = self._proposal_value(accepted_terms)
        if accepted_value < self.player_reservation:
            return self._below_reservation(accepted_value, accepted_terms)
        self.player_request_value = self.sponsor_offer_value
        return CoreOutcome(
            status="signed",
            log="You accepted the sponsor's proposal.",
            multiplier=1.0,
        )

    def apply_walk_away(self) -> CoreOutcome:
        return CoreOutcome(
            status="rejected",
            log="You walked away rather than accept the available package.",
        )

    def apply_legacy(self, action_id: str) -> CoreOutcome:
        self.round += 1
        roll = self.rng.randint(1, 20)
        if roll == 1:
            return CoreOutcome(
                status="banned",
                log="A critical misunderstanding ended the negotiation.",
                stat_changes={"charisma": -1},
            )
        if roll == 20:
            self.current_terms = shape_terms_from_ideal(
                self.ideal, self.sponsor_reservation, self.car_value
            )
            return CoreOutcome(
                status="signed",
                log="A perfect pitch closed the deal at the sponsor's maximum package.",
                multiplier=1.5,
            )
        step = max(1.0, self.benchmark_value * 0.10 * (0.75 ** self.round))
        if action_id == "aggressive_pitch":
            self.player_request_value = money_amount(self.player_request_value + step * 0.35)
            self.leverage = max(0, self.leverage - (7 if self.sponsor_tier != "local" else 3))
            log = "You pushed hard for a larger package, but spent some leverage."
        elif action_id == "charm":
            self.player_request_value = money_amount(
                self.player_request_value - step * (0.45 + min(self.charisma, 10) / 40)
            )
            log = "Your presentation improved the sponsor's confidence."
        else:
            self.player_request_value = money_amount(
                self.player_request_value - step * (0.65 if self.results >= 60 else 0.35)
            )
            log = "You tied the package to measurable results and race level."
        luck = self.rng.gauss(0, self.benchmark_value * 0.015)
        sponsor_step = max(1.0, step * (0.9 + self.manager_level * 0.03)) + luck
        self.sponsor_offer_value = money_amount(min(
            self.sponsor_reservation,
            self.sponsor_offer_value + max(0.0, sponsor_step),
        ))
        self.current_terms = shape_terms_from_ideal(
            self.ideal,
            min(self.sponsor_offer_value, self.player_request_value),
            self.car_value,
        )
        if self.sponsor_offer_value >= self.player_request_value:
            final_value = self._settlement_value()
            self.current_terms = shape_terms_from_ideal(self.ideal, final_value, self.car_value)
            return CoreOutcome(
                status="signed",
                log="The negotiation reached a fair agreement.",
                multiplier=1.0,
            )
        if self.leverage == 0 or self.round >= 8:
            return CoreOutcome(
                status="rejected",
                log="The meeting ended without an agreement.",
            )
        self.objection = (
            "The sponsor still questions whether the results justify the requested package."
        )
        return CoreOutcome(status="ongoing", log=log)
