# Test-day sponsorship implementation

## Purpose

A test day can act as an evaluation gate between a progression opportunity and a
sponsorship negotiation:

```text
Progression edge -> test day -> result evaluation -> sponsor negotiation -> contract
```

This prevents a player from receiving an unrealistic high-level sponsor offer
simply because they have enough XP, money, or manager access.

## Existing foundation

The current dataset already contains championship test days and prelude events.
They can use the existing event eligibility, car selection, rental support,
result entry, result history, progression edges, and sponsor negotiation flow.
Test days can remain non-scoring championship events while still producing a
result that a sponsor evaluates.

## Sponsorship models

### Test first, sponsor afterward

The player enters and completes the test day before the sponsor becomes
available. This is the recommended first implementation because it avoids
circular funding: the player supplies or rents the test vehicle and pays the
test-day cost before receiving the full sponsor package.

### Provisional sponsor test contract

The sponsor funds only the evaluation event:

- one test-day car;
- test-day entry fee;
- basic technical support;
- no regular salary;
- no full-season commitment.

Possible results:

```text
Successful test -> full sponsorship negotiation
Weak test       -> smaller or shorter evaluation offer
Failed test     -> provisional contract ends
Abandoned test  -> sponsor withdraws
```

This is appropriate when the player cannot reasonably own the target car before
the evaluation.

### Conditional sponsorship agreement

The player negotiates a provisional agreement first. The sponsor pays for the
test, but full benefits activate only if the player passes.

```text
Provisional agreement -> test completed -> accepted result -> active contract
                                      -> failed result   -> expired contract
```

## Suggested states

```text
eligible -> test_required -> test_offered -> test_accepted -> test_completed
          -> sponsor_review -> negotiation_available -> accepted -> active
```

Failure states include `test_failed`, `test_abandoned`, `offer_expired`,
`sponsor_rejected`, and `cooldown_active`.

The existing sponsor contract already supports signing, activation, expiry, car
support, entry-fee coverage, payments, and equipment. New provisional and review
fields would be needed for the complete lifecycle.

## Test success conditions

A test does not always need to require a win. The progression edge or sponsor
programme can configure:

- complete the test;
- avoid a DNF;
- finish in the top ten;
- finish in the top five;
- achieve a minimum qualifying position;
- score minimum points;
- provide a valid imported result;
- meet a manufacturer-specific target.

Examples:

```text
Dealership programme: complete the test day.
National sponsor: finish in the top ten.
Factory programme: finish in the top five or achieve a podium.
Porsche N-GT: complete two of three races and score eight points.
```

## Data ownership

The test requirement belongs to a progression edge, not to a Porsche-specific
branch in the sponsor plugin.

Example:

```csv
id,source_id,target_id,edge_type,test_event_id,test_required,test_minimum_position,reason
porsche_to_ngt,porsche_cup_championship,fia_n_gt_championship,brand,porsche_cup_championship_test_day,true,10,Complete the Porsche evaluation
```

The progression system decides whether negotiation may begin. The plugin
continues to negotiate the package: payment, salary, maintenance, entry fees,
gear, result bonus, and DNF penalty.

## Porsche example

### Eligibility

The player needs:

- an active manager;
- a qualifying lower or same-level championship win;
- the required licence;
- no conflicting manufacturer contract.

### Test day

The manager presents a Porsche Cup evaluation opportunity. The player may
receive a Porsche Cup test car, entry support, and basic equipment, but no
regular salary yet.

### Result outcomes

```text
Pass:        Porsche negotiates a Porsche Cup programme.
Strong pass: Porsche offers a stronger package.
Weak pass:   Porsche offers a three-race evaluation.
Fail:        Porsche declines this season and applies a cooldown.
```

### Full negotiation

Only after the test result is accepted does normal negotiation begin:

```text
sponsor  = Porsche Motorsport
target   = Porsche Cup Championship
car      = Porsche Cup 996
programme = Porsche development
```

## Implementation difficulty

| Feature | Difficulty | Reason |
|---|---|---|
| Existing test day as a prerequisite | Low/medium | Existing events and event history already exist |
| Hide negotiation until test completion | Medium | Sponsor access must inspect result history |
| Minimum test result | Medium | Host must inspect recorded position/result |
| Test-required manager message | Medium | Manager offers need blocked/pending explanations |
| Sponsor-provided test car | Medium | Existing rental and loaned-car logic can be reused |
| Provisional contract | Medium/high | Needs provisional state and review outcome |
| Provisional-to-full transition | High | Needs lifecycle persistence and transitions |
| Multiple evaluation races | High | Needs counters, thresholds, and migration |
| Promotion/rejection/second-chance chains | High | Needs generic persisted programme history |

## Recommended first implementation

Start with:

```text
progression edge
    + optional test event
    + optional minimum result
    + sponsor blocked until test passes
```

The first implementation should identify the edge, show **Test required**, let
the player enter the existing test event, record the result normally, evaluate
the threshold, and unlock sponsor negotiation after a passing result.

## Responsibility boundaries

```text
Progression edge:
Can this player reasonably attempt the next route?

Test event:
Can this player demonstrate enough ability?

Sponsor negotiation:
What support package will the sponsor provide?

Sponsor contract:
What must the player do after signing?
```

Keeping these responsibilities separate allows Porsche, Renault, Honda, BMW,
and future expansion championships to reuse the same test-and-sponsorship
system.
