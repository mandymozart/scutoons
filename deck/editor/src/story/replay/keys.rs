//! U2 in the window (`fixtures/keys.json`): one key of a variant overwritten, the blocking's key changed under it, the mark
//! seen and cleared. Each step takes its place from the last drawn frame.
use super::{mid, App, ChapterKey, MouseButton, NamedKey, Pick, Rect, CHAPTER, SCENE};
use deck_kit::editor::timeline::Event;
use serde_json::{from_value, json, Value};

const FIELD: &str = "camera.shot.wide.distance";

impl App {
    pub(in crate::story) fn replay_story_keys(&mut self, frames: u64) -> Result<(), String> {
        if frames != 24 {
            return Err("The Story keys replay needs 24 frames".into());
        }
        let variant = |id: &str| Pick::Representation(id.into());
        match self.frames {
            2 => self.story_click(&Pick::Toon("catpope".into()), true, MouseButton::Left),
            3 => self.story_click(&Pick::Season(1), true, MouseButton::Left),
            4 => self.story_click(&Pick::Chapter(ChapterKey::parse(CHAPTER).unwrap()), true, MouseButton::Left),
            5 => {
                self.story_click(&Pick::Scene(SCENE.into()), false, MouseButton::Left)?;
                self.replay_story_key(NamedKey::Enter)
            }
            6 | 18 => self.story_click(&variant("webtoon"), true, MouseButton::Left),
            12 => self.story_click(&variant("blocking"), true, MouseButton::Left),
            7 | 13 | 19 => self.keys_click(|p| lane(p)["header"].clone()),
            8 | 14 | 20 => self.keys_click(|p| p["controls"]["Curve"].clone()),
            9 => self.keys_raise(30.0),
            15 => self.keys_raise(60.0),
            11 => self.keys_expect("taken", json!([0, 2])),
            21 => self.keys_expect("marked", json!([1])),
            22 => self.keys_click(|p| p["controls"]["Take the base's"].clone()),
            23 => {
                self.keys_expect("marked", json!([]))?;
                self.keys_expect("taken", json!([0, 1, 2]))
            }
            _ => Ok(()),
        }
    }

    fn keys_probe(&self) -> Result<Value, String> {
        self.story_editor.controls.timeline_probe().ok_or_else(|| "No Story timeline".into())
    }

    fn keys_click(&mut self, place: impl Fn(&Value) -> Value) -> Result<(), String> {
        let place = place(&self.keys_probe()?);
        let [x, y, w, h]: [f32; 4] = from_value(place).map_err(|_| "The control is not drawn")?;
        self.replay_story_click(mid(Rect { x, y, w, h }), MouseButton::Left);
        Ok(())
    }

    /// the second key dragged up in the open graph
    fn keys_raise(&mut self, by: f32) -> Result<(), String> {
        let (x, y): (f32, f32) = from_value(self.keys_probe()?["keyPoints"]["1"].clone()).map_err(|_| "The key is not drawn")?;
        self.pointer(x, y);
        self.press();
        self.story_timeline_input(Event::Move(x, y - by));
        self.story_timeline_input(Event::Release);
        self.release();
        Ok(())
    }

    fn keys_expect(&self, what: &str, keys: Value) -> Result<(), String> {
        let found = lane(&self.keys_probe()?)[what].clone();
        if found != keys {
            return Err(format!("Expected {keys} {what}, found {found}"));
        }
        println!("Story keys {what} {keys}");
        Ok(())
    }
}

fn lane(probe: &Value) -> &Value {
    let mut lanes = probe["keys"].as_array().into_iter().flatten();
    lanes.find(|row| row["field"] == FIELD).unwrap_or(&Value::Null)
}
