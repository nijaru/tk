use crate::model::{Task, Tasks, check_links};
use anyhow::{Context, Result, bail, ensure};
use std::{
    env,
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
};

const MARKER: &str = ".tk.json";

pub fn locate(init: bool) -> Result<PathBuf> {
    if let Some(path) = env::var_os("TK_TASKS_DIR").filter(|p| !p.is_empty()) {
        return Ok(env::current_dir()?.join(path));
    }
    let here = env::current_dir()?;
    for dir in here.ancestors() {
        let store = dir.join(".tasks");
        if init || store.try_exists()? || dir.join(".git").try_exists()? {
            return Ok(store);
        }
    }
    Ok(here.join(".tasks"))
}

fn lock(dir: &Path) -> Result<File> {
    let file = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join(".lock"))?;
    file.lock()?;
    Ok(file)
}

pub fn init(dir: &Path) -> Result<()> {
    fs::create_dir_all(dir)?;
    let _guard = lock(dir)?;
    if dir.join(MARKER).try_exists()? {
        return verify(dir);
    }
    for item in fs::read_dir(dir)? {
        let name = item?.file_name();
        ensure!(
            name == ".lock" || name == ".gitignore",
            "refusing to initialize nonempty {}",
            dir.display()
        );
    }
    let ignore = dir.join(".gitignore");
    if !ignore.try_exists()? {
        atomic(&ignore, b".lock\n.tmp.*\n")?;
    }
    atomic(&dir.join(MARKER), b"{\"format\":3}\n")
}

pub fn verify(dir: &Path) -> Result<()> {
    ensure!(dir.is_dir(), "no store at {}; run tk init", dir.display());
    let data = fs::read(dir.join(MARKER)).with_context(|| {
        format!(
            "missing or unreadable {MARKER} in {}; migrate older stores first",
            dir.display()
        )
    })?;
    ensure!(
        serde_json::from_slice::<serde_json::Value>(&data)?["format"] == 3,
        "unsupported store format in {}",
        dir.display()
    );
    Ok(())
}

fn read(path: &Path) -> Result<Task> {
    ensure!(
        path.symlink_metadata()?.is_file(),
        "expected a regular file"
    );
    let mut task: Task = serde_json::from_slice(&fs::read(path)?)?;
    task.validate()?;
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or_default();
    ensure!(
        stem.split('-').next() == Some(&task.r#ref),
        "filename disagrees with ref {}",
        task.r#ref
    );
    task.path = path.into();
    Ok(task)
}

pub fn load(dir: &Path) -> Result<Tasks> {
    let mut tasks = Tasks::new();
    for item in fs::read_dir(dir)? {
        let path = item?.path();
        if path.file_name().is_some_and(|n| n == MARKER)
            || path.extension().is_none_or(|e| e != "json")
        {
            continue;
        }
        let task = read(&path).with_context(|| path.display().to_string())?;
        if let Some(other) = tasks.insert(task.r#ref.clone(), task) {
            bail!(
                "duplicate ref in {} and {}",
                other.path.display(),
                path.display()
            );
        }
    }
    Ok(tasks)
}

pub fn change(dir: &Path, edit: impl FnOnce(&mut Tasks, &str) -> Result<Task>) -> Result<Task> {
    let _guard = lock(dir)?;
    let mut tasks = load(dir)?;
    let now = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Nanos, true);
    let mut task = edit(&mut tasks, &now)?;
    task.updated = now;
    task.validate()?;
    if task.path.as_os_str().is_empty() {
        task.path = dir.join(format!("{}.json", task.r#ref));
        ensure!(!task.path.try_exists()?, "task file already exists");
    }
    let id = task.r#ref.clone();
    tasks.insert(id.clone(), task);
    // Independent broken chains must be repairable one document at a time.
    check_links(&tasks, [&tasks[&id]])?;
    let task = tasks.remove(&id).unwrap();
    let mut data = serde_json::to_vec_pretty(&task)?;
    data.push(b'\n');
    atomic(&task.path, &data)?;
    Ok(task)
}

fn atomic(path: &Path, data: &[u8]) -> Result<()> {
    let parent = path.parent().context("missing store directory")?;
    let mut tmp = tempfile::Builder::new()
        .prefix(".tmp.")
        .tempfile_in(parent)?;
    tmp.write_all(data)?;
    tmp.as_file().sync_all()?;
    tmp.persist(path)?;
    #[cfg(unix)]
    File::open(parent)?.sync_all()?;
    Ok(())
}
