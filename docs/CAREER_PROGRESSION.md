# Flexible career progression and Career Goals

## Purpose

Career Goals should recommend the player's next meaningful step, not simply
display every championship with a higher prize or level. The system must work
with the current `gtr2career` roster and with future expansion packs that add
new championships, cars, teams, or manufacturer pathways.

The progression model should answer three separate questions:

1. **What is the player doing now?**
2. **What is the most sensible immediate objective?**
3. **What can the player aim for after that objective?**

The answers must use campaign state, results, readiness, and dataset-defined
progression relationships.

## Current Career Goals problem

The current implementation uses the most recently joined championship, or the
most recent championship event when no membership exists, as a baseline. It
then shows any championship whose:

- level is higher;
- first-place prize is higher; or
- paddock-credibility reward is higher.

The candidates are sorted toward the highest values and the first three are
shown.

This causes several problems:

- a player who is currently in Hot Hatch 300 may be shown FIA GT goals before
  finishing Hot Hatch 300;
- a player who failed to win Hot Hatch 200 may be pushed toward a distant
  championship instead of being offered a retry;
- car, licence, budget, trailer, manager, calendar, and sponsor requirements are
  not used to determine whether the goal is a sensible next step;
- expansion championships with high prizes can dominate the list even when
  there is no progression relationship to the player's current path;
- an active championship and a completed championship are treated too similarly.

## Current roster progression table

The current dataset has useful broad tiers, but the tiers alone should not be
treated as a fixed linear ladder.

| Broad stage | Current championships | Typical role |
|---|---|---|
| Entry | Amateur, Honda Civic, Hot Hatch 200, Fiesta ST Cup | First complete championship and basic results |
| Development | Formula Ford, Caterham, Radical SR3, Hot Hatch 300 | Build speed, technical experience, or manufacturer identity |
| Professional touring/sports | BTCC 1997, Porsche Cup, British GTO | Professional seats and strong brand/team routes |
| Professional GT development | FIA N-GT | Porsche, Ferrari, TVR, and Nissan progression |
| Top GT | FIA GT | Endgame or major factory/team programme |

The `level` field is useful as a broad comparison, but it does not determine a
complete progression by itself. For example:

- Hot Hatch 300 can lead to Formula Ford, Caterham, Radical, BTCC, or a
  manufacturer-specific opportunity depending on the player's car and results;
- Porsche Cup naturally leads to Porsche N-GT, but not every level-3
  championship should lead to Porsche;
- a Honda Civic result should make Honda Accord BTCC more relevant than an
  unrelated high-prize GT championship;
- a driver who failed in Hot Hatch 200 may sensibly retry it or move sideways
  into Formula Ford rather than jump directly to GT racing.

## State table: current examples and sensible next goals

### Example 1: Angel.db

| State | Interpretation | Immediate goal | Next reasonable goals | Stretch goals | Avoid showing now |
|---|---|---|---|---|---|
| XP 265; Hot Hatch 200 won; Hot Hatch 300 currently active; International C and National A licences; no manager persisted | The player has progressed into the current level-2 championship and should complete the active commitment before being pushed upward | **Win or complete Hot Hatch 300**, with readiness and budget guidance | After a successful Hot Hatch 300 season: Formula Ford, Caterham, or Radical; Renault-specific support may point toward BTCC Renault | BTCC after the player has the budget, motorhome, service runway, and a suitable professional sponsor/team route | FIA N-GT, FIA GT, and unrelated high-prize championships before the current season is resolved |

The player should not receive three distant “career goals” while Hot Hatch 300
is still active. The first card should be the active championship objective.

If Hot Hatch 300 is won, the next display can become:

1. **Immediate next step:** choose a feasible level-2 development route:
   Formula Ford, Caterham, or Radical;
2. **Brand route:** Renault Megane support or a Renault BTCC preparation path
   if the player has the Renault connection and professional requirements;
3. **Stretch route:** BTCC, if the licence, car, motorhome, budget, and season
   window are ready.

### Example 2: XP 200, Hot Hatch 200 not won

| State | Interpretation | Immediate goal | Alternative goal | Later goals | Avoid showing now |
|---|---|---|---|---|---|
| XP 200; Hot Hatch 200 completed but not won; no stronger completed result | The player has two valid directions: improve the current result or move into a nearby development category | **Win Hot Hatch 200** or improve the final result through a retry | **Formula Ford**, if the player has the National B licence, car, equipment, and budget | Caterham, Radical, or Hot Hatch 300 after a qualifying result or suitable readiness | Porsche Cup, N-GT, GT, and goals selected only because they have larger prizes |

The system should show the retry and Formula Ford as parallel options, not imply
that only one is legally correct.

### Example 3: championship won, no active membership

| State | Immediate goal | Follow-up goals |
|---|---|---|
| Level-1 championship won | Enter or prepare for a level-2 route | Formula Ford, Caterham, Radical, or Hot Hatch 300 depending on prerequisites |
| Level-2 championship won | Enter or prepare for a level-3 route | BTCC, Porsche Cup, or British GTO depending on brand, car, licence, and budget |
| Level-3 championship won | Choose a professional specialization | N-GT, manufacturer development, or a stronger level-3 renewal |
| N-GT championship won | Apply for top-level development | FIA GT, factory promotion, or a second N-GT season with improved terms |

### Example 4: active championship with poor results

| State | Immediate goal | Secondary option | What should not happen |
|---|---|---|---|
| Active championship, currently outside the target position | Finish the season, recover readiness, or satisfy the remaining contract | Retry the same championship or move to a cheaper adjacent route after completion | Automatically recommend a much higher championship because its prize is larger |
| Active championship with repeated DNFs | Complete enough races to evaluate the season | Seek technical support, maintenance, or a lower-risk customer programme | Treat the player as ready for promotion solely because of one earlier win |

## Proposed flexible progression model

### 1. Championship nodes

Every championship remains a generic dataset-defined node with existing fields
such as:

- stable ID and name;
- level;
- required licence;
- eligible cars;
- entry and join costs;
- calendar;
- prizes;
- events and scoring.

Optional progression metadata should be added for recommendations, not for
basic eligibility:

- progression family, such as `hot_hatch`, `single_seater`, `touring`,
  `porsche`, `renault`, or `gt`;
- discipline tags;
- manufacturer or brand tags;
- feeder and destination relationships;
- recommended level range;
- recommended result threshold;
- whether the relationship is a retry, lateral move, promotion, or stretch
  route.

### 2. Explicit progression edges

Expansion packs should be able to add explicit relationships without changing
engine code. A separate dataset table could contain rows such as:

```text
source_id,target_id,edge_type,minimum_position,priority,reason,car_used
hot_hatch_300_championship,formula_ford_championship,lateral,10,50,Build single-seater experience,
hot_hatch_300_championship,caterham_championship,promotion,5,70,Move into lightweight sports cars,hot_hatch_300_vw_golf_gti
hot_hatch_300_championship,radical_championship,promotion,5,70,Move into prototype development,
hot_hatch_300_championship,btcc_1997,stretch,3,40,Professional touring-car route,
porsche_cup_championship,fia_n_gt_championship,promotion,1,100,Porsche N-GT development route,porsche_996_cup
```

The table should not replace normal requirements. It explains why a candidate
is recommended; the existing eligibility system still decides whether it can
be joined.

An edge can be:

- **retry**: improve or win the current championship;
- **lateral**: change discipline at a similar stage;
- **promotion**: move to a higher development stage;
- **brand**: follow the same manufacturer or vehicle family;
- **stretch**: a possible but demanding next step;
- **fallback**: a lower-cost or lower-risk route after failure.

### 3. Result state

The recommendation engine should classify the player's relationship with the
current or latest championship:

- active and not started;
- active and in progress;
- completed and won;
- completed with a podium;
- completed in a qualifying position;
- completed outside the target position;
- abandoned or failed;
- historically won but currently inactive.

The result state controls the order of goals.

For example:

- active championship → finish the current championship first;
- win → promote or specialize;
- top-three → promotion, renewal, or evaluation;
- midfield result → retry, lateral route, or lower-risk route;
- failed season → explain the failure and provide a recovery option.

### 4. Readiness filter

Before a championship becomes an immediate goal, the system should check:

- licence;
- eligible car or realistic rental option;
- equipment;
- insurance;
- trailer or motorhome;
- projected entry and preparation budget;
- service and repair runway;
- calendar window;
- manager requirement;
- sponsor or team requirement;
- whether the player can join early enough to use the championship calendar.

Goals that fail readiness should still be visible as **Preparation goals**, but
not ranked as the immediate next action.

### 5. Goal categories

Instead of showing three indistinguishable championships, Career Goals should
show up to three roles:

1. **Current objective**
   - finish, win, or recover the active championship;
2. **Next feasible route**
   - the highest-priority explicit progression edge that is currently joinable
     or nearly ready;
3. **Alternative or stretch route**
   - a lateral, brand, or more demanding route with a clear missing-readiness
     explanation.

Example for Angel while HH300 is active:

```text
Current objective:
  Win Hot Hatch 300 Championship

Next feasible route:
  Caterham Championship
  or Formula Ford, depending on budget and car readiness

Alternative/stretch route:
  BTCC 1997
  Requires professional funding, motorhome, and a ready BTCC car
```

### 6. Expansion-pack behavior

Expansion packs should be able to add:

- new championship nodes;
- new car and manufacturer tags;
- new progression edges;
- new sponsor or team routes;
- new result thresholds;
- new fallback and lateral routes.

If no explicit edge exists, the engine can use a conservative fallback:

- offer retries for the current or latest championship;
- consider championships one level higher;
- require at least one matching progression family or compatible car tag;
- rank by readiness and cost before prize value;
- never jump more than one level as an immediate goal unless the dataset marks
  the edge as a direct promotion.

This allows a new expansion championship to participate without forcing every
dataset to use the same fixed ladder.

## Proposed ranking algorithm

Candidate goals should be ranked in this order:

1. active-championship completion or recovery;
2. explicit retry edge after a non-winning result;
3. explicit promotion edge after a qualifying result;
4. explicit brand/manufacturer edge;
5. currently joinable lateral route;
6. nearly-ready preparation route;
7. stretch route;
8. generic fallback candidate.

Within each group, rank by:

- readiness;
- progression-edge priority;
- result fit;
- distance from current level;
- compatible car/brand history;
- budget feasibility;
- calendar usefulness;
- prize and career value.

Prize money should be a late tie-breaker, not the primary definition of a
career goal.

## Recommended implementation stages

### Stage 1: Correct current UI behavior

- Keep the active championship as the baseline while it is in progress;
- show retry/win goals after a non-winning championship;
- stop sorting solely by highest level and prize;
- include readiness explanations.

### Stage 2: Add generic recommendation data

- add progression family and edge tables;
- support expansion-defined edges;
- expose edge reasons to the GUI;
- preserve existing saves because recommendation data is derived.

### Stage 3: Add richer result states

- distinguish win, podium, completed, failed, abandoned, and active states;
- keep the latest championship result separate from later one-off events;
- add result-window and recent-form summaries.

### Stage 4: Add planning-aware ranking

- use the existing quest entry plan and budget forecast;
- classify goals as ready, preparation, or stretch;
- show the first blocker instead of only “prepare”.

This approach fits the current roster, produces sensible Angel goals, and lets
future packs define new career routes without requiring a fixed engine ladder.
