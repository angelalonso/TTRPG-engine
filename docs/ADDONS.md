# Add-on packs

Add-on packs extend an existing dataset with new cars, events, championships,
images, and HTML. They are installed from the Dataset Editor with **Import
add-on (.zip)**. Packs are additive: they cannot replace existing stable IDs or
assets.

## Pack layout

```text
japanese-progression.zip
├── addon.json
├── objects.csv
├── events.csv
├── quests.csv
├── costs.csv
├── cost_rules.csv
├── progression_edges.csv
├── html/
│   └── japanese_round_1.html
└── img/
    └── japanese_round_1.jpeg
```

The archive root must contain `addon.json`. CSV files must use the same headers
as the selected dataset. New columns are appended to the dataset table.
Supported tables include objects, costs, cost rules, events, quests,
championships, progression edges, obligations, conditions, condition groups, requirement
bindings, effects, effect bindings, sponsors, encounters, and texts.

Assets may be placed under `html/`, `img/`, or `fonts/`. Existing files are
never overwritten. Executable content, symbolic links, absolute paths, parent
traversal, unknown root files, and minified HTML are rejected.

## Manifest

```json
{
  "id": "japanese_progression",
  "name": "Japanese Progression",
  "version": "1.0",
  "description": "Adds a Japanese car and track progression.",
  "base_dataset_id": "gtr2career",
  "base_dataset_revision": 1
}
```

`base_dataset_id` and `base_dataset_revision` are optional but recommended.
When supplied, the importer rejects a pack built for another dataset identity or
save-compatibility revision.

## Installation behaviour

The importer:

1. extracts the pack to a temporary staging folder;
2. rejects unsafe paths, duplicate entries, collisions, and minified HTML;
3. merges additive CSV rows and copies new assets;
4. verifies that referenced assets exist;
5. runs the normal dataset validator;
6. restores the original CSVs and removes copied assets if validation fails;
7. records the pack in `addons/installed.json`.

Installing a content pack does not change the save-compatibility
`dataset_revision`. Campaign saves record the installed add-on IDs as
`dataset_addons`. Loading a save whose required packs are missing is rejected so
the campaign never silently loses content. Newly installed additive packs are
allowed and become part of the campaign's add-on set when it is saved again.
