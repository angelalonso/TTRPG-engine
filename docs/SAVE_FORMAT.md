# Save format and compatibility

Dataset revision 157 is the current `gtr2career` dataset revision. It preserves
serialized campaign state while renaming the Renault Megane stable ID to
`hot_hatch_300_renault_megane_rs` and migrating saved car, maintenance, event,
sponsor, image, and generated-page references. Revisions 148 through 157 are
available as one-step migrations; the 148→149 through 155→156 steps are
state-preserving, and the 156→157 step performs the ID migration. That migration
also grants a missing trailer required by an active sponsored vehicle; the
owned car's instance ID, purchase price, loan state, expiry, and service flags
are preserved.
Revision 41 renamed the stable trailer
definitions to `enclosed_trailer` and `motorhome`; revision 42 assigns
vehicle-specific maintenance-cost IDs and amounts to formerly generic costs. Revision 43 refreshes all vehicle HTML pages from the vehicle export and gives the BMW M3 GTR its own page. Revision 44 removes redundant vehicle boilerplate and centers expanded vehicle images. Revision 45 applies the red border accent consistently to all vehicle catalog pages. Revision 46 adds the specific CSS override needed to keep the right-hand red border from being replaced by the shared grey aside rule. Revision 47 makes dataset icon paths explicitly relative and formalizes the GTR2 dependency manifest format.
Revision 48 applies the refreshed vehicle prices and maintenance costs, removes
per-vehicle insurance costs, and uses shared capped annual insurance premiums.
Revision 49 updates all vehicle purchase prices using conservative
source-documented 2026 GBP race-car and comparable-class estimates. The
migration is state-preserving because prices affect future acquisitions and
resale calculations, not the serialized shape of existing campaigns.
Revision 52 assigns unique HTML paths to championships that previously shared a
page, allowing every live planning slot and current value to be regenerated
without overwriting another championship. The migration is state-preserving.
Revision 53 assigns unique HTML paths to event records that previously shared
championship pages, allowing each event page to be regenerated independently.
The migration is state-preserving.
Revision 54 adds dataset-configured sponsor charisma scaling and replaces
generic race-gear and insurance catalogue boilerplate with current-value
descriptions. The migration is state-preserving.
Revision 55 normalizes licence image and HTML asset paths and exposes all
configured licences in the market. The migration is state-preserving.
Revision 115 adds the BTCC 1997 championship, explicit race start times,
configured position/pole scoring, and consistent championship round labels.
The migration is state-preserving; existing championship results default to no
pole-position bonus when loaded from older saves.
Revision 155 adds the TVR Tuscan T400R and Nissan 350Z to every FIA N-GT event,
keeps them eligible for British GTO, promotes them to level 4, and rebalances
the level-3 British GTO vehicle prices. The migration is state-preserving:
existing inventory retains its captured purchase price and eligibility, while
future acquisitions use the new definitions.
Revision 139 changes championship progression levels: Formula Ford becomes
level 2; Porsche Cup, BTCC 1997, and British GTO become level 3; FIA N-GT
becomes level 4; and FIA GT becomes level 5. Existing trophy IDs are preserved,
while their stored levels and achievement-history levels are migrated to the
new progression levels.
Revision 50 tightens vehicle price bands by progression level: higher-level
cars are always more expensive, while cars within one level remain close enough
to preserve meaningful choice without undermining progression. The migration
is state-preserving because this changes future acquisitions and resale
calculations without changing serialized campaign state.
Revision 51 standardizes Hot Hatch 300 pricing and adds catalog export/import
and HTML regeneration tooling. The migration is state-preserving because the
tooling and price adjustment affect future acquisitions and presentation, not
the serialized shape of existing campaigns.
Revision 70 requires a Honda Civic for the Honda Civic Enthusiasts Meet event.
The migration is state-preserving because it changes event eligibility without
changing serialized campaign state.
Revision 71 aligns sponsor activities with their configured championship IDs
and corrects the Hot Hatch sponsor vehicle. The migration is state-preserving
because it changes sponsor eligibility and rewards without changing serialized
campaign state.
Revision 72 binds sponsor activities to the shared `honda_showdown` encounter.
Revision 73 replaces the obsolete `sponsored_shoes` sponsor equipment reference
with the existing `shoes` catalog object.
The migration is state-preserving because it makes existing sponsor activities
executable without changing serialized campaign state.
Revision 102 reduces the future purchase prices of the Radical SR3, Porsche 996
Cup, TVR T400R, and motorhome to improve promotion runway. The 101-to-102
migration is state-preserving: existing inventory, cash, obligations, and
championship progress are unchanged; only future catalog acquisitions use the
new prices.
Revision 103 persists a 30-day expiry for manager-generated sponsor offers.
Expired offers are removed before new offers are generated; existing sponsor
contracts and accepted terms are unchanged by the migration.
Revision 104 raises national sponsor retainers to at least £1,700 per month so
the first professional sponsorship can cover £950 living costs and the £750
Level 1 manager fee. The migration is state-preserving because it changes
future sponsorship offers without changing serialized campaign state.
Revision 109 makes one-time work jobs complete immediately instead of becoming
quit-able active jobs, and raises their upfront stamina cost to 30 so a full
100-stamina day supports at most three such jobs. Existing stale active entries
for one-time work jobs are discarded when loading; no earned payout or other
campaign state is changed.
Revision 74 raises the 9-to-9 job wage, extends the personal and bank loan
repayment schedules, and strengthens sponsor signing and race payments across
the configured sponsor levels. Sponsor activity payouts are now paid as
signing payments when the activity succeeds. The migration is state-preserving
because it changes future economy rules without changing serialized campaign
state.
Revision 75 corrects sponsor licence references. Revision 76 adds
manager-gated FIA N-GT and FIA GT sponsorship activities and makes world-tier
sponsors reachable at the International C stage. Both migrations are
state-preserving because they change future eligibility and economy rules
without changing serialized campaign state.
Revision 77 reduces the one-shot Market flipping payout from £7,500 to £6,000
against its £5,000 stake. This removes an easy-mode cash shortcut while
preserving the action's risk and existing save state.
Revision 78 renames the work activity IDs and their generated HTML/image
assets, adds the job image-source and thumbnail contract, and preserves active
jobs by migrating event IDs, obligation IDs, and related saved references.
Revision 56 raises the annual insurance premium caps to £2,000 for third-party,
£7,500 for basic, and £30,000 for full insurance. The migration is
state-preserving because it changes future renewal costs without changing the
serialized campaign shape.
Revision 57 removes the upfront insurance purchase fee and charges one twelfth
of the calculated capped premium each month through living costs. The
migration is state-preserving because it changes future costs without changing
serialized campaign state.
Revision 58 updates vehicle HTML labels and moves the vehicle image to the
left-hand area with price/weight/power and maintenance details on the right.
The migration is state-preserving because it changes presentation only.
Revision 59 places the vehicle stats and maintenance sections in the existing
right-hand details panel and removes vehicle names from maintenance labels.
The migration is state-preserving because it changes presentation only.
Revision 60 applies the consistent two-area layout to object catalogue HTML.
Revision 61 applies the consistent two-area layout to licence catalogue HTML.
Revision 62 updates the event HTML asset used by the Snetterton example so the
event table can display its first two embedded images as thumbnails. The
migration is state-preserving because it changes presentation only.
Revision 63 shortens the commitment review popup and removes its conditional
forecast section. The migration is state-preserving because it changes
presentation labels only.

Revision 64 adds the Britcar 24h Silverstone race event and its catalog page.
The migration is state-preserving because the new event does not change the
serialized campaign shape or existing stable IDs.

Revision 65 removes standalone reward-pool and charisma rows from targeted event
and championship HTML descriptions, places position rewards after the entry
row, and combines the configured charisma value with the first-position
reward. The migration is state-preserving because this changes presentation
only.

The native Dataset Editor increments a target dataset revision
when it changes vehicle catalog data. Revision 65 to 66 is a state-preserving
no-op migration because the change affects future catalog definitions and
generated assets, not the serialized campaign shape. The workflow's dataset
revision is separate from the save schema version; save files remain overlays
with targeted snapshots rather than copies of the dataset folder.

Revision 66 to 67 covers native race and championship authoring. It is also a
state-preserving no-op migration: catalog definitions and generated assets
change, but the serialized campaign shape does not.

Revision 67 to 68 adds organiser image paths and editor-managed repeatable
position-reward fields for races and championships. It is a state-preserving
no-op migration: these are dataset definitions and generated assets, not
serialized campaign state.

The save format is a compatibility contract. A change to persisted game state
must not make existing campaigns unusable.

The current serialized format is save version **3**, schema version **7**.
Version 3 adds dataset-family identity, captured purchase price, and targeted
definition snapshots. Older version 2/schema 1–2 saves migrate by adding empty
snapshot collections; historical definitions that were never serialized cannot
be reconstructed retroactively.
Schema version 4 removes the machine-specific `dataset_path` from serialized
saves. Loading injects the user-selected dataset folder as the runtime path;
dataset identity, revision, and frozen-definition validation remain unchanged.
Schema version 5 adds `starts_day` to sponsor contracts. Schema version 4
contracts migrate with `starts_day` equal to their original `signed_day`.
Deferred contracts use this field to keep sponsor benefits and supplied cars
inactive until their activation date.
Schema version 6 adds the optional player's `portrait_data_url` field. Older
saves migrate it to `null`, preserving the configured grey portrait fallback.
Schema version 7 adds `achievement_history`. Pre-v7 saves migrate it to an
empty array. On load, missing achievement records are backfilled from owned
championship trophies and from completed `championship_results` seasons using
the configured scoring rules. Duplicate achievement trophies with the same
stable definition ID are collapsed to one inventory entry. A save that receives
repaired achievements is rewritten so the repaired history persists.

An error stating that schema version 7 is newer while this document and the
current source support version 7 indicates that an older packaged executable is
being used. Saves must not be downgraded: update the executable, or load the
save with a version that supports schema 7. The schema-4 migration is
state-preserving and derives `starts_day` from `signed_day`.

## Version fields

Every current save contains:

- `save_version`: the serialized save format version;
- `schema_version`: the internal game-state schema version;
- `engine_version`: the engine build that last wrote the save;
- `dataset_id`: the stable dataset-family identity used to reject unrelated
  datasets;
- `dataset_revision`: a SHA-256 fingerprint of the dataset files used by the
  save.
- `dataset_revision_number`: the ordered dataset revision used by the save.
- `dataset_path` is runtime-only and is not serialized; the selected dataset
  folder is supplied by the loader.

Current saves are dataset overlays with targeted snapshots, not full dataset
copies. They store player-specific state and immutable definitions for owned
objects plus joined or in-progress events and quests. On load, the selected
dataset supplies the baseline catalog and future content; saved snapshots
override matching definitions used by existing campaign state. Owned objects
retain their captured purchase price, stable `definition_id` and `instance_id`,
and mutable service, expiry, loan, and acquisition-day state.
Icon label keys (any key containing `_icon`) are deliberately not persisted in
saves. They are stripped when writing and refreshed from the selected dataset
when loading, so replacing dataset icon artwork or configuration does not
require migrating saves. Header and speed button icons are loaded directly from
`public/img` and are not configurable per dataset.
Championship trophies use stable generated definition IDs rather than catalog
row IDs. Save writing snapshots their generated definition, and loading can
reconstruct a missing snapshot from the achievement template and trophy ID;
this keeps older saves containing dynamically generated trophies loadable.

`engine_version` is diagnostic metadata. Migrations are selected by
`save_version` and `schema_version`, not by the engine version.

## Loading rules

1. Parse and validate the JSON payload.
2. Migrate it through each supported version until it reaches the current
   version.
3. Validate the resulting `GameState`.
4. Compare `dataset_id` with the selected dataset. Compatible revision changes
   within the same dataset family load normally. A different dataset family is
   rejected.
5. Dataset migrations must advance one numbered revision at a time. Every new
   dataset revision must add a corresponding migration handler and regression
   fixture/test before the revision number is incremented.
   When a migration is performed, the save's embedded catalog is replaced with
   the current dataset catalog. This ensures future costs, rewards, obligations,
   and other rules use the new dataset from the migration point onward; already
   recorded ledger entries and completed history are preserved.
5. If structural save migration was needed, preserve the original file as a
   `.pre-migration.bak` file and write the current format.
6. Never modify a save that uses a newer unsupported save/schema version.

Older saves without version metadata are treated as legacy saves. A save with
an unknown or ambiguous value must fail explicitly rather than guessing.

## Rules for changing persisted state

- Do not rename or remove a persisted field without a migration.
- Every breaking savegame change must include a migration script before the
  change is considered complete.
- Add defaults for newly introduced fields.
- Preserve stable identifiers; display names are not identifiers.
- Increment the appropriate version when structure or meaning changes.
- Add a migration test and a serialized historical fixture.
- Add a dataset migration step in `src-tauri/src/engine/dataset_migrations.rs`
  for every new dataset revision. Do not skip revision numbers.
- Test that important gameplay state survives the migration.
- Update this document when compatibility behavior changes.

Dataset files are fingerprinted in sorted relative-path order, including file
names and contents, while excluding the `saves` directory. Changing a dataset
therefore produces an explicit compatibility error instead of silently
continuing with potentially different rules.

Dataset revision 2 expands competitive race and championship prize tables to
cover lower finishing positions. Its migration is state-preserving because the
change affects future event payouts, not the serialized shape of an existing
campaign.

Dataset revision 3 rebalances event income, recurring living and vehicle costs,
insurance, equipment lifetimes, job income, sponsorship terms, and loan
defaults. Its migration is state-preserving because these rules affect future
transactions and do not change the serialized shape of an existing campaign.

Dataset revision 148 updates the `gtr2career` GUI theme tokens to the
graphite/grey, cream/tan, and muted-red palette used by the top-right controls.
The migration is state-preserving and only advances the dataset revision.

Dataset revision 4 raised the monthly living-cost baseline to £675 plus £75 per
owned vehicle, which produced £750/month for the starter garage, and moderately
adjusted job income to keep routine work viable. Its migration is
state-preserving because these rules affect future transactions and do not
change the serialized shape of an existing campaign.

Dataset revision 5 sets monthly living costs to £750 plus 1% of the combined
value of owned vehicles. Its migration is state-preserving because the rule
changes future transactions without changing the serialized shape of an
existing campaign.

Dataset revision 6 sets the stamina cost for every job application attempt to
25, regardless of whether the application succeeds. Its migration is
state-preserving because the rule changes future transactions without changing
the serialized shape of an existing campaign.

Dataset revision 7 adds the gtr2career starting narrative, additional amateur
cars and track days, bad-luck outcomes, UK licence names, the doubled sickness
probability, and slower sponsor/progression gates. Its migration is
state-preserving because these changes affect future gameplay rules and content
without changing the serialized shape of an existing campaign.

Dataset revision 8 removes the amateur qualifier from the new vehicle names and
from the related vehicle service, championship, and event identifiers. Its
migration rewrites those persisted catalog and campaign references to their new
IDs and labels.

Dataset revision 9 adds the missing running-cost definitions for the VW Scirocco
1981 and Fiat 500 Abarth. Its migration is state-preserving because the catalog
already stores the stable service IDs; the revision makes the corresponding
cost definitions available to future transactions and UI displays.

Dataset revision 10 recalibrates the active amateur and hot-hatch race-car
running costs. Amateur cars use one shared semi-slick and racing-oil price,
with engine and gearbox rebuilds scaled to the car's value. Hot-hatch cars use
more expensive full slicks, the same racing-oil price, and Clio-Cup-like race
engine and gearbox rebuild costs. Its migration is state-preserving because the
service IDs and serialized catalog shape are unchanged.

Dataset revision 11 changes dashboard race-gear readiness so the three insurance
policies are one requirement group: owning any policy satisfies the insurance
requirement, and the missing-equipment message displays the generic label
“insurance” instead of listing policy types. Its migration is state-preserving.

Dataset revision 12 raises the base monthly living cost to £950 while preserving
the existing ownership scaling formula, and recalibrates selected job payouts,
frequency, and stamina costs. The 9-5 job pays £450/week, the 9-9 job pays
£650/week, local delivery pays £250/week with no attempt stamina cost, and small
repair service pays £200 once. Its migration is state-preserving.

Dataset revision 13 expands the annual calendar with monthly Pembrey, Castle
Combe, and Anglesey test or track-day events, and adds two amateur championships
plus a multi-class championship for the amateur and current hot-hatch vehicle
catalogues. Its migration is state-preserving because these additions do not
change the serialized campaign shape or existing stable IDs.

Dataset revision 14 removes the deprecated UK Hot Hatch Championship - National
All-Comers Series, its championship rounds, sponsor activity, and description
pages. Its migration is state-preserving; existing saved event history and
championship references remain untouched while the removed content is no longer
available in the current catalogue.

The current dataset is the baseline for future acquisitions and newly joined
content. Dataset changes should still increment `dataset_revision` and provide
a one-step migration when persisted structure or stable identities change, so
the change is visible and auditable without rewriting frozen active content.

Dataset revision 15 adds XP progression, sponsor XP requirements, and
negative-budget recovery tracking. Revision 14 saves migrate to revision 15
without changing existing player values; the debt timer fields default to
`null`. The grace period is calculated once when the balance first becomes
negative: seven days per £500 owed, capped at 28 days.

Dataset revision 16 adds dedicated description pages for the Race Gear
catalogue entries. Revision 15 saves migrate to revision 16 without changing
serialized player state or stable object IDs; the change only gives each
gear object its own explanatory HTML description.

Dataset revision 35 removes obsolete work activity entries, including
`act_freelance_writing`, and their orphaned obligation definitions from the
authoritative `gtr2career` dataset. Revision 34 saves migrate to revision 35
by removing only those deprecated entries from the embedded catalog; player
inventory, history, and other stable campaign state are preserved.

If an application reports that the 34-to-35 migration is missing, it is
running an older executable. Rebuild/reinstall the application (and rebuild
`src-tauri/target/release/rl_env` for playtests); do not edit the save's
revision number. The current migration chain contains 34-to-35 and preserves
the original save as a `.pre-migration.bak` file.

Dataset revision 17 changes the Race Gear descriptions to two-column product
pages with item images and yellow race-themed accents. Revision 16 saves
migrate to revision 17 without changing serialized player state or stable
object IDs.

Dataset revision 18 brightens the right-side explanation text on vehicle and
Race Gear description pages from `#cccccc` to `#eeeeee`. Revision 17 saves
migrate to revision 18 without changing serialized player state or stable
object IDs.

Dataset revision 25 adds a helmet requirement to every track day and amateur
race. These events still do not require a licence. Revision 24 saves migrate
to revision 25 without changing the serialized player state or stable object
IDs.

Dataset revision 19 adds the `gtr2career/disclaimer.txt` introduction content.
Revision 18 saves migrate to revision 19 without changing serialized player
state or stable object IDs.

Dataset revision 24 expands the gtr2career licence progression from National B
and National A through International C, International B, International A, and
Super Licence. The Super Licence is reward-only and cannot be purchased.
Revision 23 saves migrate to revision 24 without changing serialized player
state or stable object IDs.

Dataset revision 20 gives every gtr2career championship its own description
page and keeps every race description addressable as a separate HTML asset.
Revision 19 saves migrate to revision 20 without changing serialized player
state or stable object IDs.

Dataset revision 21 gives each gtr2career licence and insurance object its own
description page instead of sharing the generic object page. Revision 20 saves
migrate to revision 21 without changing serialized player state or stable
object IDs.

Dataset revision 22 makes licence requirements apply at the championship level
only. Individual races, including amateur races, and trackdays no longer
require a licence; joining a championship continues to require its configured
licence. Revision 21 saves migrate to revision 22 without changing serialized
player state or stable object IDs.

Revision 23 removes the licence requirement from the amateur circuit series.
Amateur races and trackdays do not require a licence, while non-amateur
championships retain their configured licence requirement. Revision 22 saves
migrate to revision 23 without changing serialized player state or stable
object IDs.

Dataset revision 26 adds manager levels with level-scaled monthly fees, UK HH200
and Formula Ford championships, trailer equipment tiers, corrected finance
activities, and the Bank Loan activity. Revision 25 saves migrate to revision
26 without changing the serialized player state or stable object IDs.

Dataset revision 27 corrects the vehicle catalog so the existing Hot Hatch 200
cars use their proper names and replaces the mistaken standalone `hh200`
vehicle with the distinct Caterham 320 definition. Revision 26 saves migrate
legacy `hh200` inventory and requirement references to `caterham_320`.

Dataset revision 28 corrects the Formula Ford specification and purchase price
to £25,000, 510 kg, and 145 BHP. Revision 27 saves migrate without changing
serialized player state or stable object IDs.

Dataset revision 29 adds the Goodwood Festival of Speed social event on 14 July,
awarding +4 paddock cred. Revision 28 saves migrate without changing
serialized player state or stable object IDs.

Dataset revision 30 gives the three trailer tiers their proper catalog pages
and blank image assets: Open Trailer, Closed Trailer, and Motorhome. Revision
29 saves migrate without changing serialized player state or stable object IDs.

Dataset revision 31 classifies the legacy Race Car Trailer as a trailer instead
of race gear, so it appears in the trailer subtab. Revision 30 saves migrate
without changing serialized player state or stable object IDs.

Dataset revision 32 updates the three trailer catalog entries to use the
dedicated `trailer_open.jpeg`, `trailer_closed.jpeg`, and
`trailer_motorhome.jpeg` assets. Revision 31 saves migrate without changing
serialized player state or stable object IDs.

Dataset revision 33 removes the obsolete Race Car Trailer object and its
vehicle prerequisite. Revision 32 saves migrate by removing obsolete
`race_trailer` inventory and catalog entries; other inventory and stable object
IDs are preserved.

Dataset revision 34 adds a typed event-completion effect that awards 19 XP when
the Formation venture succeeds. Revision 33 saves migrate without changing
serialized player state or stable IDs.

Dataset revision 36 adds shared catalogue-card pages for cars, race gear,
licences, insurance, companions, trailers, jobs, ventures, events, and
championships. Events and championships now support optional `image_path`
assets. Revision 35 saves migrate without changing serialized player state or
stable IDs.
The optional image fields default to empty for older catalog snapshots; current
overlay saves obtain them from the selected dataset. No player-state field is
renamed or reinterpreted, so save version 2 and schema version 1 are unchanged.

Dataset revision 37 adds dataset-owned planning labels, shared preparation
groups and live entry-planner slots in championship HTML. It does not rebalance
prices, payouts, prerequisites, obligations or progression levels. The 36-to-37
migration preserves the entire campaign payload except its numbered dataset
revision; loading refreshes the catalogue/content from the selected dataset.
Stable object/quest IDs, individual repayment/fault counters, memberships and
history are preserved. The serialized revision-36 fixture and a full 0-to-37
chain regression cover this step.

Resource forecasts, commitment previews and entry estimates are transient query
results, not new persisted fields. Save version 2 and schema version 1 remain
unchanged. Python playtest GUI experiment snapshots are separate diagnostic
files under ignored `rl/data/gui/`, not campaign saves.
