//! Checking and locating the store.

use crate::cli::AppCtx;
use crate::store;
use usage::{Args, RunWith};

/// Check store integrity (non-zero exit on findings)
#[derive(Args, Debug)]
pub struct Check {
    /// Print nothing when the store is clean
    #[usage(short = 'q', long)]
    pub quiet: bool,
}

impl RunWith<AppCtx> for Check {
    type Output = miette::Result<()>;

    fn run_with(self, ctx: AppCtx) -> Self::Output {
        ctx.require_store()?;
        let issues = store::check_integrity(&ctx.store)?;
        if issues.is_empty() {
            ctx.emit(
                "check",
                &serde_json::json!({ "clean": true, "findings": [] }),
                None,
                Vec::new(),
                || {
                    if self.quiet {
                        String::new()
                    } else {
                        "ok: the store is consistent".to_owned()
                    }
                },
            );
            return Ok(());
        }
        // A failure, reported once: the findings are both the message a human
        // reads and the `findings` array a machine reads.
        let findings = issues
            .iter()
            .map(|issue| format!("- {issue}"))
            .collect::<Vec<_>>()
            .join("\n");
        Err(ctx.fail(
            "check",
            crate::output::code::CHECK_FAILED,
            &findings,
            &serde_json::json!({ "clean": false, "findings": issues }),
            issues,
        ))
    }
}

/// Print the resolved task store location
#[derive(Args, Debug)]
pub struct StorePath;

impl RunWith<AppCtx> for StorePath {
    type Output = miette::Result<()>;

    fn run_with(self, ctx: AppCtx) -> Self::Output {
        let path = ctx.store.tasks_dir.display().to_string();
        let exists = ctx.store.exists;
        let source = ctx.store.source.name();
        ctx.emit(
            "path",
            &serde_json::json!({ "store": path, "exists": exists, "found": source }),
            None,
            Vec::new(),
            || path.clone(),
        );
        Ok(())
    }
}
