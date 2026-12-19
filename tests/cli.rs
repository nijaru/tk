use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Output, Stdio},
    time::Duration,
};
use tempfile::TempDir;

fn tk(dir: &Path) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_tk"));
    cmd.current_dir(dir).env_remove("TK_TASKS_DIR");
    cmd
}
fn success(out: Output) -> String {
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap().trim_end().to_owned()
}
fn run(dir: &Path, args: &[&str]) -> String {
    success(tk(dir).args(args).output().unwrap())
}
fn fail(dir: &Path, args: &[&str]) -> String {
    let out = tk(dir).args(args).output().unwrap();
    assert!(!out.status.success(), "unexpected success: {args:?}");
    assert!(out.stdout.is_empty());
    String::from_utf8(out.stderr).unwrap()
}
fn store() -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    run(dir.path(), &["init"]);
    dir
}
fn show(dir: &Path, id: &str) -> Value {
    serde_json::from_str(&run(dir, &["-j", "show", id])).unwrap()
}
fn pipe(dir: &Path, args: &[&str], text: &str) -> String {
    let mut child = tk(dir)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(text.as_bytes())
        .unwrap();
    success(child.wait_with_output().unwrap())
}

#[test]
fn list_aligns_annotations_by_display_width_without_trailing_spaces() {
    let tmp = store();
    let d = tmp.path();
    let a = run(d, &["add", "東京", "-l", "ui"]);
    let b = run(d, &["add", "Review", "--after", &a]);
    let c = run(d, &["add", "Plain"]);
    let rows = run(d, &[]);
    assert!(
        rows.lines()
            .any(|line| line == format!("{a}  東京    [ui]"))
    );
    assert!(
        rows.lines()
            .any(|line| line == format!("{b}  Review  after {a}"))
    );
    assert!(rows.lines().any(|line| line == format!("{c}  Plain")));
    assert_eq!(run(d, &["ls", "東京"]), format!("{a}  東京  [ui]"));
}

#[test]
fn capture_resume_and_close() {
    let tmp = store();
    let d = tmp.path();
    assert_eq!(run(d, &["-j"]), "[]");
    let id = pipe(
        d,
        &["add", "Ship", "-d", "-", "-l", "api,ui,api"],
        "Requirements:\n  Retry\n",
    );
    assert_eq!(id.len(), 4);
    assert_eq!(run(d, &[]), format!("{id}  Ship  [api, ui]"));
    assert_eq!(run(d, &["ls", "RETRY", "-l", "ui"]), run(d, &[]));
    assert!(run(d, &["ls", "-l", "u"]).is_empty());
    pipe(d, &["note", &id, "-"], "Investigated\nTimeout");
    assert!(run(d, &["ls", "timeout"]).contains(&id));
    let rows: Value = serde_json::from_str(&run(d, &["ls", "-j"])).unwrap();
    assert_eq!(rows[0]["ref"], id);
    assert!(rows[0].get("log").is_none() && rows[0].get("description").is_none());
    run(d, &["done", &id, "Verified"]);
    assert!(run(d, &[]).is_empty());
    assert!(run(d, &["ls", "-a"]).contains("done"));
    let task = show(d, &id);
    assert_eq!(task["description"], "Requirements:\n  Retry");
    assert_eq!(task["log"][1]["msg"], "Verified");
    fail(d, &["drop", &id, "wrong"]);
    assert_eq!(task, show(d, &id));
    run(d, &["reopen", &id]);
    assert!(show(d, &id)["done"].is_null());
    run(d, &["drop", &id, "Superseded"]);
    assert_eq!(show(d, &id)["state"], "dropped");
}

#[test]
fn list_orders_instants_without_rewriting_original_timestamps() {
    let tmp = store();
    let d = tmp.path();
    let stamps = [
        "2026-01-01T12:00:00+05:00",
        "2026-01-01T09:00:00.000000001Z",
        "2026-01-01T09:00:00Z",
        "2026-01-01T08:00:00",
        "2026-01-01",
    ];
    for ts in stamps {
        let id = run(d, &["add", ts]);
        let mut task = show(d, &id);
        task["updated"] = ts.into();
        task["log"] = json!([{"ts":ts,"msg":"test"}]);
        std::fs::write(d.join(format!(".tasks/{id}.json")), task.to_string()).unwrap();
        if ts == stamps[0] {
            assert!(run(d, &["show", &id]).contains("2026-01-01 07:00 UTC"));
        }
    }
    let rows: Vec<Value> = serde_json::from_str(&run(d, &["-j"])).unwrap();
    let times: Vec<_> = rows
        .iter()
        .map(|t| t["updated"].as_str().unwrap())
        .collect();
    assert_eq!(
        times,
        [stamps[1], stamps[2], stamps[3], stamps[0], stamps[4]]
    );
}

#[test]
fn exact_refs_only_and_guarded_replacements() {
    let tmp = store();
    let d = tmp.path();
    let id = run(d, &["add", "First"]);
    let task = show(d, &id);
    let stamp = task["updated"].as_str().unwrap();
    for arg in ["First", "Fir", &id[..3], "", "../a"] {
        fail(d, &["done", arg]);
    }
    fail(d, &["edit", &id]);
    fail(d, &["note", &id, "  "]);
    fail(d, &["edit", &id, "-t", "bad\nrow"]);
    assert_eq!(show(d, &id), task);
    run(
        d,
        &[
            "edit",
            &id,
            "-t",
            "Next",
            "-d",
            "abc",
            "-l",
            "a,b",
            "--if-updated",
            stamp,
        ],
    );
    assert!(fail(d, &["edit", &id, "-t", "lost", "--if-updated", stamp]).contains("changed"));
    run(d, &["edit", &id, "-d", "", "-l", ""]);
    let updated = show(d, &id);
    assert_eq!(updated["title"], "Next");
    assert_eq!(updated["labels"], json!([]));
    assert!(updated.get("description").is_none());
}

#[test]
fn prerequisites_are_validated_before_writing() {
    let tmp = store();
    let d = tmp.path();
    fail(d, &["add", "Partial", "--after", "missing"]);
    assert!(run(d, &[]).is_empty());
    let a = run(d, &["add", "A"]);
    let b = run(d, &["add", "B", "--after", &a]);
    let c = run(d, &["add", "C", "--after", &format!("{a},{b}")]);
    let before = show(d, &a);
    for dep in [&a, &c, &format!("{c},bad")] {
        fail(d, &["edit", &a, "-t", "oops", "--after", dep]);
    }
    assert_eq!(before, show(d, &a));
    run(d, &["drop", &a]);
    assert!(run(d, &["ls", "--ready"]).is_empty());
    run(d, &["reopen", &a]);
    run(d, &["done", &a]);
    assert_eq!(run(d, &["ls", "-r"]), format!("{b}  B"));
    let other = run(d, &["add", "Also waiting", "--after", &b]);
    fs::remove_file(d.join(format!(".tasks/{b}.json"))).unwrap();
    assert!(fail(d, &["check"]).contains(&b));
    assert!(run(d, &["ls", "-r"]).is_empty());
    assert!(run(d, &["show", &c]).contains("missing"));
    run(d, &["edit", &c, "--after", ""]);
    fail(d, &["check"]);
    run(d, &["edit", &other, "--after", ""]);
    run(d, &["check"]);
}

#[test]
fn store_discovery_stops_at_git_and_refuses_foreign_data() {
    let tmp = store();
    let d = tmp.path();
    let sub = d.join("sub");
    fs::create_dir(&sub).unwrap();
    let id = run(&sub, &["add", "parent"]);
    assert!(run(d, &[]).contains(&id));
    fs::write(sub.join(".git"), "gitdir: elsewhere").unwrap();
    fail(&sub, &[]);
    fail(d, &["-C", "sub", "add", "wrong store"]);
    let store = sub.join(".tasks");
    fs::create_dir(&store).unwrap();
    fs::write(store.join("config.json"), "{}").unwrap();
    fail(&sub, &["init"]);
    fail(&sub, &["add", "bad"]);
    assert!(!store.join(".tk.json").exists());
    fs::write(store.join(".tk.json"), r#"{"format":99}"#).unwrap();
    fail(&sub, &["init"]);
    fail(&sub, &["ls"]);
}

#[test]
fn malformed_or_duplicate_files_never_produce_a_partial_queue() {
    let tmp = store();
    let d = tmp.path();
    let id = run(d, &["add", "A"]);
    let path = d.join(format!(".tasks/{id}.json"));
    let other = d.join(format!(".tasks/{id}-copy.json"));
    fs::copy(&path, &other).unwrap();
    assert!(fail(d, &["-j"]).contains("duplicate"));
    fail(d, &["note", &id, "bad"]);
    fs::write(&other, "{").unwrap();
    fail(d, &["check"]);
    fail(d, &["ls"]);
    fs::remove_file(other).unwrap();
    let mut task = show(d, &id);
    task["extra"] = json!({"x":1});
    fs::write(path, task.to_string()).unwrap();
    run(d, &["note", &id, "ok"]);
    assert_eq!(show(d, &id)["extra"], task["extra"]);
}

#[test]
fn concurrent_creates_and_notes() {
    let tmp = store();
    let d = tmp.path();
    let launch = |args: &[&str]| tk(d).args(args).stdout(Stdio::piped()).spawn().unwrap();
    let children: Vec<_> = (0..8).map(|_| launch(&["add", "Same title"])).collect();
    let mut ids: Vec<_> = children
        .into_iter()
        .map(|c| success(c.wait_with_output().unwrap()))
        .collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), 8);
    let children: Vec<_> = ids
        .iter()
        .map(|id| launch(&["note", &ids[0], id]))
        .collect();
    for child in children {
        success(child.wait_with_output().unwrap());
    }
    let task = show(d, &ids[0]);
    let mut notes: Vec<_> = task["log"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["msg"].as_str().unwrap())
        .collect();
    notes.sort();
    assert_eq!(notes, ids);
}

#[test]
fn concurrent_opposite_dependencies_cannot_form_a_cycle() {
    let tmp = store();
    let d = tmp.path();
    let a = run(d, &["add", "A"]);
    let b = run(d, &["add", "B"]);
    let children = [(&a, &b), (&b, &a)].map(|(x, y)| {
        tk(d)
            .args(["edit", x, "--after", y])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap()
    });
    assert_eq!(
        children
            .map(|mut child| child.wait().unwrap().success())
            .iter()
            .filter(|&&ok| ok)
            .count(),
        1
    );
    run(d, &["check"]);
}

#[test]
fn a_held_lock_blocks_writes_not_reads() {
    let tmp = store();
    let d = tmp.path();
    let lock = fs::File::options()
        .read(true)
        .write(true)
        .open(d.join(".tasks/.lock"))
        .unwrap();
    lock.lock().unwrap();
    let mut writer = tk(d)
        .args(["add", "Later"])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    std::thread::sleep(Duration::from_millis(120));
    assert!(writer.try_wait().unwrap().is_none());
    assert!(run(d, &[]).is_empty());
    drop(lock);
    success(writer.wait_with_output().unwrap());
    assert!(run(d, &[]).contains("Later"));
}
