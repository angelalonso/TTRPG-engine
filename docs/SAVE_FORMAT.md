# Save format and compatibility

The current `gtr2career` dataset revision is **2**. Revision 2 replaces the
five numeric manager levels with three manager types: Regional, National UK and
International. Existing manager inventory entries migrate to the closest new
type, and duplicate managers of the same type collapse to the highest old level.

Saves from legacy revision 0 are adopted by revision 1 and then migrated to
revision 2. Saves created before the baseline reset must be converted once with:

```sh
python3 tools/convert_save_to_dataset_baseline.py gtr2career
```

The converter rewrites only the stored `dataset_revision_number` to 1 and
preserves the original database as `<name>.pre-baseline-reset.bak`. It does not
change schema versions, campaign state, inventory, history, or add-on data.
The loader also recognizes the configured historical baseline-reset range and
adopts matching saves automatically after verifying the dataset family. Future
revision numbers outside that explicit range remain rejected as unsupported.

The current serialized format is save version **3**, schema version **11**.
Version 3 adds dataset-family identity, captured purchase price, and targeted
definition snapshots. Schema version 8 adds the persisted `dataset_addons`
collection. Pre-v8 saves migrate with an empty add-on set. Schema version 9
adds persisted sponsor evaluation and renewal-review fields to sponsor
contracts; older contracts migrate with no evaluation or renewal threshold.
Schema version 10 adds repeat counts to championship achievements so repeated
top-three finishes can display multiple stars.
Schema version 11 adds persisted manager promise records.
Player state also supports an optional `exhaustion_until_day` field; older saves
default it to zero and remain compatible. It records the end of the temporary
half-recovery penalty after stamina reaches zero.
Schema version 8
adds `achievement_history`; pre-v7 saves migrate with an empty collection and
on-load repair backfills missing records.

## Version fields

Every current save contains:

- `save_version`: the serialized save format version;
- `schema_version`: the internal game-state schema version;
- `engine_version`: the engine build that last wrote the save;
- `dataset_id`: the stable dataset-family identity used to reject unrelated
  datasets;
- `dataset_revision`: a SHA-256 fingerprint of the dataset files used by the
  save;
- `dataset_revision_number`: the ordered save-compatibility revision (currently
  1);
- `dataset_addons`: the sorted stable IDs of the installed add-on packs that
  produced the save;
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
when loading. Championship trophies use stable generated definition IDs rather
than catalog row IDs. Save writing snapshots their generated definition, and
loading can reconstruct a missing snapshot from the achievement template and
trophy ID.

`engine_version` is diagnostic metadata. Migrations are selected by
`save_version` and `schema_version`, not by the engine version.

## Dataset revision 1 baseline

`dataset_revision` is the **save-compatibility** revision, not a content
counter. Content-only dataset edits do not increment it. It changes only when
persisted state, stable identities, or serialized semantics change.

Content-only changes include:

- adding or editing cars, races, championships, events, jobs, ventures, prices,
  costs, descriptions, images, HTML, and other catalog data;
- adding or removing add-on packs;
- regenerating HTML pages or thumbnails;
- changing eligibility, rewards, presentation, or dataset configuration.

These changes are audited through the dataset SHA-256 fingerprint stored on the
save. They remain visible to the user and do not require a new save migration.

A save-compatibility revision change still requires:

- a one-step migration handler;
- a serialized historical fixture;
- a regression test that proves important gameplay state survives;
- a `docs/SAVE_FORMAT.md` update;
- incrementing the revision without skipping numbers.

### Revision 2 manager-type migration

Revision 2 changes manager object identities:

- `manager` → `manager_regional`
- `manager_level_2` and `manager_level_3` → `manager_national_uk`
- `manager_level_4` and `manager_level_5` → `manager_international`

The migration rewrites `player.inventory[].definition_id`, removes frozen
definitions for the retired manager objects, and keeps at most one manager of
each new type. It does not change the campaign day, achievements, sponsorships
or any other owned objects.

## Add-on packs

Add-on packs are additive content overlays. Their installed IDs are stored in
`dataset/revision`-independent metadata under `addons/installed.json`, and the
same sorted IDs are persisted as `dataset_addons` in the campaign save.

Every pack listed in a save's `dataset_addons` must be installed when the save
is loaded. A missing pack is rejected with its ID listed explicitly, preventing
a campaign from silently losing content. Newly installed additive packs are
allowed and become part of the campaign's add-on set when it is saved again.

Add-on packs:

- may add approved CSV rows and `html/`, `img/`, or `fonts/` assets;
- may not replace existing stable IDs or files;
- may not contain executable code, symbolic links, absolute paths, parent
  traversal, or minified HTML;
- must pass dataset validation after merging;
- do not bump `dataset_revision` when they are content-only.

## Loading rules

1. Parse and validate the JSON payload.
2. Migrate it through each supported save/schema version until it reaches the
   current version.
3. Validate the resulting `GameState`.
4. Compare `dataset_id` with the selected dataset. A different dataset family
   is rejected.
5. Compare `dataset_addons` with the installed add-on set. A different set is
   rejected.
6. Compare `dataset_revision_number` with the current save-compatibility
   revision. A newer revision is rejected. An older revision must have a
   one-step migration.
7. When a migration is performed, the save's embedded catalog is replaced with
   the current dataset catalog. Recorded ledger entries and completed history
   are preserved.
8. If structural save migration was needed, preserve the original file as a
   `.pre-migration.bak` file and write the current format.
9. Never modify a save that uses a newer unsupported save/schema version.

## Rules for changing persisted state

- Do not rename or remove a persisted field without a migration.
- Every breaking savegame change must include a migration before the change is
  considered complete.
- Add defaults for newly introduced fields.
- Preserve stable identifiers; display names are not identifiers.
- Increment the appropriate version when structure or meaning changes.
- Add a migration test and a serialized historical fixture.
- Test that important gameplay state survives the migration.
- Update this document when compatibility behavior changes.

Changing dataset files without changing `dataset_revision` is supported for
content-only additions. The dataset fingerprint still records the exact content
used by the save, and frozen definitions keep active campaigns usable across
content updates.
