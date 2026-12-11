//! The Inspector beside a canvas, replayed (U18): `--gesture story,canvas --frames 34` on
//! `deck/ui/src/story_editor/fixtures/canvas.json` (`--story-fixture`). Story scene 25 with five shots; its video slot
//! `render` holds an instance of the master "Scene to video", which declares `{extra}` and carries the prompt
//! `{action}. {extra}` and a canon prompt with a mistyped name. The slot's canvas opens from the Inspector; a press on
//! the prompt spore gives the Inspector its five lines (two with this use's values, three missing, said in words);
//! a line typed is stored as that shot's own value in the chapter draft and taken back again; the version card shows
//! its result and what made it; the empty ground shows nothing; a press in the tree gives the Inspector back; the canon
//! prompt says its mistyped name with did-you-mean. The slot's add menu is opened by a right click, then a card is taken and held with its ghost outline in the last picture.
use super::{App, ChapterKey, InspectorPress, MouseButton, Pick, CHAPTER};
use crate::show;
use deck_ui::story_editor::{Beside, BesideView};

const SCENE: &str = "story-25";
const REP: &str = "render";
const LEVEL: &str = "story-25/render";
const TYPED: &str = "rain on the well";
const C_LAST: u64 = 33;

impl App {
    pub(in crate::story) fn replay_story_canvas(&mut self, frames: u64) -> Result<(), String> {
        if frames != C_LAST + 1 {
            return Err(format!("--gesture story,canvas requires --frames {}", C_LAST + 1));
        }
        if self.frames < 2 {
            return Ok(());
        }
        if self.workspace != show::Workspace::Story {
            return Err(format!("Expected Story, found {:?}", self.workspace));
        }
        let line = |at| InspectorPress::OwnCursor { name: "extra".into(), part: Some("25-3".into()), at };
        match self.frames {
            2 => self.story_click(&Pick::Toon("catpope".into()), true, MouseButton::Left)?,
            3 => self.story_click(&Pick::Season(1), true, MouseButton::Left)?,
            4 => self.story_click(&Pick::Chapter(ChapterKey::parse(CHAPTER).unwrap()), true, MouseButton::Left)?,
            5 => self.story_click(&Pick::Scene(SCENE.into()), true, MouseButton::Left)?,
            6 => self.story_click(&Pick::Representation(REP.into()), true, MouseButton::Left)?,
            7 => self.inspector_click(&InspectorPress::Canvas)?,
            9 => {
                if self.story_editor.story.canvas_inspector().is_some() {
                    return Err("The Inspector follows the canvas before a press landed on it".into());
                }
                self.canvas_click(Some("prompt"))?;
            }
            10 => {
                // selecting a spore of an instance is no change: the slot stays one
                self.expect_canvas_label("Instance of Scene to video")?;
                let values = self.beside_values()?;
                let lines: Vec<(Option<&str>, Option<&str>, bool)> = values.names.iter().flat_map(|n| &n.lines)
                    .map(|l| (l.part.as_deref(), l.value.as_deref(), l.missing)).collect();
                let want = [
                    (Some("25-1"), None, true),
                    (Some("25-2"), Some("PLF keeps left of the well"), false),
                    (Some("25-3"), None, true),
                    (Some("25-4"), Some("the villager never looks at him"), false),
                    (Some("25-5"), None, true),
                ];
                if values.label != "Prompt" || values.names.len() != 1 || values.names[0].name != "extra" || lines != want {
                    return Err(format!("Unexpected lines beside the canvas: {values:?}"));
                }
                if values.problems.len() != 3 || !values.problems.iter().all(|p| p.contains("{extra} has no value for 25-")) {
                    return Err(format!("The missing values are not said: {:?}", values.problems));
                }
                self.inspector_click(&line(0))?;
            }
            11 => {
                for character in TYPED.chars() {
                    let mut text = [0; 4];
                    let text = character.encode_utf8(&mut text).to_string();
                    self.story_editor.story.edit_text_field(|field| field.insert(&text));
                }
            }
            12 => {
                let own = self.saved_own()?;
                let want = serde_json::json!({ "extra": {
                    "25-2": "PLF keeps left of the well", "25-3": TYPED, "25-4": "the villager never looks at him" } });
                if own != want {
                    return Err(format!("The typed line did not land as shot 25-3's own value: {own}"));
                }
                if self.beside_values()?.problems.len() != 2 {
                    return Err("25-3 is still missing after its value was typed".into());
                }
            }
            15 => self.inspector_click(&InspectorPress::OwnClear { name: "extra".into(), part: Some("25-3".into()) })?,
            16 => {
                let own = self.saved_own()?;
                if own["extra"].get("25-3").is_some() || own["extra"].as_object().map(|o| o.len()) != Some(2) {
                    return Err(format!("25-3's value was not taken back: {own}"));
                }
                if self.beside_values()?.problems.len() != 3 {
                    return Err("25-3 is not missing again after its value was taken back".into());
                }
                self.canvas_click(Some("result.1"))?;
            }
            17 => {
                let Some(Beside::Version(version)) = self.beside()?.shown else {
                    return Err("The version card shows no version beside the canvas".into());
                };
                let rows = [("Result".to_string(), "video:catpope/3/story-25-v1.mp4".to_string()), ("Made by".into(), "Render".into())];
                if version.label != "Version 1" || version.rows != rows || version.open.is_some() {
                    return Err(format!("Unexpected version beside the canvas: {version:?}"));
                }
            }
            21 => self.canvas_click(None)?,
            22 => {
                let view = self.beside()?;
                if view.shown.is_some() || view.error.is_some() {
                    return Err(format!("The empty ground shows something beside the canvas: {view:?}"));
                }
                self.story_click(&Pick::Representation(REP.into()), true, MouseButton::Left)?;
            }
            23 => {
                if self.story_editor.story.canvas_inspector().is_some() || self.story_editor.story.inspector().is_none() {
                    return Err("A press in the tree did not give the Inspector back".into());
                }
                self.canvas_click(Some("canon-prompt"))?;
            }
            24 => {
                let values = self.beside_values()?;
                if values.label != "Canon prompt" || !values.names.is_empty() || values.problems.len() != 1
                    || !values.problems[0].contains("{acton}") || !values.problems[0].contains("Did you mean {action}?")
                {
                    return Err(format!("The mistyped name is not said: {values:?}"));
                }
            }
            28 => {
                // the picture shows the slot's add menu
                let at = self.story_editor.canvas.point_on(None).ok_or("No empty ground on the canvas")?;
                self.replay_story_click(at, MouseButton::Right);
            }
            30 => self.canvas_click(None)?,
            31 => {
                // a card taken and held: the picture shows the ghost outline of where it would land
                let (x, y) = self.story_editor.canvas.point_on(Some("canon-prompt")).ok_or("No drawn place for the canon prompt")?;
                self.pointer(x, y);
                self.press();
            }
            32 => {
                let (x, y) = self.story_editor.canvas.point_on(Some("canon-prompt")).ok_or("No drawn place for the canon prompt")?;
                self.pointer(x + 70.0, y + 45.0);
            }
            C_LAST => {
                if !self.story_editor.canvas.held() {
                    return Err("The card taken is not held by the host".into());
                }
                self.beside_values()?;
                println!("Story canvas Inspector accepted {CHAPTER} {LEVEL}: the prompt spore's five lines (two values, three missing in words), 25-3 typed into the chapter draft's own_values and taken back, the version's result and maker, nothing on the empty ground, the tree's Inspector back, the canon prompt's mistyped name with did-you-mean");
            }
            _ => {}
        }
        Ok(())
    }

    /// a real press on the canvas: on a spore or a result card, or the empty ground
    pub(super) fn canvas_click(&mut self, id: Option<&str>) -> Result<(), String> {
        let at = self.story_editor.canvas.point_on(id).ok_or_else(|| format!("No drawn place on the canvas for {id:?}"))?;
        self.replay_story_click(at, MouseButton::Left);
        Ok(())
    }

    fn beside(&self) -> Result<BesideView, String> {
        self.story_editor.story.canvas_inspector().ok_or_else(|| "The Inspector does not follow the canvas".to_string())
    }

    pub(super) fn beside_values(&self) -> Result<deck_ui::story_editor::SporeValues, String> {
        match self.beside()? {
            BesideView { shown: Some(Beside::Values(values)), .. } => Ok(values),
            other => Err(format!("No values beside the canvas: {other:?}")),
        }
    }

    /// the slot's own values in the saved chapter draft
    fn saved_own(&self) -> Result<serde_json::Value, String> {
        let saved = self.story_editor.story.saved_fixture().ok_or("No chapter draft saved")?;
        let saved: serde_json::Value = serde_json::from_str(&saved).map_err(|e| e.to_string())?;
        Ok(saved["chapters"][CHAPTER]["own_values"][LEVEL].clone())
    }
}
