//! #1215 U10: the helper program and the wire's reader, end to end without a camera – the fake's fixed lines, a refused
//! line that does not stop the pipe, and a crash that is a sentence. The deck's own half (the seam, the start when a
//! mapping asks) is `deck/native/tests/camera_helper.rs`.
use std::ffi::OsString;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use deck_camera_helper::{state_line, Helper, Pumped, State, Step, Supervisor};
use deck_core::sensors::FACE_JAW_OPEN;

const PATIENCE: Duration = Duration::from_secs(30);
const TICK: Duration = Duration::from_millis(5);

/// the program this crate builds (cargo sets it for this package's own tests)
fn helper() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_deck-camera-helper"))
}

fn args(list: &[&str]) -> Vec<OsString> {
    list.iter().map(|arg| (*arg).into()).collect()
}

/// waits for a state, never a fixed sleep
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

/// a fresh marker file (the fake appends one line per start)
fn marker(name: &str) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("pipe-{name}.starts"));
    let _ = std::fs::remove_file(&path);
    path
}

#[test]
fn the_fake_s_fixed_lines_are_what_the_wire_reads() {
    let mut helper = Helper::start(&helper(), &args(&["--fake", "--count", "1", "--interval", "0"])).unwrap();
    let mut got = None;
    until(
        || match helper.pump() {
            Pumped::Sample(sample) => {
                got = Some(sample);
                true
            }
            _ => false,
        },
        "the fake's one sample",
    );
    let sample = got.unwrap();
    assert_eq!((sample.shapes[FACE_JAW_OPEN], sample.yaw, sample.luma), (0.8, 0.25, 0.5), "the fake's first sample, number for number");
    assert_eq!((sample.energy, sample.centroid, sample.at_ms), (0.5, [0.25, 0.75], 1000.0));
    let status = helper.stop().expect("the process");
    assert!(!status.success(), "a stopped helper did not exit by itself: {status:?}");
}

#[test]
fn a_refused_line_does_not_stop_the_pipe() {
    let mut helper = Helper::start(&helper(), &args(&["--fake", "--bad", "--count", "1", "--interval", "0"])).unwrap();
    let mut got = None;
    until(
        || match helper.pump() {
            Pumped::Sample(sample) => {
                got = Some(sample);
                true
            }
            _ => false,
        },
        "the sample after the refused line",
    );
    assert_eq!(got.unwrap().shapes[FACE_JAW_OPEN], 0.8, "the good line after the bad one still arrives");
    let _ = helper.stop();
}

#[test]
fn a_state_line_is_pumped_as_the_camera_s_word() {
    let mut helper = Helper::start(&helper(), &args(&["--fake", "--state", "denied", "--count", "0"])).unwrap();
    let mut got = None;
    until(
        || match helper.pump() {
            Pumped::State(state) => {
                got = Some(state);
                true
            }
            _ => false,
        },
        "the fake's denied line",
    );
    assert_eq!(got, Some(State::Denied));
    assert_eq!(state_line(State::Denied), r#"{"state":"denied"}"#);
    let _ = helper.stop();
}

#[test]
fn a_crash_is_a_sentence_and_not_a_stall() {
    let mut supervisor = Supervisor::new(helper()).with_args(args(&["--fake", "--count", "1", "--crash"]));
    assert_eq!(supervisor.step(true), Step::Started);
    let mut why = None;
    until(
        || match supervisor.pump() {
            Pumped::Ended(sentence) => {
                why = Some(sentence);
                true
            }
            _ => false,
        },
        "the fake's crash",
    );
    let why = why.unwrap();
    assert!(why.contains("exited with 3"), "the sentence names the crash: {why}");
    assert!(!supervisor.running(), "the process is gone");
    assert!(matches!(supervisor.step(true), Step::Failed(_)), "a crash is not retried");
    assert_eq!(supervisor.step(false), Step::Off, "a new mapping may ask again");
}

#[test]
fn nothing_is_started_until_a_camera_source_is_wanted() {
    let starts_at = marker("wanted");
    let marker_flag = starts_at.to_string_lossy().into_owned();
    let mut supervisor = Supervisor::new(helper()).with_args(args(&["--fake", "--marker", &marker_flag]));
    assert_eq!(supervisor.step(false), Step::Off);
    assert!(!starts_at.exists(), "nothing wanted: no process, so no marker");
    assert_eq!(supervisor.step(true), Step::Started);
    until(|| starts_at.is_file(), "the helper's start marker");
    assert_eq!(std::fs::read_to_string(&starts_at).unwrap().lines().count(), 1, "one start");
    assert!(matches!(supervisor.step(false), Step::Stopped(_)), "the stop ends it");
    assert!(!supervisor.running());
}
