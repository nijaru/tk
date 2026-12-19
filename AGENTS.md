# tk

A Rust CLI for work that needs to survive a session. Keep capture cheap:
`tk add` prints a ref, bare `tk` lists open work, `tk show` reads the full
record. A task is not a required step in an agent's execution plan.

## Code map

- `src/cli.rs`: usage-rs derives and help snapshot. Bare invocation selects `ls`.
- `src/main.rs`: dispatch, input, task changes, and stdout. Read stdin before locking.
- `src/model.rs`: task document, identity, search, and prerequisite rules.
- `src/store.rs`: store discovery, format gate, lock, scan, and atomic persistence.
- `tests/cli.rs`: subprocess flows and concurrency. `tests/migration.rs` exercises
  the offline importer in `tools/migrate_to_v3.py`. Keep legacy readers out of the binary.

## Invariants

- Search is for discovery. Only exact refs address tasks. Titles are not identifiers.
- Write one complete document per command. Hold `.lock` across read, validation,
  and replacement. Use a same-directory temp file, file sync, rename, and directory
  sync where supported. Reads take no lock and never repair data.
- Never silently skip malformed tasks or pick one of two files with the same ref.
  Preserve unknown JSON fields. Keep requirements separate from the append-only log.
- Only done prerequisites are satisfied. Validate the final graph, not intermediate
  edits. A rejected change must not leave a partial task behind.
- Keep stdout composable. Task writes print the ref or a single JSON object.
  Lists omit the log and description. Errors go to stderr and exit nonzero.
- Don't introduce a daemon, index, configuration layer, or planning protocol
  without a concrete workflow that needs it.

## Verification

Run `cargo build --locked`, `cargo fmt --all --check`,
`cargo clippy --all-targets -- -D warnings`, and
`cargo test --all-targets -- --test-threads=3`. Use Python 3 for migration
coverage. Review help changes with `INSTA_UPDATE=always cargo test --bin tk cli::help`.
For manual checks use a disposable `TK_TASKS_DIR`; never migrate a real store
as a test. Exercise add, bare listing, `ls -r`, `ls -a`, show, note, done, and check.

The Cargo package is `tk-cli`, the executable is `tk`. Release archives also
supply the Homebrew formula and one cross-platform npm bundle. Verify packaging with
`cargo publish --dry-run --locked`; publishing is a separate decision.
