//! The authored 3D side of a character (`character:<id>`, server/schema/content/registry-character.schema.json): a
//! persona's model, its body preset for the mannequin fallback and its idle (#817), and each look's own model and
//! A-pose. The Creator's character Rig tab writes the same fields (character-rig-panel.svelte – FileSlot `look.model`,
//! persona-model.svelte `persona.model`/`body`/`animations.idle`, apose-editor.svelte `look.apose.path`); these are the
//! character's, not the rig's – a rig's own model is `body.model` (rig/body.rs). The served projection the stages read
//! is `CharacterContent` (push.rs); this is the authoring edit on the document behind it (#1146).
//!
//! The document is JSON (the Creator's entity doc), not TOML like a rig: `apply` takes the whole document as a
//! `serde_json::Value` and changes the one field, one op one undo step. The words are the Creator's: a persona's `body`
//! `two-legs` clears it (the default mannequin); an idle is `clip:<name>` or `animation:<path>` (the picker's value,
//! persona-idle.ts `idleOf`); an empty value takes the slot off.
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

/// the base persona every character has (characters.ts REGULAR_PERSONA)
pub const REGULAR_PERSONA: &str = "regular";

/// One gesture on a character's document (`op` named like rig/edit.rs `Op`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Op {
    /// the persona's 3D model (`.glb`, a CDN path from the root); none or "" takes it off
    SetPersonaModel { persona: String, model: Option<String> },
    /// the persona's body preset for the 3D fallback (`two-legs` | `more-legs` | `wings`); `two-legs`, none or ""
    /// clears it (the default mannequin – persona-model.svelte `setBody`)
    SetPersonaBody { persona: String, body: Option<String> },
    /// the persona's idle (#817): `clip:<name>` a clip of its own model, `animation:<path>` a library animation;
    /// none or "" = the model's own first clip (persona-idle.ts `idleOf`)
    SetPersonaIdle { persona: String, idle: Option<String> },
    /// the look's own 3D model (`.glb`); none or "" = the persona's is used
    SetLookModel { persona: String, look: String, model: Option<String> },
    /// the look's A-pose image (a CDN path from the root); none or "" takes it off – an A-pose left without a path and
    /// without wear slots goes (character-form.ts `setLookApose`). A look the persona lacks is created.
    SetLookApose { persona: String, look: String, path: Option<String> },
}

/// a CDN path from the root (no leading `/`, no query or drive, no empty or `.`/`..` part, no space)
fn path_ok(p: &str) -> bool {
    !p.is_empty() && !p.starts_with('/') && !p.contains(['\\', '?', '#', ':']) && !p.chars().any(char::is_whitespace) && p.split('/').all(|part| !part.is_empty() && part != "." && part != "..")
}

/// a `.glb` model path, said like the rig body's check (rig/body.rs `problems`)
fn model_path(m: &str, what: &str) -> Result<(), String> {
    if path_ok(m) && m.to_ascii_lowercase().ends_with(".glb") {
        Ok(())
    } else {
        Err(format!("{what}: the model '{m}' is no .glb path from the CDN's root (characters/<id>/<file>.glb)"))
    }
}

fn id_ok(id: &str, what: &str) -> Result<(), String> {
    if !id.is_empty() && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') && !id.starts_with('-') {
        Ok(())
    } else {
        Err(format!("'{id}' is not {what} (letters, digits and `-`)"))
    }
}

fn personas_mut(doc: &mut Value) -> Result<&mut Vec<Value>, String> {
    doc.get_mut("personas").and_then(Value::as_array_mut).ok_or_else(|| "the character document has no personas".to_string())
}

fn persona_mut<'a>(doc: &'a mut Value, persona: &str) -> Result<&'a mut Value, String> {
    personas_mut(doc)?.iter_mut().find(|p| p["id"] == persona).ok_or_else(|| format!("no persona '{persona}'"))
}

fn look_mut<'a>(doc: &'a mut Value, persona: &str, look: &str) -> Result<&'a mut Value, String> {
    persona_mut(doc, persona)?
        .get_mut("looks")
        .and_then(Value::as_array_mut)
        .and_then(|looks| looks.iter_mut().find(|l| l["id"] == look))
        .ok_or_else(|| format!("persona '{persona}' has no look '{look}'"))
}

/// `key` on the object `v`: a value sets it, none takes it off
fn slot(v: &mut Value, key: &str, value: Option<String>) {
    match value.filter(|s| !s.is_empty()) {
        Some(s) => v[key] = json!(s),
        None => {
            if let Some(o) = v.as_object_mut() {
                o.remove(key);
            }
        }
    }
}

/// `op` on the `character:<id>` document: one field changed, or why not
pub fn apply(doc: &mut Value, op: &Op) -> Result<(), String> {
    match op {
        Op::SetPersonaModel { persona, model } => {
            if let Some(m) = model.as_deref().filter(|m| !m.is_empty()) {
                model_path(m, &format!("persona '{persona}'"))?;
            }
            slot(persona_mut(doc, persona)?, "model", model.clone());
            Ok(())
        }
        Op::SetPersonaBody { persona, body } => {
            let word = body.as_deref().filter(|b| !b.is_empty());
            match word.map(crate::cast::Body::parse) {
                // `two-legs` (the default mannequin), none or "": the field goes (persona-model.svelte `setBody`)
                None | Some(Some(crate::cast::Body::TwoLegs)) => {
                    if let Some(o) = persona_mut(doc, persona)?.as_object_mut() {
                        o.remove("body");
                    }
                }
                Some(Some(b @ (crate::cast::Body::MoreLegs | crate::cast::Body::Wings))) => persona_mut(doc, persona)?["body"] = json!(b.word()),
                Some(None) => return Err(format!("persona '{persona}': the body '{}' is none of two-legs, more-legs, wings", word.unwrap_or_default())),
            }
            Ok(())
        }
        Op::SetPersonaIdle { persona, idle } => {
            let p = persona_mut(doc, persona)?;
            match idle.as_deref().filter(|i| !i.is_empty()) {
                Some(v) => {
                    let idle = v
                        .strip_prefix("clip:")
                        .map(|name| json!({ "clip": name }))
                        .or_else(|| v.strip_prefix("animation:").map(|path| json!({ "animation": path })))
                        .ok_or_else(|| format!("persona '{persona}': the idle '{v}' is `clip:<name>` or `animation:<path>`"))?;
                    if !p["animations"].is_object() {
                        p["animations"] = json!({});
                    }
                    p["animations"]["idle"] = idle;
                }
                None => {
                    // the model's own first clip: the idle goes, an empty `animations` goes with it
                    if let Some(a) = p["animations"].as_object_mut() {
                        a.remove("idle");
                        if a.is_empty() {
                            p.as_object_mut().map(|o| o.remove("animations"));
                        }
                    }
                }
            }
            Ok(())
        }
        Op::SetLookModel { persona, look, model } => {
            if let Some(m) = model.as_deref().filter(|m| !m.is_empty()) {
                model_path(m, &format!("look '{look}'"))?;
            }
            slot(look_mut(doc, persona, look)?, "model", model.clone());
            Ok(())
        }
        Op::SetLookApose { persona, look, path } => {
            if let Some(p) = path.as_deref().filter(|p| !p.is_empty()) {
                if !path_ok(p) {
                    return Err(format!("look '{look}': the A-pose '{p}' is no path from the CDN's root"));
                }
            }
            // a set path creates a look the persona lacks (character-form.ts `setLookApose`); its images stay empty,
            // the first look is the default
            if persona_mut(doc, persona)?["looks"].as_array().is_some_and(|ls| !ls.iter().any(|l| l["id"] == *look)) {
                if path.as_deref().is_none_or(|p| p.is_empty()) {
                    return Err(format!("persona '{persona}' has no look '{look}'"));
                }
                id_ok(look, "a look id")?;
                let p = persona_mut(doc, persona)?;
                if !p["looks"].is_array() {
                    p["looks"] = json!([]);
                }
                let first = p["looks"].as_array().is_none_or(|ls| ls.is_empty());
                let mut l = Map::new();
                l.insert("id".into(), json!(look));
                if first {
                    l.insert("default".into(), json!(true));
                }
                l.insert("images".into(), json!({}));
                p["looks"].as_array_mut().unwrap().push(Value::Object(l));
            }
            let l = look_mut(doc, persona, look)?;
            match path.as_deref().filter(|p| !p.is_empty()) {
                Some(p) => {
                    if !l["apose"].is_object() {
                        l["apose"] = json!({});
                    }
                    l["apose"]["path"] = json!(p);
                }
                None => {
                    if let Some(a) = l["apose"].as_object_mut() {
                        a.remove("path");
                        if a.get("slots").and_then(Value::as_array).is_none_or(|s| s.is_empty()) {
                            l.as_object_mut().map(|o| o.remove("apose"));
                        }
                    }
                }
            }
            Ok(())
        }
    }
}

/// what the inspector shows of one look: its id, its own model and its A-pose (its other fields stay the Creator's)
#[derive(Debug, Clone, PartialEq)]
pub struct LookArt {
    pub id: String,
    pub model: Option<String>,
    pub apose: Option<String>,
    pub default: bool,
}

/// what the inspector shows of one persona: its model, body preset and idle, and its looks
#[derive(Debug, Clone, PartialEq)]
pub struct PersonaArt {
    pub id: String,
    pub model: Option<String>,
    /// `two-legs` (the default, none stored), `more-legs` or `wings`
    pub body: String,
    /// `clip:<name>` | `animation:<path>`; "" = the model's own first clip
    pub idle: String,
    pub looks: Vec<LookArt>,
}

/// the personas of a `character:<id>` document as it stores them
pub fn personas(doc: &Value) -> Vec<PersonaArt> {
    let idle = |p: &Value| match &p["animations"]["idle"] {
        i if i["clip"].is_string() => format!("clip:{}", i["clip"].as_str().unwrap_or_default()),
        i if i["animation"].is_string() => format!("animation:{}", i["animation"].as_str().unwrap_or_default()),
        _ => String::new(),
    };
    doc["personas"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|p| PersonaArt {
            id: p["id"].as_str().unwrap_or_default().to_string(),
            model: p["model"].as_str().map(str::to_string),
            body: p["body"].as_str().unwrap_or("two-legs").to_string(),
            idle: idle(p),
            looks: p["looks"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|l| LookArt {
                    id: l["id"].as_str().unwrap_or_default().to_string(),
                    model: l["model"].as_str().map(str::to_string),
                    apose: l["apose"]["path"].as_str().map(str::to_string),
                    default: l["default"] == json!(true),
                })
                .collect(),
        })
        .collect()
}

/// the persona a rig subject names (`character.catpope.human` → `human`; `character.catpope` → the base `regular`)
pub fn persona_of(subject: &str) -> String {
    subject
        .strip_prefix("character.")
        .and_then(|s| s.split('.').nth(1))
        .filter(|p| !p.is_empty())
        .unwrap_or(REGULAR_PERSONA)
        .to_string()
}

/// the character a rig subject names (`character.catpope.human` → `catpope`); none for other subjects
pub fn character_of(subject: &str) -> Option<String> {
    Some(subject.strip_prefix("character.")?.split('.').next()?.to_string()).filter(|c| !c.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn catpope() -> Value {
        json!({
            "label": { "en": "Cat Pope" },
            "personas": [
                { "id": "regular", "model": "characters/catpope/catpope-regular.v2.glb", "looks": [{ "id": "default", "images": {} }] },
                { "id": "dj", "body": "wings", "animations": { "idle": { "clip": "walk" } }, "looks": [
                    { "id": "robe", "default": true, "images": {}, "apose": { "path": "characters/catpope/apose.webp" } },
                    { "id": "hat", "images": {} }
                ] }
            ]
        })
    }

    #[test]
    fn a_personas_model_sets_and_clears() {
        let mut d = catpope();
        apply(&mut d, &Op::SetPersonaModel { persona: "dj".into(), model: Some("characters/catpope/dj.glb".into()) }).unwrap();
        assert_eq!(d["personas"][1]["model"], json!("characters/catpope/dj.glb"));
        apply(&mut d, &Op::SetPersonaModel { persona: "dj".into(), model: Some(String::new()) }).unwrap();
        assert!(d["personas"][1].get("model").is_none(), "empty takes the model off");
    }

    #[test]
    fn a_personas_model_is_a_glb_path() {
        let mut d = catpope();
        let e = apply(&mut d, &Op::SetPersonaModel { persona: "dj".into(), model: Some("/abs/x.glb".into()) }).unwrap_err();
        assert!(e.contains(".glb"), "{e}");
        assert!(apply(&mut d, &Op::SetPersonaModel { persona: "dj".into(), model: Some("characters/catpope/x.png".into()) }).is_err());
        assert!(apply(&mut d, &Op::SetPersonaModel { persona: "gone".into(), model: None }).unwrap_err().contains("no persona"));
    }

    #[test]
    fn a_personas_body_two_legs_clears() {
        let mut d = catpope();
        apply(&mut d, &Op::SetPersonaBody { persona: "regular".into(), body: Some("wings".into()) }).unwrap();
        assert_eq!(d["personas"][0]["body"], json!("wings"));
        apply(&mut d, &Op::SetPersonaBody { persona: "regular".into(), body: Some("two-legs".into()) }).unwrap();
        assert!(d["personas"][0].get("body").is_none(), "the default body is not stored");
        assert!(apply(&mut d, &Op::SetPersonaBody { persona: "dj".into(), body: Some("fins".into()) }).is_err());
    }

    #[test]
    fn a_personas_idle_is_a_clip_or_an_animation() {
        let mut d = catpope();
        apply(&mut d, &Op::SetPersonaIdle { persona: "dj".into(), idle: Some("animation:animations/bounce.glb".into()) }).unwrap();
        assert_eq!(d["personas"][1]["animations"]["idle"], json!({ "animation": "animations/bounce.glb" }));
        apply(&mut d, &Op::SetPersonaIdle { persona: "dj".into(), idle: None }).unwrap();
        assert!(d["personas"][1].get("animations").is_none(), "the last idle took `animations` with it");
        assert!(apply(&mut d, &Op::SetPersonaIdle { persona: "dj".into(), idle: Some("walk".into()) }).unwrap_err().contains("clip:<name>"));
    }

    #[test]
    fn a_looks_model_sets_and_clears() {
        let mut d = catpope();
        apply(&mut d, &Op::SetLookModel { persona: "dj".into(), look: "hat".into(), model: Some("characters/catpope/hat.glb".into()) }).unwrap();
        assert_eq!(d["personas"][1]["looks"][1]["model"], json!("characters/catpope/hat.glb"));
        apply(&mut d, &Op::SetLookModel { persona: "dj".into(), look: "hat".into(), model: None }).unwrap();
        assert!(d["personas"][1]["looks"][1].get("model").is_none());
        assert!(apply(&mut d, &Op::SetLookModel { persona: "dj".into(), look: "gone".into(), model: None }).unwrap_err().contains("no look"));
    }

    #[test]
    fn an_apose_sets_creates_and_clears() {
        let mut d = catpope();
        apply(&mut d, &Op::SetLookApose { persona: "dj".into(), look: "hat".into(), path: Some("characters/catpope/hat_apose.webp".into()) }).unwrap();
        assert_eq!(d["personas"][1]["looks"][1]["apose"]["path"], json!("characters/catpope/hat_apose.webp"));
        // a look the persona lacks is created (setLookApose); clearing the path leaves an A-pose only with slots
        apply(&mut d, &Op::SetLookApose { persona: "dj".into(), look: "new".into(), path: Some("characters/catpope/new_apose.webp".into()) }).unwrap();
        let new = &d["personas"][1]["looks"][2];
        assert_eq!((new["id"].as_str(), new["apose"]["path"].as_str()), (Some("new"), Some("characters/catpope/new_apose.webp")));
        assert!(apply(&mut d, &Op::SetLookApose { persona: "dj".into(), look: "other".into(), path: None }).unwrap_err().contains("no look"), "a clear creates nothing");
        apply(&mut d, &Op::SetLookApose { persona: "dj".into(), look: "robe".into(), path: None }).unwrap();
        assert!(d["personas"][1]["looks"][0].get("apose").is_none(), "path and slots gone: the A-pose goes");
        // slots keep it alive without a path
        let mut d = catpope();
        d["personas"][1]["looks"][0]["apose"]["slots"] = json!([{ "id": "torso", "slot": "torso" }]);
        apply(&mut d, &Op::SetLookApose { persona: "dj".into(), look: "robe".into(), path: None }).unwrap();
        assert!(d["personas"][1]["looks"][0]["apose"].is_object() && d["personas"][1]["looks"][0]["apose"]["path"].is_null());
    }

    #[test]
    fn the_view_reads_back_what_is_stored() {
        let p = personas(&catpope());
        assert_eq!(p.len(), 2);
        assert_eq!((p[0].id.as_str(), p[0].model.as_deref(), p[0].body.as_str()), ("regular", Some("characters/catpope/catpope-regular.v2.glb"), "two-legs"));
        assert_eq!(p[1].idle, "clip:walk");
        assert_eq!((p[1].looks[0].id.as_str(), p[1].looks[0].apose.as_deref(), p[1].looks[0].default), ("robe", Some("characters/catpope/apose.webp"), true));
        assert_eq!(persona_of("character.catpope.human"), "human");
        assert_eq!(persona_of("character.catpope"), "regular");
        assert_eq!(character_of("character.catpope.human").as_deref(), Some("catpope"));
        assert_eq!(character_of("item.bell"), None);
    }
}
