//! The shot Inspector's replay (#1184, U16): `--gesture story,shot --frames 20` on
//! `deck/ui/src/story_editor/fixtures/shots.json` (`--story-fixture`). Into story scene `story-fixture`'s shots, the
//! shot `second` picked on the timeline's Shots lane; its view picked (memory) and its action typed in the Inspector,
//! both landing in the chapter draft's save with every other key of the shot as it was; the Action lane reads the
//! new text under the shot, the picked one brighter. Then its picture slot (#1184 unit 2): Canvas opens the slot's
//! canvas on `shots/second/asset`, and a file lands in the slot through the core's `use_file` – the Library's and the
//! drop's one writer (a fixture holds no Library, so the replay hands it the file's address as the pick would).
use super::{App, ChapterKey, InspectorPress, Level, MouseButton, NamedKey, Pick, ShotKey, CHAPTER};
use crate::show;

const SCENE: &str = "story-fixture";
const SHOT: &str = "second";
const TYPED: &str = " Langsam.";
const PICTURE: &str = "image:cat/second.png";
const S_LAST: u64 = 19;

impl App {
    pub(in crate::story) fn replay_story_shot(&mut self, frames: u64) -> Result<(), String> {
        if frames != S_LAST + 1 {
            return Err(format!("--gesture story,shot requires --frames {}", S_LAST + 1));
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
                self.story_click(&Pick::Shot(key.clone()), false, MouseButton::Left)?;
            }
            7 => {
                let view = self.story_editor.story.shot_inspector().ok_or("No shot Inspector on the picked shot")?;
                if view.key != key || view.action != "Schaut auf." || view.view.is_some() || view.locales != ["de", "en"] {
                    return Err(format!("Unexpected shot Inspector {view:?}"));
                }
                self.inspector_click(&InspectorPress::View(Some("memory")))?;
            }
            8 => self.inspector_click(&InspectorPress::ActionCursor("Schaut auf.".len()))?,
            9 => {
                // the host's key path (story_script_key) lands each character through the same field edit
                for character in TYPED.chars() {
                    let mut text = [0; 4];
                    let text = character.encode_utf8(&mut text).to_string();
                    self.story_editor.story.edit_text_field(|field| field.insert(&text));
                }
            }
            13 => self.check_shot_saved()?,
            14 => self.inspector_click(&InspectorPress::PictureCanvas)?,
            15 => {
                let slot = self.story_editor.story.canvas_slot().ok_or("The picture's canvas did not open")?;
                if slot.scene != SCENE || slot.representation != format!("shots/{SHOT}/asset") {
                    return Err(format!("The canvas opened on another slot: {slot:?}"));
                }
                self.story_slot_file(&key, PICTURE)?;
            }
            S_LAST => {
                self.check_shot_saved()?;
                if self.story_editor.story.shot_inspector().and_then(|view| view.picture).as_deref() != Some(PICTURE) {
                    return Err("The picture row does not read the slot's file".into());
                }
                println!("Story shot Inspector accepted {CHAPTER} {SCENE} {SHOT}: view memory and the action typed saved in the chapter draft, every other key as it was; the Action lane reads it, the picked brighter; the picture slot's canvas opened on shots/{SHOT}/asset and its file saved as the shot's asset");
            }
            _ => {}
        }
        Ok(())
    }

    fn check_shot_saved(&self) -> Result<(), String> {
        let saved = self.story_editor.story.saved_fixture().ok_or("No chapter draft saved")?;
        let saved: serde_json::Value = serde_json::from_str(&saved).map_err(|e| e.to_string())?;
        let path = self.args.story_fixture.as_ref().ok_or("No --story-fixture")?;
        let fixture: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(path).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        let shots = |doc: &serde_json::Value| doc["chapters"][CHAPTER]["scenes"][0]["shots"].as_array().cloned().unwrap_or_default();
        let (now, before) = (shots(&saved), shots(&fixture));
        if now.len() != before.len() {
            return Err("The shots changed in number".into());
        }
        for (now, before) in now.iter().zip(&before) {
            if now["id"] != SHOT {
                if now != before {
                    return Err(format!("Another shot changed: {now}"));
                }
                continue;
            }
            let want = serde_json::json!({ "de": format!("Schaut auf.{TYPED}"), "en": "Looks up." });
            if now["action"] != want || now["view"] != "memory" {
                return Err(format!("The shot's action or view did not land: {now}"));
            }
            if self.frames > 15 && now["asset"] != PICTURE {
                return Err(format!("The shot's picture did not land: {now}"));
            }
            let rest = |shot: &serde_json::Value| {
                let mut rest = shot.as_object().cloned().unwrap_or_default();
                rest.remove("action");
                rest.remove("view");
                rest.remove("asset");
                rest
            };
            if rest(now) != rest(before) {
                return Err(format!("Another key of the shot moved: {now}"));
            }
        }
        let probe = self.story_editor.controls.timeline_probe().ok_or("No Story timeline")?;
        let lane: Vec<(String, bool)> = probe["actions"]
            .as_array()
            .ok_or("No Action lane")?
            .iter()
            .map(|a| (a["text"].as_str().unwrap_or_default().to_string(), a["picked"].as_bool().unwrap_or(false)))
            .collect();
        if !lane.contains(&(format!("Schaut auf.{TYPED}"), true)) || lane.iter().filter(|(_, picked)| *picked).count() != 1 {
            return Err(format!("The Action lane does not read the typed action under the picked shot: {lane:?}"));
        }
        Ok(())
    }
}
