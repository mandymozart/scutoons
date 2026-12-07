//! A story shot's own words (#1184, MASTERS.md §6): its action in the chapter's languages and its view – whose
//! perspective the shot is (real, belief, narration, memory; workflows/scenes/storyboard.md "Personas, looks and
//! perspective"). A canvas reads both as variables; nothing else of the shot is edited here.
//!
//! The stored names and shapes stay as they are: `action` is a text per language (`{ "de": "…" }`, as the chapter
//! documents store it since the story scenes moved, StoryScenesMigrationTest) or one plain text (older fixtures);
//! `view` is one of [`VIEWS`]. The writers below are the one place both are written; every other key of the shot
//! stays as it was.
use crate::story::Shot;
use serde_json::{Map, Value};

/// the views a shot can take, in the order they are offered (`@scutoons/content` vocab.ts `VIEWS`)
pub const VIEWS: [&str; 4] = ["real", "belief", "narration", "memory"];

/// How a shot's action is stored.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action<'a> {
    /// no action stored
    None,
    /// one text, the same in every language
    Plain(&'a str),
    /// a text per language, in stored order
    Locales(&'a Map<String, Value>),
}

impl Shot {
    /// the action as stored
    pub fn action(&self) -> Action<'_> {
        match self.rest.get("action") {
            Some(Value::String(text)) => Action::Plain(text),
            Some(Value::Object(texts)) => Action::Locales(texts),
            _ => Action::None,
        }
    }

    /// the action's text in `locale`: a plain text is the same in every language
    pub fn action_in(&self, locale: &str) -> Option<&str> {
        match self.action() {
            Action::None => None,
            Action::Plain(text) => Some(text),
            Action::Locales(texts) => texts.get(locale)?.as_str(),
        }
    }

    /// the action to read along `chain` (the chapter's languages, first wins), else the first stored text
    pub fn action_text(&self, chain: &[String]) -> Option<&str> {
        chain.iter().find_map(|locale| self.action_in(locale).filter(|text| !text.is_empty())).or_else(|| match self.action() {
            Action::None => None,
            Action::Plain(text) => Some(text),
            Action::Locales(texts) => texts.values().find_map(Value::as_str),
        })
    }

    /// the languages the action holds a text in, stored order (none for a plain text)
    pub fn action_locales(&self) -> Vec<&str> {
        match self.action() {
            Action::Locales(texts) => texts.keys().map(String::as_str).collect(),
            _ => Vec::new(),
        }
    }

    /// the shot's view, when it is one of [`VIEWS`]
    pub fn view(&self) -> Option<&'static str> {
        let stored = self.rest.get("view")?.as_str()?;
        VIEWS.into_iter().find(|view| *view == stored)
    }
}

/// The shot `shot` of story scene `scene` in a chapter document.
fn shot_mut<'a>(doc: &'a mut Value, scene: &str, shot: &str) -> Option<&'a mut Map<String, Value>> {
    doc.get_mut("scenes")?
        .as_array_mut()?
        .iter_mut()
        .find(|s| s.get("id").and_then(Value::as_str) == Some(scene))?
        .get_mut("shots")?
        .as_array_mut()?
        .iter_mut()
        .find(|s| s.get("id").and_then(Value::as_str) == Some(shot))?
        .as_object_mut()
}

/// Write the action's text in `locale` into a chapter document, in the shape the shot has: a plain text stays one
/// text (it is the same in every language), a text per language takes or replaces `locale`'s and an emptied one
/// goes; a shot without an action starts a text per language. Only `action` changes. `None` = no such shot or an
/// action of another shape.
pub fn set_action(doc: &mut Value, scene: &str, shot: &str, locale: &str, text: &str) -> Option<()> {
    let shot = shot_mut(doc, scene, shot)?;
    match shot.get_mut("action") {
        Some(Value::String(plain)) => *plain = text.to_string(),
        Some(Value::Object(texts)) => {
            if text.is_empty() {
                texts.remove(locale);
            } else {
                texts.insert(locale.to_string(), Value::String(text.to_string()));
            }
        }
        None | Some(Value::Null) => {
            if text.is_empty() {
                return None;
            }
            let mut texts = Map::new();
            texts.insert(locale.to_string(), Value::String(text.to_string()));
            shot.insert("action".into(), Value::Object(texts));
        }
        Some(_) => return None,
    }
    Some(())
}

/// Write the shot's view into a chapter document: one of [`VIEWS`], or none (the key goes). Only `view` changes.
/// `None` = no such shot or no such view.
pub fn set_view(doc: &mut Value, scene: &str, shot: &str, view: Option<&str>) -> Option<()> {
    let view = match view {
        Some(view) => Some(VIEWS.into_iter().find(|known| *known == view)?),
        None => None,
    };
    let shot = shot_mut(doc, scene, shot)?;
    match view {
        Some(view) => {
            shot.insert("view".into(), Value::String(view.into()));
        }
        None => {
            shot.remove("view");
        }
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn chapter() -> Value {
        json!({ "scenes": [{ "id": "story-25", "canon": "blocking", "representations": [], "shots": [
            { "id": "sb-25-1", "camera": "sb-25-1", "format": "viewport", "aspect": "9:16", "shot": { "size": "wide", "angle": "high" },
              "move": "hold", "action": { "de": "Weit", "en": "Wide" }, "prompt": { "en": "a valley" }, "light": { "azimuth": 10 },
              "review": { "status": "ok" }, "note": "keep", "figures": [{ "cast": "plf" }], "dialog": [], "status": "drawn", "view": "belief" },
            { "id": "sb-25-2", "action": "Turns." },
            { "id": "sb-25-3" }
        ] }] })
    }

    fn shot(doc: &Value, index: usize) -> Shot {
        serde_json::from_value(doc["scenes"][0]["shots"][index].clone()).unwrap()
    }

    /// every key of the shot but `except`, as stored
    fn others(doc: &Value, index: usize, except: &str) -> Map<String, Value> {
        let mut rest = doc["scenes"][0]["shots"][index].as_object().unwrap().clone();
        rest.remove(except);
        rest
    }

    #[test]
    fn both_stored_shapes_read() {
        let doc = chapter();
        let stored = shot(&doc, 0);
        assert_eq!(stored.action_in("de"), Some("Weit"));
        assert_eq!(stored.action_in("jp"), None);
        assert_eq!(stored.action_locales(), ["de", "en"]);
        assert_eq!(stored.action_text(&["jp".into(), "en".into()]), Some("Wide"));
        assert_eq!(stored.view(), Some("belief"));
        let plain = shot(&doc, 1);
        assert_eq!(plain.action(), Action::Plain("Turns."));
        assert_eq!(plain.action_in("jp"), Some("Turns."));
        assert!(plain.action_locales().is_empty());
        assert_eq!(plain.view(), None);
        assert_eq!(shot(&doc, 2).action_text(&["de".into()]), None);
    }

    #[test]
    fn an_action_edit_writes_its_language_and_leaves_every_other_key() {
        let mut doc = chapter();
        let before = others(&doc, 0, "action");
        set_action(&mut doc, "story-25", "sb-25-1", "de", "PLF steigt aus.").unwrap();
        assert_eq!(doc["scenes"][0]["shots"][0]["action"], json!({ "de": "PLF steigt aus.", "en": "Wide" }));
        set_action(&mut doc, "story-25", "sb-25-1", "jp", "降りる").unwrap();
        set_action(&mut doc, "story-25", "sb-25-1", "en", "").unwrap();
        assert_eq!(doc["scenes"][0]["shots"][0]["action"], json!({ "de": "PLF steigt aus.", "jp": "降りる" }));
        assert_eq!(others(&doc, 0, "action"), before, "no other key of the shot moves");
        assert_eq!(serde_json::to_string(&others(&doc, 0, "action")).unwrap(), serde_json::to_string(&before).unwrap());
    }

    #[test]
    fn a_plain_action_stays_plain_and_a_missing_one_starts_per_language() {
        let mut doc = chapter();
        set_action(&mut doc, "story-25", "sb-25-2", "de", "Dreht sich.").unwrap();
        assert_eq!(doc["scenes"][0]["shots"][1], json!({ "id": "sb-25-2", "action": "Dreht sich." }));
        assert_eq!(set_action(&mut doc, "story-25", "sb-25-3", "de", ""), None, "nothing to write");
        set_action(&mut doc, "story-25", "sb-25-3", "de", "Wartet.").unwrap();
        assert_eq!(doc["scenes"][0]["shots"][2], json!({ "id": "sb-25-3", "action": { "de": "Wartet." } }));
        assert_eq!(set_action(&mut doc, "story-25", "sb-25-9", "de", "x"), None);
        doc["scenes"][0]["shots"][2]["action"] = json!(3);
        assert_eq!(set_action(&mut doc, "story-25", "sb-25-3", "de", "x"), None, "another shape is not guessed at");
    }

    #[test]
    fn a_view_edit_writes_only_the_view() {
        let mut doc = chapter();
        let before = others(&doc, 0, "view");
        set_view(&mut doc, "story-25", "sb-25-1", Some("memory")).unwrap();
        assert_eq!(doc["scenes"][0]["shots"][0]["view"], "memory");
        assert_eq!(others(&doc, 0, "view"), before);
        assert_eq!(set_view(&mut doc, "story-25", "sb-25-1", Some("dream")), None);
        set_view(&mut doc, "story-25", "sb-25-1", None).unwrap();
        assert!(doc["scenes"][0]["shots"][0].get("view").is_none());
        assert_eq!(others(&doc, 0, "view"), before);
        set_view(&mut doc, "story-25", "sb-25-2", Some("narration")).unwrap();
        assert_eq!(doc["scenes"][0]["shots"][1], json!({ "id": "sb-25-2", "action": "Turns.", "view": "narration" }));
    }
}
