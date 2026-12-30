# Sponsorship programme combinations

## Status

This is a design document for the current `gtr2career` dataset and sponsor
negotiation flow. It describes sponsorship combinations that can be represented
by adapting the existing event, sponsor, manager, contract, and negotiation
systems. It is not yet a binding engine requirement and does not add sponsors
to the dataset.

The Dataset Editor now provides sponsor authoring for regular sponsors and the
Porsche factory-driver programme profile. Runtime enforcement of all programme
conditions is being added through the shared sponsor negotiation and contract
review flow; the current implementation includes feeder-result access checks,
finishing-position-to-supplied-car mapping (for example
`1:porsche_911_rsr;2-5:porsche_911_rs`), and persisted championship-end renewal
or termination thresholds.

The purpose of this document is to define reusable sponsorship patterns before
deciding which real or fictional sponsors should be added.

## 1. Design principles

The game should distinguish between two broad relationships:

1. **Commercial sponsorship**: the player negotiates an exposure package with a
   business or sponsor. Results, charisma, licence, manager support, and race
   level influence the package and acceptance chance.
2. **Sporting or manufacturer programme**: the player earns access to a team,
   car, or manufacturer pathway through results. The sporting prerequisites are
   mostly fixed; only secondary terms should be negotiable.

These relationships may be combined. For example, a player can have a
manufacturer-supplied car, a tyre/equipment deal, and a local commercial
sponsor at the same time, provided brand conflicts and contract capacity allow
it.

Every programme should describe:

- the sponsor or manufacturer identity;
- the target championship, race tier, or car family;
- how the player discovers it;
- hard prerequisites;
- soft evaluation factors;
- what is guaranteed and what is conditional;
- contract length and activation date;
- performance and conduct obligations;
- renewal, promotion, probation, or failure results;
- which terms can be negotiated.

## 2. Common programme characteristics

### Discovery method

- **Cold call**: the player approaches a sponsor directly. This is most useful
  for local businesses, equipment suppliers, and small commercial sponsors.
- **Manager proposal**: a manager introduces the player to a sponsor or team.
  Manager level should improve access and package quality, not guarantee a
  successful agreement.
- **Championship result**: a result creates an invitation or eligibility for a
  manufacturer programme.
- **Networking**: a social, enthusiast, media, or industry event creates an
  introduction.
- **Automatic renewal**: an existing contract produces a renewal offer if its
  obligations were met.

### Support components

A programme can contain any combination of:

- initial cash;
- monthly retainer;
- per-race payment;
- entry-fee coverage;
- car loan or team seat;
- maintenance or repair coverage;
- tyres, fuel, oil, or parts;
- race clothing and safety equipment;
- transport or trailer support;
- technical support;
- result bonuses;
- championship bonuses;
- testing opportunities;
- access to a higher championship or manufacturer pathway.

The existing contract model already represents many of these through initial
money, monthly payments, entry-fee coverage, maintenance, repair coverage, car,
gear, result bonus, DNF penalty, target, and expiry fields.

### Contract duration

- **Single race**: useful for appearance events, testing, or a sponsor proving
  the player is marketable.
- **Evaluation block**: usually two to four races, with renewal based on
  results.
- **Partial season**: a fixed number of rounds, often with the remainder
  unlocked by performance.
- **Full season**: support for the current championship year.
- **Multi-year ladder**: a current programme includes a possible promotion to a
  defined championship in a later year.

### Performance conditions

Conditions should be expressed in familiar terms rather than an unexplained
single probability:

- minimum finishing position in a championship;
- minimum points after a number of rounds;
- minimum number of podiums or wins;
- minimum number of completed races;
- maximum number of DNFs;
- minimum qualifying or finishing average;
- championship position at a review date;
- attendance at sponsor or media events;
- no breach of exclusivity or conduct obligations.

## 3. Sponsorship combinations

### Combination A: local commercial support

**Purpose:** Give a new driver a realistic first sponsor without requiring a
championship win.

**Typical sponsors:**

- local repair shop;
- pub or restaurant;
- local logistics company;
- small dealership;
- employer or family business.

**Characteristics:**

- discovery through cold call or networking;
- local, regional, or low national race tier;
- small initial payment and monthly support;
- no car supplied;
- little or no negotiation complexity;
- may require charisma, a local connection, or completion of a social event;
- may pay a small result bonus or cover one entry fee;
- short or one-year contract.

**Current implementation:** The existing local sponsors in `sponsors.csv`
already fit this pattern. Their current support should remain modest and their
requirements should be more about exposure and reliability than elite results.

**Recommended adaptation:** Add optional local-link and networking conditions,
but do not make a local sponsor require a manager or a championship victory.

### Combination B: club or one-make championship sponsor

**Purpose:** Support drivers who compete in a specific entry-level
championship.

**Typical sponsors:**

- Civic club or dealer network;
- Fiesta club or Ford dealer network;
- Hot Hatch club;
- championship organiser partner;
- parts shop serving the category.

**Characteristics:**

- target is one championship rather than an arbitrary race tier;
- the player must use the specified car or manufacturer family;
- equipment is more likely than a loaned car;
- payments are often per race or based on finishing position;
- result bonuses are visible and easy to understand;
- the sponsor may require participation in club or enthusiast events;
- one-year contract, normally ending with the championship season.

**Current implementation:**

- `act_sponsor_honda_civic_club`;
- `act_sponsor_ford_fiesta_club`;
- `act_sponsor_hot_hatch_club`.

These already use championship targets, loaned cars, equipment, recurring
payments, and position-based payouts.

**Recommended adaptation:** Treat these as championship-specific commercial
packages rather than generic sponsor negotiations. A player should be able to
compare packages before committing, and the result conditions should be shown
in the event detail.

### Combination C: national championship package

**Purpose:** Fund a credible driver for a complete national or high-level
one-make season.

**Typical sponsors:**

- national automotive suppliers;
- energy companies;
- tools and manufacturing companies;
- national dealer groups;
- motorsport service networks.

**Characteristics:**

- requires the appropriate licence and championship entry;
- usually requires several previous starts, podiums, or a strong feeder result;
- includes a larger initial payment and monthly retainer;
- may cover entry fees and some maintenance;
- may provide equipment and technical support;
- has a championship-position bonus;
- may include media or appearance obligations;
- full-season contract with a season-end review.

**Current implementation:** The Honda Civic National and Ford Fiesta National
sponsor activities fit this pattern.

**Recommended adaptation:** Keep these as negotiable commercial contracts, but
add explicit partial-season and renewal conditions. A national package should
not automatically become a factory programme merely because it supplies a car.

### Combination D: equipment or technical-support deal

**Purpose:** Reduce operating costs without pretending that the sponsor funds
the entire season.

**Typical sponsors:**

- helmet, suit, glove, or shoe manufacturers;
- tyre companies;
- oil and lubricant suppliers;
- brake or suspension suppliers;
- race preparation shops;
- transport and trailer companies.

**Characteristics:**

- may be discovered through a race result, networking, or an existing sponsor;
- supplies equipment, discounts, consumables, or repair coverage;
- usually pays little or no monthly cash;
- may require visible branding or exclusive use of the product;
- can be combined with a local or national cash sponsor;
- may have a minimum number of starts or a minimum championship tier;
- often renews based on attendance and exposure rather than winning.

**Current implementation:** Equipment support already appears in sponsor
activities through `sponsor_equipment_ids`, and general sponsors can provide
repair value.

**Recommended adaptation:** Make technical support a first-class package type
that can exist independently from a cash sponsor. It should not consume the
same sponsorship slot as a manufacturer programme unless the brands conflict.

### Combination E: manager-negotiated professional commercial deal

**Purpose:** Provide a route into professional racing for a driver who has
results but lacks the network to approach important sponsors.

**Typical sponsors:**

- national or continental companies;
- automotive technology companies;
- telecommunications and energy companies;
- large logistics or manufacturing groups.

**Characteristics:**

- discovered through a manager proposal;
- manager type controls which sponsor tiers are reachable;
- proposal expires after a defined period;
- package is negotiable;
- sponsor can request a target championship, car, or season scope;
- result bonus and DNF penalty are negotiable within sponsor limits;
- contract may pay enough for ordinary living and manager costs but not every
  racing expense;
- renewal depends on results and obligations.

**Current implementation:** This is the current sponsor plugin's strongest
pattern. It already supports manager access, sponsor tiers, proposal expiry,
negotiated packages, walkaway limits, and persisted contracts.

**Recommended adaptation:** Keep this as the main commercial negotiation flow.
Do not use it as the only way to model manufacturer programmes. The player
should not be able to negotiate their way past a factory programme's sporting
eligibility conditions.

### Combination F: manager-obtained evaluation seat

**Purpose:** Represent a realistic first professional opportunity when a driver
is promising but has not proved enough to receive a full season.

**Typical providers:**

- professional racing teams;
- manufacturer customer teams;
- national championship teams;
- factory development departments.

**Characteristics:**

- usually requires a manager or a strong direct result;
- lasts two to four races or one test plus one race;
- car and technical support may be supplied;
- only part of the season is guaranteed;
- player pays some uncovered costs;
- renewal depends on points, finishing rate, or team feedback;
- failure does not necessarily end the career, but closes this pathway for a
  cooldown period.

**Recommended adaptation:** Use the existing sponsor contract and deferred
activation concepts, but add an evaluation-round count and review conditions.
This is the most useful bridge between commercial sponsorship and factory
programmes.

### Combination G: manufacturer contingency programme

**Purpose:** Reward drivers who buy and race a manufacturer's car without
giving them a factory seat.

**Typical providers:**

- Porsche customer racing;
- Honda or Ford dealer networks;
- Nissan customer racing;
- BMW customer teams;
- regional one-make organisers.

**Characteristics:**

- requires the player's car to match the manufacturer or eligible car family;
- supplies prize money, parts discounts, technical advice, or maintenance;
- may pay by result or championship position;
- does not guarantee a car loan or professional seat;
- may be available to several drivers at once;
- can become a recommendation for a factory evaluation after strong results.

**Recommended adaptation:** This is an inexpensive way to add manufacturer
flavour without immediately requiring a complete factory ladder. It can reuse
existing `sponsor_payouts`, repair coverage, and equipment fields.

### Combination H: earned factory-driver programme

**Purpose:** Provide the prestigious championship-to-championship progression
described by the Porsche example.

**Typical providers:**

- Porsche Motorsport;
- Ferrari customer or factory-supported programme;
- BMW Motorsport;
- TVR factory or customer programme;
- Nissan performance programme;
- Ford, Honda, or Renault manufacturer development programmes.

**Characteristics:**

- unlocked by a defined sporting achievement;
- manufacturer or team identity is central to the offer;
- car or seat is supplied or heavily subsidised;
- terms are mostly fixed rather than freely negotiable;
- may include equipment, entry fees, maintenance, and technical support;
- includes strict performance, attendance, conduct, and brand-exclusivity
  conditions;
- normally starts the following game year;
- can be evaluation, partial-season, or full-season;
- can renew, promote, downgrade, or terminate based on results.

**Example: Porsche ladder**

```text
Porsche Cup champion in the 996
    -> Porsche 911 RSR N-GT programme
Porsche Cup 2nd-5th in the 996
    -> Porsche 911 RS N-GT programme
Winning N-GT in the Porsche 911 RSR
    -> Porsche 911 GT2 (993) FIA GT programme
```

Possible thresholds:

- Porsche Cup champion in the 996: supplies a Porsche 911 RSR for N-GT;
- Porsche Cup 2nd-5th in the 996: supplies a Porsche 911 RS for N-GT;
- Porsche Cup 6th or lower: does not qualify for the N-GT programme;
- N-GT champion in the Porsche 911 RSR: supplies a Porsche 911 GT2 (993) for
  GT;
- N-GT top three: GT test or partial-season offer;
- repeated DNFs or poor finishing average: renewal in N-GT, probation, or no
  promotion.

**Recommended adaptation:** Add a separate programme definition for the
sporting gate, feeder championship, target championship, supplied car, and
review conditions. The normal negotiation can still handle secondary terms,
but it should not determine whether the player qualifies for the programme.

#### Initial Porsche programme decision

The first Porsche factory-driver partnership should use the following specific
entry and renewal rules:

- an active manager is required;
- the player must have won a completed championship before applying;
- the previous championship victory must be at level **2 or 3**;
- level-1 championship victories do **not** unlock this Porsche programme;
- the partnership targets the Porsche Cup Championship and its Porsche Cup
  car;
- after a completed Porsche Cup season, the same partnership may be renewed for
  one additional year only when the player's final championship position is in
  the top five;
- finishing sixth or lower terminates the Porsche sponsorship at the end of the
  contract year;
- a terminated partnership may later require a new qualifying achievement or
  manager proposal before it can be offered again.

For the first version, “top five” means the player's final recorded position in
the targeted championship, not an individual race result. The rule should be
shown as a visible contract condition rather than hidden inside the negotiation
probability.

### Manager offer prioritization

Manager-arranged sponsor offers use the active or latest configured route as
their baseline. Directly connected next-step championships are ranked before the
current championship, and unrelated championships are not exposed merely because
they have a larger prize, car, or visibility value. Within each route class,
offers are ranked by how much of the target championship's estimated season cost
the package covers:

```text
coverage = support_value / season_cost
effective_coverage = coverage * max(0, 1 - manager_scope_penalty)
```

`support_value` includes the event's highest sponsor payout and the net asset
cost of its supplied car, required trailer, and sponsored equipment.
`season_cost` uses the same rounded-up model as the rest of the sponsor market:
join fee, entry fees, scheduled maintenance, net car, net trailer, net gear
package, and the living/travel reserve. Manager-adjusted coverage applies the
configured per-level penalty for offers in a manager's extended reach. Edge
priority, raw coverage, and stable event ID are deterministic tie-breakers, and
the manager keeps at most two offers. This avoids rewarding a high headline
payout or expensive car that leaves most of the target season unfunded or jumps
over the configured career route.

### Manager compensation and dashboard advice

A manager purchase is a one-time signing fee followed by a rank-scaled annual
retainer collected in monthly instalments through living costs. The current
dataset uses £5,000 / £15,000 / £30,000 signing fees and £9,000 / £18,000 /
£27,000 annual retainers for Regional / National UK / International managers.
The manager also receives a
10% commission from sponsor-funded deals. The retainer is separate from the
championship season-cost estimate.

The commission is paid by the sponsor on top of the negotiated package. It does
not reduce the player-facing sponsor budget or the player's contract cash. This
is the most straightforward model that remains realistic enough: it keeps
manager income predictable, rewards deal-making, avoids charging the player
twice, and avoids separately valuing supplied cars, trailers, and equipment for
commission.

The dashboard uses the primary configured next-step edge and the best
manager-arranged offer coverage for that target to recommend hiring or
upgrading a manager only when the configured coverage threshold is met and the
current manager scope cannot reach the target.

### Manufacturer FIA GT invitation and test ladder

Completing an FIA GT season grants manufacturer invitations regardless of final
position. The manager view lists the held invitations and suggests two matching
tests. Each test is a one-round championship gated by its invitation and uses the
manufacturer's temporary test car.

Current invitation-test programmes:

- Maserati MC12;
- Lister Storm;
- Lamborghini Murcielago R-GT;
- Saleen S7-R;
- Prodrive / Ferrari 550;
- Chrysler Viper GTS-R.

Winning the test grants that manufacturer's FIA GT seat entitlement and enables
the corresponding manager programme. Ferrari is handled separately: winning FIA
N-GT with the Ferrari 360 grants the Ferrari 575 FIA GT factory programme, with
no Ferrari 550-style test. The Prodrive/Ferrari 550 chain remains the invitation
test chain.


**Purpose:** Connect brands that share ownership or technical relationships
without pretending that every brand has a direct factory ladder.

**Examples:**

- Fiat/Alfa Romeo performance scholarship from Hot Hatch 300;
- Renault/Nissan development opportunity;
- Vauxhall/General Motors performance evaluation;
- Volkswagen Group customer-racing scholarship;
- Ford dealer or manufacturer route from Fiesta/Focus to BTCC.

**Characteristics:**

- usually requires an exceptional result rather than ordinary eligibility;
- may lead to a test, interview, or evaluation rather than an immediate seat;
- target brand may differ from the feeder brand;
- should require an additional fit condition, manager recommendation, or test;
- should be rarer than a same-brand progression;
- may be limited to a partial season.

**Important limitation:** Corporate ownership alone should not automatically
make a progression realistic. A Fiat or Alfa Romeo Hot Hatch 300 victory should
not directly guarantee a Ferrari GT seat. It could create an Italian
manufacturer scholarship, with a later Ferrari evaluation as one possible
outcome.

### Combination J: personal-brand or publicity sponsorship

**Purpose:** Let charisma, networking, media activity, and a compelling driver
profile matter without replacing sporting performance.

**Typical sponsors:**

- restaurants and hospitality companies;
- consumer brands;
- technology or mobile companies;
- local public figures or businesses;
- charities or community organisations.

**Characteristics:**

- influenced by charisma, reputation, social events, media exposure, and
  sponsor history;
- may provide cash but no car;
- can coexist with a manufacturer programme;
- may require appearance events and public commitments;
- may renew despite midfield results if exposure is strong;
- should not be sufficient by itself to unlock a factory seat.

## 4. Existing programmes, revised classification

| Current programme | Proposed combination | Main support | Main gate | Recommended change |
|---|---|---|---|---|
| Honda Civic Club | B: Club championship sponsor | Loaned Civic, gear, recurring payment, result payouts | Honda Civic Championship participation | Expose result terms and club-event obligations clearly |
| Honda Civic National | C: National championship package | Larger payment, loaned Civic, gear, result payouts | Honda Civic Championship and stronger profile | Add partial-season and renewal review |
| Ford Fiesta Club | B: Club championship sponsor | Loaned Fiesta, gear, result payouts | Fiesta ST Cup participation | Keep as club/dealer support, not factory status |
| Ford Fiesta National | C: National championship package | Larger payment, loaned Fiesta, gear, result payouts | Fiesta ST Cup and stronger results | Add Ford progression opportunity after success |
| Hot Hatch Club | B: Club championship sponsor | Loaned Hot Hatch car, gear, result payouts | Hot Hatch 200 | Allow the car/brand target to be explicit |
| FIA N-GT Manager Sponsorship | E: Professional commercial deal | Large annual payment, Porsche RS, gear | International licence and International manager | Convert from generic fixed sponsor to negotiable professional package |
| FIA GT Manager Sponsorship | E: Professional commercial deal | Very large annual payment, Viper GTS-R, gear | International licence and International manager | Keep as commercial/team route separate from factory promotion |
| Generic `sponsors.csv` rows | A/C/E: Commercial sponsors | Cash, retainer, repairs, negotiation | Tier, XP, licence, race tier, manager | Add scope and support-profile metadata gradually |
| Future Porsche programme | H: Factory-driver programme | Porsche N-GT or GT car and technical support | Porsche Cup/N-GT sporting results | Use fixed sporting eligibility plus limited term negotiation |

## 5. Suggested contract states

Commercial and factory programmes should share a broad lifecycle but use
different transition rules:

```text
available
    -> approached or proposed
    -> evaluation
    -> accepted
    -> active
    -> under review
    -> renewed / promoted / downgraded / expired / terminated
```

For a normal commercial sponsor, `approached` and `proposed` are negotiation
states. For a factory programme, `evaluation` is the important state and is
created by a sporting achievement or invitation.

The player should be able to see why a programme is unavailable, including
messages such as:

- “Requires a top-three finish in Porsche Cup.”
- “You finished 15th in BTCC; BMW requires a top-five result.”
- “This offer covers three races only. Renewal requires eight points.”
- “Ferrari requires previous Ferrari race experience for a direct factory
  application.”
- “Your current sponsor has a conflicting tyre exclusivity clause.”
- “The factory programme begins next year; no current-season seat is available.”

## 6. Result reviews and realistic failures

The player should not receive only a binary accepted/rejected result. A review
can produce:

- full-season renewal;
- promotion to a higher category;
- partial-season extension;
- test invitation;
- reduced support;
- probation contract;
- rejection with a concrete reason;
- cooldown before reapplying;
- termination for performance or conduct.

Examples:

> You were rejected for the BMW British GTO seat after finishing 15th in BTCC
> 1997. BMW requires a top-five championship result. Your manager can request a
> one-day test after your next strong result.

> Porsche supplied the 911 RS for the first three N-GT races. You scored nine
> points, so the evaluation contract has been extended through round six.

> Your Ferrari N-GT contract was not renewed. You completed the season, but
> finished outside the required top ten and recorded three avoidable DNFs.

These outcomes require a history of offers, contracts, reviews, and rejection
reasons. Until that history is added, the current event history and contract
fields can support a simpler version using active contracts and achievement
records.

## 7. Recommended order of development

To keep the concept achievable, the sponsorship system could be expanded in
this order:

1. Clarify current club, national, and manager-sponsored packages using the
   existing event and contract fields.
2. Add evaluation-duration and review conditions to support three-race and
   partial-season contracts.
3. Add manufacturer contingency and equipment-only packages using existing car,
   gear, repair, and result-payout support.
4. Add a small number of same-brand factory ladders, beginning with Porsche,
   Ferrari, BMW, TVR, Nissan, Ford, Honda, and Renault where the current roster
   supports a plausible transition.
5. Add corporate-group scholarships only where a direct brand ladder is absent.
6. Add persistent sponsor history and rejection explanations once the basic
   programme lifecycle is stable.

This order keeps the current sponsor negotiation useful while allowing earned
factory programmes to become a separate progression layer instead of forcing
all sponsorships into the same negotiation model.

## 8. Unified sponsorship and driver-development concept

The different cases should be represented by one general **sponsor
partnership** model. A partnership is an exchange:

- the player supplies sporting, marketing, technical, or customer value;
- the sponsor supplies money, a car, equipment, entry fees, technical support,
  access, or a future opportunity.

The model should not contain a hard distinction between “regular sponsor” and
“factory sponsor”. A local restaurant, a Renault dealership, Honda customer
racing, and Porsche Motorsport all use the same underlying contract concept.
They differ through configuration:

- what evidence the sponsor evaluates;
- how much support it can provide;
- what it is trying to achieve;
- what the player must do;
- how negotiable the terms are;
- how the agreement is reviewed;
- what future partnerships it can unlock.

This supports the following examples without separate mechanics:

```text
Renault Hot Hatch 300 success
    -> Renault Megane RS Hot Hatch 300 support
    -> Renault Laguna BTCC opportunity

Honda Civic Championship success
    -> Honda Civic customer support
    -> Honda Accord BTCC opportunity

Porsche Cup success
    -> Porsche 911 RS N-GT programme
    -> Porsche 911 GT2 FIA GT programme, renewal, second chance, or termination
```

## 9. Partnership definition

Each sponsor partnership should be composed of the following groups of
variables.

### 9.1 Sponsor identity and brand relationship

These fields describe who is offering support and how closely the player is
associated with the brand:

- sponsor identity and display name;
- brand or corporate group;
- logo image;
- sponsor tier and geographical reach;
- preferred race tiers;
- preferred categories or championships;
- compatible vehicle brands and car families;
- conflicting or exclusive brands;
- whether the sponsor is a business, dealer, team, manufacturer, series
  organiser, supplier, or corporate group.

The relationship can be direct or indirect. For example:

- a Renault dealer can support a Renault driver directly;
- a Renault corporate programme can support a Megane and later introduce the
  player to a Renault BTCC team;
- a group-level sponsor may support several related brands but still require a
  specific car at each stage.

### 9.2 Access and discovery

The partnership defines how the player can reach it:

- cold call;
- manager proposal;
- championship organiser introduction;
- dealership or customer event;
- result-triggered invitation;
- successful test day;
- renewal from an existing contract;
- referral from another sponsor or team.

Several access methods may coexist. A driver could cold-call a Renault dealer,
while a Renault factory development programme is only available after a
championship result and manager introduction.

### 9.3 Player evidence requirements

Sponsors should not all evaluate the same career history. Each sponsor needs an
evidence policy.

Possible evidence fields include:

- required championship win;
- required final championship position;
- minimum number of podiums;
- minimum number of wins;
- minimum number of poles;
- minimum completed races;
- maximum DNF count;
- minimum finishing average;
- minimum points total;
- required licence;
- required manager or manager level;
- required vehicle brand or car family;
- required previous relationship with the sponsor;
- required marketing or networking activity;
- required budget or operating capacity.

#### Evidence window

Every result-based requirement should state which period it examines:

- **career-wide**: all recorded results count;
- **current season**: only the current championship year counts;
- **previous season**: only the last completed season counts;
- **last two seasons**: results from the previous two years count;
- **rolling N days**: results within a configured calendar window count;
- **last N races**: only the most recent races count;
- **feeder result**: only a named championship or championship family counts;
- **contract period**: only results achieved while the current partnership was
  active count.

This is important because different sponsors have different memories.

Examples:

- A local business may care about the player's entire local reputation.
- A dealership may care mostly about the current season and local appearances.
- A manufacturer development programme may consider the last two years, with
  recent results weighted more heavily.
- A factory team selecting a GT driver may disregard an old Amateur title and
  focus on the last N-GT season.
- A renewal clause should normally evaluate the current contract period, not
  the player's entire career.

#### Evidence weighting

The evidence policy may also define weights:

- recent results weighted more heavily than old results;
- championship position more important than individual race wins;
- completed races more important than raw podium count;
- manufacturer-specific results more important than unrelated classes;
- poles and qualifying results important for a one-make or factory programme;
- marketing appearances important for consumer-facing sponsors.

The result should be explainable. The UI should be able to say:

> Porsche considered your last two seasons. Your Porsche Cup title qualified
> you, but your four recent DNFs reduced the offer to a three-race evaluation.

## 10. Sponsor support and resource limits

The sponsor should not simply have one unlimited package value. It should have
a configured support capacity and a preferred way to spend it.

### 10.1 Maximum resource capacity

The sponsor may define maximum values for:

- initial cash;
- monthly retainer;
- per-race payment;
- entry-fee coverage;
- maintenance budget;
- repair budget;
- equipment value;
- supplied car value;
- technical support value;
- number of guaranteed races;
- number of test days;
- number of customer appearances;
- maximum DNF exposure;
- total annual partnership budget.

These are sponsor limits, not necessarily the initial offer. The negotiation
may allocate the available budget between cash, a car, entry fees, equipment,
and result bonuses.

For example, a sponsor could have an annual capacity of £60,000 and prefer:

```text
Preferred package:
- £20,000 car and technical support
- £15,000 entry fees
- £10,000 maintenance
- £5,000 equipment
- £10,000 cash
```

The player could request more cash, but the sponsor would have to reduce another
benefit or reject the package.

### 10.2 Sponsor spending preference

Sponsors should define what they value, not just how much they can pay.

Possible preferences include:

- **maximum visibility**: prefers a full-season deal, strong branding,
  appearances, and high-profile events;
- **minimum cost**: prefers a cheap short evaluation and pays only for proven
  results;
- **sporting success**: prefers entry fees, technical support, and a competitive
  car over cash;
- **customer acquisition**: prefers dealer events, hospitality, and local
  appearances;
- **technical development**: prefers feedback, testing, and reliable race
  completion;
- **talent development**: accepts a high initial risk for a driver with strong
  potential;
- **risk avoidance**: provides little upfront support and pays after results;
- **brand continuity**: prefers the player to stay with the same manufacturer
  across multiple championships.

This preference affects the shape of the deal. A minimum-cost sponsor may offer:

```text
Three-race contract:
- no monthly retainer;
- entry fee for race one only;
- bonus for points;
- renewal only after a successful result.
```

A maximum-visibility sponsor may offer:

```text
Full-season contract:
- larger equipment and appearance budget;
- smaller performance bonus;
- required customer events;
- strong branding and exclusivity requirements.
```

### 10.3 Player requirements as sponsor costs

The player does not only satisfy sporting requirements. Some player obligations
consume sponsor resources or create sponsor value:

- race completion makes the support worthwhile;
- appearances consume player time and possibly stamina;
- technical reports create development value;
- using the supplied car protects the sponsor's brand and investment;
- meeting minimum results prevents wasted expenditure;
- avoiding DNFs reduces repair and reputation risk.

The negotiation should therefore display both sides:

- what the player receives;
- what the player must do;
- what the sponsor is risking;
- what causes support to increase or end.

## 11. Contract structure and outcomes

The same partnership can produce different contract outcomes depending on the
player's evidence, sponsor objectives, available budget, and negotiation.

### 11.1 Full-season contract

The sponsor supports the whole target championship year.

Typical terms:

- car or team seat for the season;
- defined equipment and maintenance support;
- entry-fee coverage;
- recurring payment;
- result bonuses;
- appearance obligations;
- season-end review.

This is appropriate for a proven champion or a strong existing partner.

### 11.2 Three-race evaluation contract

The sponsor limits risk to a small evaluation block.

Typical terms:

- two to four guaranteed races;
- supplied car or equipment;
- limited entry-fee coverage;
- no or small monthly payment;
- renewal based on points, finishing position, or race completion;
- no automatic full-season commitment.

This is appropriate when the player has a qualifying achievement but limited
recent evidence, or when the sponsor has a minimum-cost preference.

### 11.3 Partial-season contract

The sponsor supports only part of the season.

Possible structures:

- first three races guaranteed and the rest conditional;
- second half of the season unlocked by early results;
- support for only high-visibility rounds;
- support for only the rounds remaining when the player joins late;
- a fixed number of races selected by the sponsor.

### 11.4 Conditional extension

The agreement automatically extends if a condition is met.

Examples:

- score eight points in the evaluation block;
- finish at least one race in the top five;
- remain in the championship top ten after round four;
- complete all contracted races;
- attend all required sponsor appearances.

### 11.5 Renegotiation

The contract may allow a review rather than an automatic extension.

Possible outcomes:

- better payment after outperforming expectations;
- greater entry-fee or maintenance coverage;
- more guaranteed races;
- a move from evaluation to full-season support;
- reduced support after weak results;
- unchanged terms;
- sponsor refusal to continue.

Renegotiation should consider the original contract, so a player cannot simply
erase poor performance by opening a new cold call.

### 11.6 Chained progression

A partnership may define one or more future offers.

Example:

```text
Porsche Cup partnership
    if champion        -> Porsche 911 RS N-GT offer
    if top five        -> Porsche Cup renewal or N-GT test
    if midfield        -> review or reduced Porsche Cup deal
    if poor result     -> termination
```

The next offer should still be evaluated rather than silently granted. Porsche
may decide that the player is:

- promoted;
- renewed in the same class;
- offered another evaluation;
- moved to a customer team;
- rejected;
- terminated from the development pathway.

### 11.7 Second chance

A sponsor may offer one more opportunity after a failed contract:

- one test day;
- a three-race customer-team deal;
- a lower-support renewal;
- a chance to qualify again through another feeder championship.

The second chance should have a cooldown and should not be repeatable forever.

### 11.8 Termination or firing

Termination can happen because of:

- final result below the contract threshold;
- too many DNFs;
- failure to attend required races;
- failure to attend appearances;
- contract breach or conflicting sponsor;
- excessive damage or avoidable costs;
- player refusal of the supplied car or obligations;
- sponsor budget or programme closure.

The player should receive the reason and the consequences:

- car returned;
- equipment returned or retained;
- unpaid future payments cancelled;
- DNF or repayment consequences;
- reapplication cooldown;
- reputation impact;
- alternative sponsor or team routes.

## 12. Applying the model to the feeder examples

### Renault Hot Hatch 300 to Renault BTCC

#### Renault Hot Hatch 300 feeder support

Player evidence:

- win or top-three result in a lower or same-level championship;
- Renault vehicle experience preferred;
- current or previous two-season evidence depending on sponsor profile;
- active manager optional for a dealership, required for a manufacturer
  development offer.

Sponsor support:

- Renault Megane RS loan or discount;
- entry fees for three races or the full season;
- maintenance and technical support;
- dealer appearances;
- small monthly payment;
- result bonuses.

Possible outcomes:

- three-race evaluation;
- full Hot Hatch 300 season;
- renewal if top five;
- BTCC Renault Laguna evaluation after championship success;
- return to customer/dealer support after a weak season.

#### Renault BTCC progression

The BTCC offer should evaluate:

- Hot Hatch 300 final position;
- Renault-specific results;
- last two years rather than the whole career;
- completed-race percentage;
- manager recommendation;
- ability to meet BTCC operating costs.

The offer could be:

- one BTCC test;
- three-race Laguna evaluation;
- partial-season seat;
- full-season Renault Laguna programme.

### Honda Civic to Honda Accord BTCC

Honda can use the same model with different parameters:

- Civic Championship win required for the strongest offer;
- Civic results from the last two years weighted heavily;
- Honda vehicle relationship required or preferred;
- manager required for a BTCC seat;
- customer appearances and technical feedback required;
- minimum completed races more important than raw win count.

Honda might prefer reliability and customer engagement over maximum visibility,
so it could offer a stable full-season support package with moderate cash,
equipment, and entry coverage rather than a very large performance bonus.

### Porsche Cup to N-GT and GT

Porsche can use a stricter chained programme:

```text
Entry:
- active manager;
- previous level 2 or 3 championship win;
- International C licence;
- Porsche Cup target and Porsche Cup 996 support.

Porsche Cup review:
- top five: renew the same deal for another year;
- champion in the 996: unlock the N-GT programme with a supplied Porsche 911
  RSR;
- second to fifth in the 996: unlock the N-GT programme with a supplied Porsche
  911 RS;
- sixth or lower: terminate the current sponsorship;
- selected poor but promising result: one second-chance test or customer offer.

N-GT review:
- champion in the Porsche 911 RSR: unlock the GT programme with a supplied
  Porsche 911 GT2 (993);
- top three: GT test or partial-season offer;
- top five: N-GT renewal;
- lower than top five: termination, customer-team route, or second chance.
```

Porsche's sponsor objective would combine:

- maximum visibility;
- talent development;
- customer racing success;
- technical feedback;
- brand representation.

It can therefore provide more non-cash support than a local commercial sponsor,
while still requiring stricter performance and marketing obligations.

## 13. Implementation difficulty

The following ratings assume the current repository structure: CSV datasets,
Rust host logic, persisted `SponsorContract` records, and the Python sponsor
negotiation plugin.

### Low difficulty

These can mostly reuse existing fields and flows:

- sponsor logo paths and editor upload;
- sponsor search and tier filters;
- manager-required flag;
- target championship and target car fields;
- fixed initial/monthly/repair/entry-fee support;
- three-race or championship scope using current contract expiry;
- result bonuses and DNF penalties;
- accessible/inaccessible sponsor display;
- sponsor-specific descriptions and negotiation messages;
- same-deal renewal based on one final championship position.

The current editor, `sponsors.csv`, sponsor events, and `SponsorContract` already
cover much of this. The main work is validation and user-facing messaging.

### Medium difficulty

These require new generic fields and host/plugin coordination:

- previous championship-win requirement;
- maximum feeder championship level;
- target manufacturer or car-family matching;
- manager proposal filtering using sponsor conditions;
- current-season versus previous-season evidence;
- last-two-years evidence windows;
- last-N-races and completed-race calculations;
- separate evaluation period and review date;
- conditional extension after a number of races;
- three-race contracts that automatically become reviewable;
- different sponsor spending preferences;
- sponsor maximum resource budgets;
- fixed versus negotiable package components;
- conditional access to the Porsche sponsor from the manager screen.

The existing `achievement_history`, event history, manager offer list, and
contract lifecycle provide useful foundations. However, the plugin currently
receives aggregate career statistics rather than a complete, sponsor-specific
evidence report. The host would need to calculate and pass a structured sponsor
profile or validate the conditions before starting the negotiation.

### High difficulty

These require persistence and lifecycle changes beyond the current contract
fields:

- weighted evidence across different time windows;
- multiple review stages within one contract;
- automatic promotion, renewal, downgrade, second chance, or firing chains;
- sponsor history with rejected offers and reasons;
- contract-specific performance snapshots;
- sponsor budget allocation between cash, car, entry fees, maintenance, and
  equipment;
- dynamic renegotiation after an evaluation block;
- conflicting sponsor and brand exclusivity rules;
- future offers that remain available only once and expire independently;
- partial-season contracts with per-round guaranteed support;
- multiple simultaneous partnerships with separate obligations;
- sponsor programme state surviving save/load and dataset revisions.

These features need new persisted structures, migrations, serialized fixtures,
and regression tests. They should not be implemented as special Porsche
branches. A generic offer/contract/review model should be introduced first.

### Recommended implementation sequence

1. Keep one sponsor model and finish the editor fields, logo support, target
   championship/car fields, and manager/feeder-win conditions.
2. Add generic evidence-window evaluation, beginning with career-wide,
   current-season, previous-season, and last-two-seasons modes.
3. Add a generic evaluation contract with a fixed number of guaranteed races and
   a single review condition.
4. Add sponsor resource caps and spending preferences to the negotiation
   package calculation.
5. Add renewal, promotion, second-chance, and termination outcomes as generic
   contract review results.
6. Add chained offers, beginning with the Porsche Cup → N-GT path and then
   reusing the same configuration for Renault, Honda, BMW, TVR, and Nissan.
7. Add richer history, weighted evidence, exclusivity, and simultaneous deals
   only after the simpler lifecycle is stable.

This gives the player understandable short-term sponsorships while allowing a
manufacturer or dealership to invest progressively in a driver without
introducing a separate factory-driver engine.
