//! An XR experience as the deck editor makes it and the catalog stores it (`experience:<id>`, research/redesign/xr/FORMAT.md
//! "What an experience owns"): a title, a type, its toons and the ordered list of its scenes. Each scene is its own
//! `scene:<id>` document; the experience holds membership and order only. OSCT's imported shape (a configuration,
//! plugins, assets) is another document the reader plays until #1117; `is_listed` tells the two apart.
//!
//! The one writer of the shape and its checks: the editor edits through these methods, the build service's `/validate`
//! (rig/validate.rs kind `experiences`) asks `problems` before the catalog takes it. Which types there are is the
//! catalog schema's (the server checks `type` against it).
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// What the document holds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExperienceDocument {
    pub id: String,
    /// `{ <locale>: text }`
    pub title: BTreeMap<String, String>,
    /// one of the catalog schema's XrExperienceType
    #[serde(rename = "type")]
    pub kind: String,
    pub toons: Vec<String>,
    /// `scene:<id>` addresses, in the experience's order
    pub scenes: Vec<String>,
    /// warnings accepted by hand (the catalog's common field)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accepted_warnings: Option<Vec<String>>,
}

/// the type a new experience starts as
pub const FIRST_TYPE: &str = "poster";

/// Why `id` is no experience id (none = it is one): the reader's `/xr/<id>`.
pub fn id_problem(id: &str) -> Option<String> {
    let mut chars = id.chars();
    let first = chars.next().is_some_and(|c| c.is_ascii_lowercase());
    if !first || !chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') {
        return Some(format!("the id '{id}' is no experience id: lowercase letters, digits and '-', starting with a letter"));
    }
    match id.len() {
        0..=1 => Some("the id is one character long: at least 2".into()),
        65.. => Some(format!("the id is {} characters long: at most 64", id.len())),
        _ => None,
    }
}

/// An id suggested from an experience's name (the scene's rule without '_'; empty for a name with nothing to keep).
pub fn suggest_id(name: &str) -> String {
    let id = crate::scene_document::suggest_id(&name.replace('_', " "));
    let id = id.trim_start_matches(|c: char| c.is_ascii_digit() || c == '-').to_string();
    if id.len() < 2 { String::new() } else { id }
}

/// Whether a stored experience is of this shape (a list of scenes), not OSCT's imported one.
pub fn is_listed(doc: &Value) -> bool {
    doc.get("scenes").is_some() && doc.get("configuration").is_none()
}

fn scene_id(address: &str) -> Result<&str, String> {
    let id = address.strip_prefix("scene:").ok_or_else(|| format!("'{address}' is no scene address (scene:<id>)"))?;
    match crate::scene_document::id_problem(id) {
        Some(why) => Err(format!("'{address}': {why}")),
        None => Ok(id),
    }
}

impl ExperienceDocument {
    /// A new experience: its name in `locale`, no scene yet.
    pub fn new(id: &str, name: &str, locale: &str, toons: Vec<String>) -> ExperienceDocument {
        ExperienceDocument {
            id: id.to_string(),
            title: BTreeMap::from([(locale.to_string(), name.trim().to_string())]),
            kind: FIRST_TYPE.to_string(),
            toons,
            scenes: Vec::new(),
            accepted_warnings: None,
        }
    }

    pub fn key(&self) -> String {
        format!("experience:{}", self.id)
    }

    /// Its title in `locale`, else in the first language it has, else its id.
    pub fn name(&self, locale: &str) -> String {
        self.title.get(locale).or_else(|| self.title.values().next()).filter(|t| !t.trim().is_empty()).cloned().unwrap_or_else(|| self.id.clone())
    }

    /// The scene `address` added last; refused when it is no scene address or already listed.
    pub fn add_scene(&mut self, address: &str) -> Result<(), String> {
        scene_id(address)?;
        if self.scenes.iter().any(|s| s == address) {
            return Err(format!("{address} is in the experience already"));
        }
        self.scenes.push(address.to_string());
        Ok(())
    }

    /// Scene `i` moved to place `to` (clamped to the list).
    pub fn move_scene(&mut self, i: usize, to: usize) -> Result<(), String> {
        if i >= self.scenes.len() {
            return Err(format!("the experience has no scene {}", i + 1));
        }
        let s = self.scenes.remove(i);
        self.scenes.insert(to.min(self.scenes.len()), s);
        Ok(())
    }

    /// Scene `i` taken out of the experience (the scene itself stays).
    pub fn remove_scene(&mut self, i: usize) -> Result<String, String> {
        if i >= self.scenes.len() {
            return Err(format!("the experience has no scene {}", i + 1));
        }
        Ok(self.scenes.remove(i))
    }

    /// The title in `locale` set; an empty one is refused.
    pub fn set_title(&mut self, locale: &str, text: &str) -> Result<(), String> {
        if text.trim().is_empty() {
            return Err("the title is empty".into());
        }
        self.title.insert(locale.to_string(), text.trim().to_string());
        Ok(())
    }

    /// What keeps it out of the catalog as `id` (empty = it may go in): the id, the title, the toons, the scenes.
    pub fn problems(&self, id: &str) -> Vec<String> {
        let mut p = Vec::new();
        if self.id != id {
            p.push(format!("the document's id is \"{}\", the key's \"{id}\"", self.id));
        }
        p.extend(id_problem(&self.id));
        if self.title.is_empty() {
            p.push("the title is empty: it needs one language at least".into());
        }
        for (locale, text) in &self.title {
            if locale.len() != 2 || !locale.chars().all(|c| c.is_ascii_lowercase()) {
                p.push(format!("the title's language '{locale}' is no two-letter code"));
            }
            if text.trim().is_empty() {
                p.push(format!("the title in '{locale}' is empty"));
            }
        }
        if self.kind.trim().is_empty() {
            p.push("the type is empty".into());
        }
        for t in &self.toons {
            if t.is_empty() || t.len() > 64 || !t.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-') {
                p.push(format!("'{t}' is no toon id"));
            }
        }
        if self.scenes.is_empty() {
            p.push("it lists no scene: an experience needs one at least".into());
        }
        let mut seen = std::collections::BTreeSet::new();
        for s in &self.scenes {
            if let Err(why) = scene_id(s) {
                p.push(why);
            } else if !seen.insert(s.as_str()) {
                p.push(format!("{s} is listed twice"));
            }
        }
        p
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn two() -> ExperienceDocument {
        let mut e = ExperienceDocument::new("catpope-posters", "Cat Pope posters", "en", vec!["catpope".into()]);
        e.add_scene("scene:poster-wall").unwrap();
        e.add_scene("scene:foyer").unwrap();
        e
    }

    #[test]
    fn the_formats_example_reads_checks_and_writes_back_the_same() {
        let stored = json!({ "id": "catpope-posters", "title": { "en": "Cat Pope posters" }, "type": "poster", "toons": ["catpope"], "scenes": ["scene:poster-wall", "scene:foyer"] });
        let e: ExperienceDocument = serde_json::from_value(stored.clone()).unwrap();
        assert_eq!(e, two());
        assert!(e.problems("catpope-posters").is_empty());
        assert_eq!(serde_json::to_value(&e).unwrap(), stored);
        assert!(is_listed(&stored));
        assert!(!is_listed(&json!({ "id": "poster", "configuration": {}, "plugins": [] })));
    }

    #[test]
    fn scenes_are_added_once_moved_and_removed_by_their_place() {
        let mut e = two();
        assert!(e.add_scene("scene:foyer").unwrap_err().contains("already"));
        assert!(e.add_scene("character:catpope").unwrap_err().contains("no scene address"));
        assert!(e.add_scene("scene:Bad Id").is_err());
        e.move_scene(1, 0).unwrap();
        assert_eq!(e.scenes, ["scene:foyer", "scene:poster-wall"]);
        e.move_scene(0, 9).unwrap();
        assert_eq!(e.scenes, ["scene:poster-wall", "scene:foyer"]);
        assert_eq!(e.remove_scene(0).unwrap(), "scene:poster-wall");
        assert!(e.remove_scene(3).is_err());
        assert_eq!(e.scenes, ["scene:foyer"]);
    }

    #[test]
    fn each_problem_is_named() {
        let mut e = ExperienceDocument::new("X", "", "eng", vec!["Cat Pope".into()]);
        e.kind.clear();
        e.scenes = vec!["scene:a".into(), "scene:a".into(), "show:b".into()];
        let p = e.problems("y").join("\n");
        for want in ["the key's \"y\"", "no experience id", "language 'eng'", "title in 'eng' is empty", "type is empty", "'Cat Pope' is no toon id", "scene:a is listed twice", "'show:b' is no scene address"] {
            assert!(p.contains(want), "{want} in {p}");
        }
        e.scenes.clear();
        assert!(e.problems("X").iter().any(|p| p.contains("lists no scene")));
        assert!(serde_json::from_value::<ExperienceDocument>(json!({ "id": "a", "title": {}, "type": "poster", "toons": [], "scenes": [], "configuration": {} })).is_err(), "unknown fields refused");
    }

    #[test]
    fn ids_follow_the_readers_address() {
        assert_eq!(id_problem("catpope-posters"), None);
        assert!(id_problem("a").is_some());
        assert!(id_problem("1abc").is_some());
        assert!(id_problem("a_b").is_some());
        assert!(id_problem(&"a".repeat(65)).is_some());
        assert_eq!(suggest_id("Cat Pope: Posters!"), "cat-pope-posters");
        assert_eq!(suggest_id("3 Posters_wall"), "posters-wall");
        assert_eq!(suggest_id("!"), "");
        assert_eq!(id_problem(&suggest_id("Cat Pope posters")), None);
    }

    #[test]
    fn its_name_falls_back_to_another_language_then_the_id() {
        let mut e = two();
        assert_eq!(e.name("de"), "Cat Pope posters");
        e.set_title("de", "Cat-Pope-Plakate").unwrap();
        assert_eq!(e.name("de"), "Cat-Pope-Plakate");
        assert!(e.set_title("en", " ").is_err());
        e.title.clear();
        assert_eq!(e.name("en"), "catpope-posters");
    }
}
