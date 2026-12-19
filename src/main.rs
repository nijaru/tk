mod cli;
mod model;
mod store;

use anyhow::{Context, Result, ensure};
use cli::{Cli, Command, List};
use model::{Note, State, Task, Tasks};
use serde_json::json;
use std::{
    env,
    io::{self, Write},
};
use unicode_width::UnicodeWidthStr;

fn main() -> std::process::ExitCode {
    match run(Cli::parse()) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e)
            if e.downcast_ref::<io::Error>()
                .is_some_and(|e| e.kind() == io::ErrorKind::BrokenPipe) =>
        {
            std::process::ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("tk: {e:#}");
            std::process::ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<()> {
    if let Some(dir) = cli.dir {
        env::set_current_dir(dir)?;
    }
    let cmd = cli.command.unwrap_or(Command::Ls(List::default()));
    let dir = store::locate(matches!(cmd, Command::Init(_)))?;
    let mut out = io::stdout().lock();
    if matches!(cmd, Command::Init(_)) {
        store::init(&dir)?;
        if cli.json {
            writeln!(out, "{}", json!({"path":dir}))?;
        } else {
            writeln!(out, "{}", dir.display())?;
        }
        return Ok(());
    }
    store::verify(&dir)?;
    let write =
        |edit: Change| -> Result<Task> { store::change(&dir, |tasks, now| edit.apply(tasks, now)) };
    let task = match cmd {
        Command::Init(_) => unreachable!(),
        Command::Ls(list) => return list_tasks(&mut out, &store::load(&dir)?, list, cli.json),
        Command::Check(_) => {
            let tasks = store::load(&dir)?;
            model::check_links(&tasks, tasks.values())?;
            if cli.json {
                writeln!(out, "{}", json!({"tasks":tasks.len()}))?;
            } else {
                writeln!(out, "ok: {} tasks", tasks.len())?;
            }
            return Ok(());
        }
        Command::Show(arg) => {
            let tasks = store::load(&dir)?;
            let task = tasks.get(&arg.r#ref).with_context(|| missing(&arg.r#ref))?;
            if cli.json {
                writeln!(out, "{}", serde_json::to_string(task)?)?;
            } else {
                show(&mut out, task, &tasks)?;
            }
            return Ok(());
        }
        Command::Add(mut a) => {
            a.description = a.description.map(text).transpose()?;
            write(Change::Add(a))?
        }
        Command::Edit(mut e) => {
            e.description = e.description.map(text).transpose()?;
            write(Change::Edit(e))?
        }
        Command::Note(n) => write(Change::Progress(n.r#ref, None, Some(text(n.message)?)))?,
        Command::Done(c) => write(Change::Progress(
            c.r#ref,
            Some(State::Done),
            c.message.map(text).transpose()?,
        ))?,
        Command::Drop(c) => write(Change::Progress(
            c.r#ref,
            Some(State::Dropped),
            c.message.map(text).transpose()?,
        ))?,
        Command::Reopen(r) => write(Change::Progress(r.r#ref, Some(State::Open), None))?,
    };
    if cli.json {
        writeln!(out, "{}", serde_json::to_string(&task)?)?;
    } else {
        writeln!(out, "{}", task.r#ref)?;
    }
    Ok(())
}

fn missing(id: &str) -> String {
    format!("no task with ref {id:?}; use tk ls -a to find its exact ref")
}

fn text(s: String) -> Result<String> {
    if s != "-" {
        return Ok(s);
    }
    let input = io::read_to_string(io::stdin().lock())?;
    ensure!(!input.trim().is_empty(), "empty input on stdin");
    Ok(input.trim_end_matches(['\r', '\n']).to_owned())
}

fn csv(s: &str) -> Result<Vec<String>> {
    if s.is_empty() {
        return Ok(vec![]);
    }
    let mut items: Vec<_> = s.split(',').map(|v| v.trim().to_owned()).collect();
    ensure!(
        !items.iter().any(String::is_empty),
        "empty item in comma-separated list"
    );
    items.sort();
    items.dedup();
    Ok(items)
}

enum Change {
    Add(cli::Add),
    Edit(cli::Edit),
    Progress(String, Option<State>, Option<String>),
}

impl Change {
    fn apply(self, tasks: &mut Tasks, now: &str) -> Result<Task> {
        match self {
            Self::Add(a) => {
                let mut task = Task::new(tasks, a.title.trim().into(), now)?;
                task.description = a.description.unwrap_or_default();
                task.labels = csv(&a.labels.unwrap_or_default())?;
                task.blocked_by = csv(&a.after.unwrap_or_default())?;
                Ok(task)
            }
            Self::Edit(e) => {
                ensure!(
                    e.title.is_some()
                        || e.description.is_some()
                        || e.labels.is_some()
                        || e.after.is_some(),
                    "specify a field to edit"
                );
                let mut task = tasks.remove(&e.r#ref).with_context(|| missing(&e.r#ref))?;
                if let Some(expected) = e.if_updated {
                    ensure!(
                        task.updated == expected,
                        "task changed; read it again before editing"
                    );
                }
                if let Some(title) = e.title {
                    task.title = title.trim().into();
                }
                if let Some(desc) = e.description {
                    task.description = desc;
                }
                if let Some(labels) = e.labels {
                    task.labels = csv(&labels)?;
                }
                if let Some(after) = e.after {
                    task.blocked_by = csv(&after)?;
                }
                Ok(task)
            }
            Self::Progress(id, state, message) => {
                let mut task = tasks.remove(&id).with_context(|| missing(&id))?;
                if let Some(state) = state {
                    ensure!(
                        (task.state == State::Open) != (state == State::Open),
                        "{id} is already {}; {}",
                        task.state.name(),
                        if state == State::Open {
                            "nothing to reopen"
                        } else {
                            "reopen it first"
                        }
                    );
                    task.state = state;
                    task.done = (state != State::Open).then(|| now.into());
                }
                if let Some(msg) = message {
                    ensure!(!msg.trim().is_empty(), "empty note");
                    task.log.push(Note {
                        ts: now.into(),
                        msg,
                    });
                }
                Ok(task)
            }
        }
    }
}

fn list_tasks(out: &mut impl Write, tasks: &Tasks, list: List, json: bool) -> Result<()> {
    ensure!(!(list.all && list.ready), "choose either --all or --ready");
    let query = list.query.unwrap_or_default().to_lowercase();
    let mut rows: Vec<_> = tasks
        .values()
        .filter(|t| {
            (list.all || t.state == State::Open)
                && list.label.as_ref().is_none_or(|l| t.labels.contains(l))
                && t.matches(&query)
        })
        .map(|t| Ok((model::timestamp(&t.updated)?, t, t.waiting(tasks))))
        .collect::<Result<_>>()?;
    rows.retain(|(_, _, waiting)| !list.ready || waiting.is_empty());
    rows.sort_by_key(|(stamp, _, _)| std::cmp::Reverse(*stamp));
    if json {
        let summaries: Vec<_> = rows
            .into_iter()
            .map(|(_, t, waiting)| {
                json!({
                    "ref": t.r#ref, "title": t.title, "state": t.state,
                    "labels": t.labels, "waiting": waiting, "updated": t.updated
                })
            })
            .collect();
        writeln!(out, "{}", serde_json::to_string(&summaries)?)?;
        return Ok(());
    }

    // One long title shouldn't push every other row's metadata off screen.
    let width = rows
        .iter()
        .map(|(_, t, _)| t.title.width())
        .max()
        .unwrap_or(0)
        .min(48);
    for (_, t, waiting) in rows {
        write!(out, "{}  ", t.r#ref)?;
        if list.all {
            write!(out, "{:<7}  ", t.state.name())?;
        }
        write!(out, "{}", t.title)?;
        let blocked = t.state == State::Open && !waiting.is_empty();
        if blocked || !t.labels.is_empty() {
            write!(
                out,
                "{:pad$}",
                "",
                pad = width.saturating_sub(t.title.width())
            )?;
        }
        if !t.labels.is_empty() {
            write!(out, "  [{}]", t.labels.join(", "))?;
        }
        if blocked {
            write!(out, "  after {}", waiting.join(", "))?;
        }
        writeln!(out)?;
    }
    Ok(())
}

fn show(out: &mut impl Write, task: &Task, tasks: &Tasks) -> Result<()> {
    writeln!(out, "{}  {}  {}", task.r#ref, task.state.name(), task.title)?;
    if !task.labels.is_empty() {
        writeln!(out, "labels: {}", task.labels.join(", "))?;
    }
    for id in &task.blocked_by {
        match tasks.get(id) {
            Some(dep) => writeln!(out, "after: {id}  {}  {}", dep.state.name(), dep.title)?,
            None => writeln!(out, "after: {id}  missing")?,
        }
    }
    if !task.description.is_empty() {
        writeln!(out, "\n{}", task.description)?;
    }
    for note in &task.log {
        // A date-only log entry doesn't imply that someone worked at midnight.
        let format = if note.ts.len() == 10 {
            "%Y-%m-%d"
        } else {
            "%Y-%m-%d %H:%M UTC"
        };
        writeln!(
            out,
            "\n{}  {}",
            model::timestamp(&note.ts)?.format(format),
            note.msg
        )?;
    }
    Ok(())
}
