//! #1215 U10: the deck's side of the camera helper – where its program is, whether a mapped camera source asks for it, and
//! the one idle step that starts and stops it and writes what it read through U9's seam.
//!
//! The helper itself is `deck/camera-helper`'s program: one JSON line per sample on a pipe, latest wins, no frames and no
//! network. This file is the deck's half of that wire and nothing else – the spawn and stop policy is the helper crate's
//! `Supervisor`, the fold into `camera.face` and `camera.motion` is `deck-core`'s (U1), and the two places a reading lands
//! (the engine's sensors and the deck's report) are `sensors.rs`'s (U9). A6: one helper and one wire, not one per platform.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use deck_core::sensors::CameraSample;
use deck_engine::sensors::{Sensor, Sensors, Status};

use crate::sensors::{adopt, adopt_camera, Reading, Report};

pub use deck_camera_helper::{parse_line, sample_line, state_line, Line, Pumped, State, Step, Supervisor, MAX_LINE};

/// The helper's program: `DECK_CAMERA_HELPER` when it names a file, else the copy beside the deck's own binary – a build of
/// this workspace puts `deck-camera-helper` in the same folder as `deck`, as a release deck bundles it beside itself (the
/// ffmpeg lookup's rule, `deck/video/src/ffmpeg.rs`). None = this deck has none; the report says the camera is unavailable
/// and the deck plays on.
pub fn program() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("DECK_CAMERA_HELPER").map(PathBuf::from) {
        return path.is_file().then_some(path);
    }
    let beside = std::env::current_exe().ok()?.parent()?.join(format!("deck-camera-helper{}", std::env::consts::EXE_SUFFIX));
    beside.is_file().then_some(beside)
}

/// Whether the deck's hardware controls map a camera channel: a `camera <axis> <path>` line in the controls text (U6,
/// `camera jaw.open voice.cutoff`). The scene's own word – a world node whose `source` is the camera (U7) – is the caller's
/// to add: it is the scene's, not the controls'.
pub fn wanted(controls: &deck_space::controls::Controls) -> bool {
    !controls.camera_bindings().is_empty()
}

/// The deck's camera input: the helper started and stopped on demand, and the one idle step that writes what it read. One
/// per deck, on the deck's own thread: a start is a spawn and a stop is a kill and a wait, and each happens only when the
/// answer changes.
pub struct CameraInput {
    program: Option<PathBuf>,
    supervisor: Option<Supervisor>,
    /// the camera's state the deck was last told (U9's report says a change once; this keeps the engine's sensors from being
    /// rewritten every frame with the same "no camera")
    said: Option<Status>,
}

impl Default for CameraInput {
    fn default() -> CameraInput {
        CameraInput::new()
    }
}

impl CameraInput {
    /// This build's camera input: the helper [`program`] finds, or none (then every step is `Off` and the report says the
    /// camera is unavailable while a source is mapped).
    pub fn new() -> CameraInput {
        let program = program();
        let supervisor = program.clone().map(Supervisor::new);
        CameraInput { program, supervisor, said: None }
    }

    /// arguments after the program's name (the checks' `--fake`; U11's camera choice when the helper takes one)
    pub fn with_args<I, S>(mut self, args: I) -> CameraInput
    where
        I: IntoIterator<Item = S>,
        S: Into<OsString>,
    {
        let args: Vec<OsString> = args.into_iter().map(Into::into).collect();
        self.supervisor = self.program.clone().map(|program| Supervisor::new(program).with_args(args));
        self
    }

    /// the program this deck would start, when it has one
    pub fn program(&self) -> Option<&Path> {
        self.program.as_deref()
    }

    /// One idle step: start the helper when `wanted`, stop it when not, and write what it read into `sensors` (the deck's
    /// engine) and `report` (its flash side). A helper that cannot start or crashes is said once, as a log line and as the
    /// report's `camera.face: unavailable`; the deck plays on either way.
    pub fn step(&mut self, wanted: bool, sensors: &Sensors, report: &mut impl Report) -> Step {
        self.step_with(wanted, sensors, report, |_| {})
    }

    /// As [`step`](CameraInput::step), and every sample it takes also goes to `apply` – the deck's tick hands the sample
    /// to the controls' camera bindings (U6, `Controls::camera`), so a mapped mouth moves its parameter in the same frame
    /// the sensors got it. The sample is deck-core's fold input, so the controls fold the same numbers the sensors did.
    pub fn step_with<F: FnMut(&CameraSample)>(&mut self, wanted: bool, sensors: &Sensors, report: &mut impl Report, mut apply: F) -> Step {
        let Some(supervisor) = self.supervisor.as_mut() else {
            if wanted {
                say(&mut self.said, Status::Unavailable, sensors, report);
            }
            return Step::Off;
        };
        let step = supervisor.step(wanted);
        match &step {
            Step::Started => tracing::info!("camera helper: started"),
            Step::Stopped(code) => {
                tracing::info!("camera helper: stopped ({code:?})");
                say(&mut self.said, Status::Unavailable, sensors, report);
            }
            Step::Failed(why) => {
                tracing::warn!("camera helper: {why}");
                say(&mut self.said, Status::Unavailable, sensors, report);
            }
            Step::Running | Step::Off => {}
        }
        match supervisor.pump() {
            Pumped::Sample(sample) => {
                self.said = Some(Status::Live);
                adopt_camera(sensors, report, &sample);
                apply(&sample);
            }
            Pumped::State(state) => say(&mut self.said, status_of(state), sensors, report),
            Pumped::Ended(why) => {
                tracing::warn!("camera helper: {why}");
                say(&mut self.said, Status::Unavailable, sensors, report);
            }
            Pumped::Nothing => {}
        }
        step
    }
}

/// the camera's state, said once per change: the deck's report says a changed state once anyway, and the engine's sensors
/// are not rewritten with "no camera" on every frame
fn say(said: &mut Option<Status>, status: Status, sensors: &Sensors, report: &mut impl Report) {
    if *said == Some(status) {
        return;
    }
    *said = Some(status);
    adopt(sensors, report, &Reading::state(Sensor::CameraFace, status));
    adopt(sensors, report, &Reading::state(Sensor::CameraMotion, status));
}

/// the engine's word for the helper's camera state
fn status_of(state: State) -> Status {
    match state {
        State::Asking => Status::Asking,
        State::Denied => Status::Denied,
        State::Unavailable => Status::Unavailable,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_camera_mapping_is_what_asks_for_the_helper() {
        let mut controls = deck_space::controls::Controls::new(&["voice.cutoff"]);
        assert!(!wanted(&controls), "no mapping: no camera source, so no helper");
        assert_eq!(controls.load_text("cc 1 7 voice.cutoff\n"), Vec::<String>::new(), "another controller kind is not a camera");
        assert!(!wanted(&controls));
        assert_eq!(controls.load_text("camera jaw.open voice.cutoff\n"), Vec::<String>::new(), "a camera line loads");
        assert!(wanted(&controls), "a mapped camera channel asks for the helper");
        assert_eq!(controls.load_text("motion tilt.x voice.cutoff\n"), Vec::<String>::new());
        assert!(!wanted(&controls), "the phone's motion is not the camera");
    }

    #[test]
    fn the_camera_state_is_the_engine_s_word() {
        assert_eq!(status_of(State::Asking), Status::Asking);
        assert_eq!(status_of(State::Denied), Status::Denied);
        assert_eq!(status_of(State::Unavailable), Status::Unavailable);
        assert_eq!(parse_line(&state_line(State::Denied)), Ok(Line::State(State::Denied)));
    }
}
