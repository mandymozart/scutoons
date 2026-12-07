//! U2 in the window (`fixtures/keys.json`): one key of a variant overwritten, the blocking's key changed under it, the mark
//! seen and cleared both ways; the base's keys seen by the pills; a change reviewed and a setting changed in the
//! Inspector; a field of the added bubble keyed. Each step takes its place from the last drawn frame.
use super::{mid, App, ChapterKey, MouseButton, NamedKey, Pick, Rect, CHAPTER, SCENE};
use deck_kit::editor::timeline::Event;
use deck_space::story::{FollowKind, FollowMode};
use deck_ui::story_editor::InspectorPress;
use serde_json::{from_value, json, Value};

const FIELD: &str = "camera.shot.wide.distance";

impl App {
    pub(in crate::story) fn replay_story_keys(&mut self, frames: u64) -> Result<(), String> {
        if frames != 54 {
            return Err("The Story keys replay needs 54 frames".into());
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
            6 | 18 | 31 => self.story_click(&variant("webtoon"), true, MouseButton::Left),
            12 | 25 => self.story_click(&variant("blocking"), true, MouseButton::Left),
            7 | 13 | 19 | 26 | 32 => self.keys_click(|p| lane(p)["header"].clone()),
            8 | 14 | 20 | 27 | 33 => self.keys_click(|p| p["controls"]["Curve"].clone()),
            9 => self.keys_raise("1", 30.0),
            15 | 28 => self.keys_raise("1", 60.0),
            24 => self.keys_raise("1", -20.0),
            29 => self.keys_raise("2", 20.0),
            11 => self.keys_expect("taken", json!([0, 2])),
            21 | 34 => self.keys_expect("marked", json!([1])),
            22 => self.keys_click(|p| p["controls"]["Take the base's"].clone()),
            23 => {
                self.keys_expect("marked", json!([]))?;
                self.keys_expect("taken", json!([0, 1, 2]))
            }
            35 => self.keys_click(|p| p["controls"]["Keep mine"].clone()),
            36 => {
                self.keys_expect("marked", json!([]))?;
                self.keys_expect("taken", json!([0, 2]))
            }
            37 => self.keys_click(|p| p["controls"]["Layer 0"].clone()),
            38 => self.keys_click(|p| lane(p)["header"].clone()),
            39 => self.keys_click(|p| p["controls"]["Curve"].clone()),
            40 => {
                self.keys_expect("base", Value::Null)?;
                self.keys_click(|p| p["controls"]["Layer 1"].clone())
            }
            41 => self.inspector_click(&InspectorPress::Review),
            43 => {
                let at = ["curve", FIELD, "key", "2"].map(String::from).to_vec();
                self.inspector_click(&InspectorPress::Answer { at, take: true })
            }
            45 => self.inspector_click(&InspectorPress::Follow(FollowKind::Keys)),
            47 => self.keys_choose("follow"),
            48 => {
                let follow = self.story_editor.story.inspector().and_then(|view| view.follow).ok_or("No follow settings")?;
                let waiting = follow.changes.map_or(1, |changes| changes.review.len() + changes.marks.len());
                if (follow.follow.keys, waiting) != (FollowMode::Take, 0) {
                    return Err(format!("Expected keys to follow and none to wait, found {:?}, {waiting}", follow.follow.keys));
                }
                println!("Story keys follow, the review is empty");
                self.keys_click(|p| p["added"][0]["header"].clone())
            }
            50 => self.keys_choose("bubble at y"),
            51 => {
                let place = self.keys_probe()?["keyInput"].clone();
                let [x, y, w, h]: [f32; 4] = from_value(place).map_err(|_| "The new field's row is not open")?;
                self.story_timeline_input(Event::AddKeyAt(x + w * 0.25, y + h * 0.5));
                Ok(())
            }
            53 => {
                let row = self.story_editor.story.scene_draft("webtoon").ok_or("No webtoon row")?;
                let keys = row["curve"]["holder.bubble.at.y"]["key"].as_array().map_or(0, Vec::len);
                if keys != 1 {
                    return Err(format!("Expected the bubble's first key, found {keys}"));
                }
                println!("Story keys the added bubble has its first key");
                Ok(())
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

    fn keys_choose(&mut self, line: &str) -> Result<(), String> {
        let lines = self.story_editor.controls.menu_lines();
        let (_, place) = lines.iter().find(|(name, _)| name == line).ok_or_else(|| format!("No menu line {line}: {lines:?}"))?;
        self.replay_story_click(mid(*place), MouseButton::Left);
        Ok(())
    }

    /// a key dragged up in the open graph
    fn keys_raise(&mut self, key: &str, by: f32) -> Result<(), String> {
        let (x, y): (f32, f32) = from_value(self.keys_probe()?["keyPoints"][key].clone()).map_err(|_| "The key is not drawn")?;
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
