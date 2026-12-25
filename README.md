# TTRPG Engine

This is a configurable TTRPG engine for games and simulations.

The runtime is domain-neutral. Objects, activities, inventory, and visible
terminology are loaded from the selected dataset directory. Scheduled and player-started events are two presentations of the same event model:
each has a type and a resolution method (`manual`, `random`, or `encounter`).

Each dataset can include:

- `objects.csv` for purchasable objects
- `player.csv` for character/player characteristics such as budget, charisma, or future skills
- `config.csv` for UI labels, including `dealer_name` for the catalog/dealer tab
- `costs.csv` for reusable cost definitions referenced by object `cost_1`, `cost_2`, and so on
- `cost_rules.csv` for rules that generate costs from days, events, or object acquisition
- `cost_rule_conditions.csv` for optional rule conditions
- `events.csv` for scheduled, one-time, and recurring events
- `sponsors.csv` for tiered sponsor identities, race-tier interests, and
  reusable proposal valuation defaults
- `texts.csv` for randomized messages. Its first column is a variable name and
  every remaining column is an alternative phrase; rows with the same variable
  are combined, so the number of phrase columns is not fixed.

## Plugin template

`plugins/plugin_template.py` is the standard Python starting point for new
plugins. Running it normally opens a themed Hello World window with a Close
button. It also demonstrates the versioned JSON stdin/stdout protocol and
declares its required input through the structured discovery command:

```sh
python3 plugins/plugin_template.py -inputlist
```

The command returns an `inputs` array containing the player's name. A normal
invocation receives one JSON request on stdin, for example:

```json
{"protocol_version":1,"plugin_id":"plugin_template","operation":"provide_result","payload":{"player_name":"Ada"}}
```

Use `--json` when invoking the protocol from another program:

```sh
printf '%s\n' '{"protocol_version":1,"plugin_id":"plugin_template","payload":{"player_name":"Ada"}}' \
  | python3 plugins/plugin_template.py --json
```

Plugin web views can load `/plugin.css`. The stylesheet uses the same theme
variables as the main application and includes the reusable
`plugin-window`, `plugin-window__header`, `plugin-window__content`, and
`plugin-window__footer` classes.

Messages can request a random phrase with `{text:variable_name}`. The engine
chooses one non-empty value using the current game random state, so messages
remain reproducible in seeded playtests. For example,
`{text:job_9-5_fail}` can select any phrase from that variable in `texts.csv`.

The dataset can define `days_per_year` in `config.csv`. The starting age is the
`age` row in `player.csv`. Object service schedules are configured with
`service_1_interval_days` through `service_4_interval_days` in `objects.csv`.

`player.csv` uses `id,name,value` columns. Each row becomes a numeric player
characteristic, and its value is initialized when a new game starts. The default dataset defines `age, Age, 18`, `budget, Budget, 20000`, and
`charisma, Charisma, 1`.

`objects.csv` and `events.csv` may include a `description_html` column.
Its value is a path relative to the dataset folder, such as `./html/object_1.html`.
The file is loaded into the detail popup when the entry name is selected. The popup's
footer remains a separate UI area for actions such as acquiring an object, starting an
action, entering an event, or recording an event result.

Events also support `duration_value` and `duration_unit` columns. Day and week
durations advance the calendar by the corresponding number of whole days when
the event is entered. Hour and minute durations remain on the same calendar day.
Events can also define `charisma_reward`; successful events award both
`reward_pool` to the budget and `charisma_reward` to the player's charisma.
The sample dataset uses `race` events for cash and charisma rewards and
`track_day` events for small charisma gains without prize money.

Events tagged `social` are non-race sponsor, enthusiast, media, charity, or
owners' events. They can require one or more cars through
`required_object_ids` and award charisma without awarding money. Optional
event-specific outcomes belong in `event_outcomes.csv`, whose columns are
`event_id,outcome_id,probability,reward_pool_delta,charisma_reward_delta,message`.
A row with `outcome_id=failure` is tested after an apparent successful result,
so one dataset can define a 15% mishap for a social event while another omits
the behavior entirely.

Events may be grouped into a quest by setting the same
`quest_id` in `events.csv` and adding a row to `quests.csv` with
`id,name,success_points,failure_points`. The Events screen calculates the
player's points as results are recorded and shows the final quest result
after every round is complete. `required_object_ids` accepts semicolon-separated
base object IDs; a race with `formula_ford;renault_clio_cup` allows either car,
while a single ID requires that specific car.

The inventory screen's Service Bay tab only shows objects whose type is
`vehicle`; the Driver's room tab shows non-car equipment and licences.
Additional inventory tabs can be declared in `config.csv` with matching
`inventory_tab_<id>_name` and `inventory_tab_<id>_types` rows. The type value is
semicolon-separated, for example `inventory_tab_office_types,equipment;license`.
The Racing Market creates one purchase button per object type; optional
`market_category_<type>` labels control the button text.

### Object thumbnails

`market_default_sort` in `config.csv` selects `price` or `name`. Objects define
their own optional `availability_days` and `image_path`; matching images under
the dataset folder are shown as fitted market thumbnails. By default, a
thumbnail is loaded from `./img/<id>.jpeg`, where `<id>` is the object's `id`
from `objects.csv`. For example, the `honda_civic` object uses
`./img/honda_civic.jpeg`. Add a value in the `image_path` column to override
this convention when the filename or format differs.

Daily sickness is configured with `sickness_daily_probability`,
`sickness_recovery_stamina`, and `sickness_final_recovery` in `config.csv`.
Recurring events can be stopped from the Activities tab. Work events are jobs,
and only one job may be active at a time. Their `success_rate` controls the
probability of finding/starting the event. Recurring obligations are defined
in `obligations.csv`, rather than in engine code: each row selects an event,
resource, amount, interval, due weekdays, maximum payments, fault limit,
consequence, and all fault/failure text. A job can therefore require a
dataset-defined stamina payment on workdays; a loan can grant money once and
require a dataset-defined budget payment every month, with missed-payment
consequences configured independently.

Objects with `lifetime_days` expire automatically. In the sample racing
dataset, the basic helmet, track suit, gloves, and racing boots expire after
1,050, 750, 500, and 650 days respectively; upgraded variants have their own
longer lifetimes. Licences are not resellable.

Cost rules can be scoped to a specific owned object by adding an `object,id`
condition. The sample dataset uses this for race consumables, annual engine and
gearbox rebuilds, insurance, and random repair issues for each vehicle.

`costs.csv` uses `id,name,amount` columns. Its IDs can be named `service_1_id`, `service_2_id`, and so on. Each object stores those IDs in `cost_1`, `cost_2`, and so on rather than embedding service prices, so multiple objects can share the same cost definition.

Cost rules support `day_elapsed`, `event_completed`, and `object_acquired` triggers. Rules can match IDs or event tags, apply a probability and multiplier, charge immediately when funds are available, or remain pending until paid. Conditions currently support event/object/player facts with operators such as `equals`, `contains`, `greater_than`, and `less_than`.

## Encounter system

The optional Encounter System is configured entirely through
`encounter_attributes.csv`, `encounter_actions.csv`, `encounter_objects.csv`,
`encounter_opponents.csv`, `encounter_outcomes.csv`, and
`encounter_config.csv`. It reuses the player's existing attributes and
inventory, supports turn-based encounter moves, opponent strategies, cooldowns,
loss conditions, retreat, and configurable consequences. A player-started event
can reference an encounter through its optional `encounter_id`; the Activities tab
then exposes that encounter using the linked event and configuration labels.

The following loaded encounter columns are compatibility-only and are not
executable: `encounter_attributes.visible_to_player`,
`encounter_actions.ai_weight`, `encounter_objects.consumable_in_encounter`,
`encounter_opponents.action_weights`, `encounter_opponents.scripted_actions`,
and `encounter_config.rng_mode`. Capability metadata marks each column as
unsupported, and dataset validation/preview reports a diagnostic instead of
silently treating it as a rule. Use the executable fields described by the
capability metadata for encounter behavior; these compatibility columns do
not provide visibility, AI weighting/script execution, encounter
consumption, or alternate RNG semantics.

Entering an event charges its entry fee and creates a pending participation. The
`Events` screen provides a text input for the user-entered result. Results matching
`success`, `successful`, `win`, `won`, `1`, `yes`, or `true` receive the event reward;
all other non-empty results are recorded as unsuccessful.

## Current status

The engine supports a versioned, dataset-driven rules foundation. The bounded
contract below describes what is executable today and what may be loaded for
forward compatibility without being interpreted:

| Area | Supported now | Loaded but unsupported or incomplete |
| --- | --- | --- |
| Encounters | Dataset-defined attributes, actions, objects, opponents, outcomes, cooldowns, retreat/loss consequences, event links, and seeded headless resolution. | The editor does not yet provide complete encounter authoring, and desktop/API/preview parity is not complete for every encounter operation. |
| Obligations | `obligations.csv` rows are loaded and processed with dataset-defined resource, amount, interval, payment/fault limits, and consequences; counters are persisted independently. | Remaining obligation authoring and lifecycle edge cases are not a promise of a complete generic loan/obligation workflow. |
| Plugins | Dataset-relative manifests, capability checks, bounded JSON stdin/stdout transport, timeout/output validation, and the built-in race-results integration. | A plugin capability is not automatically available on every surface; unsupported or unavailable manifests fail validation/dispatch rather than becoming engine rules. |
| Editor preview | Lossless dataset documents, metadata-driven authoring, atomic staged export, and `dataset_preview` validation, capability discovery, explanations, modifiers, and non-mutating execute diagnostics. | The preview is not a full desktop renderer or a guarantee of complete runtime parity; unsupported columns are reported as diagnostics and ignored by execution. |
| Transfers | Explicit `none`, `rental`, `loan`, and `returnable` policy values are loaded; configured rental cost/duration, rental expiry, buy/sell eligibility, and headless transaction checks are supported. | Generic loan/return ownership flows are not exposed as a complete cross-surface workflow; legacy racing rental fallback remains compatibility behavior. |
| Cross-surface APIs | Desktop, headless, preview, and the localhost `game_api` use shared engine operations for state, events, eligibility, transactions, advancement, and event results. | Complete desktop/API/preview equivalence is still pending; the HTTP server is a local development API, not a public deployment contract. |

Loaded-but-unsupported columns are reported as structured validation warnings
and preview diagnostics rather than silently treated as executable behavior.
The repository includes racing, cooking, and pony-stable proof fixtures through
the same headless engine. Quest-run finalization, exactly-once reward receipts,
and configured rental expiry are supported.

## How to test

Use the Makefile for the standard checks:

```sh
make help
make check
make platform-check
make run
make perf PERF_ITERATIONS=10 PERF_DAYS=30
```

`make platform-check` is an informational, non-failing capability probe. It
reports whether this machine has the prerequisites for the Linux desktop,
Windows GNU, and Android package targets; unavailable optional targets do not
block `make check`. Windows and Android packaging require their
platform-specific toolchains.

`make fmt-check` checks Rust formatting. `make check` runs formatting,
strict Rust Clippy, all Rust tests, the frontend type-check/build, Python
editor compilation and regression tests, and dataset validation. Validate
another dataset with:

```sh
make dataset-check DATASET_PATH=tests/fixtures/cooking
```

`make perf` runs the standalone release performance tester without adding
timers or instrumentation to the application. Override `PERF_DATASET`,
`PERF_ITERATIONS`, `PERF_WARMUP`, and `PERF_DAYS` as needed.

To build a self-contained Windows GNU staging package, use:

```sh
make build-windows
```

The target downloads and pins the x64 fixed WebView2 runtime, embeds its
runtime path into the Windows build, and stages the result in
`ttrpg-engine-windows/`. The staged executable is `brokefast.exe`, also
copied to the repository root. The executable in
`src-tauri/target/x86_64-pc-windows-gnu/release/` and the staged executable can
therefore run without a separately installed WebView2 runtime. The runtime is
cached under `.cache/webview2/` and can be updated deliberately by overriding
`WINDOWS_WEBVIEW2_VERSION` and `WINDOWS_WEBVIEW2_CAB_URL`.

## Releases

Build a versioned native release archive for the current platform:

```sh
make release-help
make release VERSION=0.1.0
```

The archive and its SHA-256 checksum are written to `release/`. The package
contains the application executable, the `gtr2career` dataset without local
saves, bundled plugins, and the README. Override `RELEASE_VERSION`,
`RELEASE_PLATFORM`, or `RELEASE_DIR` when needed.

Create a matching annotated Git tag and upload the archive and checksum
manually to a release on either provider:

- [GitHub Releases](https://docs.github.com/en/repositories/releasing-projects-on-github/about-releases)
- [GitLab Releases](https://docs.gitlab.com/user/project/releases/)

Both platforms document Releases on their free offerings. GitHub release
assets must each be smaller than 2 GiB.

## Automated play

The supported automatic player is the local masked-PPO RL workflow. The Rust
environment remains authoritative for state transitions, action legality,
randomness, and goal checks. Use the Makefile for the complete lifecycle:

```sh
make playtest-prepare
make playtest-train RL_MODEL=rl/models/ppo-baseline
make playtest-evaluate RL_MODEL=rl/models/ppo-baseline
make playtest RL_MODEL=rl/models/ppo-baseline
```

Start with `make playtest-manual` to try legal choices yourself, or
`make playtest-random` for an untrained baseline. See
[`docs/000_rl.md`](docs/000_rl.md) for the beginner workflow, configurable
penalties, reward explanations, checkpointing, fast-route comparisons and
reinforcement-learning troubleshooting.

For an explained graphical alternative, run `make playtest-gui`. The optional
Python/Tk launcher provides selectable phases, settings and reward controls,
manual legal-action selection, live output and readable reports while keeping
the existing Make/CLI workflows intact.

The Dashboard also includes a read-only 30-day currency/recovery forecast.
Dataset HTML can place a live quest-entry planner using a
`data-engine-slot="quest-plan"` section. Starting a cost-bearing or recurring
commitment opens a paused confirmation with obligations and a conditional
projection. See [planning authoring and limits](docs/PLANNING.md).

For low-overhead performance measurements, use the separate performance
tester. It runs the engine in a standalone process, so production code paths
are not instrumented or slowed down:

```sh
cargo run --manifest-path src-tauri/Cargo.toml --release --bin performance -- \
  --dataset gtr2career --iterations 20 --warmup 2 --days 365 \
  --output performance-results.json
```

The terminal output shows count, mean, median, p95, maximum, and operations
per second for game initialization, day advancement, event discovery and
submission, encounter queries, and JSON state serialization. The JSON report
also includes every timing sample, error counts, operation counters, process
ID, and peak resident memory when `/proc` is available. Use the same command
before and after a change and compare `median_ns`, `p95_ns`, and
`operations_per_second`; use `--no-output` for a quick terminal-only probe.

## Local reinforcement learning

The repository also includes an optional local RL environment. The Rust
`rl_env` process is authoritative for game transitions, seeded randomness,
eligibility, action masks, and goal status. Python supplies the optional
Gymnasium and masked-PPO training layer; normal application builds do not
require these dependencies.

Build and smoke-test the dependency-free environment:

```sh
make rl-build
make rl-smoke
```

Install the optional training dependencies in a virtual environment:

```sh
python3 -m venv .venv
. .venv/bin/activate
pip install -r rl/requirements.txt
python3 rl/train.py --goal "championships:level=1,count=1" \
  --timesteps 100000 --output rl/models/ppo-baseline
python3 rl/evaluate.py --model rl/models/ppo-baseline --episodes 20 \
  --goal "championships:level=1,count=1"
python3 rl/playtest.py --model rl/models/ppo-baseline --episodes 20 \
  --goal "championships:level=1,count=1" \
  --output rl/data/ppo-playtest.json
```

The RL action catalogue uses stable engine IDs and a legal-action mask. The
environment is used by the automatic-play wrapper:

```sh
make playtest RL_MODEL=rl/models/ppo-baseline
```

Playtest exports are ordered event traces. The default records only the AI's
actions; add `--trace observations` for the state before and after each action,
or `--trace decisions` to include policy probabilities and ranked legal
alternatives. Convert an export to a readable event log with:

```sh
python3 rl/translate_playtest.py rl/data/playtest-decisions.json
```

For scripting a live, non-UI game process, run:

```sh
DATASET_PATH=gtr2career cargo run --manifest-path src-tauri/Cargo.toml --bin game_api
curl http://127.0.0.1:8787/state
curl http://127.0.0.1:8787/events
curl http://127.0.0.1:8787/transactions
curl -X POST -d '{"event_id":"event_id"}' http://127.0.0.1:8787/eligibility
curl -X POST -d '{"id":"event_id"}' http://127.0.0.1:8787/activity
curl -X POST http://127.0.0.1:8787/advance
```

The API also exposes `GET /health`. Requests are limited to a 16 KiB header
and 1 MiB JSON body because this server is intended for local development,
not public deployment.

Events can be entered with
`POST /event` and `{"event_id":"...","object_id":"..."}` before submitting
their result.

`GET /transactions` and `POST /eligibility` expose the same backend transaction
and event-entry eligibility decisions used by the headless and desktop paths,
including structured reason codes and failed facts.

The API also accepts `POST /event-result` with
`{"entry_id":"...","result":"success"}`. It is intentionally a small
localhost-only HTTP server using Rust's standard library.

For non-mutating dataset checks and authoring diagnostics, run:

```sh
cargo run --manifest-path src-tauri/Cargo.toml --bin dataset_preview -- \
  --dataset gtr2career --validate
cargo run --manifest-path src-tauri/Cargo.toml --bin dataset_preview -- \
  --dataset gtr2career --capabilities
```

## Dataset authoring

The in-game **Dataset Editor** provides native **Add car** and **Edit car**
actions for the selected dataset. It writes the related CSV data, generated
images/thumbnails, references, and standard vehicle HTML directly through the
Tauri backend.

It provides **Add car** and **Edit car** buttons, updates related catalog
tables and stable-ID references, confirms calculated maintenance costs,
normalizes images to 800x600, creates 400x300 thumbnails, and regenerates the
standard vehicle HTML page. Content-only authoring does **not** increment the
save-compatibility `dataset_revision`; only changes to persisted state, stable
identities, or serialized semantics require a new revision with its matching
migration fixture and regression test.

The editor also provides an **Add-on packs** section with **Import add-on
(.zip)**. Add-ons are additive content packs containing an `addon.json`
manifest plus optional CSV rows and `html/`, `img/`, or `fonts/` assets. See
[`docs/ADDONS.md`](docs/ADDONS.md) for the pack format and validation rules.

`dataset_editor.py` remains as a legacy guided authoring library for helper
compatibility tests; it is not connected to the game UI.

The same tool also has a Colors step. It edits `gtr2career/colors.csv` (or the
selected export folder's `colors.csv`) using `element_id`, `label`,
`hex_color`, `category`, and `default_hex` columns. `hex_color` and
`default_hex` must be six-digit `#RRGGBB` values. The tool creates the file
with defaults when it is missing, groups entries by category, previews changes
live, supports the native color picker and per-entry/global reset, and writes
atomically. The Tauri app reads this file from the active dataset at startup
through `get_theme_colors`; missing or malformed rows fall back to the built-in
defaults so the app can still launch. The named interaction palette and the
mapping from theme tokens to their uses are documented in
[`docs/COLORS.md`](docs/COLORS.md).

## Python plugins

Game-specific integrations can run as external plugins. The Rust/Tauri
application starts a plugin process and exchanges one JSON request and one
JSON response over standard input/output, so plugins can be written in Python
without embedding a Python interpreter in the desktop application. This is
efficient for race-result imports and other occasional operations; long-lived
or high-frequency systems should use a persistent process or a native Rust
implementation instead.

The first plugin is `gtr2career/plugins/race_results.py`. It normalizes race results,
validates championship finishing positions, and calculates championship
standings from the current catalog and previous results. Rust remains
authoritative for rewards, event history, trophies, and saved game state.
Configure a different implementation with:

```sh
TTRPG_RACE_RESULTS_PLUGIN=/path/to/gtr2career/plugins/race_results.py \
TTRPG_PYTHON=/path/to/python3 \
cargo tauri dev
```

The plugin receives `result`, `event`, `player_position`, `competitors`,
`previous_results`, and `events`; it returns the normalized result,
championship competitors, pole-position status, and standings. The result
window also offers **Autodetect latest result**, which scans the configurable
`results_directory` for the newest `.txt` file and loads its classifications
into an editable review form before saving. Plugin errors are reported to the
user and do not partially apply the race result.

Race events require an owned object with `type=insurance`. The default dataset
includes third-party, up-to-7500, and full-cover policies. Events and
championships support multi-select vehicle filters, and activity returns can
display both money and configured characteristic rewards such as charisma.

The dataset also contains manufacturer FIA GT invitation and test programmes.
Completing an FIA GT season grants manufacturer invitations; the manager lists
them and suggests two tests. Winning an invitation test grants the matching FIA
GT seat entitlement and programme. The Ferrari 575 factory programme is instead
fed by a Ferrari N-GT win, while the Prodrive/Ferrari 550 programme uses the
invitation-test path.

The dataset also includes `gtr2career/plugins/sponsor_negotiator.py`, a
data-driven sponsor matchmaking and negotiation plugin. `sponsors.csv`
contains the sponsor tier (`local`, `regional`, `national`, `continental`, or
`world`), the race tiers each sponsor may consider, and the base value of
cash, retainers, and services. The initial dataset contains three local
sponsors: a repair group, a restaurant, and a pub. Each sponsor has a single
budget used as the hard negotiation ceiling, plus a spending goal such as
visibility, minimum cost, sporting or technical fit. Each sponsor tier is
configured for its matching racing tier; manufacturer and other special deals
may declare a broader interest.

The plugin weights podiums, race wins, championships, race tier, and charisma
into an attraction score. Event visibility is explicit dataset content;
championship visibility sums its rounds plus a championship bonus. The shared
`sponsor_market.py` module computes fair value, budget fit and arbitrary
event/championship bundles for both manager and sponsor views. Managers come in
three types: Regional (level 1),
National UK (levels 2–3), and International (levels 4–5). `manager_types.csv`
defines each type's native band, sponsor tier, number of levels it may reach
above that band, and per-level penalty. The manager type caps the sponsor tiers
it can reach and produces expiring championship offers inside its band plus any
configured out-of-band reach. Offers prefer directly connected next-step
championships from the current route, then rank them by manager-adjusted
coverage of estimated season costs. A manager has a one-time signing fee plus a
rank-scaled annual retainer collected in monthly instalments through living
costs: £9,000, £18,000, or £27,000 per year. Managers also receive a 10%
commission from sponsor-funded deals. The commission is paid by the sponsor on
top of the negotiated package and does not reduce the player-facing budget. The dashboard
recommends hiring or upgrading a manager when the primary next step's
manager-arranged sponsorship is material and the current manager scope cannot
reach it. Without a manager, all negotiations are cold calls. Cold calls start
at five percent below the ideal package. Counter-proposals stay within a
fifteen-percent negotiation band, with manager rank improving the sponsor's
tolerance and acceptance chance. Out-of-band assignments reduce that manager
influence by the configured per-level penalty.
Packages expose scope, initial money, monthly payments, gear, cars,
maintenance, entry fees, result bonuses, and DNF penalties.

The line-delimited `--json` mode is used by tests and external callers. A
one-shot versioned plugin request is also accepted when the plugin is declared
through `gtr2career/plugins.csv`; it returns the initial matchmaking state using
the standard plugin response envelope. Standalone execution opens the
compatibility Tk window.

The dataset also includes `gtr2career/plugins/manager_advisor.py`, a read-only
manager progression view. The host invokes it through the generic
`provide_companion_detail` capability and supplies the authoritative current
route, eligible progression edges, offers, promises, player status/results, and
sponsor scope data. The plugin renders a manager coverage table from the current
championships and `sponsors.csv`, then the progression detail. It does not change
the campaign state; if it is missing or fails, the host falls back to the manager
HTML page.

For standalone manual and bulk testing, see
[`SPONSOR_PLUGIN_TESTING.md`](SPONSOR_PLUGIN_TESTING.md). The accompanying
`tools/sponsor_test.py` command runs the fast end-to-end smoke suite, while
`tools/sponsor_bulk_test.py` runs reproducible matrices of manager levels and
race tiers and can export table, CSV, or JSON results.

## How to compile

cargo tauri build
