use super::{
    mid,
    timeline::{axis, rect},
    App, MouseButton,
};
use crate::Hit;
use serde_json::{json, Value};

const LAST: u64 = 8;
const CUT: f64 = 35.0; // the genuine Cat Pope seed under D5's missing-length policy

impl App {
    pub(crate) fn story_fixture_seconds(&self) -> Option<f64> {
        if self.story_editor.fixture
            && self.args.frames == Some(LAST + 1)
            && self
                .args
                .gesture
                .as_ref()
                .is_some_and(|(from, to)| from == "story" && to == "animatic")
        {
            // Fixture replay injects the clock at the native frame boundary only.
            Some(
                100.0
                    + match self.frames {
                        0..=3 => 0.0,
                        4 => 0.0625,
                        _ => 0.25,
                    },
            )
        } else {
            None
        }
    }

    pub(in crate::story) fn replay_story_animatic(&mut self, frames: u64) -> Result<(), String> {
        if frames != LAST + 1 {
            return Err(format!(
                "Story animatic replay requires --frames {}",
                LAST + 1
            ));
        }
        match self.frames {
            2 => {
                self.timeline_control("Beats", 0)?;
                self.seek_story_cut(CUT - 0.125)?;
            }
            3 => self.press_story_transport()?,
            4 => self.record_story_cut(25, "sb-25-7", "Beats", true)?,
            5 => self.record_story_cut(26, "sb-26-1", "Beats", true)?,
            6 => self.press_story_transport()?,
            7 => {
                self.record_story_cut(26, "sb-26-1", "Beats", false)?;
                self.timeline_control("Time", 0)?;
                self.seek_story_cut(CUT - 0.125)?;
            }
            LAST => {
                self.record_story_cut(25, "sb-25-7", "Time", false)?;
                let path = self
                    .args
                    .screenshot
                    .as_ref()
                    .ok_or("Pass --screenshot with an output path")?
                    .with_file_name("native-animatic-trace.json");
                let trace = std::mem::take(&mut self.story_editor.animatic_trace);
                std::fs::write(
                    path,
                    serde_json::to_vec_pretty(&trace).map_err(|why| why.to_string())?,
                )
                .map_err(|why| why.to_string())?;
            }
            _ => {}
        }
        Ok(())
    }

    fn seek_story_cut(&mut self, seconds: f64) -> Result<(), String> {
        let probe = self.timeline_probe()?;
        let (_, y) = mid(rect(&probe["ruler"])?);
        self.replay_story_click((axis(&probe, seconds)?, y), MouseButton::Left);
        Ok(())
    }

    fn press_story_transport(&mut self) -> Result<(), String> {
        let hit = self
            .panel
            .hits
            .iter()
            .find_map(|(r, hit)| matches!(hit, Hit::StoryPlay).then_some(*r))
            .ok_or("No drawn Story transport")?;
        self.replay_story_click(mid(hit), MouseButton::Left);
        Ok(())
    }

    fn record_story_cut(
        &mut self,
        number: u32,
        shot: &str,
        ruler: &str,
        playing: bool,
    ) -> Result<(), String> {
        let probe = self.timeline_probe()?;
        if probe["mode"] != ruler {
            return Err(format!("Expected the {ruler} ruler"));
        }
        let playhead = probe["playhead"]
            .as_f64()
            .ok_or("No drawn Story playhead")?;
        let native = &mut self.story_editor;
        let frame = native
            .animatic_frame
            .as_ref()
            .ok_or("No Story animatic frame")?;
        let views = native.stage.scene.frame().and_then(|frame| frame.rendered_views())
            .ok_or("Both Story views must have drawn the cut")?;
        let rendered = native.stage.scene.rendered_shot();
        let scene = format!("story-{number}");
        let reference = format!("scene:catpope-3-{number}-blocking");
        if frame.scene != scene
            || frame.shot.as_deref() != Some(shot)
            || frame.reference.as_deref() != Some(reference.as_str())
            || rendered != Some(shot)
            || playing != frame.playing
        {
            return Err(format!(
                "Expected {scene}/{shot} from the renderer, got {} / {rendered:?}",
                frame.scene
            ));
        }
        let sample: Value = json!({
            "frame": self.frames, "scene": frame.scene, "shot": frame.shot, "reference": frame.reference,
            "views": views, "rendered_camera": rendered, "playing": frame.playing, "ruler": ruler,
            "chapter_seconds": playhead, "scene_seconds": frame.seconds,
        });
        native.animatic_trace.push(sample);
        Ok(())
    }
}
