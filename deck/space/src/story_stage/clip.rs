//! Render's clip: a stretch of the show clock drawn frame by frame through the cameras its shots name, each frame
//! Frame's still of that moment (`Frame::still`), so frame k is the still at `Clip::moment(k)`, byte for byte. Never
//! drawn in real time: the clock steps by 1 / fps, so a slow machine takes longer and gets the same frames.
use super::render::{Files, Frame, PlayheadTime, Still, Target};
use crate::space::{figure::Figures, portrait::Portraits};
use crate::story::Look;
use std::path::Path;

pub const FPS_MAX: u32 = 120;

/// how often a frame is asked again while the scene's renderer, models and pictures load
const LOADING_TRIES: usize = 600;

/// a moment this close to a cut is already in the shot it starts (s)
const AT_CUT: f64 = 1e-9;

/// From `at` (seconds of the show clock) on, the clip looks through shot `shot`'s camera.
#[derive(Debug, Clone, PartialEq)]
pub struct Cut {
    pub shot: String,
    pub at: f64,
}

/// A stretch of the show clock, `from` up to (not including) `until`, at `fps` frames a second, cut between shots.
#[derive(Debug, Clone, PartialEq)]
pub struct Clip {
    cuts: Vec<Cut>,
    from: f64,
    until: f64,
    fps: u32,
    bpm: f64,
    per_bar: u32,
}

impl Clip {
    /// The cuts in time order, the first at or before `from`; the clock's tempo for the moments' beats.
    pub fn new(cuts: Vec<Cut>, (from, until): (f64, f64), fps: u32, (bpm, per_bar): (f64, u32)) -> Result<Self, String> {
        if !(1..=FPS_MAX).contains(&fps) {
            return Err(format!("Render: {fps} frames a second; a clip takes 1 to {FPS_MAX}."));
        }
        if !(from.is_finite() && until.is_finite() && from >= 0.0 && until > from) {
            return Err(format!("Render: the stretch {from} to {until} s is empty."));
        }
        let Some(first) = cuts.first() else { return Err("Render: the clip has no shot.".into()) };
        if first.at > from + AT_CUT {
            return Err(format!("Render: nothing is shot before {} s; the clip starts at {from} s.", first.at));
        }
        if cuts.iter().any(|c| !c.at.is_finite()) || cuts.windows(2).any(|w| w[1].at <= w[0].at) {
            return Err("Render: the cuts are not in time order.".into());
        }
        if !(bpm.is_finite() && bpm > 0.0 && per_bar > 0) {
            return Err(format!("Render: the tempo {bpm} bpm in {per_bar} is no clock."));
        }
        Ok(Self { cuts, from, until, fps, bpm, per_bar })
    }

    pub fn fps(&self) -> u32 {
        self.fps
    }

    /// how many frames the stretch holds: every moment from `from` on, one 1 / fps apart, before `until`
    pub fn len(&self) -> usize {
        ((self.until - self.from) * f64::from(self.fps) - AT_CUT).ceil().max(1.0) as usize
    }

    pub fn is_empty(&self) -> bool {
        false
    }

    /// frame `k`'s moment of the show clock (s); counted from `from`, never summed, so no error grows along the clip
    pub fn moment(&self, k: usize) -> f64 {
        self.from + k as f64 / f64::from(self.fps)
    }

    /// the shot frame `k` looks through: the last cut at or before its moment
    pub fn shot(&self, k: usize) -> &str {
        let t = self.moment(k);
        self.cuts.iter().rev().find(|c| c.at <= t + AT_CUT).unwrap_or(&self.cuts[0]).shot.as_str()
    }

    /// frame `k`'s moment as the still takes it: paused there, at the clip's tempo
    pub fn playhead(&self, k: usize) -> PlayheadTime {
        PlayheadTime { seconds: self.moment(k), bpm: self.bpm, per_bar: self.per_bar, playing: false }
    }

    /// frame `k`'s file in a picture sequence
    pub fn file_name(k: usize) -> String {
        format!("frame-{k:05}.png")
    }
}

/// Where a clip is drawn: the GPU, the stage's ground colour and the sets' folder.
pub struct Device<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub ground: [f32; 3],
    pub sets: &'a Path,
}

impl Frame {
    /// Frame `k` of `clip`: the still of its shot at its moment. `Ok(None)` while the scene still loads.
    pub fn clip_frame(
        &mut self,
        target: &mut Target<'_>,
        clip: &Clip,
        k: usize,
        look: &Look,
        size: (u32, u32),
        assets: impl Fn(&Files) -> (Portraits, Figures),
    ) -> Result<Option<Still>, String> {
        if k >= clip.len() {
            return Err(format!("Render: the clip has {} frames, no frame {k}.", clip.len()));
        }
        self.still(target, clip.shot(k), look, clip.playhead(k), size, assets)
    }

    /// Every frame of `clip` in order, each handed to `each` as soon as it is read back; waits for the scene to load. An
    /// error from a frame or from `each` ends the clip with that sentence.
    pub fn clip(
        &mut self,
        on: &Device<'_>,
        clip: &Clip,
        look: &Look,
        size: (u32, u32),
        assets: impl Fn(&Files) -> (Portraits, Figures),
        mut each: impl FnMut(usize, Still) -> Result<(), String>,
    ) -> Result<(), String> {
        for k in 0..clip.len() {
            let mut made = None;
            for _ in 0..LOADING_TRIES {
                let mut encoder = on.device.create_command_encoder(&Default::default());
                let mut target = Target {
                    device: on.device,
                    queue: on.queue,
                    encoder: &mut encoder,
                    scale: 1.0,
                    time: clip.moment(k) as f32,
                    ground: on.ground,
                    sets: on.sets,
                };
                let still = self.clip_frame(&mut target, clip, k, look, size, &assets)?;
                on.queue.submit([encoder.finish()]);
                if still.is_some() {
                    made = still;
                    break;
                }
            }
            let still = made.ok_or_else(|| format!("Render: frame {k} never loaded its models and pictures."))?;
            each(k, still)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cut(shot: &str, at: f64) -> Cut {
        Cut { shot: shot.into(), at }
    }

    fn clip(cuts: Vec<Cut>, stretch: (f64, f64), fps: u32) -> Result<Clip, String> {
        Clip::new(cuts, stretch, fps, (120.0, 4))
    }

    #[test]
    fn a_clip_counts_its_frames_from_its_start_and_cuts_on_the_frame_at_or_after_a_cut() {
        let c = clip(vec![cut("wide", 0.0), cut("close", 1.0)], (0.0, 2.0), 24).unwrap();
        assert_eq!(c.len(), 48);
        assert_eq!(c.moment(0), 0.0);
        assert_eq!(c.moment(47), 47.0 / 24.0);
        assert_eq!((c.shot(23), c.shot(24), c.shot(47)), ("wide", "close", "close"));
        // a stretch that is not a whole number of frames takes the frame that starts inside it
        let odd = clip(vec![cut("wide", 0.0)], (0.5, 0.55), 24).unwrap();
        assert_eq!(odd.len(), 2);
        assert_eq!(odd.moment(1), 0.5 + 1.0 / 24.0);
        // a clip starting inside a later shot looks through it from its first frame
        let late = clip(vec![cut("wide", 0.0), cut("close", 1.0)], (1.5, 2.0), 12).unwrap();
        assert_eq!((late.len(), late.shot(0)), (6, "close"));
        let p = late.playhead(2);
        assert_eq!((p.seconds, p.bpm, p.per_bar, p.playing), (1.5 + 2.0 / 12.0, 120.0, 4, false));
        assert_eq!(Clip::file_name(7), "frame-00007.png");
    }

    #[test]
    fn a_clip_without_shots_time_or_order_is_refused_with_why() {
        assert!(clip(vec![], (0.0, 1.0), 24).unwrap_err().contains("no shot"));
        assert!(clip(vec![cut("a", 0.0)], (1.0, 1.0), 24).unwrap_err().contains("is empty"));
        assert!(clip(vec![cut("a", 0.0)], (0.0, 1.0), 0).unwrap_err().contains("1 to 120"));
        assert!(clip(vec![cut("a", 0.5)], (0.0, 1.0), 24).unwrap_err().contains("nothing is shot before 0.5 s"));
        assert!(clip(vec![cut("a", 0.0), cut("b", 0.0)], (0.0, 1.0), 24).unwrap_err().contains("not in time order"));
        assert!(Clip::new(vec![cut("a", 0.0)], (0.0, 1.0), 24, (0.0, 4)).unwrap_err().contains("no clock"));
    }
}
