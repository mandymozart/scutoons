//! Two variants of a story scene side by side: a frame for each in the one stage, each drawn through the camera alone,
//! both on one clock.
use super::{Figures, Frame, PlayheadTime, Portraits, Rect, SceneLook, Target, Through};
use crate::story::{Shot, StoryScene};
use crate::story_stage::{Stage, Waiting};

/// a scene and its frame, boxed: a frame is too large to pass over the main thread's stack twice
type Side = (String, Result<Box<Frame>, String>);

#[derive(Default)]
pub(in crate::story_stage) struct Compared {
    sides: [Option<Side>; 2],
    start: Option<f32>,
}

/// What both sides show.
#[derive(Clone, Copy)]
pub struct CompareView<'a> {
    pub through: Through<'a>,
    pub look: SceneLook,
    pub shot: Option<(&'a StoryScene, Option<&'a Shot>)>,
    pub playhead: Option<PlayheadTime>,
}

impl Stage {
    /// A frame for each side's scene (none: no scene there); the reads it still waits for. Without scenes it lets go of both.
    pub fn prepare_compare(&mut self, references: [Option<&str>; 2]) -> Vec<String> {
        if references == [None, None] {
            self.compared = Compared::default();
            return Vec::new();
        }
        let mut reads = Vec::new();
        for (side, reference) in references.into_iter().enumerate() {
            let held = self.compared.sides[side].as_ref().map(|(id, _)| id.as_str());
            if held == reference {
                continue;
            }
            self.compared.sides[side] = None;
            let Some(reference) = reference else { continue };
            let frame = match self.prepare_scene(reference) {
                Ok(frame) => Ok(Box::new(frame)),
                Err(Waiting::Error(why)) => Err(why),
                Err(Waiting::Read(path)) => {
                    if self.asked.insert(path.clone()) {
                        reads.push(path);
                    }
                    continue;
                }
            };
            self.compared.sides[side] = Some((reference.into(), frame));
        }
        reads
    }

    /// why `side` has no picture
    pub fn compare_status(&self, side: usize, through: Through<'_>) -> Option<String> {
        match &self.compared.sides[side] {
            None => Some("Loading scene…".into()),
            Some((_, Err(why))) => Some(why.clone()),
            Some((_, Ok(frame))) => match through {
                Through::Shot(id) if !frame.cameras.iter().any(|camera| camera == id) => Some(format!("This variant has no camera {id}")),
                _ => frame.error().map(str::to_string),
            },
        }
    }

    pub fn draw_compared(&mut self, side: usize, target: &mut Target<'_>, rect: Rect, view: CompareView<'_>, assets: impl Fn() -> (Portraits, Figures)) -> Option<(&wgpu::TextureView, bool)> {
        let start = *self.compared.start.get_or_insert(target.time);
        let (_, frame) = self.compared.sides[side].as_mut()?;
        let frame = frame.as_mut().ok()?;
        frame.start_time = Some(start);
        frame.set_playhead(view.playhead);
        frame.draw(target, (None, rect), view.through, view.look, view.shot, assets).camera
    }

    /// The camera shot and the time each side last painted, for a check run.
    pub fn compared_shots(&self) -> [Option<(&str, f32)>; 2] {
        [0, 1].map(|side| {
            let frame = self.compared.sides[side].as_ref()?.1.as_ref().ok()?;
            let preview = frame.preview.as_ref()?;
            preview.renderer.as_ref()?;
            Some((frame.rendered_shot.as_deref()?, preview.last_time?))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    const FIXTURE: &str = include_str!("../../../../ui/src/story_editor/fixtures/looks.json");
    const BOTH: [Option<&str>; 2] = [Some("scene:fixture-main"), Some("scene:fixture-alt")];

    fn stage() -> Stage {
        let mut stage = Stage::default();
        stage.load_fixture(FIXTURE).unwrap();
        stage
    }

    #[test]
    fn each_side_holds_its_own_scene_and_names_a_camera_it_lacks() {
        let mut stage = stage();
        assert!(stage.prepare_compare(BOTH).is_empty());
        for side in [0, 1] {
            assert_eq!(stage.compare_status(side, Through::Shot("close")), None);
        }
        assert_eq!(stage.compare_status(0, Through::Shot("side")).unwrap(), "This variant has no camera side");
        assert_eq!(stage.compare_status(1, Through::Shot("side")), None);
        stage.prepare_compare([None, None]);
        assert!(stage.compared.sides.iter().all(Option::is_none));
    }

    #[test]
    fn a_side_waits_for_its_read_and_a_saved_draft_is_drawn_anew() {
        let mut stage = Stage::default();
        let same = [Some("scene:fixture-main"); 2];
        assert_eq!(stage.prepare_compare(same), ["/scenes/fixture-main?draft=1"], "one read for both");
        assert!(stage.prepare_compare(same).is_empty());
        assert_eq!(stage.compare_status(0, Through::Scene).unwrap(), "Loading scene…");
        let mut stage = self::stage();
        stage.prepare_compare(BOTH);
        let mut doc = serde_json::from_str::<serde_json::Value>(FIXTURE).unwrap()["scenes"]["scene:fixture-main"].clone();
        doc["camera"]["shot"][1]["id"] = "near".into();
        stage.refresh_draft("fixture-main", serde_json::json!({ "content": doc }));
        stage.prepare_compare(BOTH);
        assert_eq!(stage.compare_status(0, Through::Shot("near")), None);
    }

    #[test]
    fn both_sides_paint_the_same_shot_at_the_same_time() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
            eprintln!("no adapter on this machine: the two sides were not painted");
            return;
        };
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let mut stage = stage();
        let paint = |stage: &mut Stage, time, playhead| {
            let mut encoder = device.create_command_encoder(&Default::default());
            for side in [0, 1] {
                let mut target = Target { device: &device, queue: &queue, encoder: &mut encoder, scale: 1.0, time, ground: [0.0; 3], sets: Path::new("") };
                let view = CompareView { through: Through::Shot("wide"), look: SceneLook::Blocking, shot: None, playhead };
                let rect = Rect { x: 0.0, y: 0.0, w: 64.0, h: 64.0 };
                stage.draw_compared(side, &mut target, rect, view, || (Portraits::manual(), Figures::manual()));
            }
            queue.submit([encoder.finish()]);
        };
        // the second side comes later, as a changed variant does
        stage.prepare_compare([BOTH[0], None]);
        paint(&mut stage, 5.0, None);
        stage.prepare_compare(BOTH);
        for _ in 0..500 {
            paint(&mut stage, 7.5, None);
            if stage.compared_shots().iter().all(Option::is_some) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(stage.compared_shots(), [Some(("wide", 2.5)); 2]);
        paint(&mut stage, 9.0, Some(PlayheadTime { seconds: 1.25, bpm: 120.0, per_bar: 4, playing: false }));
        assert_eq!(stage.compared_shots(), [Some(("wide", 1.25)); 2]);
        assert!(stage.compared.sides.iter().flatten().all(|(_, frame)| frame.as_ref().unwrap().overview.is_none()));
    }
}

#[cfg(test)]
#[test]
fn the_held_sides_stay_small() {
    let (held, frame) = (std::mem::size_of::<Compared>(), std::mem::size_of::<Frame>());
    eprintln!("compare holds {held} bytes, a frame is {frame}");
    assert!(held < 256);
}
