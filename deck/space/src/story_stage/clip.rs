//! Render's clip: a stretch of the show clock drawn frame by frame through the cameras its shots name, each frame
//! Frame's still of that moment (`Frame::still`), so frame k is the still at `Clip::moment(k)`, byte for byte. Never
//! drawn in real time: the clock steps by 1 / fps, so a slow machine takes longer and gets the same frames.
use super::render::{Files, Frame, PlayheadTime, Still, Target};
use crate::space::{figure::Figures, portrait::Portraits};
use crate::look::ink::Controls;
use crate::story::Look;
use deck_ui::story_editor::{SceneTimes, Story};
use std::path::Path;

pub const FPS_MAX: u32 = 120;

/// how often a frame is asked again while the scene's renderer, models and pictures load
const LOADING_TRIES: usize = 600;

/// a moment this close to a cut is already in the shot it starts (s)
const AT_CUT: f64 = 1e-9;

/// From `at` (seconds of the show clock) on, the clip looks through camera `shot` at `bpm`.
#[derive(Debug, Clone, PartialEq)]
pub struct Cut {
    pub shot: String,
    pub at: f64,
    pub bpm: f64,
}

/// A stretch of the show clock, `from` up to (not including) `until`, at `fps` frames a second, cut between shots.
#[derive(Debug, Clone, PartialEq)]
pub struct Clip {
    cuts: Vec<Cut>,
    from: f64,
    until: f64,
    fps: u32,
    per_bar: u32,
}

impl Clip {
    /// The cuts in time order, the first at or before `from`, each with its tempo; `per_bar` beats a bar.
    pub fn new(cuts: Vec<Cut>, (from, until): (f64, f64), fps: u32, per_bar: u32) -> Result<Self, String> {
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
        if let Some(c) = cuts.iter().find(|c| !(c.bpm.is_finite() && c.bpm > 0.0 && per_bar > 0)) {
            return Err(format!("Render: the tempo {} bpm in {per_bar} is no clock.", c.bpm));
        }
        Ok(Self { cuts, from, until, fps, per_bar })
    }

    /// Story scene `scene` as the animatic plays it: a cut at each shot's start through its camera at its tempo, the
    /// whole scene. A shot without a camera is refused.
    pub fn of_scene(story: &Story, scene: &str, fps: u32) -> Result<Self, String> {
        let times = scene_times(story, scene)?;
        let until = times.until;
        Self::of_times(times, (0.0, until), fps)
    }

    /// Shot `shot` of story scene `scene` as the animatic plays it: its own stretch, so frame 0 is its start, the moment
    /// Frame draws its still.
    pub fn of_shot(story: &Story, scene: &str, shot: &str, fps: u32) -> Result<Self, String> {
        let times = scene_times(story, scene)?;
        let at = times.shots.iter().position(|each| each.shot == shot).ok_or_else(|| format!("Render: {scene} has no shot {shot}."))?;
        let from = times.shots[at].at;
        let until = times.shots.get(at + 1).map_or(times.until, |next| next.at);
        Self::of_times(times, (from, until), fps)
    }

    /// the shots whose span meets the stretch, each a cut through its camera
    fn of_times(times: SceneTimes, (from, until): (f64, f64), fps: u32) -> Result<Self, String> {
        let starts: Vec<f64> = times.shots.iter().map(|each| each.at).collect();
        let cuts = times
            .shots
            .into_iter()
            .enumerate()
            .filter(|(i, each)| each.at < until && starts.get(i + 1).is_none_or(|next| *next > from + AT_CUT))
            .map(|(_, each)| match each.camera {
                Some(camera) => Ok(Cut { shot: camera, at: each.at, bpm: each.bpm }),
                None => Err(format!("Render: shot {} has no camera.", each.shot)),
            })
            .collect::<Result<Vec<_>, _>>()?;
        Self::new(cuts, (from, until), fps, times.per_bar)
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

    /// the camera frame `k` looks through: the one of the last cut at or before its moment
    pub fn shot(&self, k: usize) -> &str {
        self.cut(k).shot.as_str()
    }

    fn cut(&self, k: usize) -> &Cut {
        let t = self.moment(k);
        self.cuts.iter().rev().find(|c| c.at <= t + AT_CUT).unwrap_or(&self.cuts[0])
    }

    /// frame `k`'s moment as the still takes it: paused there, at its cut's tempo
    pub fn playhead(&self, k: usize) -> PlayheadTime {
        PlayheadTime { seconds: self.moment(k), bpm: self.cut(k).bpm, per_bar: self.per_bar, playing: false }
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

fn scene_times(story: &Story, scene: &str) -> Result<SceneTimes, String> {
    story.scene_times(scene).ok_or_else(|| format!("Render: the chapter has no story scene {scene}."))
}

impl Frame {
    /// Frame `k` of `clip`: the still of its shot at its moment. `Ok(None)` while the scene still loads.
    pub fn clip_frame(
        &mut self,
        target: &mut Target<'_>,
        clip: &Clip,
        k: usize,
        look: (&Look, Controls),
        size: (u32, u32),
        assets: impl Fn(&Files) -> (Portraits, Figures),
    ) -> Result<Option<Still>, String> {
        if k >= clip.len() {
            return Err(format!("Render: the clip has {} frames, no frame {k}.", clip.len()));
        }
        self.still(target, clip.shot(k), look, clip.playhead(k), size, assets)
    }

    /// Every frame of `clip` in order, in `look` with its canvas's controls, each handed to `each` as soon as it is read back; waits for the scene to load. An
    /// error from a frame or from `each` ends the clip with that sentence.
    pub fn clip(
        &mut self,
        on: &Device<'_>,
        clip: &Clip,
        look: (&Look, Controls),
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
        Cut { shot: shot.into(), at, bpm: 120.0 }
    }

    fn clip(cuts: Vec<Cut>, stretch: (f64, f64), fps: u32) -> Result<Clip, String> {
        Clip::new(cuts, stretch, fps, 4)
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
        assert!(Clip::new(vec![Cut { bpm: 0.0, ..cut("a", 0.0) }], (0.0, 1.0), 24, 4).unwrap_err().contains("no clock"));
    }

    /// the keys fixture with three shots: 4 s through wide, 2.5 s through close at 90 bpm, then the still length
    fn story(third_camera: bool) -> Story {
        let mut fixture: serde_json::Value =
            serde_json::from_str(include_str!("../../../ui/src/story_editor/fixtures/keys.json")).unwrap();
        let third = if third_camera { serde_json::json!({ "id": "third", "camera": "wide" }) } else { serde_json::json!({ "id": "third" }) };
        fixture["chapters"]["chapter:catpope:3"]["scenes"][0]["shots"] = serde_json::json!([
            { "id": "first", "camera": "wide", "length": 4 },
            { "id": "second", "camera": "close", "length": 2.5, "timing": { "tempo": 90 } },
            third
        ]);
        let mut story = Story::default();
        story.load_native_fixture(&fixture.to_string()).unwrap();
        story.open_chapter(deck_ui::story_editor::ChapterKey::parse("chapter:catpope:3").unwrap());
        story
    }

    #[test]
    fn a_story_scene_gives_its_clip_cut_at_its_shots_starts_at_their_tempi() {
        let story = story(true);
        let c = Clip::of_scene(&story, "story-25", 24).unwrap();
        assert_eq!(c.len(), 276);
        assert_eq!((c.shot(0), c.shot(95), c.shot(96), c.shot(155), c.shot(156), c.shot(275)), ("wide", "wide", "close", "close", "wide", "wide"));
        let (first, second) = (story.shot_moment("story-25", "first").unwrap(), story.shot_moment("story-25", "second").unwrap());
        assert_eq!((c.playhead(95).bpm, c.playhead(96).bpm, c.playhead(156).bpm), (first.1, 90.0, first.1));
        assert_eq!(c.playhead(96).per_bar, second.2);
        // a shot's still is frame 0 of its stretch: the same camera, moment and tempo Frame draws it with
        for (shot, camera, frames) in [("first", "wide", 96), ("second", "close", 60), ("third", "wide", 120)] {
            let own = Clip::of_shot(&story, "story-25", shot, 24).unwrap();
            let (seconds, bpm, per_bar) = story.shot_moment("story-25", shot).unwrap();
            let p = own.playhead(0);
            assert_eq!((own.shot(0), p.seconds, p.bpm, p.per_bar, p.playing), (camera, seconds, bpm, per_bar, false), "{shot}");
            assert_eq!(own.len(), frames, "{shot}");
            assert_eq!(own.shot(frames - 1), camera, "{shot} holds its camera to its end");
        }
    }

    #[test]
    fn a_story_clip_without_a_scene_shot_or_camera_says_why() {
        let story = story(false);
        assert!(Clip::of_scene(&story, "nowhere", 24).unwrap_err().contains("no story scene nowhere"));
        assert!(Clip::of_shot(&story, "story-25", "nowhere", 24).unwrap_err().contains("has no shot nowhere"));
        assert!(Clip::of_scene(&story, "story-25", 24).unwrap_err().contains("shot third has no camera"));
        // a shot's own stretch needs only its own camera
        assert!(Clip::of_shot(&story, "story-25", "second", 24).is_ok());
    }
}
