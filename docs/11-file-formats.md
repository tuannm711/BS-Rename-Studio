# 11 · File formats

The files that Smart Rename Studio writes, for people who script it or read its journals. All are
UTF-8 JSON. Paths are Windows paths; times are RFC 3339 with an offset unless noted.

## 1. Promises

- Every version reads the files of all earlier public versions, back to v0.1.0. The core tests load
  a stored journal of each older format.
- A file made by a **newer** format is refused with a clear message, never half understood. The
  version is checked before anything else is parsed.
- Unknown fields are ignored. New optional fields may appear without a new version number; a new
  rule type, record type or meaning gets one.

| File | Version field | Version in v0.1.0 |
|---|---|---|
| Workspace `.srsw` | `schema_version` | 1 |
| Preset `.json` | `schema_version` | 1 |
| Journal `run-*.jsonl` | `schema_version` in the first line; missing means 1 | 2 |
| Output of `srs … --json` | `schema_version` | 1 |

Journal version 1 was written by development builds only.

## 2. Rules

Workspaces and presets hold the same rule object.

```json
{
  "id": 1,
  "enabled": true,
  "label": "",
  "condition": { "kinds": ["Image"], "extensions": "jpg, heic", "name_glob": "IMG_*", "requires_field": "Exif.DateTaken" },
  "kind": { "type": "Affix", "prefix": "2024_", "suffix": "" }
}
```

Only `id` and `kind` are required. An empty `condition` applies to every file. `kinds` takes
`Folder`, `Image`, `Audio`, `Video`, `Pdf`, `Office`, `Other`.

| `kind.type` | Fields |
|---|---|
| `FindReplace` | `find`, `replace`, `case_sensitive`, `regex`, `first_only`, `target`: `Stem`, `Ext`, `Full` |
| `Affix` | `prefix`, `suffix` |
| `Insert` | `text`, `position`, `from_end` |
| `Remove` | `start`, `count`, `from_end` |
| `Case` | `mode`: `Lower`, `Upper`, `Title`, `Sentence`; `target` |
| `Normalize` | `unicode`: `Nfc`, `Nfd`, `Keep`; `strip_diacritics`, `collapse_spaces`, `trim`, `space_to`, `sanitize`, `replacement` |
| `Numbering` | `start`, `step`, `width`, `position`: `Prefix`, `Suffix`, `Replace`; `separator`, `reset_per_folder` |
| `Extension` | `mode`: `Lower`, `Upper`, `Replace`, `Remove`; `value` |
| `Template` | `expr`, `missing`, `counter_start`, `counter_step`, `reset_per_folder` |
| `MoveTo` | `folder`, `base`: `ScanRoot`, `CurrentFolder`; `missing`. At most one per list of rules |

`missing` is `Error`, `KeepName` (keep the name, or stay in the folder, with a warning) or
`SkipFile`. Template syntax: [08 · section 1](08-tham-chieu.md).

## 3. Preset

```json
{ "schema_version": 1, "id": "user.scans", "name": "Scans", "category": "Document",
  "description": "", "favorite": false, "rules": [ … ] }
```

`category`: `Image`, `Audio`, `Video`, `Document`, `Excel`, `Folder`. Ids that start with `sys.`
belong to the built-in presets; importing one stores it under `user.`. An exported file holds one
preset or an array of them; `srs --preset FILE` wants exactly one. The app keeps the user's presets
in `%APPDATA%\SmartRename\presets`.

## 4. Workspace

```json
{ "schema_version": 1, "name": "Huế 2024", "inputs": ["D:\\Ảnh"], "mode": "Advanced",
  "quick_rule": null, "quick_numbering": null, "advanced_rules": [ … ], "mapping": null }
```

`mode` says which part is used: `Quick` (`quick_rule`, then `quick_numbering`), `Advanced`
(`advanced_rules`) or `Mapping`:

```json
"mapping": {
  "path": "D:\\codes.xlsx", "sheet": "Sheet1", "header_row": 1,
  "csv": { "encoding": "Auto", "delimiter": null, "has_header": true },
  "config": { "key_column": 0, "match_by": "RelativePath", "target": { "Column": 1 },
              "keep_extension": true, "allow_formulas": false, "case_sensitive": false }
}
```

`match_by`: `RelativePath`, `FileName`, `BaseName`. `target`: `{"Column": n}` or
`{"Template": "SP-{Table.Code}"}`. Columns count from 0. `delimiter` is a byte value.

## 5. Journal

One file per run, `%APPDATA%\SmartRename\journal\<run id>.jsonl`, one JSON object per line, field
`t` names the record. Lines are only ever appended. **Do not edit a journal**: undo trusts it.

The first line, `Run`, is the whole plan:

| Field | Meaning |
|---|---|
| `schema_version`, `run_id`, `kind` | `kind`: `Rename`, `Undo`, `Resume` |
| `created`, `label`, `workspace`, `rule_summary` | For the History screen |
| `source_run` | The run that an undo or resume belongs to |
| `items` | `id`, `from`, `to`, `identity` (volume and file index), `size`, `mtime_ns` (nanoseconds since 1970) |
| `steps` | `item`, `from`, `to`, `kind`, `unit`. `kind`: `Direct`, `ToTemp`, `FromTemp`, `MakeDir`, `RemoveDir`. Folder steps have `item` 0 and the folder in both paths |
| `units` | Steps that succeed or roll back together: `kind` (`Single`, `Chain`, `Cycle`, `CaseOnly`, `Folder`), `items`, `first_step`, `step_count` |

Then, in the order things happened (`step` and `unit` are positions in those lists):

| Record | Meaning |
|---|---|
| `Intent` | Written and flushed to disk **before** the step touches the file system |
| `Done`, `Fail` (`error`) | How it went |
| `RollbackIntent`, `RollbackDone`, `RollbackFail` | The same for undoing the earlier steps of a failed unit |
| `SkipUnit` (`unit`, `reason`) | A file changed since the preview, so the unit was not started |
| `Made` (`identity`) | The folder was created by this run. Since version 2 |
| `Existed` | The folder was there already, so undo leaves it alone. Since version 2 |
| `Kept` | A folder was not removed, because it holds something. Since version 2 |
| `Reconcile` (`state`) | The user's check after an interruption: `Done`, `NotDone`, `Unknown` |
| `End` (`status`, `finished`) | `completed`, `partial`, `cancelled` or `reconciled` |

A journal without `End` is a run in progress if `journal\.lock` is locked, otherwise an interrupted
one. An `Intent` without an answer is the only step whose result is unknown. A last line that is cut
short (power loss) is ignored; a broken line anywhere else is an error.

## 6. Output of `srs --json`

One object on stdout, also when the command fails. Messages for people go to stderr.

| Command | Fields besides `schema_version`, `command`, `exit_code` |
|---|---|
| Any, stopped by an error before the preview | `error`: `{ "vi", "en" }` |
| `preview`, `rename` | `dry_run`, `counts` (`total`, `to_change`, `moving`, `warnings`, `errors`, `unchanged`, `skipped`), `items` (`from`, `to`, `status`, `code`, `message`, `via_temp`), `new_folders`, `table_errors`, `not_scanned`, `run` |
| `undo` | `dry_run`, `run_id`, `items` (`from`, `to`), `kept` (files that stay, with the reason), `new_folders`, `removed_folders`, `run` |
| `history` | `runs` (`run_id`, `kind`, `created`, `label`, `status`, `journal`, `items`, `at_new_name`, `at_old_name`, `unknown`, `undone_by`, `resumed_by`), `unreadable` |

`run` is `null` when nothing was executed, otherwise: `run_id`, `journal`, `done` (a count),
`skipped`, `failed`, `not_started`, `stuck` (at a temporary name), `stopped` (Ctrl+C), `aborted`,
`created_folders`, `kept_folders`.

`items[].status`: `ok`, `warning`, `error`, `unchanged`, `skipped`. Codes are listed in
[08 · section 3](08-tham-chieu.md). `runs[].status`: `completed`, `partial`, `stopped`,
`interrupted`, `reconciled`, `in_progress`. Test codes, not messages.
