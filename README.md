# tk

A task tracker for a Git checkout. Each task is a JSON file in `.tasks/`.
No daemon, database, or configuration.

Give a task a title and, when useful, a description of the work. Append notes
as you go. The four-character ref stays the same when the title changes.

## Install

This README describes the Rust rewrite and format-3 task stores. Install it
from current source:

```bash
cargo install --locked --git https://github.com/nijaru/tk
```

The Cargo package is named `tk-cli`; the executable is `tk`. Once 0.2.0 is
published, you can use `cargo install --locked tk-cli --version 0.2.0` or
download the matching archive from [GitHub Releases](https://github.com/nijaru/tk/releases).

**Check `tk --version` before opening a store.** Homebrew
(`nijaru/tap/tk`) and npm (`@nijaru/tk`) versions through 0.1.7 are the
[older Go implementation](https://github.com/nijaru/tk/blob/v0.1.7/README.md).
They can write incompatible files alongside format-3 tasks. Use 0.2.0 or
later for format 3, and migrate older stores before using the Rust binary.

## Quick start

```bash
$ cd myapp
$ tk init
initialized /home/me/myapp/.tasks/

$ tk add "Implement auth" -d "Validate token expiry." -l backend
55ka  Implement auth

$ tk add "Write tests" -b 55ka
fqne  Write tests

$ tk                                  # all open tasks
55ka  open     Implement auth  backend
fqne  open     Write tests [blocked]

2 entries, 1 blocked
```

Everything that happens to a task is a small change to one document:

```bash
$ tk note 55ka "Using the JWT approach"
55ka  open  Implement auth
$ tk done 55ka "Verified token expiry"
55ka  done  Implement auth

$ tk ready                            # open tasks with no outstanding blockers
fqne  open     Write tests

1 entry

$ tk ls -a                            # everything, including finished work
55ka  done     Implement auth  backend
fqne  open     Write tests

2 entries

$ tk open 55ka                        # reopening forgets the completion time
```

## Resuming work across sessions

Use one task for the outcome you want to return to. Keep its ref in the
handoff. If a side issue comes up, add it separately rather than changing
the current task. Only add a blocker if work really has to stop.

```bash
tk note 55ka "Token checks pass. Next: test expired tokens, then run the suite."
tk add "Clean up auth fixtures"
tk show 55ka                # resume from the last note, not the oldest ready task
```

`tk ready` lists candidates, not assignments. Two agents can see the same task.
Coordinate ownership separately. For worktrees that should share a backlog,
set `TK_TASKS_DIR` to the same absolute store directory in each.

## Commands

| Command | Description |
| ------- | ----------- |
| `tk` | Same as `tk ls`: all open tasks, oldest first |
| `tk init` | Create `.tasks/` here |
| `tk add <title>` (`new`) | Create a task (`-d` description, `-l` labels, `-b` blocker, `-q` ref only) |
| `tk list` (`ls`) | List tasks: open by default, `-a` for everything, `-s`/`-l`/`-q` to filter |
| `tk ready` (`rdy`) | List open tasks that nothing is blocking |
| `tk show <ref>` | Show one task: its fields, blockers, and log |
| `tk note <ref> <text>` (`log`) | Append a log entry |
| `tk done <ref> [message]` / `tk drop <ref> [message]` / `tk open <ref>` | Complete, abandon, or reopen a task |
| `tk label <ref> +x -y` (`tag`) | Add and remove labels |
| `tk block <ref> <blocker>` / `tk unblock <ref> <blocker>` | Add or remove a dependency |
| `tk edit <ref>` | Change fields, labels, or blockers in one write |
| `tk check` (`ck`) | Check store integrity; non-zero exit on findings |
| `tk path` | Print the store this directory resolves to |

A `<ref>` is the 4-character ref or part of the title: `tk show 55ka`,
`tk show auth`, and `tk show AUTH` all work. Two matches is an error, not a
guess.

Use `-d -` with `add` or `edit` to read a multiline description from stdin.
Clear it with `tk edit 55ka -d ""`. Search titles, descriptions, and labels
with `tk ls -q expiry`. A message on `done` or `drop` appends a log entry
in the same write as the state change.

## The record

```json
{
  "ref": "55ka",
  "title": "Implement auth",
  "description": "Validate token expiry.",
  "state": "open",
  "labels": ["backend"],
  "created": "2026-09-10T15:10:32.379590000Z",
  "updated": "2026-09-10T15:10:32.439805000Z",
  "done": null,
  "blocked_by": [],
  "log": [
    {"ts": "2026-09-10T15:10:32.4Z", "msg": "Using the JWT approach"}
  ]
}
```

- `ref`, `title`, `state`, `created`, `updated` are required.
- `description` is optional. Existing format-3 stores need no migration.
- `labels`, `blocked_by`, and `log` are always present, possibly empty. `done` is
  always present and `null` unless the state is `done` or `dropped`.
- Key order is the file's shape; the parser does not care, but writing it back
  keeps that order.
- **Keys tk does not know are preserved.** Add `"assignee": "nick"` by hand and
  it survives every tk write, so a field you need today does not require a
  format change.

Edit the description when the requirements change. Use the append-only log for
progress and outcomes. Longer documents can live beside the entries in a
subdirectory such as `.tasks/reports/`.

## Identity and files

A ref is four characters from the Crockford base32 alphabet
(`0123456789abcdefghjkmnpqrstvwxyz`), assigned once, unique in the store, never
reused. Crockford leaves out `i`, `l`, `o`, and `u`, so a ref read off a screen
or typed from memory cannot be confused with `1` or `0`.

An entry lives at `.tasks/<ref>-<slug>.json`. The slug is made from the title
when the task is created and does not follow later title changes — renaming a
title therefore moves nothing and breaks no reference.

## Blocking and readiness

A task is ready when it is open and every prerequisite is done. Dropping a
prerequisite does **not** satisfy it. If the requirement no longer applies,
use `tk unblock <task> <prerequisite>`. An exact ref also works when the
prerequisite file is missing.

`tk show` distinguishes outstanding and met prerequisites. Missing or
ambiguous refs never count as done. `tk check` reports broken references and
cycles. A command that would introduce a cycle fails before writing.

## Labels

Labels change by delta: `+x` adds, `-x` removes. A bare label is refused, with a
message saying so, because the bare form reads like an add and behaves like a
replacement of whatever was there — the one way a stray command silently discards
someone else's work. Replacing the whole set is `tk edit --label a,b`, which is
what you type when that is what you mean.

## JSON output

Every command answers `--json` with the same envelope, including failures:

```json
{
  "ok": true,
  "command": "show",
  "rev": "addd674e715fd5c2",
  "data": { "ref": "55ka", "title": "Implement auth", "state": "done", "…": "…" },
  "issues": [],
  "error_code": null
}
```

The keys are always present, on success and failure alike, so a caller indexes
into either without a shape check. A failing run exits non-zero and still writes
the envelope to stdout with `ok: false`.

`error_code` is a stable kind: `not_found`, `ambiguous`, `stale_revision`,
`not_a_store`, `store_not_found`, `invalid_input`, `check_failed`, `io`,
`parse`, `usage`, `error`. A human sees a sentence; a machine sees the code.
`issues` carries anything true but not fatal — an entry that could not be read,
a blocker that names nothing — and a human sees those on stderr while the exit
code stays zero, because the read itself succeeded.

## Store selection

Without an override, tk walks up from the working directory to the nearest
`.tasks/` or `.git`. `--tasks-dir <dir>` (or `TK_TASKS_DIR`) names the store
exactly: no walking, and a missing store is an error rather than a new one. Only
`tk init` creates a store, so a stray `tk add` reports a missing store instead
of starting a second task queue. `tk path` says which store was chosen and how.

A store written by an older layout is refused with the reason and the remedy
rather than read as empty:

```
$ tk ls
Error: not a tk format-3 store at /home/me/myapp/.tasks
  found store.json and records/, the v1 layout (an appended event log)
  This binary reads only format 3 stores. Convert an older store with
  tools/migrate_to_v3.py, or start a fresh one with 'tk init'.
```

## Concurrency and integrity

A mutation locks `.tasks/.lock`, reads the store once, validates the complete
change, then atomically replaces one document. An invalid blocker cannot leave
a half-created task behind. Separate commands are independent, not a transaction.
Readers take no lock.

`show --json` carries a `rev`, a fingerprint of the document as read. Pass it
back to refuse a change prepared against a stale read — the only defense against
two writers silently clobbering each other:

```bash
rev=$(tk show 55ka --json | jq -r .data.rev)
tk note 55ka "after that pull" --if-rev "$rev"
```

The lock serializes cooperating `tk` processes only. An editor, a Git checkout,
or an older binary writes without it, so re-read after a pull.

Reads report rather than repair. `tk show` names an unresolvable blocker, `tk ls`
says on stderr which files it could not read, and `tk check` exits non-zero on
any finding — an unparseable file, a filename that disagrees with its contents, a
duplicate ref, a blocking loop, a state that disagrees with its `done` time, or a
file in the store that tk did not write (debris from an interrupted write, say).
Directories are ignored: tk writes files, so a directory beside them is yours.

## Migrating from v0 or v1

Older layouts are refused, not read. Convert one once:

```bash
tools/migrate_to_v3.py .tasks            # add --dry-run to plan only
tk check                                 # expect no findings
```

It handles both older layouts — v0 (one document per task, with or without the
old `config.json`)
and v1 (`store.json` plus `records/<ulid>.jsonl` event logs, including the event
fold) — reuses a legacy ref as the new ref when it is valid and free, remaps
`blocked_by`, and writes `MIGRATION.md` mapping every old handle to its new ref.
Descriptions are preserved. Some older fields become marked log entries rather than being
dropped: `checkpoint` becomes `status: …`, acceptance criteria become
`acceptance: …`, and evidence becomes `verified: …`. Consumed files move to
`.tasks/legacy/` rather than being deleted, and fields with no equivalent at all
(`priority`, `project`, due dates, estimates, assignees, parents)
are counted and reported by name. It is deliberately not a subcommand: it runs
once per store and then has no reason to exist.

**Stop older writers first.** An older `tk` sees zero tasks in a v3 store and
will write its own files beside them; the v3 side refuses the older layout, the
older side does not notice.

## Shell completions

Completions and manpages are generated from the CLI spec with the
[usage CLI](https://usage.jdx.dev) (`tk __usage_spec__` prints the spec).

```bash
usage generate completion fish tk --usage-cmd "tk __usage_spec__"
usage generate completion bash tk --usage-cmd "tk __usage_spec__"
usage generate completion zsh  tk --usage-cmd "tk __usage_spec__"
tk __usage_spec__ | usage generate manpage -f -
```

## Storage

```
.tasks/
  .tk.json                        # {"format": 3}
  .lock                           # the mutation lock
  .gitignore                      # .lock, .tmp.*
  55ka-implement-auth.json        # one task per file
  reports/                        # optional: documents a task refers to
  legacy/                         # whatever a migration moved aside
  MIGRATION.md                    # old handles -> refs, if migrated
```

The store file contains only the layout version. Queries read the task files directly.

## Environment

- `NO_COLOR` — disable colored output
- `TK_TASKS_DIR` — task store directory (same contract as `--tasks-dir`)

## Development

```bash
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets -- --test-threads=3
```

The concurrency tests spawn eight processes each, so the limited thread count
keeps a busy machine clear of the per-user process limit. `tests/migration.rs`
needs `python3` and skips itself when it is missing.

## License

[MIT](LICENSE)
