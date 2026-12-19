//! Creating entries, and creating the store.

use usage::{Args, RunWith};

use crate::cli::AppCtx;
use crate::format;
use crate::ops;
use crate::store::{Result, StoreError};

pub(super) fn description(value: Option<String>) -> Result<Option<String>> {
    match value.as_deref() {
        Some("-") => Ok(Some(
            std::io::read_to_string(std::io::stdin()).map_err(StoreError::Io)?,
        )),
        _ => Ok(value),
    }
}

/// Initialize .tasks/ here
#[derive(Args, Debug)]
pub struct Init {
    /// Initialize even if a store already exists here
    #[usage(long)]
    pub force: bool,
}

impl RunWith<AppCtx> for Init {
    type Output = miette::Result<()>;

    fn run_with(self, ctx: AppCtx) -> Self::Output {
        if ctx.store.exists && !self.force {
            let existing = ctx.store.tasks_dir.display().to_string();
            return Err(ctx.fail(
                "init",
                crate::output::code::INVALID_INPUT,
                &format!("a store already exists at {existing}"),
                &serde_json::Value::Null,
                Vec::new(),
            ));
        }
        ctx.store.txn_init()?;
        let path = ctx.store.tasks_dir.display().to_string();
        ctx.emit(
            "init",
            &serde_json::json!({ "store": path, "format": crate::store::FORMAT }),
            None,
            Vec::new(),
            || format!("initialized {path}/"),
        );
        Ok(())
    }
}

/// Create a task
#[derive(Args, Debug)]
pub struct Add {
    /// What needs doing
    pub title: String,
    /// Task description, or - to read it from stdin
    #[usage(short = 'd', long)]
    pub description: Option<String>,
    /// Labels, comma-separated
    #[usage(short = 'l', long, delimiter = ',')]
    pub label: Vec<String>,
    /// A ref this task waits on
    #[usage(short = 'b', long = "blocked-by", value_name = "REF")]
    pub blocked_by: Vec<String>,
    /// Print only the new ref
    #[usage(short = 'q', long)]
    pub quiet: bool,
}

impl RunWith<AppCtx> for Add {
    type Output = miette::Result<()>;

    fn run_with(self, ctx: AppCtx) -> Self::Output {
        ctx.require_store()?;
        let quiet = self.quiet;
        let edit = ops::Edit {
            description: description(self.description)?,
            labels: self.label,
            add_blockers: self.blocked_by,
            ..Default::default()
        };
        let view = ops::save(
            &ctx.store.txn()?,
            ops::Target::New(&self.title),
            edit,
            &ctx.now(),
        )?;
        let new_ref = view.entry.r#ref.clone();
        let rev = view.rev.clone();
        let title = format::truncate(&view.entry.title, 70);
        ctx.emit("add", &view, Some(rev), Vec::new(), move || {
            if quiet {
                new_ref
            } else {
                format!("{new_ref}  {title}")
            }
        });
        Ok(())
    }
}
