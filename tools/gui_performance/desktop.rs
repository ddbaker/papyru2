//! Computer Use supplies the actual user actions. This test launches the release
//! app, isolates its writable data, and checks evidence from two real sessions.
use std::{
    fs,
    net::TcpListener,
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result, ensure};

struct Workload {
    folder: &'static str,
    dirs: u64,
    files: u64,
}

const CURRENT: Workload = Workload {
    folder: "current_1000d_5000f_20260425_222457",
    dirs: 1000,
    files: 5000,
};

const EVENTUAL: Workload = Workload {
    folder: "eventual_3500d_50000f_20260425_222457",
    dirs: 3500,
    files: 50000,
};

const SEED: [f64; 4] = [128., 140., 900., 550.];
const FIELDS: [&str; 4] = ["x", "y", "width", "height"];
const PROFILE: &str = "log/papyru2_runtime_profile.log";
const BOOT: &str = "log/papyru2_boot_profile.log";
const BOUNDS: &str = "conf/window_position.toml";

#[test]
#[ignore = "interactive Windows test, see docs/gui_performance.md"]
fn desktop_current() -> Result<()> {
    exercise(CURRENT)
}

#[test]
#[ignore = "interactive Windows test, see docs/gui_performance.md"]
fn desktop_eventual() -> Result<()> {
    exercise(EVENTUAL)
}

fn prepare(repo: &Path, load: &Workload) -> Result<PathBuf> {
    let fixture = Path::new("target-codex/boot_profile_workloads")
        .join(load.folder)
        .join("data/user_document");
    ensure!(
        repo.join(&fixture).is_dir(),
        "Missing {}",
        fixture.display()
    );
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis();
    let relative = PathBuf::from(format!("target-codex/gui-runs/{}-{stamp}", load.files));
    let home = repo.join(&relative);
    fs::create_dir_all(home.parent().unwrap())?;
    fs::create_dir(&home)?;
    fs::create_dir(home.join("conf"))?;
    fs::create_dir_all(home.join("data/user_document"))?;
    fs::copy(
        repo.join("conf/papyru2_conf.toml"),
        home.join("conf/papyru2_conf.toml"),
    )?;
    let mut seed = String::from("window_mode = \"windowed\"\n");
    for (name, value) in FIELDS.into_iter().zip(SEED) {
        seed.push_str(&format!("{name} = {value:.1}\n"));
    }
    fs::write(home.join(BOUNDS), seed)?;

    // The app scans the actual fixture. New daily notes live outside the
    // junction. Only fixed relative paths and generated digits reach mklink.
    let link = relative.join("data/user_document/workload");
    let status = Command::new("cmd.exe")
        .current_dir(repo)
        .args(["/d", "/c", "mklink", "/J"])
        .arg(link.to_string_lossy().replace('/', "\\"))
        .arg(fixture.to_string_lossy().replace('/', "\\"))
        .status()?;
    ensure!(
        status.success()
            && repo.join(&link).canonicalize()? == repo.join(&fixture).canonicalize()?,
        "Cannot attach the documented workload"
    );
    Ok(home)
}

fn run_session(exe: &Path, home: &Path, phase: &str) -> Result<String> {
    let offset = fs::metadata(home.join(PROFILE))
        .map(|m| m.len() as usize)
        .unwrap_or(0);
    let start_ms = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis();
    let mut child = Command::new(exe)
        .current_dir(home)
        .env("PAPYRU2_HOME", home)
        .env("PAPYRU2_BOOT_PROFILE", "1")
        .env("PAPYRU2_RUNTIME_PROFILE", "1")
        .env("PAPYRU2_GUI_PROFILE", "1")
        .spawn()?;
    println!("{phase} pid={} home={}", child.id(), home.display());
    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        ensure!(
            start.elapsed() < Duration::from_secs(900),
            "Timed out. Close only the test window for pid {}",
            child.id()
        );
        thread::sleep(Duration::from_millis(100));
    };
    ensure!(status.success(), "{phase} exited with {status}");
    let events = fs::read_to_string(home.join(PROFILE))?;
    let events = events
        .get(offset..)
        .context("Runtime log was truncated")?
        .to_owned();
    let launch = format!("[test] epoch_ms={start_ms} stage=launch\n{events}");
    fs::write(home.join(format!("{phase}.log")), &launch)?;
    ensure!(!events.contains('\0'), "Corrupt runtime log in {phase}");
    Ok(launch)
}

fn exercise(load: Workload) -> Result<()> {
    ensure!(cfg!(windows), "Requires a Windows desktop");
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()?;
    let exe = repo.join("target/release/papyru2.exe");
    ensure!(exe.is_file(), "Build the release binary first");
    let _lock = TcpListener::bind(("127.0.0.1", 46927))
        .context("Close the other papyru2 instance first")?;
    let home = prepare(&repo, &load)?;
    drop(_lock);
    let first = run_session(&exe, &home, "edit")?;
    let saved = read_bounds(&home.join(BOUNDS))?;
    let boot = fs::read_to_string(home.join(BOOT))?;
    let second = run_session(&exe, &home, "restart")?;
    let mut summary = String::new();
    let result = evaluate(&load, &first, &second, &boot, saved, &mut summary);
    let note = verify_note(&first, &home);
    for error in [result.as_ref().err(), note.as_ref().err()]
        .into_iter()
        .flatten()
    {
        summary.push_str(&format!("FAILED {error:#}\n"));
    }
    println!("{summary}");
    fs::write(home.join("measurements.txt"), &summary)?;
    result.and(note)
}

fn verify_note(first: &str, home: &Path) -> Result<()> {
    let note = first
        .lines()
        .filter(|line| {
            line.contains("stage=autosave.try_autosave_in_edit ") && line.contains("saved=true")
        })
        .filter_map(|line| {
            line.split_once(" path=")?
                .1
                .rsplit_once(" text_len=")
                .map(|pair| pair.0)
        })
        .next_back()
        .context("No successful autosave path")?;
    let note = Path::new(note).canonicalize()?;
    ensure!(
        note.starts_with(home.join("data/user_document")),
        "Note outside test home"
    );
    ensure!(
        note.file_name().unwrap() == "g.txt" && fs::read_to_string(&note)? == "abdcef",
        "Unexpected saved note. Check the edit sequence and caret movement"
    );
    Ok(())
}

fn field<'a>(line: &'a str, key: &str) -> Result<&'a str> {
    line.split_whitespace()
        .filter_map(|item| item.split_once('='))
        .find(|(name, _)| *name == key)
        .map(|(_, value)| value)
        .with_context(|| format!("Missing {key}"))
}

fn number(line: &str, key: &str) -> Result<u64> {
    Ok(field(line, key)?.parse()?)
}

fn events<'a>(log: &'a str, stage: &'a str) -> impl Iterator<Item = &'a str> {
    log.lines()
        .filter(move |line| field(line, "stage").ok() == Some(stage))
}

fn one<'a>(log: &'a str, stage: &str) -> Result<&'a str> {
    let mut rows = log
        .lines()
        .filter(|line| field(line, "stage").ok() == Some(stage));
    let first = rows.next().with_context(|| format!("Missing {stage}"))?;
    ensure!(rows.next().is_none(), "Duplicate {stage}");
    Ok(first)
}

fn elapsed(log: &str, start: &str, end: &str) -> Result<u64> {
    number(one(log, end)?, "epoch_ms")?
        .checked_sub(number(one(log, start)?, "epoch_ms")?)
        .with_context(|| format!("{end} precedes {start}"))
}

fn read_bounds(path: &Path) -> Result<[f64; 4]> {
    let values: toml::Table = toml::from_str(&fs::read_to_string(path)?)?;
    ensure!(
        values.get("window_mode").and_then(toml::Value::as_str) == Some("windowed"),
        "Expected windowed mode"
    );
    let mut result = [0.; 4];
    for (item, field) in result.iter_mut().zip(FIELDS) {
        *item = values
            .get(field)
            .and_then(toml::Value::as_float)
            .context(field)?;
    }
    Ok(result)
}

fn rect(log: &str, stage: &str) -> Result<[f64; 4]> {
    let line = one(log, stage)?;
    let mut rect = [0.; 4];
    for (item, name) in rect.iter_mut().zip(FIELDS) {
        *item = field(line, name)?.parse()?;
    }
    Ok(rect)
}

fn same_bounds(expected: [f64; 4], observed: [f64; 4]) -> Result<()> {
    ensure!(
        expected
            .iter()
            .zip(observed)
            .all(|(a, b)| (a - b).abs() <= 2.0),
        "Geometry mismatch. Expected {expected:?}, observed {observed:?}"
    );
    Ok(())
}

fn placement(first: &str, second: &str, saved: [f64; 4]) -> Result<()> {
    let initial = rect(first, "window.ready")?;
    let moved = rect(first, "window.close")?;
    same_bounds(SEED, initial)?;
    ensure!(
        (moved[0] - initial[0])
            .abs()
            .max((moved[1] - initial[1]).abs())
            >= 20.,
        "Move the window before closing"
    );
    ensure!(
        (moved[2] - initial[2])
            .abs()
            .max((moved[3] - initial[3]).abs())
            >= 20.,
        "Resize the window before closing"
    );
    same_bounds(moved, saved)?;
    same_bounds(moved, rect(second, "window.ready")?)?;
    same_bounds(moved, rect(second, "window.close")?)
}

fn latency(log: &str, stage: &str, key: &str, minimum: usize, summary: &mut String) -> Result<u64> {
    let mut values = events(log, stage)
        .map(|row| number(row, key))
        .collect::<Result<Vec<_>>>()?;
    ensure!(
        values.len() >= minimum,
        "Expected at least {minimum} {stage} samples, found {}",
        values.len()
    );
    values.sort_unstable();
    let p95 = values[(values.len() * 95).div_ceil(100) - 1];
    let max = *values.last().unwrap();
    summary.push_str(&format!(
        "{stage} samples={} p95_us={p95} max_us={max}\n",
        values.len()
    ));
    Ok(max)
}

fn evaluate(
    load: &Workload,
    first: &str,
    second: &str,
    boot: &str,
    saved: [f64; 4],
    summary: &mut String,
) -> Result<()> {
    let scan = events(first, "file_tree.build_file_items")
        .next()
        .context("Missing startup scan")?;
    let files = number(scan, "file_count")?;
    let dirs = number(scan, "dir_count")?;
    ensure!(
        files >= load.files && dirs >= load.dirs && number(scan, "read_dir_errors")? == 0,
        "Incomplete workload. Observed {files} files, {dirs} directories"
    );
    let reopened = events(second, "file_tree.build_file_items")
        .next()
        .context("Missing restart scan")?;
    ensure!(
        number(reopened, "file_count")? == files + 1
            && number(reopened, "dir_count")? == dirs
            && number(reopened, "read_dir_errors")? == 0,
        "Restart scan should include the same workload and the new note"
    );
    ensure!(
        boot.contains("reason=initial_file_tree_load_completed")
            && boot.contains("file_tree.priority_daily_total"),
        "Missing two-phase boot"
    );
    let paint = elapsed(first, "launch", "editor.first_paint")?;
    let tree = elapsed(first, "launch", "file_tree.first_visible_row_painted")?;
    let restart = elapsed(second, "launch", "file_tree.first_visible_row_painted")?;
    let create = elapsed(first, "subject.first_edit", "file.create")?;
    let subject = elapsed(first, "subject.first_edit", "subject.first_edit_painted")?;
    let create_io = number(one(first, "file.create")?, "duration_ms")?;
    // A single write can emit multiple watcher events. Count at most one skip
    // per completed save, and ignore refreshes from initial file creation.
    let mut saves = 0;
    let mut skips = 0;
    let mut waiting = false;
    for line in first.lines() {
        match field(line, "stage").ok() {
            Some("autosave.try_autosave_in_edit") if line.contains("ok=true saved=true") => {
                saves += 1;
                waiting = true;
            }
            Some("file_tree.watcher_refresh_apply") if waiting => {
                if line.contains("apply_skipped=true reason=unchanged_structure") {
                    skips += 1;
                }
                waiting = false;
            }
            _ => {}
        }
    }
    summary.push_str(&format!(
        "files={files} dirs={dirs} first_paint_ms={paint} full_tree_paint_ms={tree} restart_tree_ms={restart}\n\
         subject_change_to_create_ms={create} create_operation_ms={create_io} first_subject_paint_ms={subject} \
         autosaves={saves} saves_with_skipped_rebuild={skips} saved={saved:?}\n"
    ));
    let edit = latency(first, "editor.edit_painted", "elapsed_us", 6, summary)?;
    let cursor = latency(first, "editor.cursor_painted", "elapsed_us", 6, summary)?;
    let delay = latency(first, "editor.ui_delay", "max_us", 10, summary)?;
    placement(first, second, saved)?;
    for session in [first, second] {
        ensure!(
            field(
                one(session, "file_tree.first_visible_row_painted")?,
                "daily_folder"
            )? == "true",
            "Today's folder was not the first visible row"
        );
    }
    let created = first
        .split_once("stage=file.create ")
        .context("Missing create")?
        .1;
    let mut failures = Vec::new();
    if !events(created, "file_tree.watcher_refresh_apply")
        .any(|line| field(line, "apply_skipped").ok() == Some("false"))
    {
        failures.push("No file-tree update after creating the new note".to_owned());
    }
    if saves < 2 || skips < 2 {
        failures.push("Expected two autosaves and two unchanged-tree refreshes".to_owned());
    }
    for (metric, ms) in [("File creation", create), ("Subject paint", subject)] {
        if ms >= 250 {
            failures.push(format!("{metric} took {ms} ms, expected under 250 ms"));
        }
    }
    for (metric, value, limit_ms) in [
        ("First editor paint", Duration::from_millis(paint), 3000),
        ("Full tree", Duration::from_millis(tree), 20000),
        ("Restart tree", Duration::from_millis(restart), 20000),
        ("Editor paint", Duration::from_micros(edit), 175),
        ("Cursor paint", Duration::from_micros(cursor), 175),
        ("UI delay", Duration::from_micros(delay), 175),
    ] {
        if value > Duration::from_millis(limit_ms) {
            failures.push(format!("{metric} took {value:?}, limit {limit_ms} ms"));
        }
    }
    ensure!(failures.is_empty(), "{}", failures.join("\n"));
    Ok(())
}

#[test]
fn stale_reopened_geometry_and_stale_toml_both_fail() -> Result<()> {
    let first = "stage=window.ready x=128 y=140 width=900 height=550\nstage=window.close x=256 y=250 width=777 height=488";
    let good = "stage=window.ready x=256 y=250 width=777 height=488\nstage=window.close x=256 y=250 width=777 height=488";
    let moved = [256., 250., 777., 488.];
    placement(first, good, moved)?;
    assert!(placement(first, first, moved).is_err());
    assert!(placement(first, good, SEED).is_err());
    assert!(placement(good, good, moved).is_err());
    Ok(())
}

#[test]
fn missing_reordered_or_repeated_measurements_do_not_pass() {
    let log = "stage=a epoch_ms=5\nstage=b epoch_ms=3\nstage=c epoch_ms=6\nstage=c epoch_ms=7";
    assert!(elapsed(log, "a", "b").is_err());
    assert!(elapsed(log, "a", "c").is_err());
    assert!(elapsed(log, "a", "d").is_err());
    assert!(latency(log, "cursor", "elapsed_us", 1, &mut String::new()).is_err());
}

#[test]
fn detects_stalls_missing_watcher_events_and_incomplete_workloads() -> Result<()> {
    let first = "stage=launch epoch_ms=0
stage=editor.first_paint epoch_ms=300
stage=file_tree.build_file_items file_count=5000 dir_count=1000 read_dir_errors=0
stage=window.ready x=128 y=140 width=900 height=550
stage=file_tree.first_visible_row_painted epoch_ms=800 daily_folder=true
stage=subject.first_edit epoch_ms=900
stage=file.create epoch_ms=905 duration_ms=4
stage=subject.first_edit_painted epoch_ms=910
stage=file_tree.watcher_refresh_apply apply_skipped=false
stage=autosave.try_autosave_in_edit ok=true saved=true
stage=file_tree.watcher_refresh_apply apply_skipped=true reason=unchanged_structure
stage=autosave.try_autosave_in_edit ok=true saved=true
stage=file_tree.watcher_refresh_apply apply_skipped=true reason=unchanged_structure
stage=window.close x=256 y=250 width=777 height=488\n".to_owned()
        + &"stage=editor.edit_painted elapsed_us=1100\nstage=editor.cursor_painted elapsed_us=2300\n".repeat(6)
        + &"stage=editor.ui_delay max_us=1000\n".repeat(10);
    let second = "stage=launch epoch_ms=0
stage=file_tree.build_file_items file_count=5001 dir_count=1000 read_dir_errors=0
stage=window.ready x=256 y=250 width=777 height=488
stage=file_tree.first_visible_row_painted epoch_ms=800 daily_folder=true
stage=window.close x=256 y=250 width=777 height=488";
    let check = |log: &str| {
        evaluate(
            &CURRENT,
            log,
            second,
            "reason=initial_file_tree_load_completed file_tree.priority_daily_total",
            [256., 250., 777., 488.],
            &mut String::new(),
        )
    };
    check(&first)?;
    check(
        &first
            .replace("epoch_ms=905", "epoch_ms=1149")
            .replace("epoch_ms=910", "epoch_ms=1149"),
    )?;
    let skip =
        "stage=file_tree.watcher_refresh_apply apply_skipped=true reason=unchanged_structure\n";
    let duplicate = first.replacen(skip, "", 1).replace(skip, &skip.repeat(2));
    assert!(check(&duplicate).is_err());
    let slow = first
        .replace("epoch_ms=800", "epoch_ms=22000")
        .replace("epoch_ms=905", "epoch_ms=1850")
        .replace("epoch_ms=910", "epoch_ms=1860");
    let failures = check(&slow).unwrap_err().to_string();
    for label in ["Full tree", "File creation", "Subject paint"] {
        assert!(failures.contains(label), "{failures}");
    }
    for (from, to) in [
        ("elapsed_us=2300", "elapsed_us=180000"),
        ("stage=editor.cursor_painted", "stage=missing"),
        ("stage=editor.edit_painted", "stage=missing"),
        ("file_count=5000", "file_count=5001"),
        ("max_us=1000", "max_us=200000"),
        ("epoch_ms=300", "epoch_ms=4000"),
        ("epoch_ms=905", "epoch_ms=1150"),
        ("epoch_ms=910", "epoch_ms=1150"),
        ("file_count=5000", "file_count=5"),
        ("apply_skipped=true", "apply_skipped=false"),
        ("apply_skipped=false", "apply_skipped=true"),
        ("saved=true", "saved=false"),
    ] {
        assert!(
            check(&first.replacen(from, to, 1)).is_err(),
            "Missed {from} -> {to}"
        );
    }
    Ok(())
}
