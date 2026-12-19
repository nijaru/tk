use anyhow::{Result, bail, ensure};
use chrono::{DateTime, NaiveDate, NaiveDateTime, Utc};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    path::PathBuf,
};

pub type Tasks = BTreeMap<String, Task>;
const ALPHABET: &[u8] = b"0123456789abcdefghjkmnpqrstvwxyz";

#[derive(Default, Deserialize, Serialize, PartialEq, Eq, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub enum State {
    #[default]
    Open,
    Done,
    Dropped,
}

impl State {
    pub fn name(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Done => "done",
            Self::Dropped => "dropped",
        }
    }
}

#[derive(Deserialize, Serialize)]
pub struct Note {
    pub ts: String,
    pub msg: String,
}

#[derive(Default, Deserialize, Serialize)]
pub struct Task {
    #[serde(skip)]
    pub path: PathBuf,
    pub r#ref: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    pub state: State,
    pub labels: Vec<String>,
    pub created: String,
    pub updated: String,
    pub done: Option<String>,
    pub blocked_by: Vec<String>,
    pub log: Vec<Note>,
    #[serde(flatten)]
    extra: BTreeMap<String, serde_json::Value>,
}

// Legacy dates and zone-less times use UTC. Keep the original spelling on disk
// and in JSON: callers can pass updated straight back to --if-updated.
pub fn timestamp(ts: &str) -> Result<DateTime<Utc>> {
    if let Ok(stamp) = DateTime::parse_from_rfc3339(ts) {
        return Ok(stamp.to_utc());
    }
    if let Ok(local) = ts.parse::<NaiveDateTime>() {
        return Ok(local.and_utc());
    }
    if let Ok(date) = ts.parse::<NaiveDate>() {
        return Ok(date.and_time(chrono::NaiveTime::MIN).and_utc());
    }
    bail!("invalid timestamp: {ts}")
}

impl Task {
    pub fn new(tasks: &Tasks, title: String, now: &str) -> Result<Self> {
        for _ in 0..128 {
            let id: String = rand::random::<[u8; 4]>()
                .map(|n| ALPHABET[usize::from(n % 32)] as char)
                .into_iter()
                .collect();
            if !tasks.contains_key(&id) && !tasks.values().any(|t| t.blocked_by.contains(&id)) {
                return Ok(Self {
                    r#ref: id,
                    title,
                    created: now.into(),
                    ..Self::default()
                });
            }
        }
        bail!("could not allocate a free task ref")
    }

    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.r#ref.len() == 4 && self.r#ref.bytes().all(|b| ALPHABET.contains(&b)),
            "invalid ref: {}",
            self.r#ref
        );
        ensure!(
            !self.title.trim().is_empty() && !self.title.contains(char::is_control),
            "expected a nonempty, single-line title"
        );
        ensure!(
            self.labels
                .iter()
                .all(|l| !l.trim().is_empty() && !l.contains(char::is_control)),
            "invalid label"
        );
        ensure!(
            (self.state == State::Open) == self.done.is_none(),
            "inconsistent completion date"
        );
        for ts in [&self.created, &self.updated]
            .into_iter()
            .chain(&self.done)
            .chain(self.log.iter().map(|n| &n.ts))
        {
            timestamp(ts)?;
        }
        Ok(())
    }

    pub fn matches(&self, query: &str) -> bool {
        query.is_empty()
            || [&self.r#ref, &self.title, &self.description]
                .into_iter()
                .chain(&self.labels)
                .chain(self.log.iter().map(|n| &n.msg))
                .any(|s| s.to_lowercase().contains(query))
    }

    pub fn waiting<'a>(&'a self, tasks: &Tasks) -> Vec<&'a str> {
        self.blocked_by
            .iter()
            .filter(|id| !tasks.get(*id).is_some_and(|t| t.state == State::Done))
            .map(String::as_str)
            .collect()
    }
}

// Enter and leave explicitly: a long chain must not consume the call stack.
pub fn check_links<'a>(tasks: &'a Tasks, roots: impl IntoIterator<Item = &'a Task>) -> Result<()> {
    let mut visited = HashSet::new();
    let mut active = HashSet::new();
    for root in roots {
        let mut stack = vec![(root, false)];
        while let Some((task, leaving)) = stack.pop() {
            let id = &task.r#ref;
            if leaving {
                active.remove(id);
                visited.insert(id);
            } else if !visited.contains(id) {
                ensure!(active.insert(id), "prerequisite cycle through {id}");
                stack.push((task, true));
                for dep in &task.blocked_by {
                    let Some(next) = tasks.get(dep) else {
                        bail!("{id}: missing prerequisite {dep}")
                    };
                    stack.push((next, false));
                }
            }
        }
    }
    Ok(())
}
