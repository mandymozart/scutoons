
use std::ffi::OsString;
use std::io::BufRead;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use deck_core::sensors::CameraSample;
use serde::{Deserialize, Serialize};

pub mod tracker;

pub const MAX_LINE: usize = 64 * 1024;

const BAD_NAMED: u64 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Asking,
    Denied,
    Unavailable,
}

impl State {
    pub fn word(self) -> &'static str {
        match self {
            State::Asking => "asking",
            State::Denied => "denied",
            State::Unavailable => "unavailable",
        }
    }

    pub fn parse(word: &str) -> Option<State> {
        [State::Asking, State::Denied, State::Unavailable].into_iter().find(|state| state.word() == word)
    }
}

#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Line {
    Sample(CameraSample),
    State(State),
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct SampleWire {
    #[serde(default)]
    shapes: Vec<f32>,
    #[serde(default)]
    yaw: f32,
    #[serde(default)]
    pitch: f32,
    #[serde(default)]
    roll: f32,
    #[serde(default)]
    energy: f32,
    #[serde(default)]
    centroid: [f32; 2],
    #[serde(default)]
    luma: f32,
    #[serde(default)]
    at_ms: f64,
}

impl From<&CameraSample> for SampleWire {
    fn from(sample: &CameraSample) -> SampleWire {
        SampleWire {
            shapes: sample.shapes.to_vec(),
            yaw: sample.yaw,
            pitch: sample.pitch,
            roll: sample.roll,
            energy: sample.energy,
            centroid: sample.centroid,
            luma: sample.luma,
            at_ms: sample.at_ms,
        }
    }
}

impl SampleWire {
    fn into_sample(self) -> CameraSample {
        let mut shapes = [0.0; 52];
        for (slot, value) in shapes.iter_mut().zip(self.shapes) {
            *slot = value;
        }
        CameraSample { shapes, yaw: self.yaw, pitch: self.pitch, roll: self.roll, energy: self.energy, centroid: self.centroid, luma: self.luma, at_ms: self.at_ms }
    }
}

const SAMPLE_KEYS: [&str; 8] = ["shapes", "yaw", "pitch", "roll", "energy", "centroid", "luma", "at_ms"];

pub fn sample_line(sample: &CameraSample) -> String {
    serde_json::to_string(&SampleWire::from(sample)).unwrap_or_default()
}

pub fn state_line(state: State) -> String {
    format!("{{\"state\":\"{}\"}}", state.word())
}

pub fn parse_line(line: &str) -> Result<Line, String> {
    let text = line.trim();
    if text.is_empty() {
        return Err("an empty line".to_string());
    }
    if text.len() > MAX_LINE {
        return Err(format!("a line of {} bytes, past the {MAX_LINE} this wire allows", text.len()));
    }
    let value: serde_json::Value = serde_json::from_str(text).map_err(|e| format!("not JSON ({e})"))?;
    let object = value.as_object().ok_or_else(|| "not a JSON object".to_string())?;
    if let Some(word) = object.get("state") {
        let word = word.as_str().ok_or_else(|| "\"state\" is not a word".to_string())?;
        return State::parse(word).map(Line::State).ok_or_else(|| format!("no camera state is called '{word}' (asking, denied, unavailable)"));
    }
    if !SAMPLE_KEYS.iter().any(|key| object.contains_key(*key)) {
        return Err("neither a \"state\" nor a sample's numbers".to_string());
    }
    let wire: SampleWire = serde_json::from_value(value).map_err(|e| format!("not a camera sample ({e})"))?;
    Ok(Line::Sample(wire.into_sample()))
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Why {
    Closed,
    Failed(String),
}

#[derive(Debug, Default)]
struct Slot {
    sample: Option<CameraSample>,
    state: Option<State>,
    ended: Option<Why>,
}

fn lock(slot: &Mutex<Slot>) -> MutexGuard<'_, Slot> {
    slot.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn read(stdout: std::process::ChildStdout, slot: &Mutex<Slot>) {
    let mut reader = std::io::BufReader::new(stdout);
    let mut line = String::new();
    let mut refused = 0u64;
    loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) => {
                lock(slot).ended = Some(Why::Closed);
                return;
            }
            Ok(_) => match parse_line(&line) {
                Ok(Line::Sample(sample)) => {
                    let mut held = lock(slot);
                    held.sample = Some(sample);
                    held.state = None;
                }
                Ok(Line::State(state)) => {
                    let mut held = lock(slot);
                    held.state = Some(state);
                    held.sample = None;
                }
                Err(why) => {
                    refused += 1;
                    if refused <= BAD_NAMED {
                        tracing::warn!("camera helper: refused a line ({why}): {}", short(&line));
                    } else if refused % 100 == 0 {
                        tracing::warn!("camera helper: {refused} lines refused so far");
                    }
                }
            },
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => {
                lock(slot).ended = Some(Why::Failed(format!("the pipe failed: {e}")));
                return;
            }
        }
    }
}

fn short(line: &str) -> String {
    let text = line.trim();
    if text.chars().count() <= 80 {
        return text.to_string();
    }
    format!("{}…", text.chars().take(80).collect::<String>())
}

#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq)]
pub enum Pumped {
    Nothing,
    Sample(CameraSample),
    State(State),
    Ended(String),
}

pub struct Helper {
    child: Option<Child>,
    reader: Option<JoinHandle<()>>,
    slot: Arc<Mutex<Slot>>,
    program: PathBuf,
    ending: Option<(Why, Instant)>,
}

const END_GRACE: Duration = Duration::from_millis(500);

impl Helper {
    pub fn start(program: &Path, args: &[OsString]) -> std::io::Result<Helper> {
        let mut child = Command::new(program).args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::inherit()).spawn()?;
        let stdout = child.stdout.take().expect("a piped stdout");
        let slot = Arc::new(Mutex::new(Slot::default()));
        let reader = {
            let slot = Arc::clone(&slot);
            std::thread::spawn(move || read(stdout, &slot))
        };
        Ok(Helper { child: Some(child), reader: Some(reader), slot, program: program.to_path_buf(), ending: None })
    }

    pub fn program(&self) -> &Path {
        &self.program
    }

    pub fn pump(&mut self) -> Pumped {
        let (pumped, ended) = {
            let mut held = lock(&self.slot);
            if let Some(sample) = held.sample.take() {
                (Some(Pumped::Sample(sample)), None)
            } else if let Some(state) = held.state.take() {
                (Some(Pumped::State(state)), None)
            } else {
                (None, held.ended.take())
            }
        };
        if let Some(pumped) = pumped {
            return pumped;
        }
        if let Some(why) = ended {
            self.ending = Some((why, Instant::now()));
        }
        let Some((_, since)) = &self.ending else { return Pumped::Nothing };
        let since = *since;
        let status = self.reap();
        if status.is_none() && since.elapsed() < END_GRACE {
            return Pumped::Nothing;
        }
        let (why, _) = self.ending.take().expect("an end");
        Pumped::Ended(sentence(&why, status, &self.program))
    }

    fn reap(&mut self) -> Option<ExitStatus> {
        self.child.as_mut()?.try_wait().ok().flatten()
    }

    pub fn running(&mut self) -> bool {
        self.reap().is_none() && self.child.is_some()
    }

    pub fn stop(&mut self) -> Option<ExitStatus> {
        let mut child = self.child.take()?;
        if matches!(child.try_wait(), Ok(None)) {
            let _ = child.kill();
        }
        let status = child.wait().ok();
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
        status
    }
}

impl Drop for Helper {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}

fn sentence(why: &Why, status: Option<ExitStatus>, program: &Path) -> String {
    let name = program.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| program.display().to_string());
    match (why, status) {
        (Why::Closed, Some(status)) => match status.code() {
            Some(code) => format!("the camera helper {name} exited with {code}"),
            None => format!("the camera helper {name} was killed"),
        },
        (Why::Closed, None) => format!("the camera helper {name} closed its pipe"),
        (Why::Failed(read), _) => format!("the camera helper {name}: {read}"),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    Off,
    Started,
    Running,
    Stopped(Option<i32>),
    Failed(String),
}

pub struct Supervisor {
    program: PathBuf,
    args: Vec<OsString>,
    helper: Option<Helper>,
    failed: Option<String>,
}

impl Supervisor {
    pub fn new(program: PathBuf) -> Supervisor {
        Supervisor { program, args: Vec::new(), helper: None, failed: None }
    }

    pub fn with_args(mut self, args: impl IntoIterator<Item = OsString>) -> Supervisor {
        self.args = args.into_iter().collect();
        self
    }

    pub fn program(&self) -> &Path {
        &self.program
    }

    pub fn step(&mut self, wanted: bool) -> Step {
        if wanted {
            if self.helper.is_some() {
                return Step::Running;
            }
            if let Some(why) = self.failed.clone() {
                return Step::Failed(why);
            }
            match Helper::start(&self.program, &self.args) {
                Ok(helper) => {
                    self.helper = Some(helper);
                    Step::Started
                }
                Err(e) => {
                    let why = format!("{} did not start: {e}", self.program.display());
                    self.failed = Some(why.clone());
                    Step::Failed(why)
                }
            }
        } else {
            self.failed = None;
            match self.helper.take() {
                Some(mut helper) => Step::Stopped(helper.stop().and_then(|status| status.code())),
                None => Step::Off,
            }
        }
    }

    pub fn pump(&mut self) -> Pumped {
        let pumped = match self.helper.as_mut() {
            Some(helper) => helper.pump(),
            None => return Pumped::Nothing,
        };
        if let Pumped::Ended(why) = &pumped {
            self.failed = Some(why.clone());
            self.helper = None;
        }
        pumped
    }

    pub fn running(&mut self) -> bool {
        self.helper.as_mut().is_some_and(Helper::running)
    }

    pub fn failed(&self) -> Option<&str> {
        self.failed.as_deref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LITERAL: &str = r#"{"shapes":[0.1,0.2],"yaw":0.5,"pitch":-0.25,"roll":0.0,"energy":0.25,"centroid":[0.5,0.75],"luma":0.125,"at_ms":12.5}"#;

    #[test]
    fn a_hand_written_line_parses_to_its_sample() {
        let Line::Sample(sample) = parse_line(LITERAL).unwrap() else { panic!("a sample") };
        assert_eq!((sample.yaw, sample.pitch, sample.roll), (0.5, -0.25, 0.0));
        assert_eq!((sample.energy, sample.centroid, sample.luma), (0.25, [0.5, 0.75], 0.125));
        assert_eq!(sample.at_ms, 12.5);
        assert_eq!(&sample.shapes[..3], &[0.1, 0.2, 0.0], "two blendshapes, the other fifty zero");
        assert_eq!(parse_line(&sample_line(&sample)), Ok(Line::Sample(sample)));
    }

    #[test]
    fn a_sample_writes_one_line_of_its_numbers() {
        let mut sample = CameraSample { shapes: [0.0; 52], yaw: 0.0, pitch: 0.0, roll: 0.0, energy: 0.0, centroid: [0.0, 0.0], luma: 0.0, at_ms: 0.0 };
        sample.shapes[deck_core::sensors::FACE_JAW_OPEN] = 0.8;
        sample.luma = 0.25;
        let text = sample_line(&sample);
        assert!(!text.contains('\n'), "one line: {text}");
        assert!(text.contains("\"at_ms\":0.0"), "the clock travels too: {text}");
        let Line::Sample(back) = parse_line(&text).unwrap() else { panic!("a sample") };
        assert_eq!(back.shapes[deck_core::sensors::FACE_JAW_OPEN], 0.8);
        assert_eq!(back.luma, 0.25);
    }

    #[test]
    fn a_state_is_a_word_and_no_numbers() {
        for state in [State::Asking, State::Denied, State::Unavailable] {
            assert_eq!(parse_line(&state_line(state)), Ok(Line::State(state)));
            assert_eq!(parse_line(&format!("{{\"state\":\"{}\"}}", state.word())), Ok(Line::State(state)));
        }
        assert!(parse_line(r#"{"state":"granted"}"#).unwrap_err().contains("granted"), "a made-up state is refused by name");
        assert!(parse_line(r#"{"state":3}"#).unwrap_err().contains("not a word"));
    }

    #[test]
    fn a_line_that_is_not_this_wire_is_refused_with_its_fault() {
        assert!(parse_line("   ").unwrap_err().contains("empty"));
        assert!(parse_line("hello").unwrap_err().contains("not JSON"));
        assert!(parse_line("[1,2]").unwrap_err().contains("not a JSON object"));
        assert!(parse_line("{}").unwrap_err().contains("neither a \"state\" nor a sample"));
        assert!(parse_line(r#"{"shapes":"lots"}"#).unwrap_err().contains("not a camera sample"));
        assert!(parse_line(&format!("{{\"luma\":{}}}", "0".repeat(MAX_LINE))).unwrap_err().contains("past the"));
    }

    #[test]
    fn the_newest_sample_is_the_one_kept_and_a_state_replaces_it() {
        let slot = Mutex::new(Slot::default());
        for (i, luma) in [0.1f32, 0.2, 0.3].into_iter().enumerate() {
            let sample = CameraSample { shapes: [i as f32; 52], yaw: 0.0, pitch: 0.0, roll: 0.0, energy: 0.0, centroid: [0.0, 0.0], luma, at_ms: i as f64 };
            {
                let mut held = lock(&slot);
                held.sample = Some(sample);
                held.state = None;
            }
        }
        let taken = lock(&slot).sample.take().unwrap();
        assert_eq!((taken.shapes[0], taken.luma), (2.0, 0.3), "the third sample, not the first: latest wins");
        assert!(lock(&slot).sample.is_none(), "taken once");
        lock(&slot).state = Some(State::Denied);
        assert_eq!(lock(&slot).state.take(), Some(State::Denied), "a state is the word the deck pumps next");
    }

    #[test]
    fn a_helper_that_cannot_start_is_not_retried() {
        let mut supervisor = Supervisor::new(PathBuf::from("no-such-camera-helper"));
        let Step::Failed(first) = supervisor.step(true) else { panic!("a failed start") };
        assert!(first.contains("did not start"), "{first}");
        assert!(!supervisor.running());
        assert_eq!(supervisor.step(true), Step::Failed(first), "the same reason, not a spawn per frame");
        assert_eq!(supervisor.pump(), Pumped::Nothing, "nothing to pump");
        assert_eq!(supervisor.step(false), Step::Off, "the answer changed: the deck may try again later");
        assert!(supervisor.failed().is_none());
    }
}
