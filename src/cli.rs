use usage::{Args, Cli, Subcommands};

/// Track work in .tasks/. Run tk alone to see open tasks, most recently updated first.
#[derive(Cli)]
#[usage(bin = "tk", version)]
pub struct Cli {
    /// Print compact JSON instead of text
    #[usage(short = 'j', long, global)]
    pub json: bool,
    /// Run from this directory
    #[usage(short = 'C', long, global)]
    pub dir: Option<String>,
    #[usage(subcommand)]
    pub command: Option<Command>,
}

#[derive(Subcommands)]
pub enum Command {
    /// Create a store here
    Init(Empty),
    /// Create a task and print its ref
    Add(Add),
    /// Search titles, descriptions, labels and notes
    Ls(List),
    /// Read a task and its history
    Show(Ref),
    /// Replace only the specified fields
    Edit(Edit),
    /// Append a progress note
    Note(Note),
    /// Complete a task with an optional outcome
    Done(Close),
    /// Abandon a task with an optional reason
    Drop(Close),
    /// Return a closed task to the open list
    Reopen(Ref),
    /// Validate the store and its prerequisites
    Check(Empty),
}

#[derive(Args)]
pub struct Empty {}

#[derive(Args, Default)]
pub struct List {
    /// Case-insensitive substring or ref
    pub query: Option<String>,
    /// Include completed and dropped tasks
    #[usage(short = 'a', long)]
    pub all: bool,
    /// Only open tasks whose prerequisites are done
    #[usage(short = 'r', long)]
    pub ready: bool,
    /// Require this exact label
    #[usage(short = 'l', long)]
    pub label: Option<String>,
}

#[derive(Args)]
pub struct Add {
    /// A single line of text
    pub title: String,
    /// Description, or - for stdin
    #[usage(short = 'd', long)]
    pub description: Option<String>,
    /// Comma-separated labels
    #[usage(short = 'l', long)]
    pub labels: Option<String>,
    /// Comma-separated prerequisite refs
    #[usage(long)]
    pub after: Option<String>,
}

#[derive(Args)]
pub struct Edit {
    /// Exact task ref
    pub r#ref: String,
    /// New title
    #[usage(short = 't', long)]
    pub title: Option<String>,
    /// Description, - for stdin, or empty to clear
    #[usage(short = 'd', long)]
    pub description: Option<String>,
    /// Comma-separated labels, or empty to clear
    #[usage(short = 'l', long)]
    pub labels: Option<String>,
    /// Comma-separated prerequisite refs, or empty to clear
    #[usage(long)]
    pub after: Option<String>,
    /// Only edit if updated still matches this timestamp
    #[usage(long = "if-updated")]
    pub if_updated: Option<String>,
}

#[derive(Args)]
pub struct Ref {
    /// Exact task ref
    pub r#ref: String,
}

#[derive(Args)]
pub struct Note {
    /// Exact task ref
    pub r#ref: String,
    /// Note text, or - for stdin
    pub message: String,
}

#[derive(Args)]
pub struct Close {
    /// Exact task ref
    pub r#ref: String,
    /// Outcome, or - for stdin
    pub message: Option<String>,
}

#[test]
fn help() {
    insta::assert_snapshot!(usage::test::help_tree(Cli::spec(), usage::test::Page::Long));
}
