use crate::{show, App, Args};
use deck_kit::base::draw::Rect;
use deck_ui::story_editor::{ChapterKey, Level, Pick, ShotKey};
use std::path::PathBuf;
use winit::{
    event::MouseButton,
    keyboard::{Key, NamedKey},
};
mod cameras;
mod timeline;
mod animatic;
mod looks;

const CHAPTER: &str = "chapter:catpope:3";
const SCENE: &str = "story-25";
const SHOT: &str = "sb-25-1";
const INSIDE: &str = "Go inside (Enter)";
const OUTSIDE: &str = "Go outside (Exit)";
const LAST: u64 = 17;

pub(crate) fn navigation_shot(args: &Args, frame: u64) -> Option<PathBuf> {
    let (from, to) = args.gesture.as_ref()?;
    if from != "story" || args.story_fixture.is_none() {
        return None;
    }
    let name = match (to.as_str(), frame) {
        ("navigation", 6) => "native-context-menu.png",
        ("navigation", 7) => "native-shots.png",
        ("navigation", 9) => "native-slices.png",
        ("looks", 29) => "native-blocking.png",
        ("looks", 39) => "native-previs.png",
        ("looks", 49) => "native-detail.png",
        ("cameras", 8) => "native-before-assignment.png",
        ("animatic", 4) => "native-scene-25.png",
        ("animatic", 5) => "native-scene-26.png",
        ("animatic", 8) => "native-return-to-25.png",
        _ => return None,
    };
    Some(args.screenshot.as_ref()?.with_file_name(name))
}

impl App {
    pub(super) fn replay_story_navigation(&mut self, frames: u64) -> Result<(), String> {
        if frames != LAST + 1 {
            return Err(format!(
                "--gesture story,navigation requires --frames {}",
                LAST + 1
            ));
        }
        if self.frames < 2 {
            return Ok(());
        }
        if self.workspace != show::Workspace::Story {
            return Err(format!("Expected Story, found {:?}", self.workspace));
        }
        let scene = Pick::Scene(SCENE.into());
        let key = ShotKey {
            scene: SCENE.into(),
            shot: SHOT.into(),
        };
        let shot = Pick::Shot(key.clone());
        let shots = Level::Shots(SCENE.into());
        let slices = Level::Slices(key);
        match self.frames {
            2 => self.story_click(&Pick::Toon("catpope".into()), true, MouseButton::Left)?,
            3 => self.story_click(&Pick::Season(1), true, MouseButton::Left)?,
            4 => self.story_click(
                &Pick::Chapter(ChapterKey::parse(CHAPTER).unwrap()),
                true,
                MouseButton::Left,
            )?,
            5 => {
                self.expect_story_level(&Level::Scenes)?;
                self.story_click(&scene, true, MouseButton::Right)?;
            }
            6 => self.choose_story_menu(INSIDE)?,
            7 => {
                self.expect_story_level(&shots)?;
                self.story_click(&shot, false, MouseButton::Right)?;
            }
            8 => self.choose_story_menu(INSIDE)?,
            9 => {
                self.expect_story_level(&slices)?;
                self.story_outside()?;
            }
            10 => self.choose_story_menu(OUTSIDE)?,
            11 => {
                self.expect_story_level(&shots)?;
                self.story_outside()?;
            }
            12 => self.choose_story_menu(OUTSIDE)?,
            13 => {
                self.expect_story_level(&Level::Scenes)?;
                self.story_click(&scene, false, MouseButton::Left)?;
                self.replay_story_key(NamedKey::Enter)?;
            }
            14 => {
                self.expect_story_level(&shots)?;
                self.story_click(&shot, false, MouseButton::Left)?;
                self.replay_story_key(NamedKey::Enter)?;
            }
            15 => {
                self.expect_story_level(&slices)?;
                self.replay_story_key(NamedKey::Escape)?;
            }
            16 => {
                self.expect_story_level(&shots)?;
                self.replay_story_key(NamedKey::Escape)?;
            }
            LAST => {
                self.expect_story_level(&Level::Scenes)?;
                println!("Story navigation accepted {CHAPTER} {SCENE} {SHOT} menu and keyboard round trips");
            }
            _ => {}
        }
        Ok(())
    }

    fn expect_story_level(&self, expected: &Level) -> Result<(), String> {
        let chapter = self.tabs.front().map(|tab| tab.key.as_str());
        let actual = self.story_editor.story.level();
        if chapter != Some(CHAPTER) || actual != expected {
            return Err(format!(
                "Expected {CHAPTER} {expected:?}; found {chapter:?} {actual:?}"
            ));
        }
        println!("Story navigation reached {expected:?}");
        Ok(())
    }

    fn story_click(&mut self, pick: &Pick, tree: bool, button: MouseButton) -> Result<(), String> {
        let controls = &self.story_editor.controls;
        let hits = if tree {
            &controls.tree
        } else {
            controls.timeline_hits()
        };
        let rect = hits
            .iter()
            .find(|(_, p)| p == pick)
            .map(|(r, _)| *r)
            .ok_or_else(|| format!("No drawn Story hit for {pick:?}"))?;
        self.replay_story_click(mid(rect), button);
        Ok(())
    }

    fn choose_story_menu(&mut self, label: &str) -> Result<(), String> {
        let (actual, rect) = self
            .story_editor
            .controls
            .context_hit()
            .ok_or_else(|| format!("No drawn Story context row for {label}"))?;
        if actual != label {
            return Err(format!("Expected context row {label}, found {actual}"));
        }
        self.replay_story_click(mid(rect), MouseButton::Left);
        Ok(())
    }

    fn story_outside(&mut self) -> Result<(), String> {
        let controls = &self.story_editor.controls;
        let area = controls.timeline_area().ok_or("No Story timeline")?;
        let at = (area.x + area.w * 0.6, area.y + area.h * 0.88);
        if controls
            .timeline_hits()
            .iter()
            .any(|(r, _)| r.has(at.0, at.1))
        {
            return Err("The replay needs empty timeline space".into());
        }
        self.replay_story_click(at, MouseButton::Right);
        Ok(())
    }

    fn replay_story_click(&mut self, (x, y): (f32, f32), button: MouseButton) {
        self.pointer(x, y);
        if button == MouseButton::Right {
            self.press_view(button);
        } else {
            self.press();
            self.story_timeline_input(deck_kit::editor::timeline::Event::Release);
        }
        self.release();
    }

    fn replay_story_key(&mut self, key: NamedKey) -> Result<(), String> {
        if self.story_key(&Key::Named(key), false) {
            Ok(())
        } else {
            Err(format!("Story did not handle {key:?}"))
        }
    }
}

fn mid(rect: Rect) -> (f32, f32) {
    (rect.x + rect.w * 0.5, rect.y + rect.h * 0.5)
}
