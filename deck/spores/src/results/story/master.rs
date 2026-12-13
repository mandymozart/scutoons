//! A master opened from the Library with no slot (#1176 unit 2, MASTERS qualifier 2): the canvas
//! drawn as it is stored, its wildcards standing for nothing ("unresolved"), and – when it holds any –
//! "Pick a slot to try it on" offered instead of Run, with the slots of the chapter that use it.
//! The hosts only show what this returns: the weave, the offer and the sentences.
use protocol::spore_network as sp;
use protocol::spore_network::{Level, Scope, Weave};
use serde_json::Value;

use super::pinned;
use crate::authoring;
use crate::builtin;
use crate::wildcard::{self, Unresolved};

/// The offer that stands where Run would: a master with wildcards needs a slot to run.
pub const TRY_ON: &str = "Pick a slot to try it on";

/// What a run of the master with no slot hears: a run lands in a slot.
pub const RUNS_IN_A_SLOT: &str = "A run lands in a slot: open the canvas from a slot to run it.";

/// What a change to the master's weave hears while it is open with no slot: it is edited in a slot.
pub const READ_ONLY: &str = "The master is shown as stored: pick a slot to change or run it.";

/// A slot of the chapter whose canvas is this master: `<scene>/<representation>`, as `CanvasSlot`
/// names it, and what the try-on menu shows for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Use {
    pub scene: String,
    pub representation: String,
    pub label: String,
}

/// The master as the Library opens it: the key it is kept under (its address, or `generator:<id>@<version>` for a
/// version slots are pinned to), its name, the weave with every wildcard unresolved, the
/// wildcards that stand for nothing here, and the slots that use it.
#[derive(Debug, Clone)]
pub struct Master {
    pub canvas: String,
    pub name: String,
    pub weave: Weave,
    pub unresolved: Vec<Unresolved>,
    pub uses: Vec<Use>,
}

impl Master {
    /// "Pick a slot to try it on" instead of Run: `Some` when a wildcard stands for nothing without a
    /// slot (`CanvasDoc::unresolved_without_slot`); `None` = it holds none.
    pub fn try_on(&self) -> Option<&'static str> {
        (!self.unresolved.is_empty()).then_some(TRY_ON)
    }

    /// What the head says over the master: its name and that it is opened with no slot.
    pub fn label(&self) -> String {
        format!("Master {} · no slot", self.name)
    }

    /// Why a press of Run is refused here: the wildcards that stand for nothing, else that a run
    /// lands in a slot.
    pub fn refusal(&self) -> String {
        if self.unresolved.is_empty() {
            return RUNS_IN_A_SLOT.into();
        }
        let names: Vec<&str> = self.unresolved.iter().map(|u| u.wildcard.label()).collect();
        format!("{} stand for nothing without a slot: {}.", names.join(", "), TRY_ON.to_lowercase())
    }

    /// The try-on menu: one row per slot that uses the master, or the sentence when none does.
    pub fn try_on_rows(&self) -> Result<&[Use], &'static str> {
        if self.uses.is_empty() {
            Err("No slot uses it yet: pick it in a slot's Library to try it on.")
        } else {
            Ok(&self.uses)
        }
    }
}

/// The key `open` takes for the master the Library names by its `address`: what `slot` (the one the Library is open for)
/// stands on when it follows this master; else the chapter's own copy or a shipped canvas; else, held only at versions
/// slots are pinned to, the furthest of them. `None` = the chapter does not hold it.
pub fn held_as(doc: &Value, address: &str, slot: Option<(&str, &str)>) -> Option<String> {
    let here = slot.filter(|(scene, representation)| super::canvas(doc, scene, representation) == Some(address));
    if let Some(key) = here.and_then(|(scene, representation)| pinned::stands_on(doc, scene, representation).ok().flatten()) {
        return Some(key);
    }
    if crate::builtin::ships(address) || matches!(authoring::read(doc, address), Ok(Some(_))) {
        return Some(address.into());
    }
    let keys = doc.get(authoring::CANVASES)?.as_object()?.keys();
    let versions = keys.filter(|key| key.split_once('@').is_some_and(|(of, _)| of == address));
    versions.filter_map(|key| Some((authoring::read_at(doc, key, address).ok()??.version, key))).max().map(|(_, key)| key.clone())
}

/// Open the master kept under `key` (`generator:<id>`, stored in the chapter `doc` or shipped, or the version
/// `generator:<id>@<version>` a slot is pinned to) with no slot. A broken document or a key that names no canvas is
/// refused with its sentence.
pub fn open(doc: &Value, key: &str) -> Result<Master, String> {
    let canvas = key.split('@').next().unwrap_or(key);
    let stored = if key == canvas {
        authoring::resolve(doc, canvas, None, canvas)?
    } else {
        authoring::read_at(doc, key, canvas)?.ok_or_else(|| format!("The chapter does not hold {key}."))?
    };
    let mut weave = Weave {
        scope: Scope::Story,
        toons: None,
        context: canvas.into(),
        levels: vec![Level { address: canvas.into(), label: stored.name.clone() }],
        spores: Vec::new(),
        threads: Vec::new(),
        stubs: Vec::new(),
        problems: Vec::new(),
        canvas: None,
        home: None,
    };
    authoring::author(&mut weave, &stored, &crate::startup::master(&stored));
    // no slot, no source: the "not based on another one" warning is a slot's, not the master's
    weave.problems.retain(|p| !(p.at == builtin::SOURCE && p.severity == sp::Severity::Warning));
    wildcard::resolve_weave(&mut weave, doc, None);
    Ok(Master {
        canvas: key.into(),
        name: stored.name.clone(),
        unresolved: stored.unresolved_without_slot(),
        uses: uses(doc, key),
        weave,
    })
}

/// Every slot of the chapter that stands on the canvas kept under `key` – a representation's `ref`, a webtoon slice's `image`, a shot's
/// `asset` – in the chapter's order (`slots`).
pub fn uses(doc: &Value, key: &str) -> Vec<Use> {
    super::slots(doc)
        .into_iter()
        .filter(|(scene, representation)| matches!(pinned::stands_on(doc, scene, representation), Ok(Some(on)) if on == key))
        .map(|(scene, representation)| Use { label: format!("{scene} · {representation}"), scene, representation })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authoring::LIBRARY;
    use serde_json::json;

    fn chapter() -> Value {
        json!({ "scenes": [{
            "id": "story-25", "canon": "script",
            "representations": [
                { "kind": "script", "id": "script", "ref": "season-script:catpope:1", "scene": 25 },
                { "kind": "scene", "id": "blocking", "ref": "scene:blocking-25" },
                { "kind": "video", "id": "render", "ref": "generator:render", "based": { "on": "blocking", "seen": 6 } }
            ]
        }] })
    }

    /// The shipped Render kept as a master with "this scene's canon" and "this slot", used in story-25/render.
    fn with_master(doc: &mut Value) -> String {
        let mut master = authoring::resolve(doc, builtin::RENDER, None, "output").unwrap();
        master.id = "generator:script-to-video".into();
        master.name = "Script to video".into();
        master.home = LIBRARY.into();
        master.spores.push(crate::wildcard::Wildcard::Canon.spore("canon"));
        master.spores.push(crate::wildcard::Wildcard::Slot.spore("here"));
        authoring::store(doc, &master).unwrap();
        assert!(super::super::use_as_instance(doc, "story-25", "render", &master.id).unwrap());
        master.id
    }

    #[test]
    fn a_master_opened_with_no_slot_shows_its_wildcards_unresolved_and_offers_a_slot_to_try_it_on() {
        let mut doc = chapter();
        let id = with_master(&mut doc);
        let master = open(&doc, &id).unwrap();
        assert_eq!(master.label(), "Master Script to video · no slot");
        assert_eq!(master.try_on(), Some(TRY_ON));
        assert_eq!(master.refusal(), "This scene's canon, This slot stand for nothing without a slot: pick a slot to try it on.");
        assert_eq!(
            master.try_on_rows().unwrap(),
            [Use { scene: "story-25".into(), representation: "render".into(), label: "story-25 · render".into() }]
        );
        // the cards: the head says "unresolved", the problem row why
        let graph = crate::weave::graph(&master.weave);
        let word = |id: &str| graph.graph.nodes.iter().find(|n| n.id == id).unwrap().detail.clone();
        assert_eq!(word("canon"), "unresolved");
        assert_eq!(word("here"), "unresolved");
        assert!(master.weave.problems.iter().any(|p| p.at == "canon" && p.severity == sp::Severity::Error));
        assert!(master.weave.problems.iter().all(|p| p.at != builtin::SOURCE), "{:?}", master.weave.problems);
        // in its slot the same cards say what they stand for here
        let here = super::super::project(&doc, "chapter:catpope:3", "story-25", "render", "render").unwrap();
        let graph = crate::weave::graph(&here);
        let word = |id: &str| graph.graph.nodes.iter().find(|n| n.id == id).unwrap().detail.clone();
        assert_eq!(word("canon"), "here: script");
        assert_eq!(word("here"), "here: render");
    }

    #[test]
    fn a_master_without_wildcards_offers_no_try_on_and_one_no_slot_uses_says_so() {
        let doc = chapter();
        let master = open(&doc, builtin::RENDER).unwrap();
        assert_eq!(master.try_on(), None);
        assert_eq!(master.refusal(), RUNS_IN_A_SLOT);
        assert_eq!(master.uses.len(), 1, "story-25/render uses the shipped Render");
        let mut doc = chapter();
        let id = with_master(&mut doc);
        doc["scenes"][0]["representations"][2]["ref"] = json!("video:take-1");
        assert!(open(&doc, &id).unwrap().try_on_rows().is_err());
        assert!(open(&doc, "generator:nothing").is_err());
    }
}
