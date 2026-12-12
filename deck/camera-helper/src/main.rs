//! #1215 U10: the camera helper's program. #1215 U11: the tracker behind it.
//!
//! The deck starts this program only when a mapped camera source needs it and stops it when none does (the deck's half is
//! `deck/native/src/camera_helper.rs`). Its contract is `deck-camera-helper`'s wire, nothing else:
//!
//! - stdout: one JSON line per sample, flushed as written – the 52 blendshapes, the head's yaw/pitch/roll, the frame's
//!   energy, centroid and luma, and the adapter's clock. Never a frame, never a picture, never a request: the numbers are
//!   all that leaves this process, and it has no network code at all (the ticket's "nothing leaves the device").
//! - stdin: nothing (the deck closes it; the camera is nobody's question to answer here).
//! - stderr: this program's own complaints. The deck gives it its own log, so a message here is a log line, never a block.
//! - exit: the tracker runs until the deck stops it or its stdout closes (the deck is gone: the helper exits 0). A camera
//!   or model that cannot start writes `{"state":"unavailable"}` and exits 2 – the deck's report says so and the deck plays
//!   on.
//!
//! The source kinds: without a flag the real tracker runs – the Face Landmarker bundle through `tract` (U11) and the
//! platform's camera (Media Foundation on Windows, V4L2 on Linux). `--fake` writes a fixed script of samples, so the deck's
//! checks can follow one line from this pipe into a module's output; `--crash` writes one and exits with 3 so a crash is
//! proven to be a report line; `--idle` writes nothing and waits, so the CPU of a running helper can be measured.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use deck_camera_helper::tracker::{capture, model, FaceModel, Tracker};
use deck_camera_helper::{sample_line, state_line, State};
use deck_core::sensors::{CameraSample, FACE_JAW_OPEN};

/// The fake's fixed samples: the mouth opens, then closes; the head turns, then returns; the frame's luma falls. The first
/// one is #1215 U9's conformance probe's sample in spirit (jaw 0.8, yaw 0.25, luma 0.5), so a check can follow one line
/// from this pipe to the module's jaw, turn and luma outputs.
fn fixed(at_ms: f64, jaw: f32, yaw: f32, luma: f32) -> CameraSample {
    let mut shapes = [0.0f32; 52];
    shapes[FACE_JAW_OPEN] = jaw;
    CameraSample {
        shapes,
        yaw,
        pitch: 0.0,
        roll: 0.0,
        energy: 0.5,
        centroid: [0.25, 0.75],
        luma,
        at_ms,
    }
}

fn fixed_samples() -> [CameraSample; 3] {
    [
        fixed(1000.0, 0.8, 0.25, 0.5),
        fixed(1033.0, 0.0, 0.0, 1.0),
        fixed(1066.0, 0.0, -0.25, 0.0),
    ]
}

#[derive(Default)]
struct Flags {
    fake: bool,
    idle: bool,
    crash: bool,
    /// write a line that is not this wire first: the deck must refuse it and keep reading
    bad: bool,
    /// a state line before the samples (`asking`, `denied`, `unavailable`)
    state: Option<State>,
    /// appended to at every start, so a check can count the starts without a process listing
    marker: Option<PathBuf>,
    /// the model file, when the caller knows better than `discover`
    model: Option<PathBuf>,
    count: usize,
    interval: Duration,
}

fn main() -> ExitCode {
    match run(std::env::args().skip(1).collect()) {
        Ok(code) => code,
        Err(why) => {
            eprintln!("deck-camera-helper: {why}");
            ExitCode::from(2)
        }
    }
}

fn run(args: Vec<String>) -> Result<ExitCode, String> {
    let mut flags = parse(args)?;
    if let Some(path) = &flags.marker {
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        writeln!(file, "start {}", std::process::id())
            .map_err(|e| format!("{}: {e}", path.display()))?;
    }
    if flags.idle {
        park();
    }
    if flags.fake {
        return fake(&flags);
    }
    track(&mut flags)
}

/// the fixed script of U10: what the deck's checks drive this program with, no camera and no model
fn fake(flags: &Flags) -> Result<ExitCode, String> {
    if flags.bad {
        line(r#"{"nonsense":1}"#)?;
    }
    if let Some(state) = flags.state {
        line(&state_line(state))?;
    }
    for sample in fixed_samples().into_iter().take(flags.count) {
        line(&sample_line(&sample))?;
        std::thread::sleep(flags.interval);
    }
    if flags.crash {
        eprintln!("deck-camera-helper --crash: the fake's camera went away");
        return Ok(ExitCode::from(3));
    }
    park();
}

/// The real tracker: the bundle through tract, the platform's camera, one frame at a time. A sample line per frame, until
/// the deck stops this program or its stdout closes.
fn track(flags: &mut Flags) -> Result<ExitCode, String> {
    let path = match flags.model.take().or_else(model::discover) {
        Some(path) => path,
        None => {
            return unavailable(&format!(
                "no face model: set {} to the Face Landmarker bundle ({}), or put it beside this program or in model/",
                model::MODEL_ENV,
                model::MODEL_FILE
            ))
        }
    };
    let face = match FaceModel::load(&path) {
        Ok(face) => face,
        Err(why) => return unavailable(&format!("{}: {why}", path.display())),
    };
    let camera = match capture::open() {
        Ok(camera) => camera,
        Err(why) => return unavailable(&why),
    };
    let mut tracker = Tracker::new(camera, Box::new(face));
    eprintln!(
        "deck-camera-helper: {} · {}",
        tracker.camera(),
        tracker.model()
    );
    loop {
        match tracker.sample() {
            Ok(sample) => match line(&sample_line(&sample)) {
                Ok(()) => {}
                Err(why) => {
                    eprintln!("deck-camera-helper: {why}");
                    return Ok(ExitCode::from(0));
                }
            },
            Err(why) => return unavailable(&why),
        }
    }
}

/// The camera or the model cannot run: say so on the wire once, then exit 2 (the deck reports `camera.face: unavailable`
/// and plays on). A pipe that already closed is the deck gone: exit 0 quietly.
fn unavailable(why: &str) -> Result<ExitCode, String> {
    eprintln!("deck-camera-helper: {why}");
    match line(&state_line(State::Unavailable)) {
        Ok(()) => Ok(ExitCode::from(2)),
        Err(_) => Ok(ExitCode::from(0)),
    }
}

fn parse(args: Vec<String>) -> Result<Flags, String> {
    let mut flags = Flags {
        count: 3,
        interval: Duration::from_millis(20),
        ..Flags::default()
    };
    let mut rest = args.into_iter();
    while let Some(arg) = rest.next() {
        let mut value = |what: &str| rest.next().ok_or_else(|| format!("{arg} needs {what}"));
        match arg.as_str() {
            "--fake" => flags.fake = true,
            "--idle" => flags.idle = true,
            "--crash" => flags.crash = true,
            "--bad" => flags.bad = true,
            "--state" => {
                let word = value("a word")?;
                flags.state = Some(State::parse(&word).ok_or_else(|| {
                    format!("no camera state is called '{word}' (asking, denied, unavailable)")
                })?);
            }
            "--marker" => flags.marker = Some(PathBuf::from(value("a path")?)),
            "--model" => flags.model = Some(PathBuf::from(value("a path")?)),
            "--count" => {
                flags.count = value("a number")?
                    .parse()
                    .map_err(|e| format!("--count: {e}"))?
            }
            "--interval" => {
                flags.interval = Duration::from_millis(
                    value("milliseconds")?
                        .parse()
                        .map_err(|e| format!("--interval: {e}"))?,
                )
            }
            other => {
                return Err(format!(
                    "{other} is not this helper's flag (--model, --fake, --idle, --crash, --bad, --state, --marker, --count, --interval); without one it runs the real tracker"
                ));
            }
        }
    }
    Ok(flags)
}

/// one line of the wire, flushed as it is written: the deck reads a sample as soon as it is measured
fn line(text: &str) -> Result<(), String> {
    let mut out = std::io::stdout().lock();
    writeln!(out, "{text}")
        .and_then(|()| out.flush())
        .map_err(|e| format!("the deck closed the pipe ({e})"))
}

/// wait to be stopped (the deck kills it; nothing here spins, reads or times out)
fn park() -> ! {
    loop {
        std::thread::sleep(Duration::from_secs(3600));
    }
}
