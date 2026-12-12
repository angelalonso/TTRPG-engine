# Dataset HTML audit

HTML cleanup needs more care than image cleanup because several pages are
loaded through runtime conventions rather than literal CSV references.

Do **not** delete:

- `html/<event_id>_gtr2.html` for race events — the app loads these
  dynamically before entering a race;
- files under `html/templates/` — the Dataset Editor uses them to regenerate
  pages;
- any page referenced by `description_html` in `objects.csv`, `events.csv`, or
  `quests.csv`;
- pages referenced by add-on pack manifests or plugin configuration.

The older direct-reference candidate list was removed because it incorrectly
listed dynamic GTR2 override pages. Use a reference-aware audit before deleting
HTML files.
