//! One snapshot, one validated task, one durable write per mutation.
use crate::ids;
use crate::model::{Entry, EntryView, LogEntry, State};
use crate::store::{self, Result, StoreError, Txn};

pub enum Target<'a> {
    New(&'a str),
    Existing(&'a str, Option<&'a str>),
}

#[derive(Default, PartialEq)]
pub struct Edit {
    pub title: Option<String>,
    pub description: Option<String>,
    pub state: Option<State>,
    pub labels: Vec<String>,
    pub blockers: Option<Vec<String>>,
    pub add_blockers: Vec<String>,
    pub remove_blockers: Vec<String>,
    pub note: Option<String>,
}

pub fn save(txn: &Txn<'_>, target: Target<'_>, edit: Edit, now: &str) -> Result<EntryView> {
    let scan = txn.store().scan()?;
    let known = scan.known();
    let resolve = |input: &str| ids::resolve(&known, input).map_err(StoreError::from);
    let (path, mut entry) = match target {
        Target::New(title) => {
            let id = scan.free_ref()?;
            (None, Entry::new(id, title.trim().into(), now.into()))
        }
        Target::Existing(input, rev) => {
            if edit == Edit::default() {
                return Err(StoreError::InvalidInput("nothing to change".into()));
            }
            let (path, entry) = scan.find(&resolve(input)?)?;
            store::check_rev(entry, rev)?;
            (Some(path.as_path()), entry.clone())
        }
    };
    if let Some(title) = edit.title {
        entry.title = title.trim().into();
    }
    if entry.title.is_empty() {
        return Err(StoreError::EmptyTitle);
    }
    if let Some(description) = edit.description {
        entry.description = (!description.trim().is_empty()).then_some(description);
    }
    if let Some(state) = edit.state
        && state != entry.state
    {
        entry.state = state;
        entry.done = state.is_closed().then(|| now.to_owned());
    }
    if let Some(note) = edit.note {
        let msg = note.trim();
        if msg.is_empty() {
            return Err(StoreError::InvalidInput(
                "a log entry needs a message".into(),
            ));
        }
        entry.log.push(LogEntry {
            ts: now.into(),
            msg: msg.into(),
        });
    }
    if !edit.labels.is_empty() {
        apply_label_changes(&mut entry.labels, &edit.labels);
    }

    if edit.blockers.is_some() || !edit.add_blockers.is_empty() || !edit.remove_blockers.is_empty()
    {
        // All flags compose in this order. Check the final graph once, never
        // an intermediate state or a partially persisted task.
        if edit.blockers.is_some() {
            entry.blocked_by.clear();
        }
        for input in edit.blockers.into_iter().flatten().chain(edit.add_blockers) {
            let id = resolve(&input)?;
            scan.find(&id)?;
            entry.blocked_by.push(id);
        }
        for input in edit.remove_blockers {
            // An exact dangling ref remains removable even if its task is gone.
            let id = if entry.blocked_by.contains(&input) {
                input
            } else {
                resolve(&input)?
            };
            entry.blocked_by.retain(|b| b != &id);
        }
        entry.blocked_by.sort();
        entry.blocked_by.dedup();
        if let Some(path) = store::blocking_loops(&scan.entries, Some(&entry)).pop() {
            return Err(StoreError::WouldCycle {
                blocked: entry.r#ref,
                path,
            });
        }
    }

    entry.updated = now.into();
    let path = txn.write(&entry, path)?;
    Ok(store::view_of(&entry, &store::file_name(&path), &known))
}

/// Fold label changes into a set: bare values replace, `+`/`-` adjust.
fn apply_label_changes(current: &mut Vec<String>, changes: &[String]) {
    let bare: Vec<String> = changes
        .iter()
        .filter(|c| !c.starts_with(['+', '-']))
        .map(|c| c.trim().to_owned())
        .filter(|c| !c.is_empty())
        .collect();
    if !bare.is_empty() {
        current.clear();
        current.extend(bare);
    }
    for change in changes {
        if let Some(add) = change.strip_prefix('+') {
            current.push(add.trim().to_owned());
        } else if let Some(remove) = change.strip_prefix('-')
            && !remove.trim().is_empty()
        {
            let remove = remove.trim();
            current.retain(|l| !l.eq_ignore_ascii_case(remove));
        }
    }
    normalize_labels(current);
}

/// Lowercase, drop blanks and duplicates, sort: one spelling per label, so
/// filtering and counting are unambiguous.
fn normalize_labels(labels: &mut Vec<String>) {
    labels.retain(|l| !l.trim().is_empty());
    for label in labels.iter_mut() {
        *label = label.trim().to_lowercase();
    }
    labels.sort();
    labels.dedup();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{Ctx, Filter, TASKS_DIR};

    const NOW: &str = "2026-01-10T12:00:00Z";
    const LATER: &str = "2026-02-01T09:30:00Z";

    fn store() -> (tempfile::TempDir, Ctx) {
        let dir = tempfile::tempdir().expect("temp dir");
        let ctx = Ctx::at_tasks_dir(dir.path().join(TASKS_DIR));
        ctx.txn_init().unwrap();
        (dir, ctx)
    }

    fn add(ctx: &Ctx, title: &str) -> EntryView {
        save(
            &ctx.txn().unwrap(),
            Target::New(title),
            Edit::default(),
            NOW,
        )
        .unwrap()
    }

    fn update(txn: &Txn<'_>, id: &str, edit: Edit, now: &str) -> Result<EntryView> {
        save(txn, Target::Existing(id, None), edit, now)
    }

    fn add_blocker(txn: &Txn<'_>, id: &str, blocker: &str, now: &str) -> Result<EntryView> {
        update(
            txn,
            id,
            Edit {
                add_blockers: vec![blocker.into()],
                ..Default::default()
            },
            now,
        )
    }

    #[test]
    fn the_log_keeps_every_entry_in_order() {
        let (_dir, ctx) = store();
        let view = add(&ctx, "Alpha");
        let txn = ctx.txn().unwrap();
        let add_log = |msg: &str, now| {
            update(
                &txn,
                &view.entry.r#ref,
                Edit {
                    note: Some(msg.into()),
                    ..Default::default()
                },
                now,
            )
        };
        add_log("first", NOW).unwrap();
        let view = add_log("second", LATER).unwrap();
        assert_eq!(view.entry.log.len(), 2);
        assert_eq!(view.entry.log[0].ts, NOW);
        assert_eq!(view.entry.log[1].msg, "second");
        assert_eq!(view.entry.updated, LATER, "the log is the record of change");

        // Nothing about the log is replaceable, so there is no second narrative
        // to go stale or to disagree with it.
        assert!(matches!(
            add_log("   ", NOW),
            Err(StoreError::InvalidInput(_))
        ));
    }

    #[test]
    fn labels_are_normalized_and_deltas_compose() {
        let (_dir, ctx) = store();
        let view = add(&ctx, "Alpha");
        let txn = ctx.txn().unwrap();
        let labels = |changes: &[&str]| {
            update(
                &txn,
                &view.entry.r#ref,
                Edit {
                    labels: changes.iter().map(|s| s.to_string()).collect(),
                    ..Default::default()
                },
                NOW,
            )
            .unwrap()
            .entry
            .labels
        };
        assert_eq!(
            labels(&["+Backend", "+backend", "+ api "]),
            ["api", "backend"]
        );
        assert_eq!(labels(&["+urgent", "-backend"]), ["api", "urgent"]);
        // A bare label replaces the whole set.
        assert_eq!(labels(&["ops"]), ["ops"]);
        // Add and remove compose in one call, case-insensitively.
        assert_eq!(labels(&["+One", "-one"]), ["ops"]);
        assert_eq!(labels(&["+one", "-ops", "-ONE"]), Vec::<String>::new());
    }

    #[test]
    fn closing_stamps_and_reopening_clears() {
        let (_dir, ctx) = store();
        let view = add(&ctx, "Alpha");
        let txn = ctx.txn().unwrap();
        let done = update(
            &txn,
            &view.entry.r#ref,
            Edit {
                state: Some(State::Done),
                ..Default::default()
            },
            LATER,
        )
        .unwrap();
        assert_eq!(done.entry.done.as_deref(), Some(LATER));
        let reopened = update(
            &txn,
            &done.entry.r#ref,
            Edit {
                state: Some(State::Open),
                ..Default::default()
            },
            LATER,
        )
        .unwrap();
        assert!(reopened.entry.done.is_none());
        assert_eq!(reopened.entry.created, NOW, "created never moves");
        assert_eq!(reopened.entry.log.len(), 0);
    }

    #[test]
    fn blocking_is_checked_before_it_is_written() {
        let (_dir, ctx) = store();
        let a = add(&ctx, "Alpha");
        let b = add(&ctx, "Beta");
        let c = add(&ctx, "Gamma");
        let txn = ctx.txn().unwrap();

        add_blocker(&txn, &b.entry.r#ref, &a.entry.r#ref, NOW).unwrap();
        add_blocker(&txn, &c.entry.r#ref, &b.entry.r#ref, NOW).unwrap();

        // Direct loop.
        let err = add_blocker(&txn, &a.entry.r#ref, &a.entry.r#ref, NOW).unwrap_err();
        assert!(matches!(err, StoreError::WouldCycle { .. }), "{err:?}");
        // Indirect loop, with the path in the message.
        let err = add_blocker(&txn, &a.entry.r#ref, &c.entry.r#ref, NOW).unwrap_err();
        match err {
            StoreError::WouldCycle { path, .. } => {
                assert_eq!(
                    path,
                    format!(
                        "{} -> {} -> {} -> {}",
                        a.entry.r#ref, c.entry.r#ref, b.entry.r#ref, a.entry.r#ref
                    )
                );
            }
            other => panic!("expected a refusal, got {other:?}"),
        }
        // Nothing was written by the refusals.
        let store = ctx.store().unwrap();
        let alpha = store.get(&a.entry.r#ref).unwrap();
        assert!(
            alpha.entry.blocked_by.is_empty(),
            "{:?}",
            alpha.entry.blocked_by
        );

        // A blocker that does not exist is an error, not a drop.
        assert!(add_blocker(&txn, &a.entry.r#ref, "nope", NOW).is_err());
    }

    #[test]
    fn readiness_follows_blockers_and_completion() {
        let (_dir, ctx) = store();
        let a = add(&ctx, "Alpha");
        let b = add(&ctx, "Beta");
        let txn = ctx.txn().unwrap();
        add_blocker(&txn, &b.entry.r#ref, &a.entry.r#ref, NOW).unwrap();
        let store = ctx.store().unwrap();
        let ready = |f: Filter| store.list(&f).unwrap().0;
        // `ready` is open with nothing in the way — the same filter `tk ready`
        // builds, not a concept of its own.
        let startable = || Filter {
            state: Some(State::Open),
            blocked: Some(false),
            ..Default::default()
        };
        assert_eq!(ready(startable()).len(), 1);

        // Completing the blocker lets the blocked entry start.
        update(
            &txn,
            &a.entry.r#ref,
            Edit {
                state: Some(State::Done),
                ..Default::default()
            },
            LATER,
        )
        .unwrap();
        let ready = ready(startable());
        assert_eq!(ready.len(), 1);
        assert_eq!(ready[0].entry.r#ref, b.entry.r#ref);
    }

    #[test]
    fn a_dangling_blocker_is_unresolved_and_never_ready() {
        let (_dir, ctx) = store();
        let a = add(&ctx, "Alpha");
        let path = ctx.tasks_dir.join(&a.file);
        let mut entry: Entry =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        entry.blocked_by = vec!["zzzz".into()];
        std::fs::write(&path, serde_json::to_string_pretty(&entry).unwrap()).unwrap();

        let view = ctx.store().unwrap().get(&a.entry.r#ref).unwrap();
        assert_eq!(view.unresolved_blockers, ["zzzz"]);
        assert!(view.is_blocked());
        assert!(
            !view.is_ready(),
            "unresolved counts as blocking, never as done"
        );
    }

    #[test]
    fn the_multi_field_edit_writes_once_and_orders_nothing_badly() {
        let (_dir, ctx) = store();
        let view = add(&ctx, "Alpha");
        let txn = ctx.txn().unwrap();
        let edit = Edit {
            title: Some("Alpha, revised".into()),
            labels: vec!["+backend".into()],
            note: Some("started".into()),
            ..Default::default()
        };
        let out = update(&txn, &view.entry.r#ref, edit, LATER).unwrap();
        assert_eq!(out.entry.title, "Alpha, revised");
        assert_eq!(out.entry.labels, ["backend"]);
        assert_eq!(out.entry.log.len(), 1);
        assert_eq!(out.entry.updated, LATER);
        assert_eq!(out.file, view.file, "a title change does not move the file");
        assert_eq!(out.entry.created, NOW);

        // A bad reference fails the whole edit: the blockers are resolved before
        // anything is written.
        let edit = Edit {
            title: Some("Should not stick".into()),
            add_blockers: vec!["nope".into()],
            ..Default::default()
        };
        assert!(update(&txn, &view.entry.r#ref, edit, LATER).is_err());
        let after = ctx.store().unwrap().get(&view.entry.r#ref).unwrap();
        assert_eq!(after.entry.title, "Alpha, revised");
    }

    #[test]
    fn an_edit_with_nothing_to_do_is_refused() {
        let (_dir, ctx) = store();
        let view = add(&ctx, "Alpha");
        let txn = ctx.txn().unwrap();
        assert!(matches!(
            update(&txn, &view.entry.r#ref, Edit::default(), NOW),
            Err(StoreError::InvalidInput(_))
        ));
    }

    #[test]
    fn every_operation_refuses_a_stale_revision_without_writing() {
        let (_dir, ctx) = store();
        let view = add(&ctx, "Alpha");
        let txn = ctx.txn().unwrap();
        let edit = || Edit {
            note: Some("note".into()),
            ..Default::default()
        };
        let changed = update(&txn, &view.entry.r#ref, edit(), LATER).unwrap();
        let target = Target::Existing(&view.entry.r#ref, Some(&view.rev));
        assert!(matches!(
            save(&txn, target, edit(), LATER),
            Err(StoreError::StaleRevision { .. })
        ));
        assert_eq!(txn.store().get(&view.entry.r#ref).unwrap().rev, changed.rev);
    }
}
