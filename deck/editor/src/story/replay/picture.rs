//! A shot's picture from the master "Shot picture" (U17), replayed in the editor on
//! `deck/ui/src/story_editor/fixtures/shot-picture.json` (deck-spores `tests_shot_picture`, `--story-fixture`):
//! `--gesture story,shot-picture --frames 14` opens shot sb-25-3's picture, an instance with the driver's and a
//! designer's version, the latest picked, and sets Frame's look to Ink as the instance's serialized overwrite;
//! `shot-frame` opens sb-25-5's, the Frame alone to the pick, its still picked with no driver; `shot-unblocked` opens
//! story scene 26's shot, not blocked, whose canvas says why it cannot run.
use super::{mid, App, ChapterKey, InspectorPress, Level, MouseButton, NamedKey, Pick, ShotKey, CHAPTER};
use crate::show;
use deck_spores::results::story::driver;
use deck_spores::results::Results;

const L_LAST: u64 = 13;
pub(super) const L_SHOT: u64 = 11;

/// what each check run opens: the story scene, the shot, and what its picture's canvas must say
pub(super) fn of(gesture: &str) -> Option<(&'static str, &'static str)> {
    match gesture {
        "shot-picture" => Some(("story-25", "sb-25-3")),
        "shot-frame" => Some(("story-25", "sb-25-5")),
        "shot-unblocked" => Some(("story-26", "sb-26-1")),
        _ => None,
    }
}

impl App {
    pub(in crate::story) fn replay_story_picture(&mut self, frames: u64, gesture: &str) -> Result<(), String> {
        let (scene, shot) = of(gesture).ok_or_else(|| format!("no check run {gesture}"))?;
        if frames != L_LAST + 1 {
            return Err(format!("--gesture story,{gesture} requires --frames {}", L_LAST + 1));
        }
        if self.frames < 2 {
            return Ok(());
        }
        if self.workspace != show::Workspace::Story {
            return Err(format!("Expected Story, found {:?}", self.workspace));
        }
        let key = ShotKey { scene: scene.into(), shot: shot.into() };
        let slot = format!("shots/{shot}/asset");
        match self.frames {
            2 => self.story_click(&Pick::Toon("catpope".into()), true, MouseButton::Left)?,
            3 => self.story_click(&Pick::Season(1), true, MouseButton::Left)?,
            4 => self.story_click(&Pick::Chapter(ChapterKey::parse(CHAPTER).unwrap()), true, MouseButton::Left)?,
            5 => {
                self.story_click(&Pick::Scene(scene.into()), false, MouseButton::Left)?;
                self.replay_story_key(NamedKey::Enter)?;
            }
            6 => {
                self.expect_story_level(&Level::Shots(scene.into()))?;
                self.story_click(&Pick::Shot(key), false, MouseButton::Left)?;
            }
            7 => self.inspector_click(&InspectorPress::PictureCanvas)?,
            9 => {
                let opened = self.story_editor.story.canvas_slot().ok_or("The picture's canvas did not open")?;
                if opened.scene != scene || opened.representation != slot {
                    return Err(format!("The canvas opened on another slot: {opened:?}"));
                }
                let doc = self.story_editor.story.canvas_doc().ok_or("No chapter draft")?;
                let view = driver::view(doc, CHAPTER, scene, &slot)?;
                let inputs = driver::inputs(doc, CHAPTER, scene, &slot, None, None)?;
                let picked = view.versions.iter().find(|v| v.picked).and_then(|v| v.result.artifact()).map(|a| a.work.clone());
                let expected = match gesture {
                    "shot-picture" => view.label.as_deref() == Some("Instance of Shot picture") && view.versions.len() == 2 && inputs.refusals.is_empty(),
                    "shot-frame" => picked.as_deref() == Some("image:catpope/3/sb-25-5-frame-1.png") && inputs.refusals.is_empty(),
                    _ => inputs.refusals.iter().any(|r| r.contains("is not blocked. Make the Blocking first.")) && view.versions.is_empty(),
                };
                if !expected {
                    return Err(format!("The picture's canvas is not as the fixture left it: {:?}, {} versions, {picked:?} picked, refusals {:?}", view.label, view.versions.len(), inputs.refusals));
                }
            }
            10 if gesture == "shot-picture" => {
                let at = self.story_editor.canvas.point_on_text("frame", "look").ok_or("Frame's look text was not drawn")?;
                self.replay_story_click(at, MouseButton::Left);
            }
            11 if gesture == "shot-picture" => {
                let rows = self.story_editor.canvas.menu_rows();
                let (row, _) = rows.iter().find(|(_, words)| words == "Ink").ok_or_else(|| format!("Frame's look menu offers no Ink: {rows:?}"))?;
                self.replay_story_click(mid(*row), MouseButton::Left);
            }
            12 if gesture == "shot-picture" => {
                let saved = self.story_editor.story.saved_fixture().ok_or("No chapter draft saved")?;
                let saved: serde_json::Value = serde_json::from_str(&saved).map_err(|e| e.to_string())?;
                let level = format!("{scene}/{slot}");
                let text = saved["chapters"][CHAPTER]["spore_results"][level.as_str()].as_str().ok_or("The picture's results are not saved")?;
                let results: Results = serde_json::from_str(text).map_err(|e| e.to_string())?;
                let own = results.over("generator:shot-picture");
                let look = own.overwrites.iter().find(|overwrite| overwrite.at.iter().map(String::as_str).eq(["spores", "frame", "interface", "items", "look", "text"]));
                if look.and_then(|overwrite| overwrite.value.as_str()) != Some(deck_space::story::INK) {
                    return Err(format!("Frame's Ink overwrite is not serialized: {:?}", own.overwrites));
                }
            }
            L_LAST if gesture == "shot-picture" => println!("Story {gesture} accepted {CHAPTER} {scene}/{slot}: the picture's canvas opened as the fixture left it; Frame's look set to Ink is visible and serialized as the instance's overwrite"),
            L_LAST => println!("Story {gesture} accepted {CHAPTER} {scene}/{slot}: the picture's canvas opened as the fixture left it"),
            _ => {}
        }
        Ok(())
    }
}
