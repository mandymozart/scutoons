//! The way into a shot's replay (#1192): `--gesture story,way-in --frames 27` on
//! `deck/ui/src/story_editor/fixtures/way-in.json` (`--story-fixture`). Into story scene `story-fixture`'s shots, the
//! shot `second` (camera `close`, after `first` on `wide`) picked; its way in set to a glide in the Inspector, which the
//! core writes into the scene's camera as a move onto `close`. The animatic sought half way along the glide (it begins
//! with the shot at 4 s and runs two bars, 4 s at 120 bpm) plays the camera and the light between the two shots, and
//! past it the shot `close` in its own light.
use super::{mid, timeline::{axis, rect}, App, ChapterKey, InspectorPress, Level, MouseButton, NamedKey, Pick, ShotKey, CHAPTER, OUTSIDE};
use crate::show;

const SCENE: &str = "story-fixture";
const SHOT: &str = "second";
/// `deck_space::scene_camera::MoveKind::WAYS_IN`'s glide
const GLIDE: usize = 1;
const HALF: f64 = 6.0;
const ARRIVED: f64 = 8.5;
pub(super) const WAY_INSPECTOR_SHOT: u64 = 13;
pub(super) const WAY_HALF_SHOT: u64 = 20;
pub(super) const WAY_ARRIVED_SHOT: u64 = 25;
const LAST: u64 = 26;

impl App {
    pub(in crate::story) fn replay_story_way_in(&mut self, frames: u64) -> Result<(), String> {
        if frames != LAST + 1 {
            return Err(format!("--gesture story,way-in requires --frames {}", LAST + 1));
        }
        if self.frames < 2 {
            return Ok(());
        }
        if self.workspace != show::Workspace::Story {
            return Err(format!("Expected Story, found {:?}", self.workspace));
        }
        let key = ShotKey { scene: SCENE.into(), shot: SHOT.into() };
        match self.frames {
            2 => self.story_click(&Pick::Toon("catpope".into()), true, MouseButton::Left)?,
            3 => self.story_click(&Pick::Season(1), true, MouseButton::Left)?,
            4 => self.story_click(&Pick::Chapter(ChapterKey::parse(CHAPTER).unwrap()), true, MouseButton::Left)?,
            5 => {
                self.story_click(&Pick::Scene(SCENE.into()), false, MouseButton::Left)?;
                self.replay_story_key(NamedKey::Enter)?;
            }
            6 => {
                self.expect_story_level(&Level::Shots(SCENE.into()))?;
                self.story_click(&Pick::Shot(key), false, MouseButton::Left)?;
            }
            8 => {
                let way = self.story_editor.story.shot_inspector().and_then(|view| view.way_in).ok_or("No way in in the shot Inspector")?;
                if way.kinds[way.on] != "cut" || way.camera != "close" || !way.editable {
                    return Err(format!("The way into {SHOT} should read as a cut: {way:?}"));
                }
                self.inspector_click(&InspectorPress::WayIn(GLIDE))?;
            }
            12 => {
                let way = self.story_editor.story.shot_inspector().and_then(|view| view.way_in).ok_or("No way in in the shot Inspector")?;
                if way.kinds[way.on] != "glide" || way.length.as_deref() != Some("2 bars") {
                    return Err(format!("The glide did not land in the scene's camera: {way:?}"));
                }
            }
            // the animatic plays on the Scenes level
            14 => self.story_outside()?,
            15 => self.choose_story_menu(OUTSIDE)?,
            16 => {
                self.expect_story_level(&Level::Scenes)?;
                self.seek_way(HALF)?;
            }
            WAY_HALF_SHOT => self.check_way(HALF, true)?,
            21 => self.seek_way(ARRIVED)?,
            WAY_ARRIVED_SHOT => self.check_way(ARRIVED, false)?,
            LAST => println!("Story way in accepted {CHAPTER} {SCENE} {SHOT}: a glide set in the Inspector, written into the scene's camera; the animatic half way between wide and close in both shots' light, past it close in its own"),
            _ => {}
        }
        Ok(())
    }

    fn seek_way(&mut self, seconds: f64) -> Result<(), String> {
        let probe = self.timeline_probe()?;
        let (_, y) = mid(rect(&probe["ruler"])?);
        self.replay_story_click((axis(&probe, seconds)?, y), MouseButton::Left);
        Ok(())
    }

    fn check_way(&mut self, seconds: f64, between: bool) -> Result<(), String> {
        let native = &mut self.story_editor;
        let frame = native.animatic_frame.as_ref().ok_or("No Story animatic frame")?;
        if frame.shot.as_deref() != Some(SHOT) || (frame.seconds - seconds).abs() > 0.05 {
            return Err(format!("The animatic should stand in {SHOT} at {seconds} s: {:?} at {}", frame.shot, frame.seconds));
        }
        if frame.way_from != Some(("wide".into(), 4.0)) {
            return Err(format!("The way into {SHOT} should come from wide at 4 s: {:?}", frame.way_from));
        }
        let views = native.stage.scene.frame().and_then(|frame| frame.rendered_views()).ok_or("The camera view has not drawn")?;
        let yaw = views["camera"]["eye"].as_array().and_then(|eye| Some(eye[0].as_f64()?.atan2(eye[2].as_f64()?).to_degrees()));
        println!("way in at {seconds} s: camera eye {} key {} rim {}", views["camera"]["eye"], views["camera"]["key"], views["camera"]["rim"]);
        // wide looks from -45°, close from 25° (about their aims, near the origin)
        let yaw = yaw.ok_or("No camera eye")?;
        let on_the_way = yaw > -35.0 && yaw < 15.0;
        if on_the_way != between {
            return Err(format!("At {seconds} s the camera's eye stands at {yaw:.1}°; between wide and close: {between}"));
        }
        Ok(())
    }
}
