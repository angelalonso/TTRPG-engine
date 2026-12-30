# GUI requirements and current state

This document describes the current user interface and the boundary between
the reusable program and the active `gtr2career/` dataset.

The program supplies the screens, controls, interaction patterns, validation,
loading states, error handling, modal behavior, and generic rendering logic.
The dataset supplies visible names, labels, descriptions, images, icons,
categories, colors, calendar labels, requirements, and the content displayed
by those screens.

The interface must remain usable with another dataset. Racing-specific names
and assumptions belong in `gtr2career/`, not in the generic React components.

## 1. Startup and dataset selection

The startup screen provides up to five choices in this order:

1. **Continue** (shown only when the current dataset has at least one saved
   game)
   - Loads the most recently modified save slot for the selected valid dataset
     directly, using the same dataset, revision, and add-on validation as
     **Load Game**.
   - Does not open the save-slot chooser.
   - Reports a validation/load error visibly on the startup screen.
   - Is omitted entirely when no saved game exists; does not appear greyed out.
2. **New Game**
   - Requires a player name.
   - Allows selection of a remembered valid dataset.
   - Allows adding another dataset by selecting its folder.
   - Allows removing remembered dataset paths.
   - Creates a game and enters the dataset's intro flow.
3. **Load Game**
   - Opens the save-slot chooser for the selected valid dataset.
   - Does not silently load the newest save; use **Continue** for that.
   - Clicking a slot only selects it. A dedicated **Load** button sits to the
     left of the Export/Import controls, is greyed out while no slot is
     selected, and becomes the primary red action once a slot is selected.
     **Export selected save** is also greyed out until a slot is selected and
     exports only that selected slot. Escape closes the load screen and returns
     to the main screen; when a delete or overwrite confirmation is open,
     Escape cancels that confirmation first.
   - The **Load saved game** title is centered horizontally, and the screen's
     ordinary buttons use the same interaction hover tokens as the main
     startup screen.
   - Validates the save's dataset identity before loading. The current
     `gtr2career` dataset revision is **1**, the public baseline. Legacy saves
     without a revision number are adopted by that baseline. Pre-baseline saves
     must be converted once with
     `tools/convert_save_to_dataset_baseline.py`; the tool preserves the
     original database as a `.pre-baseline-reset.bak` file.
   - Validates the save's required add-on set. A save whose required add-on
     packs are not installed is rejected with the missing pack IDs listed
     explicitly. Newly installed additive packs are allowed and become part of
     the campaign's add-on set when it is saved again.
   - Preserves the save's owned-object and active-content snapshots while using
     the selected dataset for new purchases and newly joined content.
   - Does not require the save to retain the source machine's dataset path;
     the selected dataset folder supplies the runtime path while dataset
     identity, add-on set, and revision validation remain enforced.
   - Rejects a different dataset family and newer unsupported save/schema
     versions without modifying the original save.
4. **Settings**
   - Opens a **Settings** popup over the startup screen.
   - The popup currently provides an **Open Dataset Editor** button, which
     opens the existing dataset-editor chooser screen (dataset selection,
     adding a dataset, and **Open Editor**).
   - **Close**, clicking the overlay, or pressing Escape closes the popup.
5. **Quit**
   - Closes the application.

**Broke+Fast** heading is centered horizontally. The startup screen
choice buttons are transparent and borderless in their idle state. On mouse hover or
keyboard focus, they use a transparent border, the `--interaction-hover-background`
token (`#FFDAA2`), and the `--interaction-hover-text` token (`#A85A00`, the same
dark orange used by Market car names on hover). Keyboard focus retains a
visible focus outline for accessibility. The same interaction hover tokens are
used by in-game buttons. The palette is defined in `public/plugin.css` and
documented in `docs/COLORS.md`. An additional reusable **blue** interaction
scheme is available through the `--blue-*` tokens and the `blue-ghost` class
(light cyan hover background `#CDFAFF`, dark teal text `#2A9D90`).

The outer application background uses a vertical gradient from `#1D3A50` at
the top to `#3A2D52` at the bottom. Inner cards, dialogs, tables, and other
surfaces retain their dataset-configured surface colors.

Remembered dataset paths are stored by the application. Dataset content is
read from the selected folder and is not copied into the program.

## 2. New game and intro flow

The New Game screen collects the minimum information required to create a
campaign:

- player name;
- dataset folder;
- dataset validity state.
- optional profile picture, defaulting to the bundled grey driver portrait when
  no picture is selected.

The screen heading is **New Game**. Its dataset, picture, Add dataset, and
Create Game buttons use the shared `startup-choice` common button scheme
(transparent at rest, cream-yellow hover). Dataset buttons keep a transparent
background with a cream-yellow border in both selected and unselected states.
The player-name input also gets a cream-yellow border while focused. The
**Remove** buttons and **Back** buttons use the `danger-ghost` scheme instead.
Escape on the New Game or Dataset Editor screen returns to the previous main
startup menu, Escape closes the Settings popup, and Escape cancels an open
quit confirmation first.

Creating a game loads the catalog and starts the intro plugin/content flow.
Loading an existing save or opening an already joined championship does not
repeat the intro flow.

The intro flow is a dataset/plugin concern. The program supplies the scene
container, navigation, error handling, and close behavior; the dataset or
plugin supplies the story text, images, choices, and starting-state content.
The welcome/requirements/disclaimer text card uses the application background
gradient (`--app-background-gradient`) rather than a separate flat overlay
colour.

After the welcome card the intro plays three story slides, each with a GIF and
a caption, in order: `gtr2career_0.gif` ("Your parents aren't billionaires…
"), `gtr2career_1.gif` ("…back to square one…"), and `gtr2career_2.gif`
("Step 1: get a car. Step 2: drive it"). Continue and Skip buttons appear on
every story slide, and Escape closes the intro from anywhere.

The visual typography uses Rajdhani for display/UI elements such as headings,
tabs, labels, buttons, and table headers. Body text, descriptions, forms, and
explanatory content use the readable `--body-font` stack (`Inter`, then Noto
Sans or Segoe UI fallbacks). Numeric values may use the `--numeric-font` stack
with IBM Plex Mono, Noto Sans Mono, or Consolas fallbacks. These font stacks are
offline-safe and remain usable when the preferred fonts are not installed.

## 3. Main layout

The main screen contains:

- a persistent header;
- a persistent navigation row;
- a scrollable main content area;
- modal and popup layers above the content.

The header displays dataset-configured application title text, using the
compiled fallback **Broke+Fast**, and the same `application_name` value
also sets the native window title once a game is loaded. It also shows the
current player status:

- date;
- currency and budget;
- XP;
- recovery/stamina resource;
- a stamina progress bar when the dataset provides the relevant range.

The date is displayed in a fixed-size white header box with regular
black text. The budget is displayed in a separate fixed-size very-light creamy
green box (`#DCEFD3`); positive budgets use regular dark green text and negative
budgets use regular dark red text. The date box has rounded outer left corners
and a square inner right edge; the budget box has a square inner left edge and
rounded outer right corners.

Paddock Cred and XP are displayed together in a connected two-part header
bubble. Cred uses the tab-hover cream (`--interaction-hover-background`,
currently `#ffdaa2`) with `#8e1d36` text; XP uses a
light blue (`--blue-light`, currently `#cdfaff`) background with `#1D3A50` text. Their inner edges are square and
their outer edges are rounded.

The header's right side contains:

- pause;
- one day every five seconds;
- one day every second;
- one week every second;
- save;
- load;
- configuration;
- exit.

Save and load flows also provide explicit **Export savegame** and **Import
savegame** actions using the file explorer. Export writes the selected save
slot to a user-chosen file. Import validates dataset identity and supported
revision before installing the file into a named save slot; an existing slot
must be explicitly overwritten or given a different name.

The Space key toggles between paused time and the previous non-paused speed
when focus is not inside a text input or other editable field.

### 3.1 Visual theme and intro imagery

The selected dataset supplies the GUI theme tokens. For the active
`gtr2career/` dataset, controls use the same visual language as the top-right
icon buttons: graphite/grey surfaces and borders, cream/tan highlights, and
muted red primary and danger actions. Red remains visually distinct for
primary actions, errors, and danger states rather than being replaced by
neutral grey. In the Market table, item names use the cream-yellow link color
at rest. When the item button receives its cream reveal-on-hover background,
available names switch to a darker orange and unavailable names switch to red
so the text remains legible.

Intro story GIFs are displayed at their source brightness. The generic intro
container must not apply a full-screen darkening overlay to the story images;
text readability is handled by the text styling itself.

### 3.2 Top-right icon loading

The program contains bundled fallback SVG icons under the application
`./img/` directory:

```text
./img/pause.svg
./img/normal.svg
./img/fast.svg
./img/fastest.svg
./img/save.svg
./img/load.svg
./img/settings.svg
```

Icon configuration is read from dataset `config.csv` using these keys:

```text
speed_icon_paused
speed_icon_normal
speed_icon_fast
speed_icon_fastest
save_icon
load_icon
settings_icon
```

When a dataset value exists, the program treats it as a path relative to the
dataset folder and loads it through the dataset asset API. PNG, JPEG, GIF,
WebP, and SVG assets are supported by that API. For example:

```csv
settings_icon,./img/settings.png
```

If a key is absent, the bundled relative SVG fallback is used. If a
configured asset cannot be loaded, the error is logged and the corresponding
bundled fallback remains visible.

The browser must not be expected to resolve a dataset file by using
`/img/...` directly. Dataset assets are filesystem assets and must be loaded
through the application API.

## 4. Navigation tabs

The standard navigation tabs are:

- Dashboard;
- Inventory;
- Market;
- Events;
- Championships;
- Activities.

The tab row remains visible while the main content scrolls. Dashboard is the
default tab. Names and labels can be replaced by dataset values. Unselected tab
titles use white text; the selected tab uses the same cream-yellow as available
Market car names (`--link-text`).

## 5. Dashboard

The dashboard renders a generic player overview:

- player image;
- player images are scaled with their full height visible, constrained to the
  available width, and centered horizontally without cropping;
- age;
- XP;
- configured characteristics;
- currency/budget;
- income sources as the monthly income total with its per-source parts, for
  example `£1,950 (£4,286 + £833)`, where recurring payouts are normalized
  with the game's 30-day month and yearly payouts count as 1/12; a hover
  tooltip names each source with its monthly amount;
- race-gear readiness, and when ready it appends the soonest gear expiry as
  `Go shopping for <gear type> before <N> day(s)`, using the gear type
  (helmets, boots, gloves, suits) rather than the brand name. The hint only
  appears when the soonest expiry is within 100 days, and the candidate items
  follow the same requirement-group chain as the readiness check itself;
- living costs;
- race/paddock reputation when configured;
- highest licence when applicable;
- race-gear readiness;
- active status/progress bars for characteristics with configured ranges.

Championship cards show persisted achievement stars immediately to the left of
the organiser logo: gold for wins, silver for second place, and bronze for
third place. Repeated achievements display multiple stars.

The Event Log button opens recorded events in reverse chronological order.

The resource forecast shows current and projected values for configured
resources, including budget and recovery/stamina. The forecast horizon is
validated to 1–365 days and can be supplied by the dataset through
`forecast_days`.

Living costs include the active insurance policy's monthly charge and the
active manager's monthly retainer instalment as visible components.

The program renders the same dashboard for other datasets. The dataset
defines which characteristics, resource roles, labels, images, and forecast
values exist.

The dashboard also provides an engagement-oriented action layer:

- **Career pulse** identifies the next scheduled opportunity, countdown,
  entry cost, and reward. It uses a compact layout with no action button or
  long preparation hint; the readiness status (Ready to go, Preparation
  needed, or Open career) sits to the right of the track image and its text.
  If the player is enrolled in one or more championships, it proposes the next
  point-scoring race in that championship (the earliest such race when more
  than one championship is joined). If the player is not enrolled, it proposes
  track days or one-off events within the next 30 days that are better than the
  last one-off event the player completed, using any of level, first-place
  prize, or paddock-cred reward. Candidates are then ranked by earliest date,
  then reward pool, level, and paddock cred. The pulse opportunity title uses the same compact
  heading size as the Career Goals section title. The pulse card has a black
  background and the opportunity title is red-ish. **Ready to go** means the
  event is enterable now or would be enterable at its scheduled date; a future
  date alone is not treated as **Preparation needed**. **Preparation needed**
  is shown as cream-red text without the dark-yellow badge background.
  **Ready to go** is green text with no badge background. The event thumbnail
  uses a contain fit so the full track image remains visible.
  The whole pulse card is keyboard- and pointer-activatable and opens the
  selected event in the Events tab with its full entry/rental detail when an
  opportunity exists;
- **Momentum** surfaces the latest result, reward change, and compact resource
  forecast. The result count is presented under a **Results** label in the same
  compact uppercase label style as **Momentum**, with the count centred under
  the **Results** label. The forecast area uses a matching **Hints** label
  instead of a separator line. The **Momentum**, **Results**, and **Hints**
  labels align at the top of the card;
- **Career goals** prioritizes the active championship as the current objective,
  then uses dataset-defined progression relationships and nearby progression
  steps for next and stretch routes. If no active championship exists, the
  latest completed achievement is used as the baseline. Edge requirements such
  as a required win or minimum final position are shown in the goal explanation;
  unrelated distant championships must not be promoted merely because they have
  larger prizes. Goal buttons and their text use a compact size so that three
  goals fit without increasing the section height.
- **Manager advice** occupies the **Momentum** area's forecast hint slot, the same
  slot that otherwise shows low-resource warnings or **No hints for the next 30
  days**. Low-resource warnings take precedence while they are active; when none
  are active, manager advice replaces the no-hints message. Manager advice is
  rendered in the same plain hint format as the other forecast hints, without a
  separate warning panel or background. It uses the primary
  configured next-step edge and the target championship's manager-arranged
  sponsorship coverage. If the player has no manager or the current manager
  cannot reach the target, the warning states **You should get a Manager asap**
  or **You should get a better Manager asap**. It must not show when the current
  manager already covers the target or when no manager can reach it. The advice
  is derived from campaign state and does not add persisted goal fields. It is
  independent of the forecast's 30-day horizon and appears regardless of when
  the next championship starts.

These are presentation of existing dataset and campaign state. They do not
add separate persisted goal fields.

The dashboard order and responsive layout are intentional: Momentum is shown
first at full width; Career Pulse and Career Goals share the next row at
approximately half width each on wide screens; and those two action areas
stack vertically on narrow screens. The player overview remains available
below them at full width.

## 6. Inventory

Inventory is divided into dataset-defined sub-tabs. If no sub-tabs are
configured, the program falls back to object types.

Each owned object may display:

- name;
- image;
- description;
- type/category;
- expiration;
- loaned state;
- temporary unavailability;
- service state;
- sale availability and the reason a sale is blocked.

An owned object image is resolved from the owned object's captured/frozen
definition when the current catalog no longer has that definition ID, so a
saved or sponsored object keeps a visible image across a dataset ID migration.
Maintenance rows use the cost references captured on the owned object and are
migrated to the current stable cost IDs when the dataset revision changes.

Selling a trailer that is still a prerequisite for an owned vehicle is allowed,
but the confirmation dialog warns which owned vehicle(s) will become unusable
until a replacement trailer is bought.

For serviceable objects, the UI shows every configured service, its cost,
readiness/requirement state, service interval where available, and the service
action. In the Service Bay, each car is identified by its clickable image
instead of a separate car-name heading; clicking the image opens the car's HTML
detail. The image alt text/title still carries the car name.

The inventory can also show dataset-specific concepts such as:

- active insurance;
- sponsor agreements;
- supplied or loaned vehicles/equipment;
- companions or managers;
- trophy results and achievement statistics. Persisted championship
  achievements are listed with championship name, level, finishing position,
  and the player's age when it was achieved (for example, `21 years old`).

Championship trophies are informational achievement objects: they are not
sellable and do not open a catalog HTML detail view when no trophy detail is
configured. Other dataset-defined achievement objects retain their normal
detail behavior.

Managers are available in three dataset-defined types. A **Regional Manager**
covers level 1 championships and local/regional sponsors, a **National UK
Manager** covers level 2–3 championships and national sponsors, and an
**International Manager** covers level 4–5 championships and continental/world
sponsors. Higher-ranked managers retain access to lower sponsor tiers. A manager
may also reach a limited number of championship levels above its native band,
as configured by `manager_types.csv`; those extended-reach championships are
shown with their configured influence penalty.
Manager coverage also shows each championship's estimated season cost and
whether a sponsor's budget covers that cost fully or partially. The manager
commission is paid by the sponsor on top of the player-facing package and does
not reduce the sponsor budget used for that package. Season cost includes the
join fee, event entry fees, scheduled maintenance, and the net cost of a
provided car, trailer, and upper-class race gear.
Manager ownership is permanent, but the market price is a one-time signing fee
and the manager also charges a yearly retainer. The retainer comes from the
configured `manager_monthly_fee` cost rule and scales with manager rank:
Regional £9,000/year, National UK £18,000/year, and International £27,000/year.
It is collected in equal monthly instalments through the living-cost charge for
cash-flow stability. The manager also receives a configurable 10% commission
from sponsor-funded deals.
Sponsor budgets are stored gross with a 10% manager commission reserve, so the
player-facing budget remains the same as before the commission model.
All money values shown by the manager and sponsor views are rounded up to
multiples of five.

FIA GT completion may grant manufacturer invitation objects. The manager view
must list the invitations held by the player and suggest two matching
manufacturer tests when available. Invitation tests are presented as
one-round championships; their events require the invitation and offer the
manufacturer-supplied test car through the rental/loaner flow. Winning a test
grants the corresponding FIA GT seat entitlement, and the manager then exposes
the manufacturer programme. The Ferrari 575 factory programme is offered from a
Ferrari N-GT win rather than a Ferrari 550 test.

When the dataset configures `manager_view_plugin_id`, the manager card's
**View details** action opens a read-only progression path from that plugin
instead of the static manager HTML. The engine supplies the authoritative
current route, eligible edges, offers, promises, player status/results, and
sponsor scope data. Every manager view begins with a coverage table generated
from the current championship list and `sponsors.csv`, listing the
championships and sponsor packages that manager type can handle. With debug
mode enabled, the plugin also returns a self-contained offline HTML/JS graph
with automatic layout plus the full supporting detail. With debug mode
disabled, it shows the coverage table, the recommended next step, that step's
requirements, and alternative side moves if the recommended step is not
achieved. The view must not change campaign state. If the plugin is unavailable
or fails, the current manager HTML is shown and the failure is reported.

The program supplies the rendering and action flow. Object names, object
types, service slots, descriptions, images, costs, and dataset-specific
inventory tabs are supplied by the dataset.

The Driver's room is grouped in this order: **Sponsors**, **Insurance**,
**Licences**, **Trailers**, **Helmets**, **Gloves**, **Suits**, and **Boots**.

Insurance is presented as a single item containing the active policy name,
policy image, base premium, owned-vehicle contribution, annual premium, annual
cap, monthly charge, and the terminate action. Owned trailers and each
equipment group are shown as their own sections; equipment objects are grouped
by their `requirement_group` (helmet, gloves, tracksuit, race boots). Empty
groups are omitted. Licence, trailer, and equipment card titles use the
compact 1rem title size so each group consumes less vertical space while
keeping the same font family and title weight.

## 7. Market

The Market displays purchasable or otherwise obtainable objects. A dataset
can define market category names and ordering, including categories such as
cars, race gear, trailers, licences, and insurance.

The market supports:

- category and sub-tab filters;
- name filtering;
- sorting by name, price, owned count, or availability;
- item descriptions;
- purchase actions;
- every market item has a visible **Buy** button in its HTML detail view,
  alongside its availability or requirement explanation; unavailable items
  keep the button disabled;
- buying, signing, or acquiring any object (cars, equipment, licences,
  insurances, companions) requires a confirmation popup before the purchase
  is applied. The popup names the object and the verb (**Buy** / **Sign** /
  **Acquire** / **Switch to**) and shows the budget remaining after the
  purchase. Insurances omit the base price and quote the estimated annual and
  monthly cost with the coverage cap, for example `going up to £30,000
  depending on your cars`;
- manager rows show both the one-time signing fee and the annual retainer, for
  example `£15,000 + £18,000/year`;
- clicking a manager in the Companions market category opens the read-only
  manager view with a host-rendered **Hire** button at the bottom. The button
  performs the same purchase action as the market table and remains disabled
  when the manager is unavailable. The button is not embedded in the
  read-only manager plugin HTML;
- hiring a manager requires a confirmation dialog showing the signing fee,
  annual retainer, and monthly instalment. The generic **Purchase complete**
  feedback is suppressed for manager hires; the existing **Manager upgraded**
  alert is shown instead;
- shared detail-modal footer rows vertically centre status text with their
  action buttons, so text such as **Available** aligns with **Hire**, **Buy**,
  **Start**, or **Close**;
- insurance purchase and policy switching;
- unavailable-state explanations;
- requirement and budget feedback.

`market_default_sort` may select price or name as the initial ordering.
Objects may provide `availability_days` and `image_path`; matching images
are shown as fitted market thumbnails. When `image_path` is absent, the
program derives the thumbnail from the dataset-relative
`./img/<object-id>.jpeg` convention. Table image cells must load the
dataset's `thumb_` asset, such as `./img/thumb_<object-id>.jpeg`, rather than
the corresponding 800x600 source image.

The licence category shows every configured licence, including licences whose
current prerequisites are not yet met. Unavailable licences remain visible
with their requirement explanation, image, and HTML description.

The program does not contain racing prices or object names. Those values come
from dataset tables such as `objects.csv`, `costs.csv`, `requirements.csv`,
and `config.csv`.

### 7.1 Shared progression tier

When a dataset compares cars, races, and championships on a common progression
axis, it may provide an optional ordinal `progression_tier` field for each
entity. The GUI may display, filter, sort, and use this value for
recommendations consistently across the Market car list, Events/Races, and
Championships.

`progression_tier` is a presentation and comparison value. It is not a price,
licence requirement, manager type, or automatic eligibility gate. Missing
values remain visible as unclassified rather than being inferred from display
names or prices. Actual availability continues to use the configured
requirements and licence checks.

## 8. Events

Events can be filtered by:

- name;
- alarmed/all state;
- eligible vehicle;
- date or days remaining;
- type (sorting only);
- entry fee;
- reward.

Event rows show the configured event name, date, optional start time, entry fee, reward, and
available actions. The row thumbnail carries the event kind (race, track day,
meet, …) as its badge, so no separate type column is shown. When an event
description contains local images, the event
table may show the first two description images as fitted thumbnails, in
document order, before the event name. These table images must use the
corresponding `thumb_` assets, not the 800x600 source images. Clicking
anywhere on the row (thumbnail, name, or cells) opens the HTML details —
there is no separate Details button; the remaining row action is the alarm
toggle. Details show the event
description, resolution method,
requirements, preparation guidance, and relevant costs.

Event details distinguish between:

- mandatory events required by an active championship;
- events automatically enrolled or scheduled when their championship is
  joined;
- optional events that are free to enter or otherwise available for manual
  entry.

Dataset-configured vehicle requirements are shown exactly as defined. The
`gtr2career` Honda Civic Enthusiasts Meet accepts only a Honda Civic.

The UI reports unmet requirements such as:

- licence;
- vehicle;
- equipment;
- service;
- insurance;
- budget;
- stamina/recovery;
- other dataset-defined conditions.

Every motorsport event consumes stamina, and the cost and minimum entry stamina
scale with championship level:

| Level | Race cost | Minimum stamina before entry |
|---|---:|---:|
| 1 | 15 | 30 |
| 2 | 25 | 40 |
| 3 | 40 | 60 |
| 4 | 60 | 90 |
| 5 | 75 | 100 |

Event details and entry feedback must show stamina as a blocking requirement
when the player cannot meet the minimum. Higher-level races therefore require
the driver to arrive fresh; a normal 9–5 working week is not enough for the
top levels. A championship round missed because of insufficient stamina must be
presented as a missed round/DNF, and the dashboard or results view must make it
clear that the round was lost rather than silently skipped.

Zero stamina does not end the campaign in the `gtr2career` dataset. It produces
an **exhausted** state: the player cannot enter events, rent cars, or start
stamina-consuming activities until stamina recovers. The next two overnight
recoveries are halved. The UI must show the exhausted reason on blocked actions
and must not present empty stamina as death for this dataset.

Requirement messages are concise and do not repeat the event title or the
selected object name. Vehicle eligibility is shown once, using the dataset's
configured object label and display names rather than stable IDs, for example:

```text
Requirements not met
an eligible car is required (Alfa Romeo Giulietta, Fiat Punto Evo, Ford Focus Evo, Mazda 3 Mazdaspeed, Renault Megane RS or VW Golf GTI)
```

Equipment requirements that are already satisfied are omitted from the vehicle
line. Unmet equipment remains a separate visible blocker. The underlying
eligible set is still exactly the configured `required_object_ids`; the
simplification only removes duplication and satisfied non-vehicle entries from
the presentation.

Events may support:

- owned vehicle selection;
- rental vehicle selection;
- alarm creation;
- editable imported result rows;
- race-results plugin import;
- championship finishing position;
- pole position;
- competitor/standings data;
- pending-result review;
- race-result plugin entry first shows dataset-provided GTR2 instructions and
  requires Continue before result retrieval;
- once a result file has been detected, the review controls appear on one row
  from left to right as **Read results** (re-read the same file), **Reset**
  (clear the imported rows and stay in the dialog), and **Choose file** (select
  another result file);
- imported race results show the detected track.

The race result table is the source of truth after import. The former
“How did … finish” text field is not displayed; users correct the result by
editing the table rows.

The UI no longer exposes a transient “Choose your approach” choice. Result
resolution always uses the balanced baseline; the backend may still accept the
parameter for older API callers and saves.

The event table does not repeat the full completed-event history at its bottom;
recorded results remain available through the Event Log, race status, and the
championship result editor.

Recorded championship race results can be edited from the championship
progress popup. The races view also provides access to the same edit action.
The recorded race-result popup shows finishing position, pole status, and
rewards on separate lines and provides a correction/re-read action.
Championship result entry and editing must expose and preserve whether the
player took pole position. When standings are displayed, the configured
position-point table and pole-position bonus are applied. Missed championship
rounds are shown as DNF entries and included in standings as zero-point
non-finishes.

When the final race of a championship is recorded, a completion popup shows
the final standings. A missed final round also completes the championship with
the recorded DNF included in the final standings. Championship race enrolment
and calendar alarms expire at the end of the game year and must be renewed for
the next year.

## 9. Championships

The Championships tab renders dataset-defined quests or championship
content. It supports filtering and sorting by:

- name;
- vehicle;
- number of races;
- status;
- progress.

Sorting by level stays ascending; within the same level, championships are
ordered first by the required licence (no licence first, then by licence
level), then by their estimated season cost — the same `Season cost` value
shown on each championship card — from cheapest to most expensive. The sponsor
negotiation **Season programme** target selector uses the same ordering.

Championship details can show:

- description;
- joining requirements;
- join fee;
- event prizes by position;
- final prizes by position;
- sponsor or manager requirements;- current standings;
- race status;
- finishing positions;
- received rewards.

The Championships tab provides a **Show All** checkbox to include all
configured championships. To its left, a status message describes the active
view: when the checkbox is unchecked it states the highest visible licence
limit, such as `Licence International C and lower`, matching the normal
eligibility visibility rules. When checked it states that all configured
championships are shown.

Joining is blocked when requirements are missing, including the championship
regulations' racing kit (helmet, track suit, gloves, racing boots by default):
the join error lists the missing kit items so the player knows what to buy
first. The championships tick filters the list by owned licences: ticked, only
championships enterable with the current licences are shown and the label
names the highest licence held (or `no licence needed` when none is held);
unticked, every configured championship is listed. Pending sponsor or other
requirements use a neutral warning presentation rather than the joined-state
highlight.

The program supplies the progress and standings views. Championship names,
events, calendar dates, entry fees, prizes, descriptions, requirements,
competitors, and sponsor content are dataset data.

## 10. Activities

Activities are divided into:

- Work;
- Trade;
- Sponsor.

The Work table can show job type, pay, frequency, requirements, stamina cost,
and start/stop actions.

Job image presentation has one dataset source of truth: the job row's
`image_path` supplies the full-size HTML image and the program derives the
table asset as `thumb_<source-name>.jpeg`. Optional employer/logo imagery is
stored in the same job row as `logo_image_path` and is used by generated job
HTML. The Dataset Editor provides a Jobs section that edits job identity,
success and stamina costs, payout, frequency, description, and both images;
saving regenerates the job HTML and overwrites the 400x300 thumbnail.

The Trade table can show activity type, cost, success chance, return,
requirements, and start/stop actions.

The Sponsor tab can show sponsor funds, initial payment, recurring payment,
season-programme contracts display their scope as "season programme" with the
primary championship name,
repair coverage, supplied objects, requirements, and negotiation actions.
Manager-arranged sponsor offers are limited to at most two simultaneous offers;
when fewer than two configured offers are available, fewer may be shown.
Each manager-arranged offer row shows the championship's programme sponsor
logo and business name next to the activity name; the same business is used
when the negotiation opens. The sponsor tab offers three scopes: **Single
race**, **Season programme** (a primary championship must be selected; the
sponsor backs the whole season and the loaned car may race anywhere), and
**Career / factory programme**. Private manufacturer tests are invitation-only:
their events and championship cards stay invisible until the invitation is
granted, at which point a popup announces the tests and the races are pinned
to the event calendar for their date. The test cars are lent by the
manufacturer through the £0 rental flow. Private tests never appear as
sponsorship targets in the sponsor tab's race or championship selectors, and
the negotiation refuses them even if a stale selection is submitted.

Championship cards show the season economics: the season cost marked
affordable (green) when budget plus sponsorship support covers it, or marked
out of reach (red) with compact economic reasons in the form
`Out of reach: costs £19460, budget + sponsorship only covers £0`. When
accident bills from the current season exceed 20% of the season cost, the
reason is shown as `high money risk at your current rate of accidents`;
off-path vehicle purchases above 20% show their spending reason. The full
reason list is available as
a hover tooltip. Manager offer rows show the pinned sponsor's budget and the
percentage of the target season cost it covers. Opening a championship shows
a season plan
checklist computed by the same rules as play: overall readiness, readiness
reasons, season economics, the next event with its day, and the purchases
still required for it. When the player's current championship has no next
step on the progression map, career goals state this and list lateral
championships that lead upward.
Selecting **Review offer** opens the sponsor negotiation popup directly rather
than showing the underlying event/quest HTML first. The Companion tab
preserves the engine's priority order for those offers: a
configured next-step championship comes first, followed by estimated
season-cost coverage, then the current championship if no better next step is
available. With debug mode enabled, the manager details view lists each offer in
the same priority order, labels it as the next step or current championship,
shows the percentage of the target's estimated season cost that its package
covers (plus the manager-adjusted percentage when an out-of-band penalty
applies), and for next-step offers shows the route type, reason, and any
required finishing position.
The sponsor negotiation package editor presents the vehicle and proposed deal
terms together in a light cream-brown, dark-brown contract-style panel. It
states the sponsor, player, opportunity, supplied car/support, upfront and
monthly payments, win bonus, and DNF penalty while keeping each value editable.
It lists all configured sponsor businesses by default and provides filters for
business name/brand and access status. Inaccessible businesses remain visible
with their requirements and a disabled negotiation action.
Each accessible business also provides a racing-tier selector populated from
that sponsor's configured interested tiers. The selected tier is passed into
the negotiation instead of defaulting to local racing.

The negotiation form shows and enforces the maximum DNF penalty allowed for
the selected sponsored vehicle: half of that vehicle's configured value.

Sponsor negotiation is presented as stacked areas: a paper-contract area at
the top, a compact deal-quality bar below it, negotiation details and visual
meters below the deal bar, and the existing action buttons at the bottom. The
paper contract places the sponsor tier/brand label inside the paper using the
contract heading typography and retains the sponsorship period, target,
manager, vehicle/support,
upfront and monthly payments, win bonus, and DNF penalty. It does not show a
separate sponsor-brief or opening-dialogue panel. The
sponsor logo is shown in the paper contract's upper-right corner with the
number of days remaining until offer expiry beneath it. The deal-quality bar
shows the player's minimum on the left, current estimated deal value in the
center, and sponsor flexibility/potential on the right.
When an agreement begins in the next year, the contract sentence itself states
the start day; a separate activation notice is not shown. Vehicle choices in
the contract are restricted to vehicles allowed by the selected event or
championship.
If a championship has already started, or a year sponsorship is negotiated,
the dialog states that the agreement and any loaned car begin next year.
The negotiation loop is: a manager-arranged sponsor opening offer (or a cold
call draft) is shown; the player reviews it and can send counter-proposals,
accept the sponsor's latest counteroffer, or walk away. Editing any contract
field disables **Accept current offer** until a counter-proposal is sent and
the sponsor responds. Each sponsor response returns a revised package; the
player can keep countering or accept, and walking away ends the negotiation
for good. A below-minimum response is a soft rejection: the entered package is
preserved so the player can revise and resend without losing the draft.

When a sponsor rejects a package beyond its walkaway limit, the result message
is shown in red with a larger, prominent font.

Active activities show their type, status, payment information, obligations,
and stop action. Selecting an activity opens its details before starting it.

## 11. Configuration popup

The configuration popup can:

- change and reload the active dataset folder;
- configure the GTR2 installation folder;
- configure the GTR2 race-results folder;
- enable or disable fullscreen;
- set window width and height;
- configure popup categories for income, costs, incoming events, and alarms;
- enable or disable tutorial hints;
- enable or disable debug mode, which lets plugin views include additional
  diagnostic detail.

Changes can be saved or cancelled. Invalid paths and save/load errors are
shown in the popup rather than silently ignored.

The program owns application configuration such as window dimensions and
remembered paths. Dataset labels, icon paths, theme values, and game rules
remain in the selected dataset.

The configuration popup also provides runtime reinforcement-learning
trajectory controls when supported by the build:

- start recording normal gameplay actions;
- stop recording;
- export the captured trajectory to a JSON file;
- report export errors explicitly.

Recording is an explicit user action and does not change the campaign save.
The exported trajectory includes the captured initial state, action keys,
replayability information, and state-transition verification data.

## 12. Dataset editor

The Dataset Editor is a native dataset-authoring surface. It provides
**Add car** and **Edit car** actions for the selected dataset. The dialog
collects the car name, weight, power, price, optional required trailer, and
optional image; the trailer selector includes a **No trailer required** option.
It previews editable price-derived maintenance costs and requires explicit
confirmation before saving. Car controls are grouped separately from
reserved race and championship authoring areas. It writes the dataset's related CSV rows,
stable-ID references, 800x600 source image, 400x300 thumbnail, and standard
vehicle HTML page. Editing pre-fills current values and updates references
when the stable ID changes. A missing image uses a generated placeholder JPEG.
The editor header provides an **Exit** action using the same confirmation as the
game: **Back to main**, **Exit**, and **Cancel**, with the same wording.
Pressing Escape in the main editor view opens the same confirmation; Escape
cancels the confirmation. While an editor form dialog is open, Escape does not
open the exit confirmation.

The **Races** section provides native Add/Edit actions for core race fields:
name, day, entry fee, reward pool, tags, licence/equipment requirements,
championship linkage, and optional race-guidance metadata (circuit/venue,
class, qualifying sessions, distance in laps, start grid, and opponent count).
The **Championships** section provides native Add/Edit
actions for name, join fee, licence requirement, level, reward expression, and
description. Both sections update stable references, generated HTML, optional
images, and dataset content metadata while preserving existing championship
round rows. Generated pages use the editable templates in
`gtr2career/html/templates/car.html`, `race.html`, and
`championship.html`; saving a race also regenerates its `_gtr2.html` guidance
page from `html/templates/race_gtr2.html`. Saving an entity regenerates its
corresponding `gtr2career/html/<id>.html` file from the applicable template
without incrementing the save-compatibility `dataset_revision`. Vehicle pages,
including editor-generated and fallback-template pages, use the
`catalog-page vehicle-page` body class so the vehicle image fills the available
left panel and responds to window resizing.
Race and championship dialogs also provide a separate organiser-image
selector. Their position rewards are edited as repeatable position/amount
rows rather than as a single opaque string.
Licence and vehicle/equipment requirement fields use CSV-backed multi-select
lists of stable IDs. Championship editing shows its ordered event composition,
including races and test days, and allows selecting another event, reordering
events, removing or adding events, and opening an event for direct editing.
Reward pools remain supported because they are part of event outcome and
dataset compatibility behavior.

The **Jobs** section provides native Add/Edit actions for work activities.
It writes the job row in `events.csv`, its workday obligation in
`obligations.csv`, the shared `html/templates/job_template.html` output, the
configured source/logo images, and a regenerated `thumb_<job-id>.jpeg`.

The **Ventures** section provides native Add/Edit/Delete actions for Trade
activities and finance activities shown in the Ventures view, including the
Bank Loan and Subprime Online Loan rows. Finance activities retain their
repayment obligation when edited, including payment amount, interval/unit, and
number of payments. Editing or renaming preserves the obligation's stable
event reference; deleting one removes
its associated obligation only when that obligation belongs to the deleted
stable event ID. New finance activities are not created without the required
repayment-obligation authoring fields.

The **Sponsors** section provides native Add/Edit/Delete actions for dataset
sponsors. Each sponsor can have a configurable logo image. Sponsor authoring
uses one unified sponsor model: ordinary commercial sponsors and factory-driver
programmes are distinguished by optional sporting and programme conditions, such
as a manager requirement, previous championship-win requirement, maximum feeder
championship level, feeder championship, feeder car, finishing-position-to-
supplied-car map (for example `1:porsche_911_rsr;2-5:porsche_911_rs`), target
championship, target car, and renewal top-position condition, in addition to
the regular sponsor tier, race interests, financial support, brand, XP, and
licence fields.

### Testing progression

The Dataset Editor provides an **Open progression map** action after the
Progression Relationships section. The map opens as a full-window surface and
displays championship boxes in a left-to-right matrix of progression slots.
Championship boxes can be moved between slots; relationship lines update live
to reflect the temporary layout. Small plus/minus controls can add or remove
left, right, and bottom edge capacity; minus controls are disabled when the
edge contains an item or the minimum matrix size would be breached. A visible
map error panel must replace the map if rendering fails rather than leaving only
a blank background.

Right-clicking a championship opens its relation menu directly, centered in the
window rather than at the pointer so it remains fully visible. The menu lists
incoming and outgoing relations as `to: <championship>` or
`from: <championship>` with a colour swatch. Existing relations appear above
the destination-only Add control. Clicking a relation row opens the same full
relationship editor as clicking its line. The Add control creates a new draft
relationship with default promotion settings; relationship details are edited
from the relation line or its edit dialog. A source and target championship may
have more than one progression relationship. The map renders each connection as
a separate parallel line with its own colour, and each edge remains an
independently editable draft row. Connections from the same source use distinct
shades of the relationship-type colour, and lines are drawn as regular solid
strokes. Connections that stay in the same column must use separate routing
lanes so they do not overlap. When several lines leave or enter the same
championship box, their attachment points must be separated by a few pixels so
each line remains visible. Incoming and outgoing ports must not share the
vertical middle; when both exist, outgoing ports use one side of the centre and
incoming ports the other, leaving the middle clear.

Each relationship line can be clicked to open the full relationship editor.
That editor uses scrollable source and target championship selectors, a
relationship-type selector containing `retry`, `lateral`, `promotion`, `brand`,
`stretch`, and `fallback`, minimum final position, priority, an optional car-used
selector populated from the source championship's configured cars, reason,
required tags, and blocked tags. It can remove the relationship. A minimum
final position of 1 represents a championship win. Line clicks must not move
championship boxes.

Selecting a championship hides relationship lines that are neither incident to
it nor part of its downstream progression path. Only the related lines remain
visible until the selection is cleared.

Layout and relationship edits are written to the editor draft files when
**Save changes** is used. Layout positions are stored in the editor's
`progression_layout.csv` and are not loaded by the running game. Progression
relationship edits are written to the temporary `progression_edges_draft.csv`
file. The editor and map load that draft when it exists. An explicit
**Apply progression changes** action is required before the draft overwrites the
active `progression_edges.csv` source; cancelling or closing the editor must not
apply the draft automatically.

### 12.1 Add-on packs

The Dataset Editor provides an **Add-on packs** section with an
**Import add-on (.zip)** action. Add-ons are additive content packs installed
on top of the selected dataset. A pack contains an `addon.json` manifest at the
archive root, optional dataset CSV rows, and optional `html/`, `img/`, or
`fonts/` assets.

The manifest declares the pack ID, name, version, optional description,
compatible base dataset identity, and compatible base dataset revision. The
importer:

- rejects absolute paths, `..` traversal, symbolic links, duplicate entries,
  unknown top-level files, and executable content;
- rejects any pack row or asset that would replace an existing stable ID or
  file;
- requires referenced CSV assets to exist either in the pack or in the base
  dataset;
- validates the merged dataset before accepting the pack;
- preserves the original CSV files and removes copied assets if validation
  fails;
- records installed packs in `addons/installed.json`;
- never bumps the save-compatibility `dataset_revision` for content-only
  additions.

The importer does not change campaign save files. The installed add-on set is
recorded when the campaign is saved and checked when it is loaded. A save whose
required packs are missing is rejected rather than silently losing content.
Newly installed additive packs are allowed and become part of the campaign's
add-on set when it is saved again. The pack layout and manifest format are
documented in `docs/ADDONS.md`.

## 13. Other dialogs and popups

The program supplies reusable dialogs for:

- save/load slots;
- event log;
- object/event/activity details;
- rental cars;
- race result entry;
- sponsor negotiation;
- encounters;
- requirements/dependency checks;
- feedback;
- confirmations;
- alerts;
- tutorial hints.

Buttons labelled **Cancel** and **Quit**, and the cancel branches of
delete/overwrite confirmations, use the shared `danger-ghost` style: transparent
background and border with the dataset danger-action red text at rest, then the
creamy-pink danger hover/focus background and red text. The same class can be
reused on other danger-adjacent buttons.

The race-results plugin uses one editable table, empty before import. It
allows DNF as an explicit result. Before saving, it requires the user's
result, rejects duplicate positions, and asks for confirmation when a
rewarded position has no driver name; failed user-result or duplicate-position
checks block saving. It also provides a manual damage dropdown, defaulting to
cosmetic damages when configured and offering **No damages** as an option.

Dialogs support loading states, validation, explicit errors, and appropriate
close behavior. Escape closes the highest-priority open popup. Exit from the
main screen requires confirmation.

Commitment review popups stay concise: they show the cost of trying, relevant
obligation terms, and the consequence after the configured missed-obligation
limit. They do not include the old “If accepted” forecast section, and
`{fault_limit}` is rendered as its configured numeric value.

HTML descriptions are loaded from the dataset through the backend, displayed
in a sandboxed frame, and have their local image/stylesheets embedded or
resolved safely inside the dataset boundary.
Escape closes the highest-priority open popup, including an HTML description
popup, without exiting the game while another popup is active.

Catalog HTML for race gear, trailers, insurance, companions, and licences uses a
consistent two-area layout: the item picture occupies the left area, while
the item description and configured specifications occupy the right area.

Driver's room licence entries show their configured catalogue image, matching
the image treatment used for insurance entries.

Licence HTML descriptions state extra requirements for licences such as the
FIA Super Licence. Vehicle HTML descriptions keep the vehicle image in the left catalog panel
and place the price/weight/power bar and maintenance costs in the existing
right-hand details panel alongside the vehicle title and required equipment,
while preserving the final maintenance row. Maintenance labels omit the
vehicle name and use concise names such as “SEMI-SLICK TYRE SET”, “RACE TIRE
SET”, “OIL CHANGE”, “ENGINE REBUILD”, “GEARBOX REBUILD”, “COSMETIC REPAIR”,
“CHANGE DAMAGED PIECES”, and “FACTORY REBUILD”.

Targeted event and championship HTML descriptions omit standalone reward-pool
and charisma rows. When position rewards are present, that block follows the
entry row, starts on a new line, and includes the configured charisma value on
the first-position reward.

Championship detail HTML may expose runtime-populated, compact **Standings**,
**Calendar**, and **Info** sections. These sections use the quest's configured
scoring and dataset labels; they must not invent a separate scoring system.

## 14. GTR2 dependency screen/plugin

The GTR2 dependency screen reads the selected dataset's `requirements.txt`.
The current structured format is:

```text
type|name|expected relative file path|download URL
```

Example:

```text
Track|Pembrey|GameData/Locations/pembrey/Pembrey.AIW|https://example.invalid/pembrey
```

The UI displays the dependency type, name, expected path, download URL, and
installed/not-installed state. Paths are checked relative to the configured
GTR2 installation folder. Empty paths are displayed as not configured and
are not checked.

The program supplies parsing, display, path validation, and external-link
opening. `gtr2career/requirements.txt` supplies the actual GTR2 dependency
list.

When an event has no dedicated `html/<event_id>_gtr2.html`, the GTR2 guidance
screen uses the dataset label `gtr2_default_instructions`. The default
`gtr2career` template uses the following placeholders:

```text
{track} {class} {car} {qualifying} {distance}
{race_time} {start_grid} {opponents}
```

The UI fills them from the event, its championship, the selected owned or
rental vehicle, and the configured dataset defaults. Event metadata may provide
`venue_name`, `race_class`, `qualifying_sessions`, `race_distance_laps`,
`start_grid`, and `opponent_count`; when absent, the dataset configuration
provides the fallback values `gtr2_default_qualifying_sessions`,
`gtr2_default_race_laps`, `gtr2_default_race_time`, `gtr2_default_start_grid`,
and `gtr2_default_opponents`.

The same placeholder filling applies to per-event
`html/<event_id>_gtr2.html` overrides, so those pages can leave `{car}` for the
selected vehicle. Current race pages are generated from
`html/templates/race_gtr2.html`. Saving a race from the Dataset Editor
regenerates its `_gtr2.html` page. The same fallback applies to rental entries.

## 15. GUI quality and error rules

The GUI must:

- disable controls while an operation is loading;
- show errors in a banner, popup, or form error area;
- avoid silently replacing failed operations with success-shaped output;
- preserve keyboard and Escape behavior;
- keep the header and navigation usable while content scrolls;
- use accessible button labels and titles for icon-only controls;
- use dataset labels instead of hardcoded racing terminology where practical;
- keep generic layout and interaction logic in the program;
- keep racing-specific content in the dataset.

Result flows should make successful, podium, milestone, and setback outcomes
visibly distinct from ordinary ledger updates. Tutorial hints may be shown
inline with dashboard momentum/resource guidance rather than as a separate
permanent accounting panel.

Calendar-facing messages use the short date presentation, for example
`05.Jul.`, instead of “day 200”. This applies to scheduled-event messages,
sponsor/loan dates, and similar status text when the dataset uses the month/day
calendar mode. Championship achievements show the player's age at achievement
instead of a calendar date.

## 16. Career progression and automatic-play diagnostics

For datasets that model staged careers, the GUI should show the next
progression dependencies without hiding configured content:

- the next licence and its prerequisites;
- the next championship's usable calendar window;
- required vehicle class, equipment, insurance, trailer, manager, and sponsor;
  trailer requirements are hierarchical, so a more expensive trailer in the
  same group satisfies a cheaper trailer requirement;
- estimated enrolment, entry, service, living, and financing runway;
- whether an offer is manager-arranged, negotiated, pending activation, or
  unavailable.

The GUI must distinguish “eligible to join” from “ready to enter the next
event”, and must explain when joining late in a season leaves no usable race.
Automatic-play diagnostics may report simulator-only result resolution and
non-replayable plugin actions; they must not present those actions as verified
external GTR2 driving results.

Achievement and progression popups must appear after meaningful milestones,
including the first race win, championship wins, new licence purchases or
awards, manager upgrades, and other dataset-defined unlocks. Each popup must
explain what changed and the next scenario it enables in concrete terms, such
as “You can now apply to enter Championship X” or “Your new trailer can carry
up to N cars.” It must identify the achieved milestone, list newly available
actions or capacity, and remain dismissible through the normal alert queue
without advancing time while open. Reopening or loading a save must not show
the same achievement again unless the dataset explicitly marks it repeatable.
Historical achievement repair on load restores missing trophies/history without
queuing a new “Championship won” popup.

When manager offers are enabled, the sponsor dialog should expose the
configured baseline offer, manager contribution, manager commission, gross and
player-facing sponsor budgets, negotiation room, walkaway limit, expiry, and
activation date. Accepted terms and any pending offer state must use the
persistence compatibility rules.

The Windows packaging target must use `gtr2career_win.zip` as its base archive
name, producing matching split volumes named `gtr2career_win.z*`.

## 18. Dataset authoring safeguards

The Dataset Editor must show the current dataset-relative image path while
editing every image-bearing entity, including source, logo, and organiser
images. Saving without selecting a replacement must preserve that source of
truth. Work and Trade activities must expose native add/edit/delete controls;
Trade activities are authored as ventures using the shared HTML template and
the event row's image path.

Renaming or deleting an entity must not remove an image or HTML file that is
still referenced by another CSV row, generated page, or configured asset.
Asset cleanup must be reference-aware and errors must remain visible to the
author.

The editor must use the configured player image as a full-size asset. It must
not derive `thumb_player.jpeg` from `player.jpeg`.

All authored and generated HTML must stay human-readable: one element per line,
attributes on the element's opening line, indentation reflecting nesting, and
no minified pages. This applies to dataset catalog pages, the editable
`html/templates/` files, the built-in fallback templates, plugin HTML surfaces,
and add-on pack HTML. Add-on import rejects single-line minified pages and
overly long lines before installing the pack. Regenerating an entity must
preserve this formatting.

## 19. Player profile editing

The dashboard provides an explicit player-profile editor for the player's
display name and portrait. Names are trimmed, required, and length-limited.
The portrait is optional: clearing or omitting it always restores the dataset's
grey default portrait. A custom portrait is previewed before saving, uses the
full selected image rather than a thumbnail, and failed image loading falls
back to the grey default without leaving a broken image state.

The profile editor must remain usable while the campaign is paused or running,
must report validation and file-reading errors visibly, and must not alter
career identity, inventory, or progression state.

## 20. Sponsor and automatic-play test access

The sponsor negotiator must remain independently runnable from the repository
root, without starting TTRPG Engine. The UI and requirements documentation
must provide representative command examples for local, championship, manager,
and rejection scenarios.

Automatic-play documentation must provide reproducible commands that record
seed, goal, day/step limits, dataset revision, terminal status, blockers, and
elapsed time. Bounded commands must be included so contributors can validate a
change without starting an unbounded all-championship run.
Independent sponsor smoke tests include:

```sh
python3 gtr2career/plugins/sponsor_negotiator.py \
  --race-tier national --scope championship --results 0 --charisma 20 \
  --seed 7 --json
```

```sh
python3 gtr2career/plugins/sponsor_negotiator.py \
  --race-tier national --scope championship --championships-won 3 \
  --has-agent --agent-level 3 --results 20 --wins 3 --charisma 80 \
  --target-name "Honda Civic Championship" --seed 7 --json
```

Bounded automatic-play smoke tests include:

```sh
python3 playthrough/heuristic_play.py \
  --seed 1 --max-days 120 --max-steps 50 --fast-forward-days 7 \
  --output /tmp/heuristic-route-seed1.json
```

The documented full experiment is:

```sh
python3 playthrough/heuristic_play.py \
  --goal all-championships --max-days 3650 --max-steps 10000 \
  --fast-forward-days 20 --output playthrough/heuristic-route-all-championships.json
```
