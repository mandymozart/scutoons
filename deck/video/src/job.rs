use crate::{Ffmpeg, Kind, Presets};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::thread::JoinHandle;

/// What to make: RGBA frames of `width` x `height` at `fps`, by the preset named, into `output` (a file, or for a
/// sequence a folder that is made when missing).
#[derive(Debug, Clone, PartialEq)]
pub struct Job {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub preset: String,
    pub output: PathBuf,
}

/// What made the file: for the version's `based`, so a file can be explained.
#[derive(Debug, Clone, PartialEq)]
pub struct Made {
    pub output: PathBuf,
    pub preset: String,
    pub encoder: String,
    pub ffmpeg: String,
    pub frames: usize,
    pub fps: u32,
}

/// A running encode. `push` takes one frame, `finish` ends it and checks ffmpeg's answer.
pub struct Encoder {
    child: Child,
    stdin: Option<ChildStdin>,
    log: Option<JoinHandle<String>>,
    job: Job,
    encoder: String,
    ffmpeg: String,
    frames: usize,
}

impl Encoder {
    /// Checks the job against the preset and the build, then starts ffmpeg. Every refusal is a sentence by name.
    pub fn start(ffmpeg: &Ffmpeg, presets: &Presets, job: Job) -> Result<Encoder, String> {
        let preset = presets.get(&job.preset)?;
        if job.width == 0 || job.height == 0 || !(1..=240).contains(&job.fps) {
            return Err(format!("Render: {} x {} at {} frames a second is no clip.", job.width, job.height, job.fps));
        }
        if preset.even && (job.width % 2 == 1 || job.height % 2 == 1) {
            return Err(format!("Preset {} takes even sizes; {} x {} is odd. Nothing is scaled, so the picture must be made even.", preset.name, job.width, job.height));
        }
        ffmpeg.can(preset)?;
        let target = match preset.kind {
            Kind::File => {
                if let Some(dir) = job.output.parent().filter(|d| !d.as_os_str().is_empty()) {
                    std::fs::create_dir_all(dir).map_err(|e| format!("Render: cannot make {}: {e}", dir.display()))?;
                }
                job.output.clone()
            }
            Kind::Sequence => {
                std::fs::create_dir_all(&job.output).map_err(|e| format!("Render: cannot make {}: {e}", job.output.display()))?;
                job.output.join(format!("frame-%05d.{}", preset.container))
            }
        };
        let mut cmd = Command::new(&ffmpeg.program);
        cmd.args(["-hide_banner", "-loglevel", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgba"])
            .args(["-s", &format!("{}x{}", job.width, job.height), "-r", &job.fps.to_string(), "-i", "-", "-an"])
            .args(&preset.video);
        if preset.kind == Kind::Sequence {
            cmd.args(["-start_number", "0"]);
        }
        cmd.arg(&target).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped());
        let mut child = cmd.spawn().map_err(|e| format!("Render: {} did not start: {e}", ffmpeg.version.label()))?;
        let stdin = child.stdin.take();
        let mut stderr = child.stderr.take().ok_or("Render: no way to read ffmpeg's messages.")?;
        // read its messages while it runs, so a full pipe never stops it
        let log = std::thread::spawn(move || {
            let mut text = String::new();
            let _ = stderr.read_to_string(&mut text);
            text
        });
        Ok(Encoder { child, stdin, log: Some(log), encoder: preset.needs.clone(), ffmpeg: ffmpeg.version.label(), job, frames: 0 })
    }

    /// one frame: width x height x 4 bytes, RGBA
    pub fn push(&mut self, rgba: &[u8]) -> Result<(), String> {
        let want = self.job.width as usize * self.job.height as usize * 4;
        if rgba.len() != want {
            return Err(format!("Render: a frame has {} bytes; {} x {} RGBA is {want}.", rgba.len(), self.job.width, self.job.height));
        }
        let stdin = self.stdin.as_mut().ok_or("Render: the encode is over.")?;
        if stdin.write_all(rgba).is_err() {
            return Err(self.fail("ffmpeg stopped taking frames"));
        }
        self.frames += 1;
        Ok(())
    }

    /// closes the input, waits for ffmpeg, and answers with what made the file or why it failed
    pub fn finish(mut self) -> Result<Made, String> {
        if self.frames == 0 {
            self.stdin = None;
            let _ = self.child.wait();
            return Err("Render: no frame was given, so no file is made.".into());
        }
        self.stdin = None;
        let status = self.child.wait().map_err(|e| format!("Render: waiting for ffmpeg failed: {e}"))?;
        let log = self.log.take().and_then(|h| h.join().ok()).unwrap_or_default();
        if !status.success() {
            return Err(Self::sentence(&self.ffmpeg, "failed", &log));
        }
        Ok(Made { output: self.job.output.clone(), preset: self.job.preset.clone(), encoder: self.encoder.clone(), ffmpeg: self.ffmpeg.clone(), frames: self.frames, fps: self.job.fps })
    }

    fn fail(&mut self, what: &str) -> String {
        self.stdin = None;
        let _ = self.child.wait();
        let log = self.log.take().and_then(|h| h.join().ok()).unwrap_or_default();
        Self::sentence(&self.ffmpeg, what, &log)
    }

    fn sentence(ffmpeg: &str, what: &str, log: &str) -> String {
        let lines: Vec<&str> = log.lines().filter(|l| !l.trim().is_empty()).collect();
        let tail = lines[lines.len().saturating_sub(3)..].join(" / ");
        format!("Render: {ffmpeg} {what}{}", if tail.is_empty() { ".".to_string() } else { format!(": {tail}") })
    }
}

impl Drop for Encoder {
    fn drop(&mut self) {
        // a dropped encode leaves no running process behind
        if self.stdin.take().is_some() {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}
