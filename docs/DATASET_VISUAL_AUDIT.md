# `gtr2career` visual consistency audit

## Scope

This audit covers the active `gtr2career` dataset and checks:

- missing image and HTML references;
- placeholder and generic images;
- repeated organiser and sponsor branding;
- missing object imagery;
- missing event descriptions;
- vehicle source-image and thumbnail consistency.

No dataset or code files were changed while producing this audit.

## Summary

The dataset has no missing vehicle thumbnails and almost all referenced assets
exist. The main remaining issue is visual consistency: several important
championships and events still use generic placeholders, while many sponsors and
organisers share the same image.

| Area | Finding |
|---|---:|
| Missing event asset files at audit time | 1 |
| Event rows using `event_placeholder.svg` | 36 |
| Championship rows using `championship_placeholder.svg` | 6 |
| Event rows using generic `organizer_180_motor_club.svg` | 17 |
| Objects without an image path | 19 |
| Objects using generic `object.html` | 4 |
| BTCC events without descriptions | 24 |
| Sponsors using the shared `sponsors.jpeg` logo | 15 |
| Sponsors with dedicated logo assets | 1 |
| Vehicles with missing thumbnails | 0 |

## 1. Corrected stale asset reference

The audit found that the `9-9 harder job` had a stale organiser-image
reference:

| Entity | Reference |
|---|---|
| `9_9_harder_job` | `./img/work_9_9_logo.jpeg` |

The job already had the correct active logo and thumbnail assets:

```text
./img/9_9_harder_job_logo.jpeg
./img/thumb_9_9_harder_job.jpeg
```

The CSV reference has now been changed to the existing logo path:

```text
organizer_image_path,./img/9_9_harder_job_logo.jpeg
```

This matches the `9_5_job` convention, where the organiser-image and logo-image
paths use the same employer/logo asset.

## 2. Championship placeholders

The following championships still use:

```text
./img/championship_placeholder.svg
```

- Radical SR3 Championship;
- Porsche Cup Championship;
- British GTO Championship;
- BTCC 1997;
- FIA GT Championship;
- FIA N-GT Championship.

These are important progression destinations and should receive dedicated
championship images.

The following championships already have dedicated imagery:

- Honda Civic Championship;
- Hot Hatch 200 Championship;
- Caterham Championship;
- Amateur Championship;
- Fiesta ST Cup;
- Hot Hatch 300 Championship;
- Formula Ford Championship.

## 3. Event placeholders

There are 36 event rows using:

```text
./img/event_placeholder.svg
```

They include:

- Honda and Hot Hatch enthusiast events;
- Honda and Ford sponsor activities;
- Hot Hatch sponsor activity;
- Radical championship rounds;
- Porsche Cup test days, preludes, and selected rounds;
- FIA N-GT test days, preludes, and selected rounds;
- FIA GT test days, preludes, and selected rounds.

The most visible gaps are the Porsche, N-GT, and GT events. These should use
category-specific, manufacturer-specific, circuit, or championship imagery
instead of the generic event placeholder.

## 4. Generic organiser imagery

Seventeen event rows use:

```text
./img/organizer_180_motor_club.svg
```

This affects sponsor activities, work activities, finance activities, and
generic events.

The asset is valid, but its extensive reuse makes unrelated activities appear
to have the same organiser.

There is also extensive reuse of:

```text
./img/royal_club.jpeg
./img/westuk_club.jpeg
```

These assets are valid but are shared by multiple unrelated championships and
events. Dedicated organiser or sponsor branding would improve consistency.

## 5. Sponsor logos

The sponsor table currently contains:

- 15 sponsors using the shared:

  ```text
  ./img/sponsors.jpeg
  ```

- 1 sponsor using a dedicated logo:

  ```text
  ./img/porsche_motorsport_logo.svg
  ```

The Dataset Editor now supports individual sponsor logo selection and
persistence, but most existing sponsors still use the shared fallback image.

Recommended future logo coverage includes:

- Midlands Motorsport Network;
- Roadstone Logistics;
- Greenline Insurance Services;
- Apex Dynamics Motorsport;
- Northern Star Energy;
- Crown & Field Tools;
- EuroTorque Performance;
- Meridian Mobile;
- Helix Outdoor;
- World Apex Lubricants;
- Orbit Technologies;
- Horizon Automotive Group;
- Local Repairmen Group;
- The Trackside Restaurant;
- Thy Corner Pub.

## 6. Objects without image paths

Nineteen object rows have no image path. They are primarily:

- standard and branded helmets;
- track suits;
- gloves;
- shoes;
- insurance policies;
- trophies;
- business proposal and lower-cost offer objects.

Some of these may rely on HTML or fallback rendering, but they do not have a
dedicated catalogue image. Insurance, race gear, manager-related objects, and
player-visible reward objects should receive priority.

## 7. Generic object descriptions

Four objects use the same generic HTML page:

```text
./html/object.html
```

Affected objects:

- Formula Ford Trophy;
- Trophies;
- Business Proposal;
- Lower Cost Offer.

This is acceptable for temporary internal objects, but inconsistent for
player-facing catalogue entries. They should receive dedicated descriptions or
be explicitly excluded from normal catalogue-detail presentation.

## 8. Missing event descriptions

All 24 BTCC rounds currently have no `description_html` path:

```text
btcc_1997_r01
...
btcc_1997_r24
```

BTCC event descriptions should include, where applicable:

- circuit and race format;
- eligible vehicles;
- championship context;
- preparation requirements;
- event costs;
- GTR2 instructions.

## 9. Positive findings

The audit found the following areas to be consistent:

- no vehicle with an image path is missing its thumbnail;
- no missing referenced object image was found where a path is present;
- sponsor logo paths currently reference existing files;
- the Hot Hatch 300 championship now uses the current dataset image;
- Angel.db's Hot Hatch 300 snapshot was repaired to use:
  - `./img/hot_hatch_300_championship.jpeg`;
  - `./img/hot_hatch_300_championship_organizer.jpeg`;
  - `./html/hot_hatch_300_championship.html`.

## 10. Recommended repair order

### Priority 1: Replace high-visibility placeholders

Create dedicated images for:

1. Porsche Cup Championship;
2. FIA N-GT Championship;
3. FIA GT Championship;
4. British GTO Championship;
5. BTCC 1997;
6. Radical SR3 Championship.

### Priority 2: Fix the missing file

Resolve:

```text
9_9_harder_job → ./img/work_9_9_logo.jpeg
```

### Priority 3: Improve sponsor branding

Replace the shared sponsor image with distinct logos for configured sponsor
businesses.

### Priority 4: Add championship-specific event imagery

Prioritise Porsche, N-GT, GT, and BTCC rounds with circuit, car, organiser, or
championship images.

### Priority 5: Improve generic object presentation

Add dedicated HTML and images for:

- insurance;
- helmets;
- suits;
- gloves;
- shoes;
- trophies;
- business proposal and lower-cost offer objects.

### Priority 6: Add BTCC event descriptions

Create descriptions for all 24 BTCC rounds and include GTR2 guidance where
appropriate.

## Overall conclusion

The largest remaining consistency issue is not missing technical assets across
the whole dataset. It is the concentration of generic placeholders and shared
organiser/sponsor branding in high-visibility progression content. The first
repair pass should focus on championship cards, major championship events, and
sponsor identity images.
