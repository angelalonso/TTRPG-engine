"""Shared sponsor-market valuation for manager and negotiation plugins.

Visibility and budget fit are content calculations, not presentation or
negotiation mechanics. Both the manager advisor and the sponsor negotiator use
this module so there is one definition of event, championship and bundle value.
"""

from __future__ import annotations

import csv
import math
import statistics
from dataclasses import dataclass
from pathlib import Path
from typing import Any

TIER_LEVEL = {
    "local": 0,
    "regional": 1,
    "national": 2,
    "continental": 3,
    "world": 4,
}


def _rows(dataset_path: str, filename: str) -> list[dict[str, str]]:
    path = Path(dataset_path) / filename
    if not path.is_file():
        return []
    with path.open(newline="", encoding="utf-8") as handle:
        return list(csv.DictReader(handle))


def _float(value: Any, fallback: float = 0.0) -> float:
    try:
        return float(str(value or "").strip())
    except (TypeError, ValueError):
        return fallback


def _int(value: Any, fallback: int = 0) -> int:
    try:
        return int(float(str(value or "").strip()))
    except (TypeError, ValueError):
        return fallback


def _flag(value: Any) -> bool:
    return str(value or "").strip().lower() in {"1", "true", "yes", "on"}


def round_money(value: float) -> float:
    """All monetary values are rounded up to the next multiple of five."""
    return float(math.ceil(max(0.0, value) / 5.0) * 5)


def parse_position_car_map(raw: Any) -> list[tuple[int, int, str]]:
    """Parse entries such as ``1:porsche_911_rsr;2-5:porsche_911_rs``."""
    entries: list[tuple[int, int, str]] = []
    for item in str(raw or "").split(";"):
        item = item.strip()
        if not item or ":" not in item:
            continue
        positions, car_id = item.split(":", 1)
        car_id = car_id.strip()
        if not car_id:
            continue
        positions = positions.strip()
        if "-" in positions:
            start, end = positions.split("-", 1)
            try:
                low, high = int(start), int(end)
            except ValueError:
                continue
            if low > high:
                low, high = high, low
            if low > 0 and high > 0:
                entries.append((low, high, car_id))
        else:
            try:
                position = int(positions)
            except ValueError:
                continue
            if position > 0:
                entries.append((position, position, car_id))
    return entries


def result_position(entry: dict[str, Any]) -> int:
    raw_position = entry.get("position")
    if raw_position is not None and str(raw_position).strip() != "":
        position = _int(raw_position, 0)
        if position > 0:
            return position
    return 1 if entry.get("win", True) else 0


def matching_feeder_results(
    sponsor: dict[str, str],
    results: list[dict[str, Any]],
) -> list[dict[str, Any]]:
    feeder_championship = str(sponsor.get("feeder_championship_id") or "").strip()
    if not feeder_championship:
        return []
    feeder_car = str(sponsor.get("feeder_car_object_id") or "").strip()
    matches = [
        entry
        for entry in results
        if isinstance(entry, dict)
        and str(entry.get("championship_id") or "").strip() == feeder_championship
        and (
            not feeder_car
            or str(entry.get("car_object_id") or "").strip() == feeder_car
        )
    ]
    championship_matches = [
        entry
        for entry in matches
        if str(entry.get("source") or "championship").strip().lower()
        == "championship"
    ]
    return championship_matches or matches


def sponsor_feeder_allowed(
    sponsor: dict[str, str],
    results: list[dict[str, Any]],
) -> bool:
    feeder_championship = str(sponsor.get("feeder_championship_id") or "").strip()
    if not feeder_championship:
        return True
    matches = matching_feeder_results(sponsor, results)
    if not matches:
        return False
    mapping = parse_position_car_map(sponsor.get("feeder_position_car_object_ids"))
    if not mapping:
        return True
    for entry in matches:
        position = result_position(entry)
        if any(low <= position <= high for low, high, _ in mapping):
            return True
    return False


def sponsor_supplied_car(
    sponsor: dict[str, str],
    results: list[dict[str, Any]],
) -> str:
    mapping = parse_position_car_map(sponsor.get("feeder_position_car_object_ids"))
    if mapping:
        candidates: list[tuple[int, str]] = []
        for entry in matching_feeder_results(sponsor, results):
            position = result_position(entry)
            for low, high, car_id in mapping:
                if low <= position <= high:
                    candidates.append((position, car_id))
                    break
        if not candidates:
            return ""
        candidates.sort(key=lambda item: item[0])
        return candidates[0][1]
    if not sponsor_feeder_allowed(sponsor, results):
        return ""
    return str(sponsor.get("target_car_object_id") or "").strip()


@dataclass
class Opportunity:
    id: str
    name: str
    kind: str
    visibility: float
    fair_value: float


class SponsorMarket:
    def __init__(self, dataset_path: str):
        self.dataset_path = dataset_path
        self.events = {row.get("id", ""): row for row in _rows(dataset_path, "events.csv")}
        self.quests = {row.get("id", ""): row for row in _rows(dataset_path, "quests.csv")}
        self.sponsors = _rows(dataset_path, "sponsors.csv")
        self.objects = {row.get("id", ""): row for row in _rows(dataset_path, "objects.csv")}
        self.costs = {
            row.get("id", ""): _float(row.get("amount"), 0.0)
            for row in _rows(dataset_path, "costs.csv")
        }
        self.references = {
            _int(row.get("level"), 0): row
            for row in _rows(dataset_path, "visibility_reference.csv")
        }
        config_rows = _rows(dataset_path, "config.csv")
        self.config = {
            row.get("variable", ""): row.get("value", "")
            for row in config_rows
        }
        self.market_rate = _float(self.config.get("visibility_market_rate"), 5.0)
        self.activation_base = _float(self.config.get("visibility_activation_base"), 500.0)
        self.season_bonus = _float(self.config.get("visibility_season_bonus"), 0.1)
        self.partial_threshold = _float(
            self.config.get("budget_fit_partial_threshold"), 0.5
        )
        self.car_price_exponent = _float(self.config.get("visibility_car_price_exponent"), 0.35)
        self.power_exponent = _float(self.config.get("visibility_power_exponent"), 0.25)
        self.prize_exponent = _float(self.config.get("visibility_prize_exponent"), 0.25)
        self.entry_exponent = _float(self.config.get("visibility_entry_exponent"), 0.15)
        self.field_exponent = _float(self.config.get("visibility_field_exponent"), 0.10)
        self.factor_min = _float(self.config.get("visibility_factor_min"), 0.5)
        self.factor_max = _float(self.config.get("visibility_factor_max"), 2.0)
        self.field_min = _float(self.config.get("visibility_field_min"), 0.8)
        self.field_max = _float(self.config.get("visibility_field_max"), 1.25)
        self.championship_bonus_factor = _float(
            self.config.get("visibility_championship_bonus_factor"), 0.5
        )
        self.gear_package = [
            value.strip()
            for value in str(self.config.get("sponsor_gear_package", "")).split(";")
            if value.strip()
        ]
        self.gear_included_from_level = _int(
            self.config.get("sponsor_gear_included_from_level"), 4
        )
        self.maintenance_tire_sets = _float(
            self.config.get("season_maintenance_tire_sets"), 2.0
        )
        self.living_cost = _float(self.config.get("season_living_cost"), 0.0)
        self.manager_commission = min(
            0.8,
            max(0.0, _float(self.config.get("manager_commission_percent"), 0.10)),
        )

    def _factor(self, value: float, reference: float, exponent: float) -> float:
        if value <= 0 or reference <= 0:
            return 1.0
        return max(
            self.factor_min,
            min(self.factor_max, (value / reference) ** exponent),
        )

    def _reference(self, level: int) -> dict[str, str]:
        return self.references.get(level) or self.references.get(0) or {}

    def _event_multiplier(self, event: dict[str, str]) -> float:
        tags = {tag.strip().lower() for tag in event.get("tags", "").split(";") if tag.strip()}
        event_type = event.get("type", "").strip().lower()
        if event_type in {"sponsor", "work", "trade", "finance"}:
            return 0.0
        if "test_day" in tags:
            return _float(self.config.get("visibility_test_day_multiplier"), 0.25)
        if "prelude" in tags:
            return _float(self.config.get("visibility_prelude_multiplier"), 0.6)
        if "finale" in tags:
            return _float(self.config.get("visibility_finale_multiplier"), 1.25)
        if "endurance" in tags:
            return _float(self.config.get("visibility_endurance_multiplier"), 1.2)
        if "track_day" in tags or "trackday" in tags:
            return _float(self.config.get("visibility_track_day_multiplier"), 0.25)
        if event_type == "social":
            return _float(self.config.get("visibility_social_multiplier"), 0.2)
        return 1.0

    def _computed_event_visibility(self, event: dict[str, str]) -> float:
        multiplier = self._event_multiplier(event)
        if multiplier <= 0:
            return 0.0
        quest = self.quests.get(event.get("quest_id", ""), {})
        level = _int(quest.get("level"), 0)
        reference = self._reference(level)
        base = _float(reference.get("base_visibility"), 50.0)
        car_ids = [
            object_id.strip()
            for object_id in event.get("required_object_ids", "").split(";")
            if object_id.strip()
        ]
        cars = [
            self.objects[object_id]
            for object_id in car_ids
            if object_id in self.objects
            and str(self.objects[object_id].get("type", "")).lower() == "vehicle"
        ]
        prices = [_float(car.get("price"), 0.0) for car in cars]
        powers = [_float(car.get("max_power_hp"), 0.0) for car in cars]
        car_price = statistics.median(prices) if prices else 0.0
        power = statistics.median(powers) if powers else 0.0
        p1_prize = 0.0
        for entry in event.get("position_rewards", "").split(";"):
            if ":" not in entry:
                continue
            position, amount = entry.split(":", 1)
            if position.strip() == "1":
                p1_prize = _float(amount, 0.0)
                break
        entry_fee = _float(event.get("entry_fee"), 0.0)
        field = max(1.0, _float(event.get("opponent_count"), 19.0))
        visibility = base * multiplier
        visibility *= self._factor(
            car_price,
            _float(reference.get("reference_car_price"), 0.0),
            self.car_price_exponent,
        )
        visibility *= self._factor(
            power,
            _float(reference.get("reference_power_hp"), 0.0),
            self.power_exponent,
        )
        visibility *= self._factor(
            p1_prize,
            _float(reference.get("reference_p1_prize"), 0.0),
            self.prize_exponent,
        )
        visibility *= self._factor(
            entry_fee,
            _float(reference.get("reference_entry_fee"), 0.0),
            self.entry_exponent,
        )
        field_factor = max(
            self.field_min,
            min(self.field_max, (field / 19.0) ** self.field_exponent),
        )
        return visibility * field_factor

    def event_visibility(self, event_id: str) -> float:
        event = self.events.get(event_id)
        if not event:
            return 0.0
        explicit = str(event.get("visibility", "")).strip()
        if explicit:
            return max(0.0, _float(explicit, 0.0))
        return self._computed_event_visibility(event)

    def championship_visibility(self, championship_id: str) -> float:
        total = sum(
            self.event_visibility(event_id)
            for event_id, event in self.events.items()
            if event.get("quest_id", "") == championship_id
        )
        quest = self.quests.get(championship_id, {})
        explicit_bonus = str(quest.get("visibility_bonus", "")).strip()
        if explicit_bonus:
            bonus = _float(explicit_bonus, 0.0)
        else:
            level = _int(quest.get("level"), 0)
            reference = self._reference(level)
            bonus = _float(reference.get("base_visibility"), 50.0) * self.championship_bonus_factor
        return total + max(0.0, bonus)

    def fair_value(self, visibility: float) -> float:
        return round_money(
            max(0.0, self.activation_base + max(0.0, visibility) * self.market_rate)
        )

    def event_opportunity(self, event_id: str) -> Opportunity | None:
        event = self.events.get(event_id)
        if not event:
            return None
        return Opportunity(
            id=event_id,
            name=event.get("name", event_id),
            kind="event",
            visibility=self.event_visibility(event_id),
            fair_value=self.fair_value(self.event_visibility(event_id)),
        )

    def championship_opportunity(self, championship_id: str) -> Opportunity | None:
        quest = self.quests.get(championship_id)
        if not quest:
            return None
        visibility = self.championship_visibility(championship_id)
        return Opportunity(
            id=championship_id,
            name=quest.get("name", championship_id),
            kind="championship",
            visibility=visibility,
            fair_value=self.fair_value(visibility),
        )

    def scope_opportunity(self, scope: str, target_id: str) -> Opportunity | None:
        if scope == "championship":
            return self.championship_opportunity(target_id)
        if scope == "race":
            event = self.events.get(target_id)
            if event and event.get("quest_id"):
                return self.championship_opportunity(event["quest_id"])
            return self.event_opportunity(target_id)
        return None

    def object_price(self, object_id: str) -> float:
        return _float(self.objects.get(object_id, {}).get("price"), 0.0)

    def net_asset_cost(self, object_id: str) -> float:
        object_row = self.objects.get(object_id, {})
        price = _float(object_row.get("price"), 0.0)
        resale_percent = _float(object_row.get("resale_initial_percent"), 0.75)
        return round_money(
            max(0.0, price * (1.0 - min(1.0, max(0.0, resale_percent))))
        )

    def championship_car(self, championship_id: str, car_id: str | None = None) -> str:
        if car_id:
            return car_id
        candidates = {
            object_id.strip()
            for event in self.events.values()
            if event.get("quest_id") == championship_id
            for object_id in event.get("required_object_ids", "").split(";")
            if object_id.strip() in self.objects
            and str(self.objects[object_id.strip()].get("type", "")).lower() == "vehicle"
        }
        if not candidates:
            return ""
        return min(candidates, key=self.object_price)

    def championship_trailer(self, car_id: str) -> str:
        car = self.objects.get(car_id, {})
        for object_id in car.get("requires_object_ids", "").split(";"):
            object_id = object_id.strip()
            if object_id in self.objects and str(self.objects[object_id].get("type", "")).lower() == "trailer":
                return object_id
        return ""

    def championship_maintenance(self, car_id: str) -> float:
        car = self.objects.get(car_id, {})
        costs = []
        for index in range(1, 16):
            cost_id = str(car.get(f"cost_{index}", "")).strip()
            if cost_id:
                costs.append(self.costs.get(cost_id, 0.0))
        if not costs:
            return 0.0
        tire_cost = self.costs.get(str(car.get("cost_1", "")).strip(), 0.0)
        oil_cost = self.costs.get(str(car.get("cost_2", "")).strip(), 0.0)
        brake_cost = self.costs.get(str(car.get("cost_6", "")).strip(), 0.0)
        if tire_cost or oil_cost or brake_cost:
            return round_money(
                tire_cost * max(1.0, self.maintenance_tire_sets) + oil_cost + brake_cost
            )
        return round_money(sum(costs) * 0.25)

    def championship_cost(
        self,
        championship_id: str,
        car_id: str | None = None,
    ) -> dict[str, Any] | None:
        quest = self.quests.get(championship_id)
        if not quest:
            return None
        level = _int(quest.get("level"), 0)
        selected_car = self.championship_car(championship_id, car_id)
        trailer = self.championship_trailer(selected_car) if selected_car else ""
        gear = list(self.gear_package)
        gear_included = level >= self.gear_included_from_level
        events = [
            event for event in self.events.values()
            if event.get("quest_id") == championship_id
        ]
        entry_fees = round_money(
            sum(_float(event.get("entry_fee"), 0.0) for event in events)
        )
        join_fee = round_money(_float(quest.get("join_fee"), 0.0))
        car_cost = self.net_asset_cost(selected_car) if selected_car else 0.0
        trailer_cost = self.net_asset_cost(trailer) if trailer else 0.0
        gear_cost = round_money(sum(self.net_asset_cost(object_id) for object_id in gear))
        maintenance = (
            self.championship_maintenance(selected_car) if selected_car else 0.0
        )
        living = round_money(self.living_cost)
        return {
            "championship_id": championship_id,
            "level": level,
            "join_fee": join_fee,
            "entry_fees": entry_fees,
            "car_id": selected_car,
            "car_cost": car_cost,
            "trailer_id": trailer,
            "trailer_cost": trailer_cost,
            "gear_ids": gear,
            "gear_cost": gear_cost,
            "gear_included": gear_included,
            "maintenance": maintenance,
            "living": living,
            "season_cost": round_money(
                join_fee + entry_fees + car_cost + trailer_cost + gear_cost + maintenance + living
            ),
        }

    def sponsor_budget(self, sponsor: dict[str, str]) -> float:
        """Gross sponsor budget, including the manager commission reserve."""
        return round_money(
            max(
                0.0,
                _float(
                    sponsor.get("budget")
                    or sponsor.get("support_budget")
                    or sponsor.get("base_cash")
                ),
            )
        )

    def available_sponsor_budget(
        self,
        sponsor: dict[str, str],
        commission_percent: float | None = None,
    ) -> float:
        """Budget available to the player after the manager commission reserve.

        Sponsor budgets are stored gross so the sponsor can pay the manager's
        commission without reducing the player-facing package. With no manager
        the reserve remains unallocated rather than increasing the player offer.
        """
        gross = self.sponsor_budget(sponsor)
        percent = self.manager_commission if commission_percent is None else commission_percent
        percent = min(0.8, max(0.0, _float(percent, 0.0)))
        return round_money(gross * (1.0 - percent))

    def budget_fit(self, budget: float, fair_value: float) -> str:
        if fair_value <= 0:
            return "full"
        if budget >= fair_value:
            return "full"
        if budget >= fair_value * self.partial_threshold:
            return "partial"
        return "insufficient"

    def bundle_opportunities(self, championship_ids: list[str]) -> list[Opportunity]:
        opportunities: list[Opportunity] = []
        for championship_id in championship_ids:
            opportunity = self.championship_opportunity(championship_id)
            if opportunity:
                opportunities.append(opportunity)
        for event_id, event in self.events.items():
            if event.get("quest_id") or _float(event.get("visibility"), 0.0) <= 0:
                continue
            opportunity = self.event_opportunity(event_id)
            if opportunity:
                opportunities.append(opportunity)
        return opportunities

    def best_bundle(
        self,
        budget: float,
        opportunities: list[Opportunity],
        scale: float = 500.0,
    ) -> dict[str, Any]:
        """0/1 knapsack over arbitrary championship and extra-event choices."""
        if budget <= 0 or not opportunities:
            return {"items": [], "visibility": 0.0, "cost": 0.0}
        scale = max(1.0, scale)
        capacity = int(budget // scale)
        values = [max(0.0, opportunity.visibility) for opportunity in opportunities]
        weights = [max(0, int(math.ceil(opportunity.fair_value / scale))) for opportunity in opportunities]
        best = [0.0] * (capacity + 1)
        take = [[False] * (capacity + 1) for _ in opportunities]
        for index, (value, weight) in enumerate(zip(values, weights)):
            if weight <= 0 or weight > capacity:
                continue
            for current in range(capacity, weight - 1, -1):
                candidate = best[current - weight] + value
                if candidate > best[current]:
                    best[current] = candidate
                    take[index][current] = True
        current = max(range(capacity + 1), key=lambda slot: best[slot])
        selected: list[Opportunity] = []
        for index in range(len(opportunities) - 1, -1, -1):
            if take[index][current]:
                selected.append(opportunities[index])
                current -= weights[index]
        selected.reverse()
        visibility = sum(opportunity.visibility for opportunity in selected)
        if len(selected) > 1:
            visibility *= 1.0 + max(0.0, self.season_bonus)
        cost = sum(opportunity.fair_value for opportunity in selected)
        return {
            "items": selected,
            "visibility": visibility,
            "cost": cost,
        }
