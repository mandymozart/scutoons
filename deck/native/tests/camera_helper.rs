//! #1215 U10: the deck's side of the camera helper, proven with the helper's own `--fake` source (no camera, no model).
//!
//! What these tests prove: a mapped camera source starts the helper, its fixed lines reach U9's seam (`adopt_camera` says
//! both camera sensors live), a stop kills the process and leaves none behind, a crash is one line and a report instead of
//! a stall, and a deck that maps no camera source starts no process at all. What they do not prove: the numbers' fold into
//! `camera.face`/`camera.motion` (U9's own test, `deck/native/tests/modules.rs`) and the tracker itself (U11).
#![cfg(feature = "camera")]
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use deck_engine::sensors::{Sensor, Status, Sensors};
use deck_native::camera_helper::{program, wanted, CameraInput, Step};
use deck_space::controls::Controls;

/// every wait here is for a state, with this patience (never a sleep that stands in for a result)
const PATIENCE: Duration = Duration::from_secs(30);
const TICK: Duration = Duration::from_millis(5);

/// the deck's one helper program in the environment is shared by every test in this process, so the tests take turns: a
/// settings write and a settings read from two threads are not a race this test file needs
static ENV: Mutex<()> = Mutex::new(());
/// the built helper, once for all the tests
static BUILT: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// the built helper: `cargo test -p deck-native` does not build another crate's binary, so it is built once into the same
/// target dir (a workspace `cargo build` puts it beside the deck's own binary, where `program()` looks)
fn helper() -> PathBuf {
    BUILT
        .get_or_init(|| {
            let target = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).parent().unwrap().to_path_buf();
            let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
            let out = std::process::Command::new(cargo)
                .current_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).parent().unwrap())
                .args(["build", "--quiet", "-p", "deck-camera-helper", "--target-dir"])
                .arg(&target)
                .output()
                .expect("running cargo");
            assert!(out.status.success(), "building deck-camera-helper failed:\n{}", String::from_utf8_lossy(&out.stderr));
            let exe = target.join("debug").join(format!("deck-camera-helper{}", std::env::consts::EXE_SUFFIX));
            assert!(exe.is_file(), "{} was not built", exe.display());
            exe
        })
        .clone()
}

/// this deck's camera input pointed at the built helper with `extra`'s flags and a marker file (the helper appends one line
/// per start there: a process listing is not what proves a start). The guard is held for the test's whole run.
fn input_with(extra: &[&str], marker: &Path) -> (CameraInput, MutexGuard<'static, ()>) {
    let guard = ENV.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    std::env::set_var("DECK_CAMERA_HELPER", helper());
    assert_eq!(program().as_deref(), Some(helper().as_path()), "the deck finds the program the settings name");
    let mut args: Vec<String> = extra.iter().map(|arg| (*arg).to_string()).collect();
    args.push("--marker".to_string());
    args.push(marker.to_string_lossy().into_owned());
    (CameraInput::new().with_args(args), guard)
}

/// a fresh marker file per test
fn marker(name: &str) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("camera-helper-{name}.starts"));
    let _ = std::fs::remove_file(&path);
    path
}

/// the marker's lines: one per start of the helper
fn starts(marker: &Path) -> usize {
    std::fs::read_to_string(marker).map(|text| text.lines().filter(|line| !line.trim().is_empty()).count()).unwrap_or(0)
}

/// steps until `done` says yes, with the patience bound (a state, never a fixed sleep)
fn until(mut done: impl FnMut() -> bool, what: &str) {
    let end = Instant::now() + PATIENCE;
    while Instant::now() < end {
        if done() {
            return;
        }
        std::thread::sleep(TICK);
    }
    panic!("timed out: {what}");
}

#[test]
fn a_mapped_camera_source_starts_the_helper_and_its_lines_reach_the_seam() {
    let starts_at = marker("live");
    let (mut input, _env) = input_with(&["--fake", "--count", "3"], &starts_at);
    let sensors = Sensors::default();
    let mut said: Vec<(Sensor, Status)> = Vec::new();
    // a deck that maps no camera source: the step runs and nothing starts (the marker is the process's own word)
    for _ in 0..5 {
        assert_eq!(input.step(false, &sensors, &mut |sensor: Sensor, status: Status| said.push((sensor, status))), Step::Off);
    }
    assert_eq!(starts(&starts_at), 0, "no camera source: no process");
    assert!(said.is_empty(), "and nothing is said: the ready report's own sensor_lacks names the camera nobody writes, not a mapping-less deck");
    // the mapping arrives: the helper starts and its fixed lines reach the seam as Live for both camera sensors
    said.clear();
    assert_eq!(input.step(true, &sensors, &mut |sensor: Sensor, status: Status| said.push((sensor, status))), Step::Started);
    until(
        || {
            input.step(true, &sensors, &mut |sensor: Sensor, status: Status| said.push((sensor, status)));
            said.iter().any(|(sensor, status)| *sensor == Sensor::CameraFace && *status == Status::Live)
        },
        "the fake helper's first sample through the seam",
    );
    assert!(
        said.contains(&(Sensor::CameraFace, Status::Live)) && said.contains(&(Sensor::CameraMotion, Status::Live)),
        "one sample is both sensors (their channels are U9's): {said:?}"
    );
    until(|| starts(&starts_at) == 1, "the helper's start marker");
    // the mapping goes: the stop kills it, and the deck's report says the camera is gone again
    assert!(matches!(input.step(false, &sensors, &mut |sensor: Sensor, status: Status| said.push((sensor, status))), Step::Stopped(_)), "the stop ends the process");
    assert_eq!(starts(&starts_at), 1, "one start, one process");
    assert_eq!(said.last(), Some(&(Sensor::CameraMotion, Status::Unavailable)), "the report says the camera is unavailable again");
    assert_eq!(input.step(false, &sensors, &mut |sensor: Sensor, status: Status| said.push((sensor, status))), Step::Off, "nothing runs, nothing restarts");
}

#[test]
fn a_state_line_is_the_deck_s_report() {
    let starts_at = marker("state");
    let (mut input, _env) = input_with(&["--fake", "--state", "denied", "--count", "0"], &starts_at);
    let sensors = Sensors::default();
    let mut said: Vec<(Sensor, Status)> = Vec::new();
    assert_eq!(input.step(true, &sensors, &mut |sensor: Sensor, status: Status| said.push((sensor, status))), Step::Started);
    until(
        || {
            input.step(true, &sensors, &mut |sensor: Sensor, status: Status| said.push((sensor, status)));
            said.contains(&(Sensor::CameraFace, Status::Denied))
        },
        "the helper's denied line as the deck's report",
    );
    let _ = input.step(false, &sensors, &mut |sensor: Sensor, status: Status| said.push((sensor, status)));
}

#[test]
fn a_crashed_helper_is_one_line_and_the_deck_plays_on() {
    let starts_at = marker("crash");
    let (mut input, _env) = input_with(&["--fake", "--count", "1", "--crash"], &starts_at);
    let sensors = Sensors::default();
    let mut said: Vec<(Sensor, Status)> = Vec::new();
    assert_eq!(input.step(true, &sensors, &mut |sensor: Sensor, status: Status| said.push((sensor, status))), Step::Started);
    until(
        || {
            input.step(true, &sensors, &mut |sensor: Sensor, status: Status| said.push((sensor, status)));
            said.iter().any(|(sensor, status)| *sensor == Sensor::CameraFace && *status == Status::Unavailable)
        },
        "the crash as the deck's report line",
    );
    // the crash is not retried: the same step again starts nothing, the deck keeps its frame
    for _ in 0..5 {
        assert!(matches!(input.step(true, &sensors, &mut |sensor: Sensor, status: Status| said.push((sensor, status))), Step::Failed(_)), "a crash is not a spawn loop");
    }
    assert_eq!(starts(&starts_at), 1, "one process, one start");
    assert_eq!(input.step(false, &sensors, &mut |sensor: Sensor, status: Status| said.push((sensor, status))), Step::Off, "the mapping goes: the deck may ask again");
}

#[test]
fn a_camera_sample_moves_the_mapped_parameter() {
    let starts_at = marker("controls");
    let (mut input, _env) = input_with(&["--fake", "--count", "3", "--interval", "200"], &starts_at);
    let sensors = Sensors::default();
    let mut controls = Controls::new(&["voice.cutoff"]);
    assert_eq!(controls.load_text("camera jaw.open voice.cutoff\n"), Vec::<String>::new(), "the deck's controls text maps the mouth");
    assert!(wanted(&controls), "and the mapping is what asks for the helper");
    let mut applied: Vec<(String, f32)> = Vec::new();
    // the deck's tick (U12): one step, and what the helper read is applied to the paths it maps
    until(
        || {
            input.step_with(
                wanted(&controls),
                &sensors,
                &mut |_sensor: Sensor, _status: Status| {},
                |sample| applied.extend(controls.camera(sample).map(|(path, value)| (path.to_string(), value))),
            );
            !applied.is_empty()
        },
        "the fake helper's first sample on its mapped path",
    );
    // the fake's first line is jaw 0.8 (`deck/camera-helper/src/main.rs` `fixed`), and an expression is already 0..1
    assert_eq!(applied[0].0, "voice.cutoff");
    assert!((applied[0].1 - 0.8).abs() < 1e-6, "the mouth's 0.8 reached the mapped path as {}", applied[0].1);
    let _ = input.step(false, &sensors, &mut |_sensor: Sensor, _status: Status| {});
}

#[test]
fn a_deck_with_no_camera_source_starts_no_process() {
    let starts_at = marker("unmapped");
    let (mut input, _env) = input_with(&["--fake"], &starts_at);
    let sensors = Sensors::default();
    let mut controls = Controls::new(&["voice.cutoff"]);
    assert!(!wanted(&controls));
    for _ in 0..20 {
        input.step(wanted(&controls), &sensors, &mut |_sensor: Sensor, _status: Status| {});
        std::thread::sleep(TICK);
    }
    assert_eq!(starts(&starts_at), 0, "twenty idle steps with no camera mapping: no process was started");
    // the mapping arrives and the same deck starts it: the marker is the proof that the zero above was a choice, not a broken path
    assert_eq!(controls.load_text("camera jaw.open voice.cutoff\n"), Vec::<String>::new());
    assert!(wanted(&controls));
    assert_eq!(input.step(wanted(&controls), &sensors, &mut |_sensor: Sensor, _status: Status| {}), Step::Started);
    until(|| starts(&starts_at) == 1, "the helper's start marker");
    let _ = input.step(false, &sensors, &mut |_sensor: Sensor, _status: Status| {});
}

#[test]
fn a_deck_with_no_helper_program_says_so_and_plays_on() {
    let guard = ENV.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    std::env::remove_var("DECK_CAMERA_HELPER");
    // the test binary's own folder has no helper (a workspace build puts it beside `deck`, not beside a test binary)
    assert!(program().is_none(), "no program in this build's folder");
    let mut input = CameraInput::new();
    assert!(input.program().is_none());
    let sensors = Sensors::default();
    let mut said: Vec<(Sensor, Status)> = Vec::new();
    assert_eq!(input.step(true, &sensors, &mut |sensor: Sensor, status: Status| said.push((sensor, status))), Step::Off);
    assert_eq!(said, [(Sensor::CameraFace, Status::Unavailable), (Sensor::CameraMotion, Status::Unavailable)]);
    assert_eq!(input.step(true, &sensors, &mut |sensor: Sensor, status: Status| said.push((sensor, status))), Step::Off, "and the deck keeps running");
    assert_eq!(said.len(), 2, "the same state is said once");
    drop(guard);
}
