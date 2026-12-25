# Logic requirements and current state

This document describes the generic game engine, its persistence contract, and
the content currently supplied by `gtr2career/`.

The program must remain dataset-agnostic. It owns state transitions,
requirements evaluation, time advancement, transactions, save/load, migration,
plugin integration, and generic calculations. It must not require racing
objects, championship names, sponsor names, or GTR2 filenames to be compiled
into the engine.

The dataset owns the actual game: names, labels, objects, prices, costs,
events, calendars, requirements, rewards, descriptions, images, icons,
championships, sponsors, and dependency manifests.

## 1. Core game model

The engine represents a campaign using:

- a player;
- player characteristics/resources;
- current day and time speed;
- owned object instances;
- object definitions from the catalog;
- active jobs, trades, sponsors, and obligations;
- event history;
- pending events and alerts;
- quests/championships and their progress;
- dataset identity and revision;
- catalog data loaded from the selected dataset.

The engine uses stable IDs for identity. Display names are never used as
identity keys.

Objects can be acquired, owned, serviced, rented, used, sold, expired,
loaned, supplied by a sponsor, or temporarily unavailable according to the
generic rules and dataset configuration.

Objects with `lifetime_days` expire automatically. Dataset cost rules can
apply race consumables, scheduled maintenance, insurance, and probabilistic
repairs to specific owned objects. Cost rules may be scoped with object
conditions and can trigger on elapsed days, completed events, or acquisition.

## 2. Time and calendar

The game advances in days. Time can be:

- paused;
- one day every five seconds;
- one day every second;
- one week every second;
- real-time mode when a dataset/plugin supplies it.

The active speed can be changed through the GUI or keyboard shortcut.
Automatic ticks are disabled while paused and are coordinated with pending
alerts and modal game state.

Calendar labels and formatting are dataset-configurable. The engine supports
generic day/year calculations and the current GTR2 calendar configuration,
including the stable Monday-first calendar used by the racing dataset. Status
messages that mention a calendar day use the short form `05.Jul.` rather than a
raw “day 200” value when the dataset uses month/day calendar mode.

## 3. Characteristics and resources

The engine does not assume fixed names for all characteristics. Dataset
configuration identifies roles such as:

- currency;
- recovery/stamina;
- age;
- XP;
- reputation/paddock credibility.

Characteristics may define minimum and maximum values, display names, ranges,
progress bars, and modifiers. Generic logic handles resource changes,
validation, costs, recovery, terminal conditions, and forecast calculations.

`gtr2career/` supplies the racing-specific characteristics, labels, starting
values, living costs, XP behavior, paddock credibility, licences, and stamina
rules.

## 4. Requirements system

Requirements are evaluated by generic bindings and conditions. The engine can
check combinations of:

- owned objects;
- object types;
- stable object IDs;
- licences and prerequisite licences;
- services and service readiness;
- insurance;
- money;
- stamina/recovery;
- characteristics;
- active activities;
- calendar/date conditions;
- event history;
- quest/championship state;
- dataset-defined condition groups.

Requirement failures are returned as meaningful explanations so the GUI can
show missing licences, cars, equipment, services, insurance, funds, stamina,
or other blockers. Eligibility failures identify the requirement category and
the allowed set using dataset display names. Satisfied non-vehicle alternatives
are omitted from the vehicle-eligibility line, and the GUI presents one
deduplicated line per failure rather than repeating the event name or selected
object name.

Requirement groups support reusable alternatives. For example, a dataset can
define a generic helmet requirement that accepts any object in the helmet
group, including the generic helmet and branded helmets such as the Bell RS7
Pro or Arai GP-6 Carbon. Requirements refer to the group, not one exact
catalogue version.

All owned objects in a configured requirement group satisfy that requirement,
including sponsored or branded variants of equipment.

Owned objects also satisfy requirements by their captured stable definition ID.
Eligibility checks resolve required objects against the current catalog first
and against the save's frozen definitions second, so a saved or sponsored
object remains usable by an already joined event while a dataset migration is
pending. A renamed stable ID is still handled by a dataset migration rather
than by display-name matching.

The program defines evaluation semantics. The dataset defines which
requirements exist and which objects satisfy them.

### 4.1 Shared progression tier

Datasets may define an optional ordinal `progression_tier` field on object,
event, and quest/championship definitions. It provides a common comparison
axis for cars, races, and championships, but does not replace `price`,
`required_license_id`, `license_level`, manager requirements, or any other
eligibility condition.

The engine treats a missing tier as unknown and must not infer one from a
display name, price, or licence requirement. The GUI and planning views may
use the field for ordering and recommendations, while commitment and
eligibility decisions continue to evaluate the configured requirements.

### 4.2 Multiple progression relationships

Multiple explicit progression edges may connect the same source and target
championship. Each edge is an independent dataset row with its own type,
conditions, priority, reason, and stable ID. When recommending career goals,
the highest-priority applicable edge for that source/target pair is used; a
later row must not silently replace another edge.

An edge may require a specific car used in the source championship. The
recommendation layer must treat that as an applicable-result condition using the
player's recorded event history for the source championship. A minimum final
position of 1 represents a championship win.

### 4.3 Shared progression evaluation

The generic progression evaluator uses the player's active or latest completed
route, progression step, achievement result, and configured edge requirements to
classify a route as available, preparation, stretch, retry, or blocked. Career
Goals and manager-arranged sponsor offers use the same progression boundary and
explicit-edge relationships; high prize value alone must not expose a distant
championship. Edge result requirements remain dataset data rather than
championship-specific engine branches.

### 4.4 Manager sponsor-offer ranking

Manager-arranged sponsor offers are selected from events that are legal for the
current player and whose target championship is inside the active manager's
configured native band or extended reach. When the player has an active or
latest completed route, only offers that directly target a configured outgoing
next-step championship or the current championship are eligible; unrelated
championships are excluded even when they pay more. Before any route exists,
legal offers inside the manager's scope remain eligible.

Eligible offers are ranked by:

1. route class — direct next-step target, then current championship, then
   no-baseline fallback;
2. manager-adjusted coverage — `support_value / season_cost * max(0, 1 - manager_scope_penalty)`;
3. highest priority of the direct progression edge;
4. raw coverage;
5. stable event ID, so ties are deterministic.

The top two offers are kept. `season_cost` is the championship's estimated
season cost using the same net-asset, maintenance, fee, gear, and living-reserve
calculation as the shared sponsor market. `support_value` is the event's highest
configured sponsor payout plus the net asset cost of its supplied car, required
trailer, and sponsored equipment (deduplicated). If the target championship or
season cost is missing, coverage is zero. All monetary inputs are rounded up to
multiples of five before the ratio is calculated. This ranks offers by whether
they advance the configured career route and how much of the target season they
fund, instead of by raw prize or car price.

## 5. Objects and transactions

The generic object model supports:

- vehicles;
- equipment;
- trailers or transport;
- licences;
- insurance;
- companions/managers;
- trophies;
- arbitrary dataset-defined object types.

Object definitions may include:

- stable ID and display name;
- type/category;
- price;
- image and HTML description paths;
- requirements;
- purchase/availability windows;
- lifetime and expiration;
- resale rules;
- licence level and prerequisite;
- service/cost slots;
- power and weight metadata;
- dataset-defined attributes.

The engine handles purchase, sale, rental, insurance switching,
termination, service, expiration, and temporary unavailability. Prices,
costs, names, categories, and object-specific requirements come from the
dataset.

A companion manager's market price is a one-time signing fee. While any
manager is owned, the `manager_monthly_fee` dataset amount is included in the
monthly living-cost charge as an annual retainer collected in equal monthly
instalments, scaled by the highest active manager rank. The annual values are
£9,000, £18,000, and £27,000 for Regional, National UK, and International
managers. The manager remains owned indefinitely; the retainer is not part of
the championship season-cost estimate. The manager also receives a configurable
10% commission from sponsor-funded deals.

Object definitions may declare prerequisite object IDs through
`requires_object_ids`. These prerequisites are enforced both when acquiring a
vehicle and when entering a motorsport event with that vehicle. Selling a
prerequisite object, such as a trailer still required by an owned car, remains
allowed; the sale confirmation must warn which owned objects will become
unusable until a replacement is acquired. Events requiring the affected vehicle
are then blocked by normal eligibility checks.

Requirements sharing a non-trailer `requirement_group` accept any owned object
in that group, such as any helmet for a helmet requirement. Trailers use a
capability hierarchy instead: a trailer satisfies a required trailer when it is
the same object or a more expensive trailer in the same group. In the current
dataset this means an Open Trailer satisfies open-trailer requirements; a
Closed Trailer satisfies open and closed requirements; and a Motorhome
satisfies open, closed, and motorhome-level requirements. A cheaper trailer
does not satisfy a more expensive trailer requirement. The same rule is used
for vehicle acquisition, vehicle prerequisites, and motorsport event entry.

The generic GUI must expose the purchase transaction from each market item's
HTML detail view: every configured market object has a visible `Buy` button,
and the button is disabled when acquisition is unavailable while the
requirement or budget explanation remains visible. Insurance detail views use
the same control for policy switching when switching is allowed.

Licence definitions remain available to the UI even when their prerequisites
are unmet. The UI may explain the blockers, but must not remove configured
licences from the licence catalogue.

## 6. Service and maintenance logic

Service slots are generic and can represent:

- tyres;
- oil;
- engine;
- gearbox;
- insurance;
- brakes;
- cosmetic repair;
- bolt-on repair;
- factory rebuild;
- other dataset-defined maintenance.

Each configured cost can provide an amount, service interval, event tags,
repair behavior, availability effects, and messages. The engine determines
whether a service is required, whether it can be paid, and how servicing
changes object state.

Only a service flag paired with a non-empty cost slot configured on the
object can block event entry. Stale flags in empty service slots are ignored
and must not be reported as actionable maintenance.

When a dataset renames a vehicle or its maintenance-cost IDs, the save
migration updates the captured definition and owned-object cost references so
the existing maintenance rows continue to resolve to the current catalog costs.
Instance IDs, purchase prices, loan state, expiry, and service flags remain
unchanged.

The current `gtr2career` dataset uses vehicle-specific cost IDs and
price-scaled values rather than shared generic vehicle maintenance IDs.
Race-tagged tyre and oil costs are required for the HH200 and HH300 hot-hatch
race events; an active sponsor may still cover the service through its
configured coverage, but the required-service check remains in place when no
coverage applies.

Insurance is a shared policy, not a vehicle service. It has no upfront
purchase fee. Its premium is the policy base plus a percentage of the total
purchase value of all owned vehicles, capped by policy tier, and one twelfth
of that premium is charged every month as part of living costs:

- third-party: £250 base + 1.5%, capped at £2,000/year;
- basic: £500 base + 3%, capped at £7,500/year;
- full: £750 base + 5%, capped at £30,000/year.

Vehicle definitions do not carry separate insurance service costs. A race
requires one active insurance policy, and only that policy's monthly share is
charged through living costs.

### Vehicle purchase-price evidence

Revision 49 updates all 42 configured vehicle purchase prices in
`gtr2career/objects.csv` and the read-only `gtr2career_vehicles.csv` export.
These are conservative **2026 GBP acquisition prices** for the game, not
collector valuations. The Scirocco, Fiesta ST150, Fiat 500 Abarth, and Honda
Civic are treated as road/track-converted cars. Every other vehicle is treated
as a race car. Where an exact listing was unavailable, the price uses a
comparable race-car class estimate rather than a rare-car premium.

Sources were checked on 1 November 2026. `Racecarsdirect` listings are asking
prices or comparable listings; `proxy` means a class-based estimate:

The prices below are synchronized with the current `gtr2career/objects.csv`.
Where the documented value differed from the CSV, it was updated **to make
game more playable**.

| Vehicle ID | Price | Evidence |
|---|---:|---|
| `scirocco` | £18,000 | [Racecarsdirect 167125](https://racecarsdirect.com/Advert/Details/167125), [164448](https://racecarsdirect.com/Advert/Details/164448) |
| `ford_fiesta_st150` | £19,000 | [Racecarsdirect 166391](https://racecarsdirect.com/Advert/Details/166391) |
| `honda_civic` | £22,000 | BRSCC Civic Cup listings on [Racecarsdirect](https://racecarsdirect.com/) (£19,995–£24,500) |
| `500_abarth` | £24,000 | [Racecarsdirect 164940](https://racecarsdirect.com/Advert/Details/164940), [165786](https://racecarsdirect.com/Advert/Details/165786) |
| `formula_ford` | £28,000 | [Racecarsdirect 165659](https://racecarsdirect.com/Advert/Details/165659), [96304](https://racecarsdirect.com/Advert/Details/96304), [167144](https://racecarsdirect.com/Advert/Details/167144) |
| `caterham_320` | £45,000 | [Racecarsdirect 166393](https://racecarsdirect.com/Advert/Details/166393), [165784](https://racecarsdirect.com/Advert/Details/165784); comparable Caterham race cars |
| `alfa_mito` | £29,000 | proxy: Hot Hatch 200 / Clio Cup class |
| `citroen_ds3` | £29,000 | proxy: Hot Hatch 200 / Clio Cup class |
| `ford_fiesta` | £29,000 | proxy and BRSCC Fiesta Cup listings on [Racecarsdirect](https://racecarsdirect.com/) |
| `seat_ibiza` | £29,000 | proxy: Hot Hatch 200 / Clio Cup class |
| `vauxhall_corsa` | £29,000 | proxy: Hot Hatch 200 / Corsa Cup class |
| `peugeot_207` | £29,000 | proxy: Hot Hatch 200 class; no comparable complete listing |
| `toyota_yaris` | £29,000 | proxy: Hot Hatch 200 class |
| `renault_clio` | £32,000 | Clio Cup listings on [Racecarsdirect](https://racecarsdirect.com/) |
| `giulietta` | £55,000 | proxy: TCR/Hot Hatch 300 race-car class |
| `punto` | £55,000 | [Racecarsdirect 159514](https://racecarsdirect.com/Advert/Details/159514), comparable Abarth race car |
| `focus` | £55,000 | [Racecarsdirect 161084](https://racecarsdirect.com/Advert/Details/161084), proxy: TCR class |
| `mazda3` | £55,000 | proxy: TCR/Hot Hatch 300 class |
| `megane` | £55,000 | proxy: TCR/Hot Hatch 300 class |
| `vwgolf` | £55,000 | [Racecarsdirect 151309](https://racecarsdirect.com/Advert/Details/151309), [162618](https://racecarsdirect.com/Advert/Details/162618) |
| `radical` | £47,000 | Radical SR3 listings on [Racecarsdirect](https://racecarsdirect.com/) |
| `porsche_996_cup` | £70,000 | Porsche 996 GT3 Cup listings on [Racecarsdirect](https://racecarsdirect.com/) |
| `tvr_t400r` | £170,000 | dual British GTO / FIA N-GT eligibility; class-access estimate based on [Racecarsdirect 151268](https://racecarsdirect.com/Advert/Details/151268) |
| `mosler_mt900r` | £150,000 | [Racecarsdirect 164929](https://racecarsdirect.com/Advert/Details/164929), adjusted to preserve the British GTO price band |
| `porsche_biturbo` | £135,000 | [Racecarsdirect 165562](https://racecarsdirect.com/Advert/Details/165562), adjusted to preserve the British GTO price band |
| `morgan_aero` | £115,000 | [Racecarsdirect 152261](https://racecarsdirect.com/Advert/Details/152261), adjusted for its British GTO position |
| `gillet_vertigo` | £90,000 | proxy: small-marque GT2 race cars; exceptional [Racecarsdirect 164317](https://racecarsdirect.com/Advert/Details/164317) excluded as an outlier |
| `bmw_z3mcoupe` | £100,000 | [Racecarsdirect 165402](https://racecarsdirect.com/Advert/Details/165402) |
| `nissan_350z` | £175,000 | dual British GTO / FIA N-GT eligibility; 350Z race-car listings on [Racecarsdirect](https://racecarsdirect.com/) |
| `porsche_911_rs` | £190,000 | proxy: 964 RS/RSR and Carrera Cup listings on [Racecarsdirect](https://racecarsdirect.com/); model generation is ambiguous |
| `porsche_911_rsr` | £195,000 | 2009 GT3 RSR and comparable Porsche race-car listings on [Racecarsdirect](https://racecarsdirect.com/) |
| `ferrari_360` | £190,000 | Ferrari Challenge listings on [Racecarsdirect](https://racecarsdirect.com/); N-GT auction outliers excluded |
| `bmw_m3_gtr` | £140,000 | proxy: GTR tribute/replica and S54 race cars on [Racecarsdirect](https://racecarsdirect.com/); genuine homologation cars are excluded; adjusted for British GTO performance |
| `maserati_mc12` | £330,000 | proxy: MC12 road-car values and Maserati GT3 comparables; no direct GT1 listing |
| `corvette_c5r` | £300,000 | [Racecarsdirect 142935](https://racecarsdirect.com/Advert/Details/142935), factory C5-R comparable |
| `ferrari_f550` | £310,000 | proxy: Prodrive Ferrari 550 GT1; [Racecarsdirect 121963](https://racecarsdirect.com/Advert/Details/121963) is parts-only |
| `ferrari_f575` | £290,000 | proxy: Ferrari 550 GT1 and period GT1 race-car class |
| `murcielago_rgt` | £280,000 | proxy: Reiter Engineering GT1/GT2 race-car class |
| `lister_storm` | £275,000 | proxy: period GT1 race-car class; no complete listing found |
| `porsche_911_gt2` | £300,000 | [Racecarsdirect 165562](https://racecarsdirect.com/Advert/Details/165562), historic 993 GT2 race-car comparable |
| `saleen_s7r` | £285,000 | [Racecarsdirect 160150](https://racecarsdirect.com/Advert/Details/160150), [157457](https://racecarsdirect.com/Advert/Details/157457) |
| `viper_gtsr` | £275,000 | [Racecarsdirect 164560](https://racecarsdirect.com/Advert/Details/164560), [151500](https://racecarsdirect.com/Advert/Details/151500), [150634](https://racecarsdirect.com/Advert/Details/150634) |

The Caterham 320, several Hot Hatch variants, Porsche 911 RS, Ferrari 360,
BMW M3 GTR, and some GT1 cars represent ambiguous or fictionalized catalog
configurations. Their prices are intentionally class estimates, not claims
that an identical factory model trades at that amount.

## 7. Events and outcomes

Events are generic scheduled opportunities. Dataset event definitions can
represent:

- track days;
- test days;
- meetings/social events;
- races;
- sponsor negotiations;
- work/trade activities;
- arbitrary future event types.

An event can define:

- day/date and recurrence;
- entry fee;
- reward pool;
- position rewards;
- requirements;
- eligible vehicles;
- rental support;
- stamina/resource costs;
- resolution method;
- result options;
- damage/service effects;
- XP and reputation effects;
- descriptions and images;
- optional per-event GTR2 instruction HTML at `html/<event_id>_gtr2.html`;
- optional race-guidance metadata: `venue_name`, `race_class`,
  `qualifying_sessions`, `race_distance_laps`, `start_grid`, and
  `opponent_count`, all with dataset-configuration fallbacks;
- HTML descriptions may contain multiple local images. The generic engine keeps
  their document order and asset paths in the dataset boundary so the GUI can
  derive presentation thumbnails without adding racing-specific fields. Table
  rendering must resolve raster image paths to the dataset's `thumb_` assets
  (for example, `thumb_<name>.jpeg`) and must not load the corresponding
  800x600 source image for a table thumbnail; full-size assets remain available
  to detail views.

An event may also define outcome rows with
`event_id,outcome_id,probability,reward_pool_delta,charisma_reward_delta,message`.
An outcome row named `failure` is evaluated after an apparent successful
result, allowing datasets to model event-specific mishaps without adding
specialized engine rules.

Events may link to the generic encounter system. Encounter datasets define
attributes, actions, objects, opponents, outcomes, cooldowns, retreat/loss
consequences, and event links. The loaded compatibility fields
`visible_to_player`, `ai_weight`, `consumable_in_encounter`, `action_weights`,
`scripted_actions`, and `rng_mode` are reported as unsupported and do not
change runtime behavior.

Event participation has three distinct dataset semantics:

- **mandatory** events are required by the active quest/championship;
- **championship-enrolled** events are added to the player's scheduled event
  set when the championship is joined;
- **free-to-enter** events have no entry fee and remain optional unless a
  quest marks them as required.

The engine handles eligibility, entering, pending results, result submission,
reward calculation, event history, alarms, and post-event state changes.
Eligibility also reports whether an option would be ready at the event's
scheduled date, so a future date by itself is not treated as a preparation
blocker.

Calculated monetary and characteristic rewards are rounded upward to the
nearest multiple of five before they are applied. The same rule is used for
percentage-derived service, insurance, and recurring payment amounts, so
calculated values do not introduce decimal currency.

Dataset cost transactions that produce fractional currency, including monthly
insurance shares and resale proceeds, round upward to the next whole currency
unit. The nearest-multiple-of-five rule above remains the rule for calculated
rewards.

For the active GTR2 dataset, positive XP awards are reduced to three quarters
of their configured amount and rounded up to the next whole XP point before
being applied.

For classified results, configured position rewards are used. A classified
position without a configured reward does not incorrectly receive the winner's
flat reward.

When an event resolution flow previously offered a transient approach choice,
that user-facing choice has been removed. The engine retains the generic
conserve/balanced/push semantics for API compatibility, but every GUI and
current manual/plugin result submission resolves as **balanced**. Headless and
API callers may still supply an approach value; the current GUI omits it.

The race-results plugin displays the detected-file controls on one row as
**Read results**, **Reset**, and **Choose file**. `Read results` re-reads the
same path and replaces the imported racer/standings data without starting over.
`Reset` clears the imported rows and stays in the dialog. `Choose file` selects
a different result file. The imported table is the source of truth after
import; the former free-text “How did … finish” field is not used for race
results.

Datasets may define championship rounds that do not award points, such as test
days and preludes. Their persisted `championships.csv.points_awarded` value of
`no` excludes that round from standings, round prizes, and the race count used
for scoring. All other rounds count normally.

Race results can be:

- imported through the race-results plugin;
- edited in the imported result table, including when plugin import fails;
- extended with championship position, pole, and competitor data.

The race-results plugin and imported-table result flow accept a dataset-defined damage
selection. The default is cosmetic damage when that option exists, and
**none/no damages** remains an explicit selectable value. The selected damage
type is passed through the normal event-result resolution and cost-rule logic.

The race-results plugin accepts DNF explicitly. Its editable result table must
contain the user's result, reject duplicate classified positions, and ask
before continuing when a rewarded position has no driver name.

The current default is user-entered results. Automatic/random result
probabilities, reliability, DNF behavior, home-track effects, and preparation
modifiers remain dataset/plugin concerns until generalized.

## 8. Quests and championships

The engine treats quests as generic progress containers. The GTR2 dataset uses
them as championships.

A quest/championship can contain:

- joining requirements;
- join fee;
- a sequence or set of events;
- automatically enrolled races;
- standings;
- position scoring;
- round prizes;
- final prizes;
- sponsor/manager relationships;
- companions;
- progress and completion effects.

Event definitions may include an optional `start_time` in addition to the
calendar day. The time is display metadata and does not replace the stable
event ID or calendar-day scheduling.

Championship position scoring is dataset-configured. A configured
`position_points` table is applied to each classified result, and a configured
`pole_points` value is added when the persisted result records pole position.
Older saves without the pole field load as not pole. Each scoring event in a
multi-race schedule is an independently scored championship round.
`gtr2career/championships.csv` can mark rounds with `points_awarded=no`; those
rounds (test days, preludes) are excluded from standings, scoring denominators,
and championship prizes. If no round row exists for an event, it awards points
by default.

Joining a championship adds its relevant events to the calendar. The engine
tracks completed, pending-result, and not-started races, standings, rewards,
finishing positions, and final outcomes.

Recorded championship results remain editable after submission. Editing
updates the stable event result and recorded finishing position without
changing the identity of the event. When the final race is completed, the
engine emits a completion alert with the final standings. Championship
membership and its calendar alarms are yearly: they expire at the year
boundary and must be joined again for the next year.

Championship trophies and win alerts are based on the final standings, not the
finishing position of the last race. A top-three final standing creates the
corresponding persisted trophy; a final first place also queues the
championship-win alert.

Achievement history is persisted separately from trophies in
`achievement_history`. Each record stores the championship ID and name, level,
final position, achievement day, and whether it was a win. This lets the
inventory/achievement view show championships even when the original trophy
object is absent or was created before achievement history existed. On load,
the engine backfills missing records from owned trophy objects and from
completed `championship_results` seasons. The completed-season repair computes
final standings using the configured `points_awarded` rules, creates any
missing top-three trophy, and does not replay the championship-win popup for
historical repairs. Duplicate achievement trophies that share the same stable
definition ID are collapsed to one entry. A repaired save is marked for
rewrite so the new history persists.

The engine must emit a persistent, dismissible progression alert after each
meaningful achievement, including the first race win, championship
completion, licence advancement, manager upgrade, trailer-capacity unlock,
and other dataset-defined milestones. The alert must contain a stable
achievement ID, the achieved result, and a concrete next-scenario explanation
of newly enabled actions or capacity. Examples include eligibility to apply
for a named higher championship and the maximum number of cars a newly
acquired trailer can carry. Achievement alerts are queued with normal
`pending_alerts`, pause time while displayed, survive save/load until
dismissed, and are deduplicated by stable achievement ID unless explicitly
configured as repeatable. A save migration is required if achievement
history or undismissed milestone state is added to persisted campaign data.

The requested GTR2 championship calendar, test days, preludes, race events,
entry fees, round prizes, final prizes, and championship export are stored in
`gtr2career/`, not in engine code.

The GUI may derive a short-term action layer from these generic quest
definitions. Career pulse prefers the next point-scoring race in a joined
championship. With no joined championship, it compares upcoming one-off track
days/events with the latest one-off event the player completed and proposes a
candidate that is better on level, first-place prize, or paddock cred. Career
goals compare championships with the most recently joined championship, or the
most recently completed championship when none is joined, and keep candidates
that are better on level, first-place prize, or paddock cred. The last
championship and the last one-off event are tracked independently, so a later
track day does not overwrite the championship baseline and a later championship
does not overwrite the one-off event baseline. This is derived state only and
does not change quest persistence or save compatibility.

## 9. Activities, obligations, and sponsors

The generic activity model supports:

- work;
- trade;
- sponsor negotiations;
- recurring payments;
- obligations;
- supplied or loaned objects;
- repair and entry-fee coverage;
- stop/quit actions;
- payment and failure consequences.

Bank and subprime loans cannot be stopped early through the normal activity
stop action. They may end early only when the player pays the full remaining
balance at once.

The engine tracks activity state, duration, payments, costs, obligations,
stamina effects, and history. Dataset rows define the actual jobs, trade
activities, sponsor offers, rates, probabilities, requirements, messages, and
consequences.

For work activities, `events.csv.stamina_cost` is the stamina cost to attempt
the job, while the matching `obligations.csv.amount` is the stamina cost for
each due workday. These independent dataset fields are exposed by authoring
and detail views.

Social events are pay-and-enter activities: they have no vehicle or other
requirements, no random result rows, and do not ask the player to submit a
result.

### Race-day stamina and missed rounds

Every motorsport event entry must consume stamina. Costs and minimum entry
stamina scale with the championship level. The current dataset uses:

| Level | Race cost | Minimum stamina before entry |
|---|---:|---:|
| 1 | 15 | 30 |
| 2 | 25 | 40 |
| 3 | 40 | 60 |
| 4 | 60 | 90 |
| 5 | 75 | 100 |

`race_day_stamina_cost` remains the fallback for datasets without level-specific
values. The minimum prevents a player from entering a high-level race with just
enough stamina to pay the cost and then immediately collapsing afterwards.

The surrounding recovery values are part of the same tuning decision:
daily recovery 25, weekend recovery 50, and typical work obligations consuming
14–35 stamina per working day. A full-time 9–5 job consumes most or all of the
normal daily recovery, leaving only a small net change over a working week.
That is enough to race at levels 1–3 with planning, but level 4 and level 5
require the player to arrive much fresher; a normal working week is not enough
for the top level.

If the player cannot meet the minimum stamina requirement, entry is blocked. If
a championship round is not entered and its race day passes, it is recorded as
a missed round and a DNF for sponsor-contract purposes. A missed championship
round must also be reflected as a zero-point non-finish in the final
championship classification; it must not be possible to improve the final
position by skipping races. Missed races are persisted as championship result
entries with player position 0, and standings include the player with zero
points even when every scoring round was missed. If the missed event is the
final round, the championship still completes, reports the final standings,
reviews sponsor contracts, and grants completion objects, invitations, and
achievements based on the final classification. The sponsor contract DNF
penalty is applied when the missed event matches the active contract.

This is the intended balance: lower-level racing can be combined with work,
semi-professional racing becomes exhausting, and professional/top-level racing
requires the driver to prioritise racing over a normal working week.

Reaching zero stamina does not end the career in the `gtr2career` dataset.
`terminal_recovery_at_or_below_zero` is configured to `false`. While stamina is
zero the player is exhausted: event entry, rentals, and stamina-consuming
activities are blocked until recovery. Exhaustion also applies a recovery
penalty: the next two overnight recoveries are halved. This creates downtime
without turning an empty stamina bar into a game-over condition. Datasets that
want empty recovery to remain terminal can leave the terminal setting true.

The current GTR2 sponsor and manager content is implemented through dataset
activities and sponsor definitions. More advanced generic modeling of sponsor
fit, manager tiers, negotiation cooldowns, credit history, and partial
obligation failure remains future work.

Sponsor negotiation must cap a signed DNF penalty at no more than half the
purchase value of the selected sponsored vehicle. The negotiation UI and
engine validation both enforce this limit.

Sponsor fit (affinity) combines completed races, XP, poles/podiums/wins and
championship titles scaled by the racing tier, manager level with any
out-of-band penalty, and charisma. It is calculated as:

```
fit = min(races, 100) * 0.55
    + min(XP, 500) * 0.08
    + achievement * tier_multiplier
    + (manager_level * 8 + 8) * (1 - scope_penalty)
    + min(charisma, 20) * 1.5

achievement = poles * 1.0 + podiums * 1.8 + wins * 3.5 + championships_won * 10.0
tier_multiplier = 1.0 local, 2.5 regional, 5.0 national, 10.0 continental, 25.0 world
```

Fit raises the player's minimum acceptable value
(`benchmark * (1 - min(0.25, 0.08 + fit / 1000))`) and negotiation leverage,
and it scales the opening proposals in both directions through the fit factor:

```
fit_factor = clamp(1 + (fit - 100) / 1000, 0.8, 1.3)
```

A cold call's opening request (`benchmark * 1.05`) and a manager-arranged
sponsor's opening offer (`benchmark * 0.98`) are both multiplied by the same
fit factor and capped by the sponsor's budget.

Manager-arranged negotiations are deterministic per offer: the engine seeds
the negotiation RNG from the offer's identity (dataset, sponsor activity, and
target), and it pins the championship's programme sponsor — the sponsor row
whose `target_championship_id` matches the activity's `sponsor_quest_id`.
Reopening an offer therefore shows the same business and the same opening
package. If the pinned sponsor is not currently eligible, or the plugin
rejects it (for example a feeder rule), the engine retries with a random
eligible sponsor. Sponsor counteroffers anchor to the player's submitted
package: the sponsor scales the player's numeric terms toward its value so
the term mix is preserved, falling back to the sponsor's own package mix only
when the requested support alone already exceeds the sponsor's limit.

The bargaining formula is isolated in
`gtr2career/plugins/sponsor_negotiation_model.py` (`NegotiationCore`): the
package value function, fit and fit factor, reservations, openings, and the
counter/accept/walk-away loop live there as pure functions with no dataset or
protocol access. `sponsor_negotiator.py` is the structural adapter — JSON
protocol, dataset loading, sponsor selection, term plumbing, and state
serialization. The negotiation model can be replaced or extended (multi-issue
tradeoffs, personalities, deadlines, reputation) without changing the host,
UI, save format, or protocol.

A player counter-proposal is the authoritative requested package. If the
sponsor accepts that value, the signed agreement must preserve the submitted
terms, including the selected vehicle and DNF penalty, rather than replacing
them with an automatically generated settlement package. A sponsor counteroffer
that does not immediately enter the agreement zone remains a separate package
for the player to accept or revise.

Successfully obtaining a sponsor always awards charisma. The award is
monotonic with the sponsor's initial or configured monetary value and uses the
dataset `sponsor_charisma_per_1000` scale, with a minimum positive award.

Season programmes are the standard sponsorship contract and merge the former
year and championship scopes into one: the sponsor backs the player's entire
season, anchored to a primary championship ("you have to at least compete in
this championship"). A season programme negotiated after the primary
championship has started activates on the first day of the next year;
negotiated before it starts, it activates immediately and runs to the end of
that calendar year. Benefits, monthly payments, coverage, bonuses, and the
sponsored loaned car remain active for the whole programme — the loaned car
may be used in any race, not only the primary championship's rounds — but
result bonuses, DNF penalties, and entry-fee coverage apply to the primary
championship's rounds. Missing a round of the primary championship records a
DNF and charges the contract's DNF penalty through the standard missed-race
rules, and the renewal review judges the programme on the primary
championship's final classification. Legacy `year` and `championship`
contracts from earlier saves keep their original behaviour until they expire.
Race and career/factory scopes are unchanged.

Joining a championship requires the personal racing kit (helmet, track suit,
gloves, racing boots), configured through
`championship_join_required_object_ids` and satisfied through the same
requirement-group chain as the readiness indicator, so any owned item of the
right group counts. The need for gear and money therefore comes from the game
rules rather than from scenario goals.

Manager-arranged professional offers are filtered through the same licence,
object, and manager-type requirement checks used for direct event entry. They
are ordered by configured next-step route first, then season-cost coverage as
specified in section 4.4, and at most two offers are active at once.

Private manufacturer tests (Lister, Maserati, Lamborghini, Saleen, Prodrive
Ferrari 550, Chrysler Viper) are invitation-only races that sit after the FIA
GT season. Completing a configured source championship (default:
`fia_gt_championship`) outside the top 3 grants invitations from marques other
than the one whose car the player raced most; the granted count scales with
the finishing position through `test_invitation_thresholds`
(`10:1;7:2;4:3` by default), and `test_invitation_blocked_by` maps each
invitation to the privateer car that keeps its own marque quiet. Each granted
invitation pins its test race to the calendar (alarms) and a popup announces
the tests the manager arranged. Tests and their quest rows stay invisible in
the Events and Championships lists until the invitation is held. Winning a
test records a race-level feeder result, which unlocks that marque's FIA GT
programme sponsor (feeder = the test round), and the manager then offers the
seat with the manufacturer's car.

Winning a championship grants economic access to the next level. The step is
economically ready when the budget plus the target championship's sponsor
support covers its season cost, unless accident bills or off-path spending
from the current season exceed 20% of that season cost. Accident costs are
ledger entries whose cost belongs to a damage rule; when they exceed the
threshold, the reason shown is `high money risk at your current rate of
accidents`. Off-path spending counts only race vehicles bought this season
that the target championship, the championship being raced, and any configured
next step do not require. Trailers, helmets and other riding gear, managers,
trophies, licences, and loaned cars are never counted as waste. When
a championship has no configured next step on the progression map, career
goals pivot to lateral championships at the same level that do have an
outgoing path.
The three manager types have native championship bands: Regional for level 1,
National UK for levels 2–3, and International for levels 4–5. `manager_types.csv`
defines each native band, sponsor tier, out-of-band reach above the band, and a
per-level influence penalty. A manager may therefore receive offers within its
native band or its configured extended reach, with the penalty applied to
out-of-band negotiations. Higher-ranked managers retain access to lower sponsor
tiers. Sponsor activation grants the trailer required
by the sponsored vehicle (for example, an enclosed trailer for a car whose
prerequisite is enclosed), rather than always granting the basic open trailer.
Sponsor budget fit compares a sponsor's player-facing budget with the
championship's estimated season cost. The estimate
includes the join fee, event entry fees, scheduled maintenance, and the net cost
of provided assets: car, required trailer, and race gear. Net asset cost is
purchase value minus the configured initial resale value. From the configured
upper-class level onward, the sponsor package includes race gear
unconditionally.

The estimate uses `price * (1 - resale_initial_percent)` for cars, trailers and
gear, rather than the full purchase price. The configured sponsor gear package
is included from the upper-class threshold onward. Sponsor eligibility may also
require a specific feeder championship result with a specific car and map the
finishing position to the supplied car; Porsche Motorsport uses this for its
N-GT and GT factory programmes and is not a Porsche Cup sponsor.
All calculated monetary values are rounded up to the next multiple of five.
This applies to costs, fair values, budgets, sponsor packages, payouts and
negotiation amounts.

Visibility is calculated when an event or championship does not provide an
explicit override. Event visibility is derived from level, eligible-car price,
power, P1 prize, entry fee, field size and event tags; championship visibility
sums its events plus a level-based championship bonus. Reference values live in
`visibility_reference.csv` and coefficients in `config.csv`.

### Manager compensation and sponsor commission

The manager compensation model is deliberately simple:

- a one-time signing fee;
- an annual retainer collected in monthly instalments through living costs;
- a 10% commission on sponsor-funded deals.

The commission is paid by the sponsor on top of the negotiated package. It is
not deducted from the player's contract cash or from the sponsor budget used for
the player-facing package. The sponsor budget is therefore the player-facing
ceiling, and the manager commission is an additional sponsor cost calculated
from the configured percentage.

This is the most straightforward model that is realistic enough for the game:
it gives the manager predictable retainer income, rewards them for closing
deals, avoids charging the player twice for the same support, and avoids the
complexity of valuing every supplied car, trailer, and equipment item separately
for commission. Non-cash support remains part of the sponsor package and is not
individually commissioned.

### Manufacturer invitation and test programmes

Championship definitions may grant non-market objects when their final race is
completed. The `completion_object_ids` field accepts bare object IDs and
position-qualified entries such as `1:object_id` or `4-99:object_id`. Bare
entries are granted regardless of final position; qualified entries are granted
only when the final classification is inside the configured range.

The FIA GT championship grants the Maserati, Lister, Lamborghini, Saleen,
Prodrive/Ferrari 550, and Chrysler Viper invitation objects after its final
round, regardless of the player's finishing position. The manager view lists
held invitations and suggests two matching manufacturer tests. Each test is a
one-round championship gated by its invitation and uses a manufacturer-supplied
test car through the rental/loaner path.

Winning a manufacturer test grants that manufacturer's FIA GT seat entitlement.
The entitlement gates the corresponding manager-arranged FIA GT programme.
Ferrari is a separate ladder: winning FIA N-GT with the Ferrari 360 grants the
Ferrari FIA GT seat entitlement for the Ferrari 575 factory programme; it does
not use a Prodrive/Ferrari 550 test. The Prodrive/Ferrari 550 programme follows
the invitation-test path instead.

The manufacturer programme uses the existing sponsor feeder result system:
test/N-GT feeder championship, finishing position, supplied car, target FIA GT
championship, manager access, and sponsor budget. Manufacturer test cars are
temporary rental/loaner assets and are not normal market purchases.

### 9.1 Manager dashboard advice

The dashboard may derive a manager recommendation from the current or latest
route. It is supplied to the resource-forecast hint area in Momentum rather than
Career Goals and is not limited by the forecast's 30-day horizon. Active
low-resource warnings take precedence; otherwise manager advice replaces the
"No hints for the next 30 days" message. The calculation uses the
highest-priority configured outgoing progression edge as the primary next step,
then measures the best manager-arranged sponsor offer for that target using the
same season-cost coverage calculation as manager offers.
The configured `manager_advice_min_coverage` threshold decides whether the
manager package is material. If no manager is owned and a configured manager
type can reach the target, the dashboard recommends hiring one. If a manager is
owned but its configured scope cannot reach the target while another manager
type can, the dashboard recommends a better manager. The advice is derived from
campaign and dataset state; it does not persist new goal state or block the
route without a manager.

A dataset migration also repairs a missing sponsored-vehicle trailer in saves
created before that grant was implemented.

## 10. Forecasting and planning

The engine can calculate a non-mutating commitment preview and resource
forecast. Planning can include:

- event fees;
- required purchases;
- service costs;
- insurance;
- stamina/recovery;
- expected payments;
- configured obligations;
- future budget and resource values.

Forecast horizons are bounded by the program and default/configured values are
supplied by the dataset. Planning must not alter the live campaign state.

## 11. Plugins

The program provides generic plugin integration points for:

- race-results import/autodetection;
- intro content;
- sponsor/manager extensions;
- other dataset-defined external behavior.

The generic `provide_companion_detail` capability lets a dataset-configured
plugin provide a read-only companion detail view. For managers, the host supplies
the authoritative current route, eligible progression edges, offers, promises,
player status/results, progressions, sponsor/scope data, signing fee, annual
retainer, and commission rate. The plugin returns a self-contained HTML/JS view; the engine
validates the plugin envelope and rejects malformed output. The plugin may not
mutate game state. Manager offers and progression eligibility remain
engine-authoritative. A market manager detail view may expose a host-rendered
purchase button outside the plugin content; the plugin itself never receives
purchase authority. If the plugin is missing or fails, the host falls back to
the companion HTML and reports the error.

The race-results integration supports selecting a result file, selecting the
player, reviewing imported racers and standings, pole position, resetting or
retrying imported data, re-reading the currently detected result file, editing
the imported rows directly, and saving the accepted result. The detected-file
row exposes **Read results**, **Reset**, and **Choose file** in that order.
`Read results` re-reads the existing file path and replaces the review data in
place; it does not require choosing the file again. The imported table is the
result-entry surface, including manual correction and plugin-failure fallback.

The GTR2 installation and result directories are application configuration.
The actual expected files and download links are dataset content.

The engine may record normal gameplay for reinforcement-learning workflows.
Trajectory recording is runtime-only and must not add fields to serialized
`GameState` saves. A recorded trajectory contains:

- the complete serialized initial game state;
- dataset identity and revision metadata;
- canonical action keys;
- whether each action is replayable through the RL action catalogue;
- before/after state hashes and any recorded action error.

The initial state includes the persisted random-number-generator state, so
replayable actions can be checked deterministically. A replay tool can load
the initial state, execute supported RL-compatible actions, and compare the
resulting state hashes. Actions not represented by the RL action catalogue
must remain explicitly marked non-replayable rather than being silently
discarded or treated as successful.

## 12. GTR2 dependency manifest

`gtr2career/requirements.txt` is a structured dependency manifest:

```text
type|name|expected relative file path|download URL
```

For example:

```text
Track|Pembrey|GameData/Locations/pembrey/Pembrey.AIW|https://example.invalid/pembrey
```

The program parses this format, displays only the dependency name, download
link, and current presence state (`present` or `missing`) in the requirements
list, and checks configured paths relative to the user-selected GTR2
installation folder. The checked path is intentionally not shown to the user.
It rejects absolute paths and parent-directory traversal.

The dataset supplies:

- dependency type;
- human-readable name;
- download URL.

## 13. Persistence and save compatibility

Saves use the current dataset as a baseline plus persisted campaign state and
targeted immutable definition snapshots. Loading a save reads the current
selected dataset, overlays owned-object definitions and joined/in-progress
event or quest definitions captured in the save, and uses current definitions
for future purchases and newly joined content.

The persistence contract requires:

- stable persisted IDs;
- stable dataset-family identity and explicit dataset revision numbers;
- rejection of newer unsupported revisions without modifying the save;
- one-step migrations between supported structural revisions;
- serialized fixture coverage for every migration;
- regression tests for every migration;
- documentation in `docs/SAVE_FORMAT.md`.

The GUI may export a validated save database to a user-selected file and
import it into a named slot. Import must reject a different dataset family or
newer unsupported dataset revision before changing the destination slot.

Serialized saves do not persist the machine-specific dataset folder path. When
loading, the user-selected dataset folder is injected as the runtime path;
dataset-family identity, revision compatibility, stable IDs, and frozen
definitions continue to provide save validation and portability.

When an overlay save hydrates owned definitions, it must restore the object's
catalog `type` as the runtime `object_type`; saved insurance, licence, helmet,
and other owned-object checks must therefore remain valid after save/load.

Owned objects retain their captured definition, acquisition price, acquisition
day, stable definition ID, stable instance ID, and mutable service/loan state.
Joined or in-progress championships and events retain their captured rules,
rewards, obligations, and related definitions until their persisted activity
is complete. Asset paths are not gameplay rules: if a saved event/object
definition has an empty or placeholder image path and the current catalog has
a real image for the same stable ID, loading uses the current image path while
keeping the captured rules and rewards. A later dataset revision changes prices and rules for future
acquisitions and newly joined content without rewriting those snapshots.

The current `gtr2career` dataset is revision **1**. It is the public baseline;
the historical revision chain is no longer maintained. Saves from legacy
revision 0 are adopted by revision 1 without changing campaign state.
Pre-baseline saves created before the reset must be converted once with
`tools/convert_save_to_dataset_baseline.py`, which rewrites only the stored
dataset revision number and preserves the original database as a
`.pre-baseline-reset.bak` file.

`dataset_revision` is the **save-compatibility** revision. Content-only dataset
edits do not increment it. It changes only when persisted state, stable
identities, or serialized semantics change, and each such change still requires
a one-step migration, fixture, regression test, and `docs/SAVE_FORMAT.md`
update. Ordinary catalog authoring, generated HTML, images, prices, event
eligibility, and add-on pack content are audited through the dataset SHA-256
fingerprint stored on the save instead.

Schema version 8 adds the persisted `dataset_addons` set. Pre-v8 saves migrate
with an empty add-on set. Schema version 7 added `achievement_history`;
pre-v7 saves migrate with an empty collection. When the save is decoded, the
engine backfills entries from owned championship trophies and from completed
championship seasons stored in `championship_results`; a completed-season
repair computes final standings, creates missing top-three trophies, and marks
the save for rewrite without replaying historical win popups.

Dataset revisions describe changes to dataset semantics and serialized
compatibility. They do not move racing rules into the engine.

## 14. Dataset loading and validation

The loader reads CSV and optional content files from the selected dataset
folder. It reports warnings for unsupported optional columns and errors for
invalid or unresolved required data. Installed add-on packs are merged
additively into the selected dataset before validation; the installed pack IDs
are recorded in `addons/installed.json`. The loader remains dataset-agnostic.

Add-on packs are content-only. They may add approved CSV rows and `html/`,
`img/`, or `fonts/` assets, but may not replace existing stable IDs or files,
contain executable code, use absolute or parent-traversal paths, or include
minified HTML. The effective add-on set is part of save compatibility:
every pack listed in `GameState.dataset_addons` must be installed when loading
a campaign. Newly installed additive packs are allowed; they are added to the
campaign's active set when it is saved again.

Validation checks include:

- required dataset files;
- CSV parsing;
- stable IDs;
- references between tables;
- object, cost, event, quest, and requirement references;
- asset and description references where applicable;
- dataset configuration and revision metadata.
- UI regression coverage for required market HTML actions, including a Buy
  button for available and unavailable market objects.

The engine remains tolerant of dataset-specific optional columns while keeping
generic required schema fields typed and validated.

## 15. What belongs in the program

The program/reusable engine contains:

- React screens and layouts;
- generic tabs, tables, dialogs, forms, and modal behavior;
- time advancement and speed control;
- generic resource, characteristic, and calendar calculations;
- object ownership and transaction state transitions;
- requirement evaluation;
- event and quest/championship progression;
- standings and reward calculation;
- save/load and migration machinery;
- dataset loading and validation;
- safe asset/HTML loading;
- race-results plugin integration;
- dependency-manifest parsing and path checking;
- error handling, loading states, accessibility labels, and keyboard behavior.

It must not contain GTR2-specific vehicle names, championship names, prices,
tracks, sponsor names, filenames, or hardcoded racing progression rules.

### 15.1 Native dataset car authoring

The in-game Dataset Editor provides native car authoring for the selected
dataset. It must:

- derive a lowercase stable ID from the name using underscores;
- require name, non-negative price, and positive weight and power; the
  required trailer/object ID is optional and may be left empty;
- calculate and display maintenance costs as rounded-up percentages of price:
  tires 2.5%, oil 0.75%, engine 12%, gearbox 8%, brakes 3%, cosmetic 1%,
  bolt-on 6%, and factory rebuild 20%;
- allow each calculated maintenance cost to be edited before confirmation and
  persist the confirmed value;
- require explicit confirmation of those calculated costs;
- write vehicle, cost, cost-rule, and stable-reference data without changing
  unrelated dataset values;
- normalize the source image to 800x600 and create `thumb_<id>.jpeg` at
  400x300, using a generated placeholder JPEG when no image is selected;
- generate the standard vehicle HTML page from the shared catalog template,
  including the `vehicle-page` body class required for the responsive
  full-height vehicle image;
- pre-fill current values when editing and update all stable-ID references,
  images, HTML paths, and generated cost IDs when the ID changes;
- leave the save-compatibility `dataset_revision` unchanged for ordinary
  catalog authoring; increment it only when persisted state, stable
  identities, or serialized semantics change, with the corresponding one-step
  migration, serialized fixture, and regression test.

Dataset authoring does not modify campaign save files directly. The dataset
SHA-256 fingerprint and the installed add-on set continue to provide save
audit and frozen-definition validation.

The Dataset Editor stores regular commercial sponsors and manufacturer driver
development profiles in the dataset sponsor table. A factory profile may require
an active manager and a previous championship win at or below its configured
feeder level, a specific feeder championship and feeder car, an optional
finishing-position-to-supplied-car map (for example
`1:porsche_911_rsr;2-5:porsche_911_rs`), target a championship and supplied car,
and require a configured final-position threshold for renewal. These are dataset
partnership fields; they must not become Porsche-specific branches in the
generic engine.

The GTR2 dataset uses two Porsche factory profiles: winning Porsche Cup in the
Porsche Cup 996 (position 1) supplies a Porsche 911 RSR and unlocks the N-GT
programme; finishing 2nd to 5th in that championship with the 996 supplies a
Porsche 911 RS instead; finishing 6th or lower does not qualify. Winning FIA
N-GT in that 911 RSR supplies the Porsche 911 GT2 (993) for the GT programme.
Porsche Motorsport is not a Porsche Cup sponsor.

The native Dataset Editor also provides core race and championship authoring.
Race editing covers event identity, schedule, fees, reward pool, tags,
requirements, championship linkage, and optional race-guidance metadata
(`venue_name`, `race_class`, `qualifying_sessions`, `race_distance_laps`,
`start_grid`, `opponent_count`). Licence and vehicle/equipment requirements are
stable-ID selections sourced from `objects.csv`.
Championship editing covers quest identity, join fee, licence, level, rewards,
description, and the ordered `championships.csv` event composition. It can
include races, test days, and other event types, and allows replacement and
reordering without changing stable event identity. Renaming either definition
updates stable references and generated HTML; renaming a championship also
updates its denormalized `championships.csv` round rows.
Reward pools remain part of event semantics and are not removed by the editor.
Car, race, and championship HTML is rendered from the dataset templates under
`html/templates/` whenever the corresponding entity is saved. If a custom
dataset does not provide a template, the native editor uses the built-in
standard template as a compatibility fallback.
Race organiser images are stored in `events.csv.organizer_image_path`, and
championship organiser images in `quests.csv.organizer_image_path`; uploaded
files are written as stable `<id>_organizer.jpeg` assets. Position rewards
remain serialized in the existing semicolon-delimited
`position:amount` fields, while the editor exposes them as repeatable rows.

## 16. What belongs in `gtr2career/`

The active dataset contains:

- `config.csv`: labels, title, calendar settings, icon paths, theme/config
  values, resource roles, forecast defaults, and dataset revision;
- `objects.csv`: vehicles, equipment, trailers, licences, insurance,
  companions, managers, trophies, prices, metadata, services, and paths;
- `costs.csv` and `cost_rules.csv`: maintenance, repair, insurance, damage,
  intervals, probabilities, messages, and event tags;
- `events.csv` and related outcome/effect tables: track days, tests,
  meetings, races, sponsor events, fees, rewards, and results;
- quest/championship tables: championship membership, race calendars,
  standings, round prizes, final prizes, and requirements;
- sponsor and activity tables: jobs, trade, sponsors, negotiations, payments,
  obligations, and supplied objects;
- requirement and condition tables: licences, vehicles, equipment, services,
  money, stamina, and alternatives;
- `requirements.txt`: GTR2 dependency names, expected relative files, and
  download URLs;
- `img/`: dataset images and icons;
- `html/`: dataset descriptions and catalog pages;
- `html/templates/race_gtr2.html`: the shared generated GTR2 guidance page;
- `addons/installed.json`: installed additive add-on pack registry;
- `html/templates/job_template.html`: the shared generated work-activity page;
- `gtr2career_vehicles_*.csv`, `gtr2career_events.csv`, and
  `gtr2career_quests.csv` exports outside the dataset folder are
  read-only/reporting exports and do not define runtime behavior. The quest
  export additionally flattens championship round/calendar details into one
  row per quest. `gtr2career_events_quests.csv` combines both exports using a
  `record_type` column.

The active dataset contains the nine 1997 BTCC manufacturer cars (Audi, BMW,
Ford, Honda, Nissan, Peugeot, Renault, Vauxhall, and Volvo). All BTCC 1997
rounds list those cars as their only eligible vehicles; the championship cars
field mirrors the same list for authoring. The championship requires the
National A licence, and every BTCC car requires a motorhome.

The dataset can be replaced by another dataset without changing the generic
engine, provided it supplies the required schema and valid references.
Add-on packs extend the selected dataset additively without replacing the
dataset family identity or the save-compatibility revision.

Catalog export tooling offers an interactive choice among cars, race gear,
races and championships, and money-making items. The selected export is
written as its corresponding CSV report; the export files are read-only
reporting artifacts and do not define runtime behavior.

Job authoring keeps `events.csv.image_path`, generated full-size job HTML, and
the derived `thumb_<job-id>.jpeg` synchronized. Employer/logo paths are stored
in the job row rather than hardcoded in HTML. Renaming a job stable ID requires
a dataset migration for active activity and obligation references.

All authored and generated HTML, including dataset catalog pages and the
templates under `html/templates/`, must remain human-readable. Each element
must occupy its own line, attributes stay on their element's opening line,
nesting is indented, and output must not be minified. The shared catalog and
editor generators apply this formatting automatically; manual edits must
preserve it.

## 17. Known future extensions

These are not current requirements of the generic implementation but are
natural extension points:

- automatic/random race result modeling with class, reliability, preparation,
  and home-track modifiers;
- generalized credit scoring and loan default consequences;
- richer sponsor-fit and manager-tier probability formulas;
- generic work obligation grace periods and partial pay;
- richer damage probability based on vehicle age, mileage, and intensity;
- dataset-defined calendar visibility filters;
- multiple starting stories and intro content;
- automatic vehicle dashboard-image composition from owned equipment;
- cross-dataset validation by running the same engine against a non-racing
  dataset.

## 18. Staged career and automatic-play requirements

When a dataset defines a staged career, progression must be represented by
dataset requirements and condition groups rather than racing-specific engine
branches. A valid route should make the following dependencies explicit:

- licences advance in order;
- championship level and calendar eligibility are separate from race-day
  readiness;
- vehicles, equipment, insurance, trailers, manager tiers, and sponsors are
  checked before the relevant commitment;
- an Amateur route remains playable without a manager;
- professional championship sponsorship can require a suitable manager and
  cannot be obtained through an unconfigured shortcut;
- manager-arranged offers are subject to the same event-entry licence, object,
  and level requirements as direct entry;
- a professional route must have a viable non-daily-job funding path when the
  dataset declares the driver professional.

The RL environment must preserve legal-action masks, deterministic replay,
checkpoint restore, and explicit non-replayable markers. Automatic simulator
results are evidence of engine progression only; they do not represent
external GTR2 performance unless the race-results plugin supplied and verified
the result.

Dataset authors must test each championship transition with a budget/runway
fixture, including enrolment, calendar timing, licences, vehicle class,
equipment, insurance, trailer, manager, sponsor, service, and recurring
costs. Any new sponsor-offer or manager-offer state is a persisted semantic
change and requires a dataset/save migration, serialized fixture, regression
test, and `docs/SAVE_FORMAT.md` update.

Automatic gameplay reports must also record elapsed wall-clock time, terminal
status, biggest blockers, and whether the run was interrupted. The supported
runner must save a checkpoint on interruption and resume from that checkpoint
without restarting the campaign. Progress-defining actions must be exportable
to a simple CSV trace for review.

## 19. Dataset asset and activity compatibility

Dataset activity identity is the stable event ID; display names are never
used as identity. Work and Trade rows remain generic activity definitions.
Trade rows can be authored as ventures with generated HTML, a single
`image_path` source of truth, and a derived editor thumbnail.
Finance activities exposed in the Ventures view, including bank and subprime
loans, use the same stable event identity. The editor must expose and update
their repayment amount, interval/unit, and maximum payment count. Editing or
renaming them preserves the obligation's stable event reference; deleting them
removes only obligations tied to that event ID. Creating a finance activity
requires repayment-obligation semantics and is therefore not permitted by the
basic Trade venture form.

Championship planning must expose both enrolment eligibility and first-event
readiness, including projected budget at the next event and any shortfall.
RL observations must expose the same readiness information in structured form
so automated players do not need to infer it by waiting or trial actions.

Dataset file cleanup must preserve any image, thumbnail, logo, or HTML file
that remains referenced by another dataset row or generated page. Player
portrait loading uses the configured full image path and never substitutes a
thumbnail path. These rules require regression tests covering shared assets,
venture authoring, and player image loading.

Asset-audit reports may identify directly unreferenced files, but dynamic
dataset-relative paths and thumbnail conventions must be checked before
deletion.

## 20. Player profile persistence and regression coverage

Player name and optional portrait data are persisted campaign fields. Updating
them must not change stable object, event, quest, sponsor, or dataset
identities. The grey portrait remains the semantic default when no custom
portrait is present or when a custom portrait cannot be loaded.

Adding or changing profile fields requires a save-schema migration, a
serialized fixture, and a regression test. Older saves must migrate to the
default portrait state; newer unsupported save/schema versions must still be
rejected without modifying the source save.

## 21. Sponsor and automatic-play scenario coverage

Sponsor regression coverage must include at least:

- a championship sponsorship request before any trophies and without a
  manager;
- the same request after trophies but below the required manager level;
- a manager-assisted request at the required level;
- a request after the championship has started, verifying next-year
  activation;
- a package exceeding the vehicle DNF cap or sponsor walkaway limit;
- a successful negotiation awarding charisma and recording the agreement.

Automatic-play regression runs must cover bounded deterministic seeds and
record terminal status, elapsed time, budget, blockers, inventory, and
progress. Full all-championship runs remain validation experiments rather
than substitutes for focused engine tests.
