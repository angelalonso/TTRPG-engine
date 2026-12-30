# Progression implementation concept

## Purpose

Progression should become the central career spine of the game. Championships,
sponsors, managers, cars, Career Goals, and future expansion packs should all
use the same progression relationships rather than implementing separate
notions of career advancement.

The general model is:

```text
Current player state
    + Championship progression steps
    + Dataset-defined progression edges
    + Requirements and readiness
    + Results and recent form
    -> Career Goals, manager promises, and sponsor access
```

The system must remain flexible. Progression edges describe sensible routes,
but they must not create one mandatory ladder.

## 1. Progression nodes

A progression node represents a meaningful championship opportunity. It can
reference:

- races;
- eligible cars;
- licences;
- entry and joining costs;
- calendar and usable season window;
- rewards;
- equipment and transport requirements;
- progression step;
- manufacturer, discipline, and route-family tags.

Examples include:

```text
Hot Hatch 200
Hot Hatch 300
BTCC
Porsche Cup
FIA N-GT
FIA GT
```

## 2. Progression edges

An edge describes how a player may move between two nodes:

```text
Hot Hatch 300 -> Caterham
Hot Hatch 300 -> Radical
Hot Hatch 300 -> BTCC
Porsche Cup -> FIA N-GT
FIA N-GT -> FIA GT
```

Edges should define:

- source championship;
- target championship;
- relationship type;
- minimum final position;
- whether a win is required;
- evidence window;
- manager requirement or level;
- target car family;
- target sponsor tier;
- evaluation duration;
- renewal threshold;
- fallback route after failure;
- priority;
- player-facing explanation.

The current dataset stores these relationships in:

```text
gtr2career/progression_edges.csv
```

The Dataset Editor provides a visual map and relationship authoring. Changes
are first written to `progression_edges_draft.csv` and only replace the active
`progression_edges.csv` after explicit application.

## 3. Shared progression evaluator

The engine should expose one generic evaluator, conceptually:

```text
evaluate_progression_edge(player, source, target, edge)
```

It should return a structured result such as:

- `available`;
- `blocked`;
- `preparation`;
- `stretch`;
- `failed`;
- `retry`.

It should also return explanations:

```text
Available:
You finished 2nd in Hot Hatch 200 and can apply for Hot Hatch 300 support.

Preparation:
You qualify for Caterham, but still need an open trailer and £4,000 runway.

Blocked:
BTCC requires a top-three result in Hot Hatch 300 and a professional funding path.

Recovery:
You missed the BTCC result threshold. You can retry Hot Hatch 300 or move to Radical.
```

The same evaluator should be used by:

- Career Goals;
- manager-arranged sponsor offers;
- factory-driver programmes;
- championship planning;
- sponsor contract reviews;
- future AI/RL observations.

## 4. Manager promises

The manager should not simply produce random high-value sponsor offers. The
manager should explain a route plan.

### Current position

```text
Current route:
Hot Hatch 300

Status:
In progress

Current performance:
6th in championship
4 races completed
2 podiums
```

### Next promise

```text
Your manager believes you can reach:
BTCC Renault Laguna programme

Requirement:
Finish Hot Hatch 300 in the top five

Potential sponsor:
Renault development partner

Expected support:
- three-race BTCC evaluation;
- car/team support;
- partial entry-fee coverage;
- renewal based on results.
```

### Alternative and recovery routes

```text
Caterham Championship
Requires:
- level-2 licence;
- suitable car or sponsor;
- £3,000 preparation runway.

If Hot Hatch 300 goes badly:
- retry Hot Hatch 300;
- move to Formula Ford;
- accept a lower-cost privateer route;
- return to Amateur/self-funded racing.
```

The manager should tell the player what is possible, what is conditional, and
what happens after failure.

## 5. Sponsor matching through progression

A sponsor should be matched to a specific progression opportunity, not only to
total XP or overall racing tier.

For example:

```text
Player:
Won Hot Hatch 200

Progression edge:
Hot Hatch 200 -> Hot Hatch 300

Sponsor:
Regional Motorsport Network

Sponsor interest:
regional/national
support budget: £12,000
evaluation races: 3
minimum result: top 10
```

The sponsor understands that a Hot Hatch 200 winner is valuable to Hot Hatch
300 viewers, even if the player has not yet raced in the higher category.

The sponsor interest calculation can combine:

```text
recent results
+ feeder championship success
+ brand match
+ progression-edge priority
+ audience reach
+ manager access
+ current form
```

## 6. Progression-linked contracts

A sponsor contract can be attached to a progression edge:

```text
source:
hot_hatch_200_championship

target:
hot_hatch_300_championship

contract:
evaluation_races = 3
minimum_result = top_10
renewal_result = top_5
failure_result = retry_or_terminate
```

The lifecycle can be:

```text
Offer
  -> evaluation
  -> extended evaluation
  -> full-season contract
  -> promotion
  -> renewal
  -> downgrade
  -> termination
```

### Porsche example

```text
Porsche Cup champion
    -> Porsche 911 RS N-GT evaluation
```

Initial terms may include:

- Porsche 911 RS supplied;
- gear and technical support;
- limited entry-fee coverage;
- result bonus;
- three-race evaluation period.

At the end of N-GT:

- champion: Porsche GT promotion;
- top three: GT test or partial-season offer;
- top five: N-GT renewal;
- below top five: termination, customer-team route, or second chance.

## 7. Failure and recovery

### Mild failure

```text
You finished 6th instead of the required top five.
```

Possible outcomes:

- retry the same championship;
- reduced sponsor offer;
- lateral route;
- lower-risk evaluation contract.

### Serious failure

```text
You finished last and exceeded the sponsor's DNF limit.
```

Possible outcomes:

- sponsor termination;
- return of loaned car;
- manager cooldown;
- privateer/self-funded route;
- Amateur or lower-category retry;
- cheaper progression path.

### No viable sponsor route

```text
Your current results do not qualify for any active sponsor programme.
```

The game should explain that the player must fund the next attempt personally
or return to a lower category.

## 8. Career Goals presentation

Career Goals should display roles rather than three undifferentiated
championships:

### Current objective

```text
Win Hot Hatch 300
```

### Next sponsor route

```text
BTCC Renault development programme
Requires a top-five Hot Hatch 300 result
```

### Alternative route

```text
Caterham Championship
A lower-risk development route available now
```

Career Goals are recommendations, not terminal conditions. The player may
ignore them and follow another valid progression edge.

## 9. Proposed data additions

Progression edges may use fields such as:

```csv
id,source_id,target_id,edge_type,minimum_position,requires_win,evidence_window,required_manager_level,required_tags,target_car_family,sponsor_tier,evaluation_races,renewal_position,failure_route_id,reason
```

Sponsors may reference a progression edge or target championship:

```csv
progression_edge_id,target_championship_id
```

Manager promises should eventually be persisted because they are campaign
commitments rather than temporary UI suggestions:

```csv
promise_id,edge_id,manager_id,offered_day,expires_day,status,minimum_result,fallback_route_id
```

## 10. Implementation order

### Stage 1: Central evaluator

Create one evaluator for:

- current route;
- target route;
- result requirements;
- progression distance;
- explicit edge;
- basic readiness;
- explanation.

Use it first in Career Goals.

### Stage 2: Manager offers

Replace payout-only manager offers with progression-compatible sponsor
candidates. Keep payout and car value as ranking factors, but only after
progression relevance.

### Stage 3: Sponsor contracts

Attach sponsor offers to progression edges and add:

- evaluation races;
- minimum result;
- renewal result;
- failure outcome;
- fallback route.

### Stage 4: Manager promises

Make managers show:

- next route;
- expected sponsor;
- required result;
- alternative route;
- recovery plan;
- offer expiry.

### Stage 5: Expansion integration

Allow expansion packs to add:

- new progression nodes;
- progression edges;
- sponsors for those edges;
- manager promises;
- fallback routes.

The result is a system where progression defines the career, sponsors finance
the next step, and managers explain which opportunities are realistic without
creating a separate fixed ladder for every manufacturer or dataset.
