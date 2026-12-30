# Corner Timing Game — Continuation Notes (2026-12-29)

## Goal / requirements
- Tune the straight-brake-turn-accelerate autopilot in `corner_timing_game.py` for ~50 varied corners (`straight_in`, `corner_radius`, `corner_deg`, direction): hit the apex, return all the way outside, stay on the road, and reach the grip limit / maximum feasible speed.
- Playable game must use one of those 50 examples at random on every try.
- Preserve pinned-corner tests and Python/HTML calibration parity where practical.
- Existing test definition of “grip limit” is `max_grip >= 0.99` measured **during `turn` and `power` phases only** (`tests/test_corner_timing_game.py::test_line_is_at_the_grip_limit_without_sliding`).
- **New requirement from user (2026-12-29), not implemented yet:**
  - On the fastest-line tests, the car must genuinely aim for the apex (hit the tight inside target), not merely pass near it / satisfy a loose window. Tighten the apex target/tolerance for calibration and tests (existing pinned test bounds are `-10.65 < apex < -9.75`; current target is `-10.2` with ±0.45–0.8 windows).
  - The fastest line should go **slightly over the grip limit**, with a small amount of tyre slip/skidmarks while turning **all the way out of the corner** (not just at one instant). In `car_dynamics_sim.py` `grip_usage` is clamped to `1.0`, so “over the limit” needs to be represented/checked via slip angles / skidmark emission (HTML currently emits front skidmarks at `abs(frontSlip) > 9`, rear at `abs(rearSlip) > 5`, dense every 10 ticks; skidmarks must persist through turn/power to corner exit). Revisit the existing “without sliding” assertion/test naming (`max_slip <= 10`, `max_beta <= 6`) so it permits just a little controlled skid while staying stable/on-road.
  - The fastest line must also **touch the outside piano (kerb) strips before the final straight** — i.e. the car reaches the outside exit kerb/piano zone after the corner before continuing onto the final straight. Existing `kerb_zones()` has the outside exit piano spanning roughly `s_exit - 25 .. s_finish`; add/verify a test that the car body/tyre actually contacts that outside kerb zone before the final straight (not merely finishes somewhere on the exit straight), and adjust exit-line targets/kerb geometry/tests as needed.

## Current state of the working tree
Modified/staged file:
- `gtr2career/plugins/corner_timing_game.py`
  - `min_arc_offset` added to maneuver metrics.
  - New adaptive line geometry in `reset()` (lead/peak/unwind formulas).
  - `_calibrate()` replaced with continuation/scan/bisection solver from `/tmp/opencode/calibrate_method.py` (grid starts at `bd=1.0`).
  - `max_corner_grip` added to `_run_maneuver` metrics (grip usage only while `phase in ("turn","power")`).
  - `PINNED_LINE` (old exact pinned line), `EXAMPLE_CORNERS` (50 entries from stale `calib50.json`), `_PRECOMPUTED_LINES`, `_precomputed_compatible`, and `DEFAULT_PARAMS["random_examples"] = True` inserted, **but not wired into `reset()` yet**.
  - The embedded `EXAMPLE_CORNERS` are stale/incomplete: only 12/50 reach corner grip >=0.99, so regenerate before using.
New doc:
- This file.

## Important findings (do not lose these)
1. The old pinned line is feasible and passes all pinned tests, including grip 1.0 during turn/power. Exact fields are embedded as `PINNED_LINE` (also `/tmp/opencode/old_pinned_line.json`).
   - `s_ti=162.4041346841871`, `s_apex=272.3598775598299`, `s_steer_peak=217.3820061220085`, `s_exit=382.3156204354727`, `steer_max=0.06390494385476903`, `unwind_power=0.5272557734930035`, `unwind_end=394.3156204354727`, `s_finish=416.7197551196598`, `brake_dist=17.336256614166594`, `s_brake=145.06787807002053`, `finish_time=10.750000000000114`.
2. Current new formula geometry works geometrically on all 50 (apex/exit/yaw/slip), but **fails the grip-limit requirement on 38/50** (turn/power max grip ~0.84–0.98; only 12/50 hit 1.0). Earlier calibration “passed” only because `_calibrate` checks `res["grip"]`, which takes max grip over **all** phases including straight-line braking (always 1.0). Change new calibration feasibility/reporting to use `max_corner_grip` (or check grip during turn/power) and require `>=0.99` for examples.
3. Current existing test status (`python3 -m unittest tests.test_corner_timing_game -v`): 17 pass, 2 fail, 1 error:
   - `test_line_is_at_the_grip_limit_without_sliding`: max grip 0.890 < 0.99 (new geometry).
   - `test_braking_timing_has_real_physics_consequences`: `brake_offset=-10` yields `off` instead of `win` under new geometry.
   - `test_calibrated_line_is_fastest_feasible_candidate`: `missed["exit_off"]` is `None` (car goes off) instead of `<7`.
   - Cause: new geometry does not reproduce pinned offset sensitivities. Wiring/using `PINNED_LINE` for the pinned corner `(220, 60, 100)` should restore these tests.
4. 50-corner set (exact):
   - seed `random.Random(20261228)`
   - each i: `straight_in=round(uniform(160,260),1)`, `corner_radius=round(uniform(45,90),1)`, `corner_deg=round(uniform(90,180),1)`
   - `corner_dir = 1 if i % 2 == 0 else -1`.
   - Helper: `/tmp/opencode/probe_corner.py::make_corners()`.
5. New geometry formula currently in `reset()`:
   - `lead = 75 - 0.20*deg + 0.14*R`; if `R<54`: `lead -= (54-R)*0.65`; clamp `40..70`
   - `s_ti = max(L - lead, 0.35*L)`
   - `peak_frac = clamp(0.15 + 0.007*R, 0.35, 0.85)`; `s_steer_peak = L + peak_frac*arc_len`
   - `unwind_extra = clamp(74 - 0.04*(deg-120) + 0.06*(R-60), 60, 82)`; `unwind_end = arc_end + unwind_extra`
   - `s_apex = L + 0.52*arc_len`; `s_exit = arc_end + 70`; `shape=1.1`.
6. Key insight from geometry search: **lower steering-peak fraction (`pf`, where `peak = L + pf*arc_len`) increases cornering grip** because it turns harder earlier and allows a faster line while still exiting outside.
   - Pinned works at `pf` ~0.1–0.3 with grip 1.0 (old pinned corresponds to peak slightly before arc start, `pf≈-0.025` due to different formula; old geometry lead was `0.55*arc_len`, peak halfway `s_ti..s_apex`).
   - Old geometry (`lead=0.55*arc_len`, peak halfway, unwind_extra=lead+12) works on pinned but fails most of the 50 (needs unwind_power below its clamp / saturates).
7. Subset search results (`/tmp/opencode/pf_scan.py`, grid step 2, bd 1..70, current lead/unwind/af formula):
   - `#1 #2 #4 #7 #12 #24 #44 #49`: feasible + corner grip 1.0 at `pf=0.35`.
   - `#29 #32 #50`: feasible + grip 1.0 at `pf=0.45`.
   - `#19 #38`: feasible + grip 1.0 at `pf=0.55`.
   - `#16`: no feasible in pf 0.15..0.55; default formula (`pf≈0.628`) already gave feasible `bd≈4.0` and corner grip 1.0. Test pf 0.60–0.85.
   - `#43` (`L=177.2, R=47.6, deg=90.4`): feasible at all tested pf 0.15..0.55 but corner grip only ~0.83–0.86. Needs another geometry parameter changed (lead/unwind/shape/af/s_exit/measurement or a different faster feasible window) rather than pf alone.
8. `Probe`/`Calibrator` prototype details:
   - `/tmp/opencode/probe_corner.py`: monkeypatches `CornerTimingGame._calibrate` to dummy while constructing; `Probe.evaluate()` now returns `corner_grip` from `_maneuver_metrics["max_corner_grip"]`.
   - `/tmp/opencode/calib_proto.py`: robust continuation/solver; `Calibrator.calibrate(step, bd_min, bd_max)` finds first feasible window from low `bd` upward.
   - `/tmp/opencode/vary_geom.py`: `make_geom(p, params)` builds new-base geometry with `pf`, `lead`, `af`, `shape`, `lead_out`, `uw`, `peak_frac` overrides.
   - `/tmp/opencode/pf_scan.py`: parallel pf scan over chosen corners; prints feasibility/grip.
   - `/tmp/opencode/calib50.json` / `calib50.txt`: stale default-formula 50 results (not grip-compliant).
   - `/tmp/opencode/examples_literal.py`, `/tmp/opencode/precomputed_block.txt`: stale generated example literals.
   - `/tmp/opencode/old_pinned_line.json`: old pinned exact line.
   - `/tmp/opencode/old_corner_timing_game.py`: HEAD version of plugin.
   - `/tmp/opencode/calibrate_method.py`: draft `_calibrate` currently spliced into plugin.
   - `/tmp/opencode/diag_grip.py`: step/bd diagnostic printer.

## Recommended next steps
1. **Wire precomputed/pinned lines first**:
   - In `CornerTimingGame.reset()`, keep track of explicitly passed corner params vs default; if geometry matches `PINNED_LINE` or an `EXAMPLE_CORNERS` entry and `_precomputed_compatible(p)`, use the stored line instead of `_calibrate()`.
   - Simplest pinned preservation: when computed `(d, L, R, deg)` equals `(1, 220, 60, 100)` or `(-1, 220, 60, 100)`, use `PINNED_LINE` (with `h` recalculated? defaults same). This restores all old pinned tests and avoids ~3.4 s calibration.
   - Ensure `_PRECOMPUTED_LINES` keys include `corner_dir`.
2. **Generate 50 grip-compliant examples**:
   - Find geometry (at least per-corner `pf`, and adjust other params for stubborn corners like #43) where feasible + `max_corner_grip >= 0.99`, slip <=10, beta <=6, apex **tightly on the inside target** (not just inside a loose window), exit/final in `[9,12]`, yaw/exit_yaw limits, verdict win, all on exact live path.
   - Include the new slightly-over-limit requirement: calibrate/select lines that produce modest slip/skidmarks during turn and carry them out through corner exit, while remaining controlled (`slip <= 10`, `beta <= 6`, on-road). Check live path and HTML skidmark thresholds.
   - Ensure the line touches the outside exit piano/kerb (outside edge contact within the exit kerb zone) before the final straight; add a regression assertion for this in addition to exit/final offset checks.
   - Likely use adaptive `pf` formula / per-corner search. Then store full line dicts (including s_ti/s_apex/s_steer_peak/s_exit/unwind_end/steer_max/unwind_power/brake_dist/s_brake/finish_time) in `EXAMPLE_CORNERS`.
   - Update `_calibrate` feasibility to use `res["corner_grip"]`? Careful: pinned fallback/custom calibration should keep working; at least verify all examples with live autopilot loop and `collect` max grip during turn/power.
3. **Random selection**:
   - Python: `random_examples` default True; when the caller did not explicitly pin geometry (`straight_in`, `corner_radius`, `corner_deg` not in passed params; direction can still be forced/random per example?), each reset picks one of `EXAMPLE_CORNERS` at random (use `self.rng.choice`). Preserve `PINNED` dict behavior and `run_scripted` explicit defaults.
   - HTML: embed examples in `minigame_html()` scenario (e.g., `"examples": EXAMPLE_CORNERS`) without changing `scenario["game"]` pinned fields (existing `test_html_page_generation` asserts `corner_deg=100`, `corner_dir=1`, etc.).
   - In `corner_timing_page.html`, on each `newAttempt()`/reset choose random example when enabled and use precomputed line; otherwise calibrate custom/pinned scenario. Keep existing JS calibration/geometry in sync with final Python formula.
4. **HTML parity**:
   - Port final geometry formula / calibration solver / random example handling to `corner_timing_page.html`.
   - Preserve tested literals: `const kerbW = 1.2, stripe = 2.0;`, `kerbExtra = 5.0`, `checkered finish line`, `pathPoint(line.s_finish)`, `const VIEW_ANCHOR_KMH = 100;`, `const VIEW_START_KMH = 170;`, `const VIEW_START_H = 125;`, `function targetViewH(speed)`.
5. **Tests/docs**:
   - Add regression tests: all 50 examples run live to win with apex/exit/yaw/slip/grip; verify the apex is genuinely hit (tight target/tolerance), the car goes slightly over the grip limit with continuous skidmarks through the turn/power exit, random selection varies and picks from examples; pinned tests pass. Update the existing grip-limit test expectations if they still enforce “without sliding” too strictly.
   - Update `000_REQUIREMENTS_GUI.md` / `000_REQUIREMENTS_LOGIC.md` for random examples on each try.
   - Full test command: `python3 -m unittest tests.test_corner_timing_game -v`.
6. **Perf note**: each physics eval ~34 ms; full calibration ~100–300 evals (~3–10 s). Embedding all precomputed example lines avoids calibration in normal play/HTML random mode.

## Useful commands
```bash
cd /home/aaf/Software/Dev/TTRPG-engine
python3 -m unittest tests.test_corner_timing_game -v
python3 /tmp/opencode/pf_scan.py 1,16,19,38,43 0.45,0.55,0.65,0.75
python3 /tmp/opencode/diag_grip.py pinned 18 20 22 24 24.5 26
```
