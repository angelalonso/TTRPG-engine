#!/usr/bin/env python3
"""Read-only manager progression view for TTRPG Engine.

The host sends an authoritative career snapshot. Every view starts with a
coverage table listing the championships and sponsor packages the active
manager can handle, generated from the current championships and sponsors.csv.
In debug mode the plugin also renders a self-contained HTML/SVG graph and a
side panel with the current route, applicable next routes, manager offers,
promises, sponsors, and scopes. Outside debug mode it renders only the
recommended next step, its requirements, and alternative side moves.
"""

from __future__ import annotations

import argparse
import csv
import html
import json
import logging
import sys
from pathlib import Path
from typing import Any

from sponsor_market import SponsorMarket, sponsor_feeder_allowed, sponsor_supplied_car

PLUGIN_ID = "manager_advisor"
PROTOCOL_VERSION = 1
RESULT_SCHEMA_VERSION = 1

LOGGER = logging.getLogger("manager_advisor")

BASE_CSS = """
html, body {
  min-height: 100%;
}
body {
  margin: 0;
  padding: 1.25rem;
  overflow: auto;
  background: var(--app-background, #303438);
  color: var(--primary-text, #f3f4f5);
  font-family: var(--body-font, "Inter", "Noto Sans", sans-serif);
}
.manager-view {
  max-width: 1500px;
  margin: 0 auto;
}
.manager-header {
  display: flex;
  justify-content: space-between;
  gap: 1rem;
  align-items: flex-start;
  padding-bottom: 0.8rem;
  border-bottom: 1px solid var(--surface-border, #3b4045);
}
.manager-header h1 {
  margin: 0.15rem 0 0;
}
.eyebrow {
  margin: 0;
  color: var(--muted-text, #8b9298);
  font-size: 0.8rem;
  font-weight: 700;
  letter-spacing: 0.14em;
  text-transform: uppercase;
}
.manager-title-note {
  margin: 0.35rem 0 0;
  color: var(--secondary-text, #d4d7da);
}
.manager-stats {
  display: flex;
  flex-wrap: wrap;
  justify-content: flex-end;
  gap: 0.5rem;
}
.stat {
  min-width: 7rem;
  padding: 0.5rem 0.65rem;
  border: 1px solid var(--surface-border, #3b4045);
  background: var(--surface-background, #111316);
}
.stat strong {
  display: block;
  color: var(--link-text, #eaca6f);
  font-size: 1.15rem;
}
.stat span {
  color: var(--muted-text, #8b9298);
  font-size: 0.75rem;
  letter-spacing: 0.08em;
  text-transform: uppercase;
}
.manager-layout {
  display: grid;
  grid-template-columns: minmax(0, 1.65fr) minmax(280px, 0.8fr);
  gap: 1rem;
  margin-top: 1rem;
}
.manager-focus .manager-layout {
  grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
}
.manager-coverage,
.manager-preview-panel {
  margin-top: 1rem;
}
.manager-preview-panel h2:not(:first-child) {
  margin-top: 1.25rem;
}
.coverage-scroll {
  max-height: 26rem;
  overflow: auto;
}
.coverage-table {
  width: 100%;
  border-collapse: collapse;
}
.coverage-table th,
.coverage-table td {
  padding: 0.55rem 0.65rem;
  border-bottom: 1px solid var(--surface-border, #3b4045);
  text-align: left;
  vertical-align: top;
}
.coverage-table th {
  color: var(--link-text, #eaca6f);
  font-size: 0.78rem;
  letter-spacing: 0.08em;
  text-transform: uppercase;
}
.coverage-table td:first-child {
  width: 42%;
}
.coverage-table small {
  display: block;
  margin-top: 0.2rem;
  color: var(--muted-text, #8b9298);
}
.coverage-sponsors {
  display: grid;
  gap: 0.35rem;
  margin: 0;
  padding: 0;
  list-style: none;
}
.coverage-sponsors li + li {
  padding-top: 0.35rem;
  border-top: 1px solid var(--surface-border, #3b4045);
}
.panel {
  min-width: 0;
  padding: 1rem;
  border: 1px solid var(--surface-border, #3b4045);
  background: var(--surface-background, #111316);
}
.panel h2 {
  margin: 0 0 0.6rem;
  font-size: 1rem;
}
.graph-scroll {
  max-height: 68vh;
  overflow: auto;
  border: 1px solid var(--surface-border, #3b4045);
  background: var(--app-background, #303438);
}
.graph {
  display: block;
  min-width: 100%;
}
.legend {
  display: flex;
  flex-wrap: wrap;
  gap: 0.75rem;
  margin-top: 0.65rem;
  color: var(--muted-text, #8b9298);
  font-size: 0.78rem;
}
.legend i {
  display: inline-block;
  width: 0.8rem;
  height: 0.8rem;
  margin-right: 0.3rem;
  border: 1px solid currentColor;
  vertical-align: -0.1rem;
}
.node rect {
  fill: var(--surface-background, #111316);
  stroke: var(--control-border, #737b82);
  stroke-width: 1.2;
}
.node text {
  fill: var(--primary-text, #f3f4f5);
  font-family: inherit;
}
.node .node-name {
  font-size: 12px;
  font-weight: 700;
}
.node .node-meta {
  fill: var(--muted-text, #8b9298);
  font-size: 10px;
}
.node .node-badge {
  font-size: 9px;
  font-weight: 700;
  letter-spacing: 0.08em;
}
.node.current rect {
  stroke: #f5d6a4;
  stroke-width: 3;
  fill: #3b3021;
}
.node.current .node-badge {
  fill: #f5d6a4;
}
.node.applicable rect {
  stroke: #8ed081;
  stroke-width: 2.2;
}
.node.applicable .node-badge {
  fill: #8ed081;
}
.node.offer rect {
  stroke: #7eb7ff;
  stroke-width: 2.2;
}
.node.offer .node-badge {
  fill: #7eb7ff;
}
.node:hover rect {
  stroke: #fff;
}
.edge {
  fill: none;
  stroke: var(--surface-border, #3b4045);
  stroke-width: 1.4;
  opacity: 0.45;
}
.edge.related {
  stroke: #f5d6a4;
  stroke-width: 2;
  opacity: 0.9;
}
.edge.applicable {
  stroke: #8ed081;
  stroke-width: 2.6;
  opacity: 1;
}
.edge-label {
  fill: var(--muted-text, #8b9298);
  font-size: 9px;
}
.side-card + .side-card {
  margin-top: 1rem;
}
.side-card h2 {
  margin: 0 0 0.5rem;
  color: var(--link-text, #eaca6f);
  font-size: 0.95rem;
}
.route-list,
.offer-list,
.promise-list,
.sponsor-list,
.result-list {
  display: grid;
  gap: 0.45rem;
  margin: 0;
  padding: 0;
  list-style: none;
}
.route-list li,
.offer-list li,
.promise-list li,
.sponsor-list li,
.result-list li {
  padding: 0.5rem 0.6rem;
  border: 1px solid var(--surface-border, #3b4045);
  background: var(--app-background, #303438);
}
.route-list strong,
.offer-list strong,
.promise-list strong,
.sponsor-list strong,
.result-list strong {
  display: block;
  color: var(--primary-text, #f3f4f5);
}
.route-list small,
.offer-list small,
.promise-list small,
.sponsor-list small,
.result-list small {
  display: block;
  margin-top: 0.2rem;
  color: var(--muted-text, #8b9298);
}
.sponsor-list {
  max-height: 20rem;
  overflow: auto;
}
.empty {
  margin: 0;
  color: var(--muted-text, #8b9298);
}
.note {
  margin: 0.75rem 0 0;
  color: var(--muted-text, #8b9298);
  font-size: 0.78rem;
}
@media (max-width: 980px) {
  .manager-layout,
  .manager-focus .manager-layout {
    grid-template-columns: 1fr;
  }
  .manager-header {
    flex-direction: column;
  }
  .manager-stats {
    justify-content: flex-start;
  }
}
"""


def escape(value: Any) -> str:
    return html.escape(str(value if value is not None else ""))


def load_csv(dataset_path: str, filename: str) -> list[dict[str, str]]:
    if not dataset_path:
        return []
    path = Path(dataset_path) / filename
    try:
        with path.open(encoding="utf-8", newline="") as handle:
            return list(csv.DictReader(handle))
    except OSError:
        return []


def base_stylesheet() -> str:
    root = Path(__file__).resolve().parents[2]
    try:
        return (root / "public" / "plugin.css").read_text(encoding="utf-8")
    except OSError:
        return ""


def node_layout(championships: list[dict[str, Any]]) -> tuple[dict[str, dict[str, int]], int, int]:
    by_level: dict[int, list[dict[str, Any]]] = {}
    for championship in championships:
        level = int(championship.get("level") or 1)
        by_level.setdefault(level, []).append(championship)
    levels = sorted(by_level)
    positions: dict[str, dict[str, int]] = {}
    node_width = 214
    node_height = 86
    column_step = 320
    row_step = 122
    padding = 36
    max_rows = 1
    for column, level in enumerate(levels):
        nodes = sorted(by_level[level], key=lambda item: str(item.get("name", "")))
        max_rows = max(max_rows, len(nodes))
        for row, node in enumerate(nodes):
            positions[str(node.get("id", ""))] = {
                "x": padding + column * column_step,
                "y": padding + row * row_step,
                "width": node_width,
                "height": node_height,
            }
    width = max(900, padding * 2 + max(1, len(levels)) * column_step - (column_step - node_width))
    height = max(420, padding * 2 + max_rows * row_step - (row_step - node_height))
    return positions, width, height


def render_graph(payload: dict[str, Any]) -> str:
    championships = payload.get("championships") or []
    edges = payload.get("edges") or []
    applicable_edges = payload.get("applicable_edges") or []
    offers = payload.get("manager_offers") or []
    current = payload.get("current") or {}
    current_id = str(current.get("id") or "")
    applicable_ids = {str(edge.get("id") or "") for edge in applicable_edges}
    applicable_targets = {str(edge.get("target_id") or "") for edge in applicable_edges}
    offer_targets = {
        str(offer.get("target_championship_id") or "")
        for offer in offers
        if str(offer.get("target_championship_id") or "").strip()
    }
    positions, width, height = node_layout(championships)
    node_by_id = {str(node.get("id") or ""): node for node in championships}

    def edge_path(source_id: str, target_id: str) -> tuple[str, int, int]:
        source = positions.get(source_id)
        target = positions.get(target_id)
        if not source or not target:
            return "", 0, 0
        sx = source["x"] + source["width"]
        sy = source["y"] + source["height"] / 2
        tx = target["x"]
        ty = target["y"] + target["height"] / 2
        if abs(sx - tx) < 1:
            route = sx + 64
            return f"M {sx} {sy} C {route} {sy}, {route} {ty}, {tx + 214} {ty}", int(route), int((sy + ty) / 2)
        curve = max(54, (tx - sx) / 2)
        return f"M {sx} {sy} C {sx + curve} {sy}, {tx - curve} {ty}, {tx} {ty}", int((sx + tx) / 2), int((sy + ty) / 2)

    lines: list[str] = []
    lines.append(f'        <svg class="graph" width="{width}" height="{height}" viewBox="0 0 {width} {height}" role="img" aria-label="Championship progression path">')
    lines.append("          <defs>")
    lines.append('            <marker id="arrow-other" markerUnits="userSpaceOnUse" markerWidth="10" markerHeight="10" refX="8" refY="5" orient="auto"><path d="M0,0 L10,5 L0,10 z" fill="#5b6269"/></marker>')
    lines.append('            <marker id="arrow-related" markerUnits="userSpaceOnUse" markerWidth="10" markerHeight="10" refX="8" refY="5" orient="auto"><path d="M0,0 L10,5 L0,10 z" fill="#f5d6a4"/></marker>')
    lines.append('            <marker id="arrow-applicable" markerUnits="userSpaceOnUse" markerWidth="10" markerHeight="10" refX="8" refY="5" orient="auto"><path d="M0,0 L10,5 L0,10 z" fill="#8ed081"/></marker>')
    lines.append("          </defs>")
    for edge in edges:
        edge_id = str(edge.get("id") or "")
        source_id = str(edge.get("source_id") or "")
        target_id = str(edge.get("target_id") or "")
        path, label_x, label_y = edge_path(source_id, target_id)
        if not path:
            continue
        if edge_id in applicable_ids:
            css = "edge applicable"
            marker = "arrow-applicable"
        elif source_id == current_id or target_id == current_id:
            css = "edge related"
            marker = "arrow-related"
        else:
            css = "edge"
            marker = "arrow-other"
        lines.append(f'          <path class="{css}" d="{path}" marker-end="url(#{marker})"><title>{escape(edge.get("reason") or edge.get("edge_type") or "Progression relationship")}</title></path>')
        if edge_id in applicable_ids and label_x:
            label = f'{escape(edge.get("edge_type") or "")} · {escape(edge.get("priority") or 0)}'
            lines.append(f'          <text class="edge-label" x="{label_x}" y="{label_y - 6}" text-anchor="middle">{label}</text>')
    for node in championships:
        node_id = str(node.get("id") or "")
        position = positions.get(node_id)
        if not position:
            continue
        classes = ["node"]
        badges: list[str] = []
        if node_id == current_id:
            classes.append("current")
            badges.append("CURRENT")
        if node_id in applicable_targets:
            classes.append("applicable")
            badges.append("NEXT")
        if node_id in offer_targets:
            classes.append("offer")
            badges.append("OFFER")
        x = position["x"]
        y = position["y"]
        name = str(node.get("name") or node_id)
        display_name = name if len(name) <= 27 else f"{name[:24]}…"
        lines.append(f'          <g class="{" ".join(classes)}" transform="translate({x},{y})" data-node-id="{escape(node_id)}">')
        lines.append(f'            <title>{escape(name)} — level {escape(node.get("level") or 1)}</title>')
        lines.append('            <rect width="214" height="86" rx="7"></rect>')
        lines.append(f'            <text class="node-name" x="12" y="25">{escape(display_name)}</text>')
        lines.append(f'            <text class="node-meta" x="12" y="46">Level {escape(node.get("level") or 1)}</text>')
        if node.get("required_license_id"):
            lines.append(f'            <text class="node-meta" x="12" y="62">{escape(node.get("required_license_id"))}</text>')
        if badges:
            lines.append(f'            <text class="node-badge" x="12" y="78">{escape(" · ".join(badges))}</text>')
        lines.append("          </g>")
    lines.append("        </svg>")
    return "\n".join(lines)


def render_route_list(payload: dict[str, Any]) -> str:
    applicable = payload.get("applicable_edges") or []
    car_names = {str(row.get("id", "")): str(row.get("name", "")) for row in load_csv(str(payload.get("dataset_path") or ""), "objects.csv")}
    if not applicable:
        return '<p class="empty">No eligible next route is configured for the current championship.</p>'
    lines = ['        <ul class="route-list">']
    for edge in applicable:
        target = escape(edge.get("target_name") or edge.get("target_id") or "")
        edge_type = escape(edge.get("edge_type") or "")
        priority = escape(edge.get("priority") or 0)
        minimum = edge.get("minimum_position") or 0
        requirement = "Win required" if int(minimum) == 1 else (f"Top {escape(minimum)} required" if int(minimum) > 0 else "Result review")
        car_used = str(edge.get("car_used") or "").strip()
        car_text = f" · car {escape(car_names.get(car_used, car_used))}" if car_used else ""
        reason = escape(edge.get("reason") or "")
        lines.append("          <li>")
        lines.append(f"            <strong>{target}</strong>")
        lines.append(f"            <small>{edge_type} · priority {priority} · {requirement}{car_text}</small>")
        if reason:
            lines.append(f"            <small>{reason}</small>")
        lines.append("          </li>")
    lines.append("        </ul>")
    return "\n".join(lines)


def render_other_routes(payload: dict[str, Any]) -> str:
    current = payload.get("current") or {}
    current_id = str(current.get("id") or "")
    if not current_id:
        return '<p class="empty">No current route is selected.</p>'
    applicable_ids = {str(edge.get("id") or "") for edge in (payload.get("applicable_edges") or [])}
    championships = {
        str(node.get("id") or ""): node
        for node in (payload.get("championships") or [])
    }
    others = [
        edge
        for edge in (payload.get("edges") or [])
        if str(edge.get("source_id") or "") == current_id
        and str(edge.get("id") or "") not in applicable_ids
    ]
    others.sort(key=lambda edge: int(edge.get("priority") or 0), reverse=True)
    if not others:
        return '<p class="empty">No alternative configured routes leave the current championship.</p>'
    car_names = {
        str(row.get("id", "")): str(row.get("name", ""))
        for row in load_csv(str(payload.get("dataset_path") or ""), "objects.csv")
    }
    lines = ['        <ul class="route-list">']
    for edge in others:
        target_id = str(edge.get("target_id") or "")
        target_name = str((championships.get(target_id) or {}).get("name") or target_id)
        minimum = edge.get("minimum_position") or 0
        requirement = "Win required" if int(minimum) == 1 else (f"Top {escape(minimum)} required" if int(minimum) > 0 else "Result review")
        car_used = str(edge.get("car_used") or "").strip()
        car_text = f" · car {escape(car_names.get(car_used, car_used))}" if car_used else ""
        lines.append("          <li>")
        lines.append(f"            <strong>{escape(target_name)}</strong>")
        lines.append(f"            <small>{escape(edge.get('edge_type') or '')} · priority {escape(edge.get('priority') or 0)} · {requirement}{car_text}</small>")
        if edge.get("reason"):
            lines.append(f"            <small>{escape(edge.get('reason'))}</small>")
        lines.append("          </li>")
    lines.append("        </ul>")
    return "\n".join(lines)


def offer_number(offer: dict[str, Any], key: str) -> float:
    try:
        return float(offer.get(key) or 0)
    except (TypeError, ValueError):
        return 0.0


def offer_effective_coverage(offer: dict[str, Any]) -> float:
    if offer.get("effective_coverage") not in (None, ""):
        return offer_number(offer, "effective_coverage")
    return offer_number(offer, "coverage")


def render_offer_list(payload: dict[str, Any]) -> str:
    offers = payload.get("manager_offers") or []
    if not offers:
        return '<p class="empty">No manager-arranged sponsor offers are currently active.</p>'
    indexed = list(enumerate(offers))
    indexed.sort(
        key=lambda pair: (
            -offer_number(pair[1], "route_rank"),
            -offer_effective_coverage(pair[1]),
            -offer_number(pair[1], "next_step_priority"),
            -offer_number(pair[1], "coverage"),
            pair[0],
        )
    )
    lines = ['        <ul class="offer-list">']
    for _, offer in indexed:
        target = escape(offer.get("target_name") or offer.get("target_championship_id") or "Open offer")
        route_rank = int(offer_number(offer, "route_rank"))
        next_step = bool(offer.get("next_step")) or route_rank >= 2
        target_note = " · Next step" if next_step else ""
        if route_rank == 1 and not next_step:
            target_note = " · Current championship"
        lines.append("          <li>")
        lines.append(f"            <strong>{escape(offer.get('name') or offer.get('event_id') or 'Sponsor offer')}</strong>")
        lines.append(f"            <small>Target: {target}{target_note}</small>")
        season_cost = offer_number(offer, "season_cost")
        coverage = offer_number(offer, "coverage")
        if season_cost > 0:
            lines.append(
                f"            <small>Package covers {coverage * 100:.0f}% of {money(season_cost)} estimated season costs</small>"
            )
        penalty = offer_number(offer, "manager_penalty")
        if penalty > 0:
            effective = offer_effective_coverage(offer)
            lines.append(
                f"            <small>Manager-adjusted coverage: {effective * 100:.0f}% ({penalty * 100:.0f}% influence reduction)</small>"
            )
        if next_step:
            edge_type = str(offer.get("next_step_edge_type") or "").strip()
            reason = str(offer.get("next_step_reason") or "").strip()
            edge_bits = [value for value in (edge_type, reason) if value]
            if edge_bits:
                lines.append(f"            <small>Route: {escape(' · '.join(edge_bits))}</small>")
            minimum = int(offer_number(offer, "next_step_minimum_position"))
            if minimum == 1:
                lines.append("            <small>Result requirement: Win the championship</small>")
            elif minimum > 1:
                lines.append(f"            <small>Result requirement: Finish in the top {minimum}</small>")
        payouts = escape(offer.get("sponsor_payouts") or "")
        if payouts:
            lines.append(f"            <small>Payouts: {payouts}</small>")
        lines.append("          </li>")
    lines.append("        </ul>")
    return "\n".join(lines)


def render_invitations(payload: dict[str, Any]) -> str:
    invitations = payload.get("invitations") or []
    tests = payload.get("invitation_tests") or []
    suggested = payload.get("suggested_tests") or []
    if not invitations and not tests:
        return ""
    lines = ['<section class="panel manager-invitations">', '  <h2>Manufacturer invitations</h2>']
    if invitations:
        lines.append('  <ul class="route-list">')
        for invitation in invitations:
            lines.append("    <li>")
            lines.append(f"      <strong>{escape(invitation.get('name') or invitation.get('object_id') or 'Invitation')}</strong>")
            lines.append("      <small>FIA GT manufacturer invitation</small>")
            lines.append("    </li>")
        lines.append("  </ul>")
    else:
        lines.append('  <p class="empty">No manufacturer invitations are currently held.</p>')
    if suggested:
        lines.append("  <h3>Manager suggests</h3>")
        lines.append('  <ul class="route-list">')
        for test in suggested:
            lines.append("    <li>")
            lines.append(f"      <strong>{escape(test.get('name') or test.get('quest_id') or 'Factory test')}</strong>")
            lines.append(f"      <small>Invitation test · level {escape(test.get('level') or 5)}</small>")
            lines.append("    </li>")
        lines.append("  </ul>")
    if tests:
        remaining = [test for test in tests if test not in suggested]
        if remaining:
            lines.append("  <h3>Other invitation tests</h3>")
            lines.append('  <ul class="route-list">')
            for test in remaining:
                lines.append("    <li>")
                lines.append(f"      <strong>{escape(test.get('name') or test.get('quest_id') or 'Factory test')}</strong>")
                lines.append("    </li>")
            lines.append("  </ul>")
    lines.append("</section>")
    return "\n".join(lines)


def render_promises(payload: dict[str, Any]) -> str:
    promises = payload.get("manager_promises") or []
    if not promises:
        return '<p class="empty">No manager route promises are active.</p>'
    lines = ['        <ul class="promise-list">']
    for promise in promises:
        source = escape(promise.get("source_name") or promise.get("source_id") or "")
        target = escape(promise.get("target_name") or promise.get("target_id") or "")
        minimum = promise.get("minimum_position") or 0
        requirement = "Win required" if int(minimum) == 1 else (f"Top {escape(minimum)} required" if int(minimum) > 0 else "Result review")
        lines.append("          <li>")
        lines.append(f"            <strong>{source} → {target}</strong>")
        lines.append(f"            <small>{requirement} · {escape(promise.get('status') or '')} · expires day {escape(promise.get('expires_day') or 0)}</small>")
        lines.append("          </li>")
    lines.append("        </ul>")
    return "\n".join(lines)


def render_sponsors(payload: dict[str, Any]) -> str:
    dataset_path = str(payload.get("dataset_path") or "")
    sponsors = load_csv(dataset_path, "sponsors.csv")
    contracts = payload.get("sponsor_contracts") or []
    lines: list[str] = []
    if contracts:
        lines.append('        <ul class="sponsor-list">')
        for contract in contracts:
            lines.append("          <li>")
            lines.append(f"            <strong>{escape(contract.get('sponsor_name') or contract.get('sponsor_id') or 'Sponsor')}</strong>")
            lines.append(f"            <small>Active · {escape(contract.get('sponsor_tier') or '')} · scope {escape(contract.get('scope') or '')}</small>")
            if contract.get("target_name"):
                lines.append(f"            <small>Target: {escape(contract.get('target_name'))}</small>")
            lines.append("          </li>")
        lines.append("        </ul>")
    if sponsors:
        if contracts:
            lines.append('        <p class="note">Configured sponsor scopes are listed below. Active contracts are shown above.</p>')
        lines.append('        <ul class="sponsor-list">')
        for sponsor in sponsors:
            name = escape(sponsor.get("name") or sponsor.get("id") or "Sponsor")
            tier = escape(sponsor.get("tier") or "")
            interested = escape(sponsor.get("interested_race_tiers") or "")
            categories = escape(sponsor.get("preferred_categories") or "")
            lines.append("          <li>")
            lines.append(f"            <strong>{name}</strong>")
            lines.append(f"            <small>{tier} · scopes: {interested or 'not configured'} · categories: {categories or 'not configured'}</small>")
            if sponsor.get("requires_manager", "").strip().lower() in {"1", "true", "yes", "on"}:
                lines.append("            <small>Requires an active manager.</small>")
            if sponsor.get("target_championship_id"):
                lines.append(f"            <small>Target championship: {escape(sponsor.get('target_championship_id'))}</small>")
            lines.append("          </li>")
        lines.append("        </ul>")
    if not lines:
        return '<p class="empty">No sponsor definitions are available.</p>'
    return "\n".join(lines)


def render_results(payload: dict[str, Any]) -> str:
    achievements = payload.get("achievements") or []
    if not achievements:
        return '<p class="empty">No championship results recorded yet.</p>'
    lines = ['        <ul class="result-list">']
    for record in sorted(achievements, key=lambda item: int(item.get("achieved_day") or 0), reverse=True)[:8]:
        position = record.get("position") or 0
        lines.append("          <li>")
        lines.append(f"            <strong>{escape(record.get('championship_name') or record.get('championship_id') or '')}</strong>")
        lines.append(f"            <small>Position {escape(position)} · level {escape(record.get('level') or 1)} · day {escape(record.get('achieved_day') or 0)}</small>")
        lines.append("          </li>")
    lines.append("        </ul>")
    return "\n".join(lines)


def requirement_text(edge: dict[str, Any]) -> str:
    minimum = edge.get("minimum_position") or 0
    try:
        minimum = int(minimum)
    except (TypeError, ValueError):
        minimum = 0
    if minimum == 1:
        return "Win the championship"
    if minimum > 1:
        return f"Finish in the top {minimum}"
    return "No minimum finishing position"


def object_name(payload: dict[str, Any], object_id: str) -> str:
    if not object_id:
        return ""
    dataset_path = str(payload.get("dataset_path") or "")
    for row in load_csv(dataset_path, "objects.csv"):
        if row.get("id") == object_id:
            return str(row.get("name") or object_id)
    return object_id


def render_focus_requirements(payload: dict[str, Any], edge: dict[str, Any]) -> str:
    championships = {
        str(node.get("id") or ""): node
        for node in (payload.get("championships") or [])
    }
    target = championships.get(str(edge.get("target_id") or "")) or {}
    target_level = target.get("level") or edge.get("target_level") or "—"
    target_licence = str(target.get("required_license_id") or "").strip()
    car_used = str(edge.get("car_used") or "").strip()
    required_tags = str(edge.get("required_tags") or "").strip()
    blocked_tags = str(edge.get("blocked_tags") or "").strip()
    lines = ['        <ul class="route-list">']
    lines.append("          <li>")
    lines.append("            <strong>Result requirement</strong>")
    lines.append(f"            <small>{escape(requirement_text(edge))}</small>")
    lines.append("          </li>")
    if car_used:
        lines.append("          <li>")
        lines.append("            <strong>Car</strong>")
        lines.append(f"            <small>{escape(object_name(payload, car_used))}</small>")
        lines.append("          </li>")
    lines.append("          <li>")
    lines.append("            <strong>Target championship</strong>")
    lines.append(
        f"            <small>Level {escape(target_level)}"
        + (f" · {escape(object_name(payload, target_licence))}" if target_licence else "")
        + "</small>"
    )
    lines.append("          </li>")
    if required_tags:
        lines.append("          <li>")
        lines.append("            <strong>Required tags</strong>")
        lines.append(f"            <small>{escape(required_tags.replace(';', ', '))}</small>")
        lines.append("          </li>")
    if blocked_tags:
        lines.append("          <li>")
        lines.append("            <strong>Blocked tags</strong>")
        lines.append(f"            <small>{escape(blocked_tags.replace(';', ', '))}</small>")
        lines.append("          </li>")
    lines.append("        </ul>")
    return "\n".join(lines)


def render_side_moves(payload: dict[str, Any], primary_edge_id: str) -> str:
    current = payload.get("current") or {}
    current_id = str(current.get("id") or "")
    if not current_id:
        return '<p class="empty">No current championship is selected.</p>'
    applicable_ids = {
        str(edge.get("id") or "")
        for edge in (payload.get("applicable_edges") or [])
    }
    championships = {
        str(node.get("id") or ""): node
        for node in (payload.get("championships") or [])
    }
    side_moves = [
        edge
        for edge in (payload.get("edges") or [])
        if str(edge.get("source_id") or "") == current_id
        and str(edge.get("id") or "") != primary_edge_id
    ]
    side_moves.sort(key=lambda edge: int(edge.get("priority") or 0), reverse=True)
    if not side_moves:
        return '<p class="empty">No alternative configured routes leave the current championship.</p>'
    lines = ['        <ul class="route-list">']
    for edge in side_moves:
        target_id = str(edge.get("target_id") or "")
        target_name = str((championships.get(target_id) or {}).get("name") or target_id)
        car_used = str(edge.get("car_used") or "").strip()
        car_text = f" · car {escape(object_name(payload, car_used))}" if car_used else ""
        eligibility = "eligible now" if str(edge.get("id") or "") in applicable_ids else requirement_text(edge)
        lines.append("          <li>")
        lines.append(f"            <strong>{escape(target_name)}</strong>")
        lines.append(
            f"            <small>{escape(edge.get('edge_type') or '')} · {escape(eligibility)}{car_text}</small>"
        )
        if edge.get("reason"):
            lines.append(f"            <small>{escape(edge.get('reason'))}</small>")
        lines.append("          </li>")
    lines.append("        </ul>")
    return "\n".join(lines)


LEVEL_RACE_TIER = {
    1: "local",
    2: "regional",
    3: "national",
    4: "continental",
    5: "world",
}
SPONSOR_TIER_LEVEL = {
    "local": 0,
    "regional": 1,
    "national": 2,
    "continental": 3,
    "world": 4,
}
def flag(value: Any) -> bool:
    return str(value or "").strip().lower() in {"1", "true", "yes", "on"}


def money(value: float) -> str:
    return f"£{value:,.0f}"


def manager_cost_note(companion: dict[str, Any]) -> str:
    try:
        signing = float(companion.get("price") or 0)
        annual = float(companion.get("annual_fee") or 0)
    except (TypeError, ValueError):
        return ""
    parts: list[str] = []
    if signing > 0:
        parts.append(f"Signing fee {money(signing)}")
    if annual > 0:
        parts.append(f"Annual retainer {money(annual)} per year, charged monthly")
    if not parts:
        return ""
    return f'<p class="manager-title-note">{escape(" · ".join(parts))}</p>'


def manager_rule(payload: dict[str, Any]) -> dict[str, Any] | None:
    data = payload.get("manager_type")
    if not isinstance(data, dict):
        return None
    try:
        min_level = int(data.get("min_level") or 1)
        max_level = int(data.get("max_level") or 1)
        reach_above = max(0, int(data.get("reach_above") or 0))
        penalty = max(0.0, float(data.get("penalty_per_level") or 0.0))
    except (TypeError, ValueError):
        return None
    return {
        "band": (min_level, max_level),
        "scope_max": max_level + reach_above,
        "max_tier": SPONSOR_TIER_LEVEL.get(str(data.get("sponsor_tier") or "").lower(), 0),
        "label": str(data.get("name") or "Manager"),
        "reach_above": reach_above,
        "penalty": penalty,
        "factory_access": flag(data.get("factory_access")),
    }


def sponsor_supports_championship(
    sponsor: dict[str, str],
    championship: dict[str, Any],
    rule: dict[str, Any],
    winning_cars: list[dict[str, Any]],
) -> bool:
    if not sponsor_feeder_allowed(sponsor, winning_cars):
        return False
    target = str(sponsor.get("target_championship_id") or "").strip()
    if target:
        if target != str(championship.get("id") or ""):
            return False
        return not flag(sponsor.get("feeder_win_required")) or bool(rule["factory_access"])

    tier = str(sponsor.get("tier") or "").strip().lower()
    if SPONSOR_TIER_LEVEL.get(tier, 0) > int(rule["max_tier"]):
        return False
    interests = {
        value.strip().lower()
        for value in str(sponsor.get("interested_race_tiers") or "").split(";")
        if value.strip()
    }
    try:
        level = int(championship.get("level") or 0)
    except (TypeError, ValueError):
        level = 0
    return LEVEL_RACE_TIER.get(level, "") in interests


def render_manager_coverage(payload: dict[str, Any]) -> str:
    companion = payload.get("companion") or {}
    rule = manager_rule(payload)
    if not rule:
        return ""
    dataset_path = str(payload.get("dataset_path") or "")
    winning_cars = payload.get("winning_cars") or []
    market = SponsorMarket(dataset_path)
    min_level, max_level = rule["band"]
    scope_max = int(rule["scope_max"])
    championships = sorted(
        (
            championship
            for championship in (payload.get("championships") or [])
            if min_level <= int(championship.get("level") or 0) <= scope_max
        ),
        key=lambda championship: (
            int(championship.get("level") or 0),
            str(championship.get("name") or ""),
        ),
    )
    manager_name = escape(companion.get("name") or f"{rule['label']} Manager")
    if not championships:
        rows = '<tr><td colspan="2"><p class="empty">No championships are defined for this manager band.</p></td></tr>'
    else:
        rows_list: list[str] = []
        for championship in championships:
            level = int(championship.get("level") or 0)
            licence = str(championship.get("required_license_id") or "").strip()
            licence_text = object_name(payload, licence) if licence else "No licence requirement"
            scope_note = ""
            if level > max_level:
                penalty = (level - max_level) * float(rule["penalty"])
                scope_note = f" · extended reach ({penalty:.0%} reduced influence)"
            championship_id = str(championship.get("id") or "")
            opportunity = market.championship_opportunity(championship_id)
            cost = market.championship_cost(championship_id)
            visibility = opportunity.visibility if opportunity else 0.0
            fair_value = opportunity.fair_value if opportunity else 0.0
            season_cost = cost["season_cost"] if cost else 0.0
            fitted = [
                (
                    sponsor,
                    market.budget_fit(
                        market.available_sponsor_budget(sponsor),
                        season_cost,
                    ),
                )
                for sponsor in market.sponsors
                if sponsor_supports_championship(sponsor, championship, rule, winning_cars)
            ]
            fitted = [
                (sponsor, fit)
                for sponsor, fit in fitted
                if fit != "insufficient"
            ]
            fitted.sort(
                key=lambda item: (
                    0 if item[1] == "full" else 1,
                    str(item[0].get("name") or ""),
                )
            )
            if fitted:
                sponsor_items: list[str] = []
                for sponsor, fit in fitted:
                    supplied_car = sponsor_supplied_car(sponsor, winning_cars)
                    car_name = (
                        market.objects.get(supplied_car, {}).get("name", "")
                        if supplied_car
                        else ""
                    )
                    car_note = f" · supplies {escape(car_name)}" if car_name else ""
                    gross_budget = market.sponsor_budget(sponsor)
                    available_budget = market.available_sponsor_budget(sponsor)
                    sponsor_items.append(
                        f'<li><strong>{escape(sponsor.get("name") or sponsor.get("id") or "Sponsor")}</strong>'
                        f'<small>{escape(sponsor.get("tier") or "")} · budget {money(available_budget)} available '
                        f'(gross {money(gross_budget)}, {market.manager_commission:.0%} manager commission) · {escape(fit)}{car_note}</small></li>'
                    )
                sponsor_list = "".join(sponsor_items)
                packages = f'<ul class="coverage-sponsors">{sponsor_list}</ul>'
            else:
                packages = '<p class="empty">No budget-compatible sponsor package.</p>'
            scope_details = (
                f" · Visibility {visibility:g} · Fair value {money(fair_value)}"
                f" · Season cost {money(season_cost)}"
            )
            rows_list.append(
                "<tr>"
                f"<td><strong>{escape(championship.get('name') or championship.get('id') or '')}</strong>"
                f"<small>Level {level} · {escape(licence_text)}{escape(scope_note)}{escape(scope_details)}</small></td>"
                f"<td>{packages}</td>"
                "</tr>"
            )
        rows = "".join(rows_list)
    bundle_html = render_budget_bundles(market, rule, championships, winning_cars)
    return f"""<section class="panel manager-coverage">
  <h2>{manager_name} coverage</h2>
  <p class="note">Championships and sponsor packages this manager can handle, generated from the current championships and sponsors.csv at runtime.</p>
  <div class="coverage-scroll">
    <table class="coverage-table">
      <thead><tr><th>Championship</th><th>Sponsor packages</th></tr></thead>
      <tbody>{rows}</tbody>
    </table>
  </div>
{bundle_html}
</section>"""


def manager_career_paths(
    payload: dict[str, Any],
    rule: dict[str, Any],
) -> list[list[str]]:
    min_level, max_level = rule["band"]
    scope_max = int(rule["scope_max"])
    championships = {
        str(championship.get("id") or ""): championship
        for championship in (payload.get("championships") or [])
        if min_level <= int(championship.get("level") or 0) <= scope_max
    }
    adjacency: dict[str, list[str]] = {championship_id: [] for championship_id in championships}
    has_incoming: set[str] = set()
    for edge in payload.get("edges") or []:
        source = str(edge.get("source_id") or "")
        target = str(edge.get("target_id") or "")
        if source in championships and target in championships:
            adjacency.setdefault(source, []).append(target)
            has_incoming.add(target)
    for targets in adjacency.values():
        targets.sort(
            key=lambda target: (
                int(championships[target].get("level") or 0),
                str(championships[target].get("name") or target),
            )
        )
    starts = [
        championship_id
        for championship_id in championships
        if championship_id not in has_incoming
    ]
    if not starts:
        starts = list(championships)
    paths: list[list[str]] = []

    def walk(node: str, path: list[str]) -> None:
        next_nodes = [
            target for target in adjacency.get(node, []) if target not in path
        ]
        if not next_nodes:
            if len(path) >= 2:
                paths.append(path)
            return
        for target in next_nodes:
            walk(target, path + [target])

    for start in starts:
        walk(start, [start])
    unique: dict[tuple[str, ...], list[str]] = {}
    for path in paths:
        unique.setdefault(tuple(path), path)
    return sorted(
        unique.values(),
        key=lambda path: (-len(path), [championships[item].get("name") or item for item in path]),
    )


def render_budget_bundles(
    market: SponsorMarket,
    rule: dict[str, Any],
    championships: list[dict[str, Any]],
    winning_cars: list[dict[str, Any]],
) -> str:
    championship_ids = [str(championship.get("id") or "") for championship in championships]
    opportunities = market.bundle_opportunities(championship_ids)
    candidates: list[tuple[float, dict[str, str], dict[str, Any]]] = []
    for sponsor in market.sponsors:
        tier = str(sponsor.get("tier") or "").strip().lower()
        if SPONSOR_TIER_LEVEL.get(tier, 0) > int(rule["max_tier"]) and not (
            flag(sponsor.get("feeder_win_required")) and rule["factory_access"]
        ):
            continue
        if not sponsor_feeder_allowed(sponsor, winning_cars):
            continue
        target = str(sponsor.get("target_championship_id") or "").strip()
        if target and target not in championship_ids:
            continue
        bundle = market.best_bundle(
            market.available_sponsor_budget(sponsor),
            opportunities,
        )
        if not bundle["items"]:
            continue
        candidates.append((bundle["visibility"], sponsor, bundle))
    candidates.sort(key=lambda item: item[0], reverse=True)
    if not candidates:
        return ""
    lines = ['<h2>Best budget bundles</h2>', '<ul class="route-list">']
    for visibility, sponsor, bundle in candidates[:5]:
        names = [item.name for item in bundle["items"]]
        display = ", ".join(names[:4])
        if len(names) > 4:
            display += f" + {len(names) - 4} more"
        lines.append("<li>")
        lines.append(f"<strong>{escape(sponsor.get('name') or sponsor.get('id') or 'Sponsor')}</strong>")
        lines.append(
            f"<small>Budget {money(market.available_sponsor_budget(sponsor))} available "
            f"(gross {money(market.sponsor_budget(sponsor))}) · "
            f"best visibility {visibility:g} · cost {money(bundle['cost'])}</small>"
        )
        lines.append(f"<small>{escape(display)}</small>")
        lines.append("</li>")
    lines.append("</ul>")
    return "\n".join(lines)


def render_preview_html(payload: dict[str, Any]) -> str:
    companion = payload.get("companion") or {}
    rule = manager_rule(payload)
    if not rule:
        return "<!doctype html><html><body><p>No manager type definition is configured for this manager.</p></body></html>"
    manager_name = escape(companion.get("name") or f"{rule['label']} Manager")
    min_level, max_level = rule["band"]
    scope_max = int(rule["scope_max"])
    championships = sorted(
        (
            championship
            for championship in (payload.get("championships") or [])
            if min_level <= int(championship.get("level") or 0) <= scope_max
        ),
        key=lambda championship: (
            int(championship.get("level") or 0),
            str(championship.get("name") or ""),
        ),
    )
    if championships:
        championship_items_list: list[str] = []
        for championship in championships:
            level = int(championship.get("level") or 0)
            scope_note = ""
            if level > max_level:
                penalty = (level - max_level) * float(rule["penalty"])
                scope_note = f" · extended reach ({penalty:.0%} reduced influence)"
            championship_items_list.append(
                f"<li><strong>{escape(championship.get('name') or championship.get('id') or '')}</strong>"
                f"<small>Level {level}{escape(scope_note)}</small></li>"
            )
        championship_items = "".join(championship_items_list)
        championship_html = f'<ul class="route-list">{championship_items}</ul>'
    else:
        championship_html = '<p class="empty">No championships are defined for this manager band.</p>'
    names = {
        str(championship.get("id") or ""): str(championship.get("name") or championship.get("id") or "")
        for championship in championships
    }
    paths = manager_career_paths(payload, rule)
    if paths:
        path_items = "".join(
            f"<li><strong>{' → '.join(escape(names[item]) for item in path)}</strong></li>"
            for path in paths
        )
        path_html = f'<ul class="route-list">{path_items}</ul>'
    else:
        path_html = '<p class="empty">No configured career paths run through this manager band.</p>'
    base_css = base_stylesheet().replace("</style", "<\\/style")
    return f"""<!doctype html>
<html lang="en">
  <head>
    <meta charset="utf-8">
    <meta name="viewport" content="width=device-width, initial-scale=1">
    <title>{manager_name} — manager preview</title>
    <style>{base_css}</style>
    <style>{BASE_CSS}</style>
  </head>
  <body>
    <div class="manager-view manager-preview">
      <header class="manager-header">
        <div>
          <p class="eyebrow">Manager preview</p>
          <h1>{manager_name}</h1>
          <p class="manager-title-note">Championships and career paths this manager can help you through.</p>
          {manager_cost_note(companion)}
        </div>
      </header>
      <section class="panel manager-preview-panel">
        <h2>Championships</h2>
{championship_html}
        <h2>Career paths</h2>
{path_html}
      </section>
    </div>
  </body>
</html>
"""


def render_focus_html(payload: dict[str, Any]) -> str:
    companion = payload.get("companion") or {}
    current = payload.get("current") or {}
    current_id = str(current.get("id") or "")
    current_name = escape(current.get("name") or "No current championship")
    current_status = escape(current.get("status") or "none")
    current_level = escape(current.get("level") or "—")
    manager_name = escape(companion.get("name") or "Manager")
    coverage = render_manager_coverage(payload)
    applicable = sorted(
        payload.get("applicable_edges") or [],
        key=lambda edge: (-int(edge.get("priority") or 0), str(edge.get("target_id") or "")),
    )
    primary = applicable[0] if applicable else None
    primary_edge_id = str((primary or {}).get("id") or "")
    if primary:
        target_name = escape(primary.get("target_name") or primary.get("target_id") or "")
        edge_type = escape(primary.get("edge_type") or "")
        reason = escape(primary.get("reason") or "")
        next_step = (
            f'<p><strong>{target_name}</strong><br><small>{edge_type}'
            + (f" · {reason}" if reason else "")
            + "</small></p>"
            + render_focus_requirements(payload, primary)
        )
    elif current_id:
        next_step = '<p class="empty">No eligible next step is currently available from this championship.</p>'
    else:
        next_step = '<p class="empty">No current championship. Join a championship to receive route advice.</p>'
    side_moves = render_side_moves(payload, primary_edge_id)
    base_css = base_stylesheet().replace("</style", "<\\/style")
    return f"""<!doctype html>
<html lang="en">
  <head>
    <meta charset="utf-8">
    <meta name="viewport" content="width=device-width, initial-scale=1">
    <title>{manager_name} — next step</title>
    <style>{base_css}</style>
    <style>{BASE_CSS}</style>
  </head>
  <body>
    <div class="manager-view manager-focus">
      <header class="manager-header">
        <div>
          <p class="eyebrow">Manager advice</p>
          <h1>{manager_name}</h1>
          <p class="manager-title-note">Current championship: <strong>{current_name}</strong> · Level {current_level} · {current_status}</p>
          {manager_cost_note(companion)}
        </div>
      </header>
{coverage}
{render_invitations(payload)}
      <div class="manager-layout">
        <section class="panel">
          <h2>Next step</h2>
{next_step}
        </section>
        <section class="panel">
          <h2>If it does not succeed</h2>
{side_moves}
        </section>
      </div>
      <p class="note">Enable debug mode in Configuration Settings to see the full progression map, manager offers, promises, sponsors and results.</p>
    </div>
  </body>
</html>
"""


def render_html(payload: dict[str, Any]) -> str:
    if bool(payload.get("preview")):
        return render_preview_html(payload)
    if not bool(payload.get("debug_mode")):
        return render_focus_html(payload)
    companion = payload.get("companion") or {}
    player = payload.get("player") or {}
    current = payload.get("current") or {}
    base_css = base_stylesheet().replace("</style", "<\\/style")
    current_name = escape(current.get("name") or "No current championship")
    current_status = escape(current.get("status") or "none")
    current_level = escape(current.get("level") or "—")
    current_position = current.get("position")
    current_won = current.get("won")
    if current_position is not None:
        result_text = f"Position {escape(current_position)}"
        if current_won is True:
            result_text += " · won"
    else:
        result_text = "No completed result"
    graph = render_graph(payload)
    routes = render_route_list(payload)
    other_routes = render_other_routes(payload)
    offers = render_offer_list(payload)
    promises = render_promises(payload)
    sponsors = render_sponsors(payload)
    results = render_results(payload)
    performance = current.get("performance") or {}
    performance_text = (
        f"Completed {escape(performance.get('completed') or 0)} races"
        f" · {escape(performance.get('podiums') or 0)} podiums"
        f" · {escape(performance.get('wins') or 0)} wins"
    )
    manager_name = escape(companion.get("name") or "Manager")
    coverage = render_manager_coverage(payload)
    player_name = escape(player.get("name") or "Player")
    xp = escape(player.get("xp") or 0)
    charisma = escape(player.get("charisma") or 0)
    paddock_cred = escape(player.get("paddock_cred") or 0)
    manager_level = escape(player.get("manager_level") or companion.get("level") or 0)
    return f"""<!doctype html>
<html lang="en">
  <head>
    <meta charset="utf-8">
    <meta name="viewport" content="width=device-width, initial-scale=1">
    <title>{manager_name} — progression</title>
    <style>{base_css}</style>
    <style>{BASE_CSS}</style>
  </head>
  <body>
    <div class="manager-view">
      <header class="manager-header">
        <div>
          <p class="eyebrow">Manager progression</p>
          <h1>{manager_name}</h1>
          <p class="manager-title-note">Read-only career path for {player_name}. The engine supplies the current route and eligible next steps.</p>
          {manager_cost_note(companion)}
        </div>
        <div class="manager-stats">
          <div class="stat"><strong>{xp}</strong><span>XP</span></div>
          <div class="stat"><strong>{charisma}</strong><span>Charisma</span></div>
          <div class="stat"><strong>{paddock_cred}</strong><span>Paddock cred</span></div>
          <div class="stat"><strong>{manager_level}</strong><span>Manager rank</span></div>
        </div>
      </header>
{coverage}
{render_invitations(payload)}
      <div class="manager-layout">
        <section class="panel">
          <h2>Current path</h2>
          <div class="graph-scroll">
{graph}
          </div>
          <div class="legend">
            <span><i style="border-color:#f5d6a4;background:#3b3021"></i>Current championship</span>
            <span><i style="border-color:#8ed081"></i>Eligible next step</span>
            <span><i style="border-color:#7eb7ff"></i>Manager offer</span>
            <span><i style="border-color:#3b4045"></i>Other configured route</span>
          </div>
          <p class="note">The graph is generated from the engine's authoritative progression data. It does not change the campaign.</p>
        </section>
        <aside class="panel">
          <section class="side-card">
            <h2>Current route</h2>
            <p><strong>{current_name}</strong><br>
              <small>Level {current_level} · {current_status} · {result_text}</small><br>
              <small>{performance_text}</small>
            </p>
          </section>
          <section class="side-card">
            <h2>Eligible next routes</h2>
{routes}
          </section>
          <section class="side-card">
            <h2>Other configured routes</h2>
{other_routes}
          </section>
          <section class="side-card">
            <h2>Manager offers</h2>
{offers}
          </section>
          <section class="side-card">
            <h2>Route promises</h2>
{promises}
          </section>
          <section class="side-card">
            <h2>Sponsors and scopes</h2>
{sponsors}
          </section>
          <section class="side-card">
            <h2>Recent results</h2>
{results}
          </section>
        </aside>
      </div>
    </div>
    <script>
      document.querySelectorAll('.node').forEach(function (node) {{
        node.addEventListener('click', function () {{
          const selected = node.getAttribute('data-node-id');
          document.querySelectorAll('.node').forEach(function (item) {{
            item.classList.toggle('selected', item.getAttribute('data-node-id') === selected);
          }});
        }});
      }});
    </script>
  </body>
</html>
"""


def response_for(request: dict[str, Any]) -> dict[str, Any]:
    if request.get("protocol_version") != PROTOCOL_VERSION:
        raise ValueError("unsupported protocol version")
    if request.get("plugin_id") != PLUGIN_ID:
        raise ValueError(f"request belongs to '{request.get('plugin_id')}', expected '{PLUGIN_ID}'")
    payload = request.get("payload")
    if not isinstance(payload, dict):
        raise ValueError("payload must be an object")
    html_document = render_html(payload)
    return {
        "protocol_version": PROTOCOL_VERSION,
        "plugin_id": PLUGIN_ID,
        "result_schema_version": RESULT_SCHEMA_VERSION,
        "results": [
            {
                "id": "manager_path",
                "value": {"html": html_document},
                "label": "Manager progression",
            }
        ],
    }


def parser() -> argparse.ArgumentParser:
    argument_parser = argparse.ArgumentParser(description=__doc__)
    argument_parser.add_argument(
        "--json",
        action="store_true",
        help="Accepted for manual use; the host always streams a JSON request on stdin.",
    )
    return argument_parser


def main() -> int:
    logging.basicConfig(level=logging.INFO, stream=sys.stderr)
    parser().parse_args()
    try:
        request = json.load(sys.stdin)
        response = response_for(request)
    except (json.JSONDecodeError, TypeError, ValueError) as error:
        json.dump({"error": str(error)}, sys.stdout)
        sys.stdout.write("\n")
        return 1
    json.dump(response, sys.stdout, separators=(",", ":"))
    sys.stdout.write("\n")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
