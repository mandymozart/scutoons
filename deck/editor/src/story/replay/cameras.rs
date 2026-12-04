use super::{mid, App, ChapterKey, Level, MouseButton, NamedKey, Pick, ShotKey, CHAPTER, INSIDE, SCENE};
use deck_ui::story_editor::StageAction;
use std::io::Write;

const CANON: &str = "story-25-blocking";
const BLOCKING: &str = "scene:catpope-3-25-blocking";
const FIRST: &str = "sb-25-1";
const SECOND: &str = "sb-25-2";
const LAST: u64 = 15;

impl App {
    pub(in crate::story) fn replay_story_cameras(&mut self, frames: u64, reopen: bool) -> Result<(), String> {
        if frames != LAST + 1 {
            return Err(format!("Story camera replay requires --frames {}", LAST + 1));
        }
        let camera = if reopen { FIRST } else { SECOND };
        let key = |shot: &str| ShotKey { scene: SCENE.into(), shot: shot.into() };
        let shot = |id| Pick::Shot(key(id));
        match self.frames {
            2 => self.story_click(&Pick::Toon("catpope".into()), true, MouseButton::Left)?,
            3 => self.story_click(&Pick::Season(1), true, MouseButton::Left)?,
            4 => self.story_click(&Pick::Chapter(ChapterKey::parse(CHAPTER).unwrap()), true, MouseButton::Left)?,
            5 => self.story_click(&Pick::Scene(SCENE.into()), true, MouseButton::Right)?,
            6 => self.choose_story_menu(INSIDE)?,
            7 => self.story_click(&Pick::Representation(CANON.into()), true, MouseButton::Left)?,
            8 => {
                self.expect_story_level(&Level::Shots(SCENE.into()))?;
                let story = &self.story_editor;
                if story.story.stage_scene() != Some(BLOCKING)
                    || !story.stage.scene.cameras().windows(2).any(|ids| ids[0] == FIRST && ids[1] == SECOND)
                {
                    return Err(format!("Expected the real Cat Pope blocking and its ordered DOP shots. {:?}", story.stage.scene.status()));
                }
                self.story_click(&shot(FIRST), false, MouseButton::Left)?;
            }
            9 => {
                self.expect_dop_shot(FIRST, FIRST, FIRST)?;
                self.story_click(&shot(SECOND), false, MouseButton::Left)?;
            }
            10 => {
                self.expect_dop_shot(SECOND, camera, camera)?;
                self.replay_story_key(NamedKey::Enter)?;
            }
            11 => {
                self.expect_story_level(&Level::Slices(key(SECOND)))?;
                if !reopen {
                    self.click_story_camera(StageAction::Previous)?;
                }
            }
            12 => {
                self.expect_dop_shot(SECOND, camera, FIRST)?;
                if !reopen {
                    self.click_story_camera(StageAction::Save)?;
                    self.expect_dop_shot(SECOND, FIRST, FIRST)?;
                    self.write_camera_replay()?;
                }
            }
            13 => self.replay_story_key(NamedKey::Escape)?,
            14 => {
                self.expect_story_level(&Level::Shots(SCENE.into()))?;
                self.expect_dop_shot(SECOND, FIRST, FIRST)?;
                self.story_click(&shot(FIRST), true, MouseButton::Left)?;
            }
            LAST => {
                self.expect_dop_shot(FIRST, FIRST, FIRST)?;
                let run = if reopen { "reopen" } else { "save" };
                println!("Story camera {run} accepted {CHAPTER} {SCENE}: {FIRST} and {SECOND} share {FIRST}");
            }
            _ => {}
        }
        Ok(())
    }

    fn click_story_camera(&mut self, action: StageAction) -> Result<(), String> {
        let rect = self.story_editor.stage.hits.iter().find(|(_, hit)| hit == &action)
            .map(|(r, _)| *r).ok_or_else(|| format!("No drawn Story camera action {action:?}"))?;
        self.replay_story_click(mid(rect), MouseButton::Left);
        Ok(())
    }

    fn expect_dop_shot(&self, shot: &str, stored: &str, rendered: &str) -> Result<(), String> {
        let host = &self.story_editor;
        let story = &host.story;
        let picked = story.shot_key().map(|key| (key.scene.as_str(), key.shot.as_str()));
        let camera = story.selected_shot().and_then(|shot| shot.camera.as_deref());
        let preview = host.stage.scene.rendered_shot();
        if story.stage_scene() != Some(BLOCKING) || picked != Some((SCENE, shot)) || camera != Some(stored) || preview != Some(rendered) {
            return Err(format!("Expected {BLOCKING} {SCENE}/{shot} stored {stored}, rendered {rendered}. Got {:?}, {picked:?}, {camera:?}, {preview:?}.", story.stage_scene()));
        }
        Ok(())
    }

    fn write_camera_replay(&self) -> Result<(), String> {
        let path = self.args.screenshot.as_ref().ok_or("Pass --screenshot in a fresh replay directory")?
            .with_file_name("catpope-d3.saved.json");
        let text = self.story_editor.story.saved_fixture().ok_or("The Story camera save produced no fixture")?;
        std::fs::OpenOptions::new().write(true).create_new(true).open(&path)
            .and_then(|mut file| file.write_all(text.as_bytes()))
            .map_err(|why| format!("{}: {why}", path.display()))?;
        Ok(())
    }
}
