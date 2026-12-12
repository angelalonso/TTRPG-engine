# Dataset image audit

Use the reference-aware audit tool:

```sh
python3 tools/audit_unused_assets.py
```

It scans repository text files, dataset CSV paths, default
`<id>.jpeg` / `thumb_<id>.jpeg` conventions, GTR2 event pages, and bundled
application fallback assets. `public/img` is left untouched.

The audit was last run during the repository cleanup and removed 58 unused
image files (about 31 MiB). Run the dry-run report again after adding content;
delete only after reviewing the list:

```sh
python3 tools/audit_unused_assets.py --delete
```
