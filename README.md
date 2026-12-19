# tk

`tk` keeps tasks in a checkout so you can pick up work in another session.
Each task is a JSON file in `.tasks/`. No service, database, or account.

```sh
tk init
fix=$(tk add 'Handle expired tokens' -d 'Return 401 instead of retrying.' -l auth)
tk note "$fix" 'Reproduced with a cached token. Next: check the refresh path.'
```

When you come back, run `tk` to see open tasks, most recently updated first.
Search if you remember a detail but not the ref:

```console
$ tk ls cached
55ka  Handle expired tokens  [auth]
$ tk show 55ka
55ka  open  Handle expired tokens
labels: auth

Return 401 instead of retrying.

2026-01-10 12:00 UTC  Reproduced with a cached token. Next: check the refresh path.
$ tk done 55ka 'Added a regression test. Auth tests pass.'
55ka
```

Search matches substrings in refs, titles, descriptions, labels, and notes,
ignoring case. Commands that address a task require its **exact ref**. Two
people can add tasks with the same title without making either ambiguous.

## Install

Build the current Rust version with a recent stable Rust toolchain:

```sh
cargo install --locked --git https://github.com/nijaru/tk tk-cli
```

The executable is `tk`. Older 0.1.x packages ship a different implementation
and storage format. Check `tk --version` before using an existing store.

## Commands

| Command | Result |
| --- | --- |
| `tk init` | Create `.tasks/` here and print the path. |
| `tk add TITLE` | Create a task and print its four-character ref. |
| `tk ls [TEXT]` | List open tasks. `-a` includes closed work, `-r` selects ready work, `-l LABEL` requires an exact label. |
| `tk show REF` | Read the description, prerequisites, and notes. |
| `tk edit REF` | Replace the fields you specify. `-t` changes the title. |
| `tk note REF MESSAGE` | Append a timestamped note. |
| `tk done REF [MESSAGE]` | Complete an open task. |
| `tk drop REF [MESSAGE]` | Close an open task without completing it. |
| `tk reopen REF` | Reopen a completed or dropped task. |
| `tk check` | Validate task files, refs, and prerequisites. Exit nonzero on a problem. |

`add` and `edit` take `-d DESCRIPTION`, `-l LABELS`, and `--after REFS`.
Labels and prerequisites are comma-separated lists. `edit` replaces a list
rather than adding to it. Pass an empty string to clear a field.

```sh
tk edit 55ka -l 'auth,backend' -d - < requirements.md
tk add 'Document token expiry' --after 55ka
tk ls --ready
```

Only **done** prerequisites count as satisfied. Dropping a prerequisite
doesn't release work that depended on it. If the requirement no longer
applies, edit the dependent task with `--after ''` or a shorter list.
Readiness is a filter, not a restriction on when you may finish a task.

Use `-` for a description or message to read from stdin. An outcome on
`done` or `drop` is appended to the log in the same write as the state change.

## Scripts and agents

Task writes print only the ref by default. Use `-j` or `--json` for compact
JSON on stdout. Errors go to stderr with a nonzero exit status.

- `tk -j` and `tk ls -j` return an array of summaries: `ref`, `title`, `state`,
  `labels`, `waiting` (outstanding refs), and `updated`. An empty list is `[]`.
- `tk show -j REF` and task writes with `-j` return the full task object.
- `tk init -j` returns `{"path":"…"}`. `tk check -j` returns `{"tasks":N}`.

If you read a task before replacing a field, pass the `updated` value you
read to avoid overwriting a newer `tk` change:

```sh
stamp=$(tk show 55ka -j | jq -r .updated)
tk edit 55ka --if-updated "$stamp" -l auth,api
```

Use `note` for progress that should accumulate across sessions. Concurrent
notes are serialized, so appending one doesn't require a prior read.

## Storage

`tk` searches upward for `.tasks/` and stops at the first `.git` directory
or file. Use `tk -C DIR …` to start elsewhere. `TK_TASKS_DIR` selects an
exact store directory instead of searching. Only `init` creates a store.

New files are named `<ref>.json`. The marker `.tk.json` holds `{"format":3}`.
Keep the store local or commit the marker and task files with your project.
Never commit `.lock` or `.tmp.*`. The lock coordinates `tk` writers in one
store, not editors, Git operations, or separate clones. Reads don't lock.
A malformed task or duplicate ref fails the read instead of quietly hiding work.

### Import older stores

Back up the store and stop writers first. In a source checkout, run:

```sh
python3 tools/migrate_to_v3.py --dry-run /path/to/.tasks
python3 tools/migrate_to_v3.py /path/to/.tasks
TK_TASKS_DIR=/path/to/.tasks tk check
```

The offline importer reads legacy task documents or event records, moves
consumed files into `legacy/`, and writes a handle map in `MIGRATION.md`.
Review the dry run for unresolved references and fields that won't carry over.
Move unrelated top-level JSON into a subdirectory and move extra title lines
into descriptions before importing. Dates without a time zone use UTC.
Don't run it on a format-3 store.

## Development

```sh
cargo build --locked
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets -- --test-threads=3
```

The importer and migration tests use Python 3.9 or newer. `tk __usage_spec__` emits a command spec
for the [usage CLI](https://usage.jdx.dev/).

[MIT](LICENSE)
