//! Convert CLI arguments to one task change.
use crate::cli::AppCtx;
use crate::format;
use crate::model::State;
use crate::ops::{self, Edit as Fields, Target};
use usage::{Args, RunWith};

fn update(
    ctx: &AppCtx,
    command: &'static str,
    input: &str,
    rev: Option<String>,
    fields: Fields,
) -> miette::Result<()> {
    let target = Target::Existing(input, rev.as_deref());
    let view = ops::save(&ctx.store.txn()?, target, fields, &ctx.now())?;
    ctx.emit(command, &view, Some(view.rev.clone()), Vec::new(), || {
        format::render_summary(&view)
    });
    Ok(())
}

/// Add a log entry to a task
#[derive(Args, Debug)]
pub struct Note {
    /// Ref, or part of a title
    pub r#ref: String,
    /// What happened, in one line
    pub message: Vec<String>,
    /// Refuse if the entry changed since this revision was read
    #[usage(long = "if-rev", value_name = "REV")]
    pub if_rev: Option<String>,
}

impl RunWith<AppCtx> for Note {
    type Output = miette::Result<()>;

    fn run_with(self, ctx: AppCtx) -> Self::Output {
        update(
            &ctx,
            "note",
            &self.r#ref,
            self.if_rev,
            Fields {
                note: Some(self.message.join(" ")),
                ..Default::default()
            },
        )
    }
}

/// Mark a task done
#[derive(Args, Debug)]
pub struct Done {
    /// Ref, or part of a title
    pub r#ref: String,
    /// Optional outcome to append to the log
    pub message: Option<String>,
    /// Refuse if the entry changed since this revision was read
    #[usage(long = "if-rev", value_name = "REV")]
    pub if_rev: Option<String>,
}

impl RunWith<AppCtx> for Done {
    type Output = miette::Result<()>;

    fn run_with(self, ctx: AppCtx) -> Self::Output {
        update(
            &ctx,
            "done",
            &self.r#ref,
            self.if_rev,
            Fields {
                state: Some(State::Done),
                note: self.message,
                ..Default::default()
            },
        )
    }
}

/// Drop a task without doing it
#[derive(Args, Debug)]
pub struct Drop {
    /// Ref, or part of a title
    pub r#ref: String,
    /// Optional outcome to append to the log
    pub message: Option<String>,
    /// Refuse if the entry changed since this revision was read
    #[usage(long = "if-rev", value_name = "REV")]
    pub if_rev: Option<String>,
}

impl RunWith<AppCtx> for Drop {
    type Output = miette::Result<()>;

    fn run_with(self, ctx: AppCtx) -> Self::Output {
        update(
            &ctx,
            "drop",
            &self.r#ref,
            self.if_rev,
            Fields {
                state: Some(State::Dropped),
                note: self.message,
                ..Default::default()
            },
        )
    }
}

/// Reopen a done or dropped task
#[derive(Args, Debug)]
pub struct Open {
    /// Ref, or part of a title
    pub r#ref: String,
    /// Refuse if the entry changed since this revision was read
    #[usage(long = "if-rev", value_name = "REV")]
    pub if_rev: Option<String>,
}

impl RunWith<AppCtx> for Open {
    type Output = miette::Result<()>;

    fn run_with(self, ctx: AppCtx) -> Self::Output {
        update(
            &ctx,
            "open",
            &self.r#ref,
            self.if_rev,
            Fields {
                state: Some(State::Open),
                ..Default::default()
            },
        )
    }
}

/// Add or remove labels: +add, -remove
///
/// Deltas only. Replacing a whole label set is `tk edit --label`, so a stray
/// `tk label a7b3 urgent` cannot quietly drop the labels someone else added.
#[derive(Args, Debug)]
pub struct Label {
    /// Ref, or part of a title
    pub r#ref: String,
    /// +add or -remove
    #[usage(required)]
    pub changes: Vec<String>,
    /// Refuse if the entry changed since this revision was read
    #[usage(long = "if-rev", value_name = "REV")]
    pub if_rev: Option<String>,
}

impl RunWith<AppCtx> for Label {
    type Output = miette::Result<()>;

    fn run_with(self, ctx: AppCtx) -> Self::Output {
        for change in &self.changes {
            if !change.starts_with(['+', '-']) || change[1..].trim().is_empty() {
                return Err(crate::store::StoreError::InvalidInput(
                    "labels change by delta: use +tag or -tag (tk edit --label replaces the set)"
                        .into(),
                )
                .into());
            }
        }
        update(
            &ctx,
            "label",
            &self.r#ref,
            self.if_rev,
            Fields {
                labels: self.changes,
                ..Default::default()
            },
        )
    }
}

/// Add a blocker dependency
#[derive(Args, Debug)]
pub struct Block {
    /// Ref, or part of a title
    pub r#ref: String,
    /// What it waits on: one or more refs or title fragments
    #[usage(required)]
    pub blocker: Vec<String>,
    /// Refuse if the entry changed since this revision was read
    #[usage(long = "if-rev", value_name = "REV")]
    pub if_rev: Option<String>,
}

impl RunWith<AppCtx> for Block {
    type Output = miette::Result<()>;

    fn run_with(self, ctx: AppCtx) -> Self::Output {
        update(
            &ctx,
            "block",
            &self.r#ref,
            self.if_rev,
            Fields {
                add_blockers: self.blocker,
                ..Default::default()
            },
        )
    }
}

/// Remove a blocker dependency
#[derive(Args, Debug)]
pub struct Unblock {
    /// Ref, or part of a title
    pub r#ref: String,
    /// What it no longer waits on
    #[usage(required)]
    pub blocker: Vec<String>,
    /// Refuse if the entry changed since this revision was read
    #[usage(long = "if-rev", value_name = "REV")]
    pub if_rev: Option<String>,
}

impl RunWith<AppCtx> for Unblock {
    type Output = miette::Result<()>;

    fn run_with(self, ctx: AppCtx) -> Self::Output {
        update(
            &ctx,
            "unblock",
            &self.r#ref,
            self.if_rev,
            Fields {
                remove_blockers: self.blocker,
                ..Default::default()
            },
        )
    }
}

/// Edit a task's fields in one write
#[derive(Args, Debug)]
pub struct Edit {
    /// Ref, or part of a title
    pub r#ref: String,
    /// New title
    #[usage(short = 't', long)]
    pub title: Option<String>,
    /// New description, - for stdin, or an empty string to clear
    #[usage(short = 'd', long)]
    pub description: Option<String>,
    /// Replace the whole label set
    #[usage(short = 'l', long, delimiter = ',')]
    pub label: Vec<String>,
    /// Add labels
    #[usage(long = "add-label", delimiter = ',')]
    pub add_label: Vec<String>,
    /// Remove labels
    #[usage(long = "remove-label", delimiter = ',')]
    pub remove_label: Vec<String>,
    /// Replace the blockers
    #[usage(short = 'b', long = "blocked-by", value_name = "REF")]
    pub blocked_by: Vec<String>,
    /// Add one blocker
    #[usage(long = "add-block", value_name = "REF")]
    pub add_block: Vec<String>,
    /// Remove one blocker
    #[usage(long = "remove-block", value_name = "REF")]
    pub remove_block: Vec<String>,
    /// Add a log entry along with the rest
    #[usage(short = 'n', long)]
    pub note: Option<String>,
    /// Refuse if the entry changed since this revision was read
    #[usage(long = "if-rev", value_name = "REV")]
    pub if_rev: Option<String>,
}

impl RunWith<AppCtx> for Edit {
    type Output = miette::Result<()>;

    fn run_with(self, ctx: AppCtx) -> Self::Output {
        let mut labels = self.label;
        labels.extend(self.add_label.into_iter().map(|s| format!("+{s}")));
        labels.extend(self.remove_label.into_iter().map(|s| format!("-{s}")));
        update(
            &ctx,
            "edit",
            &self.r#ref,
            self.if_rev,
            Fields {
                title: self.title,
                description: super::add::description(self.description)?,
                labels,
                blockers: (!self.blocked_by.is_empty()).then_some(self.blocked_by),
                add_blockers: self.add_block,
                remove_blockers: self.remove_block,
                note: self.note,
                ..Default::default()
            },
        )
    }
}
