//! The canvas tab (U17, MASTERS.md rules 7 and 8): what the slot's canvas is – an instance, a copy, the slot's own – and
//! New master, which keeps the canvas as it is used here as a master in a bundle. Nothing is published: the caller saves
//! the two drafts it gets, and the slot becomes the master's first instance, on its draft and so without a pin until the
//! master is published (`pinned::update` then offers it).
use serde_json::Value;

use super::{canvas, canvas_label, driver, live_listeners, master_of, owner, switch_listener, use_canvas};
use crate::authoring::{self, CanvasDoc, CANVASES, LIBRARY};
use crate::builtin;
use deck_space::masters::{self, Bundle, KIND};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Holds {
    /// follows its master
    Instance,
    /// its own since it was copied
    Copy,
    /// made in this slot
    Own,
}

impl Holds {
    /// the menu's row for it
    pub fn words(self) -> &'static str {
        match self {
            Holds::Instance => "Instance, follows its master",
            Holds::Copy => "Copy, its own from here on",
            Holds::Own => "Own canvas, made in this slot",
        }
    }
}

/// The tab: its label, what the canvas is, and the name a new master of it is offered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tab {
    pub label: String,
    pub holds: Holds,
    pub master_name: String,
}

/// The slot's canvas tab; `None` when the slot holds no canvas.
pub fn tab(doc: &Value, chapter: &str, scene: &str, representation: &str) -> Result<Option<Tab>, String> {
    let Some(address) = canvas(doc, scene, representation) else { return Ok(None) };
    let held = master_of(doc, scene, representation, address)?;
    let instance = held.use_at(&owner(chapter, &super::level(scene, representation))).locked();
    let holds = match (instance, &held.clone_of) {
        (true, _) => Holds::Instance,
        (false, Some(_)) => Holds::Copy,
        (false, None) => Holds::Own,
    };
    Ok(Some(Tab {
        label: canvas_label(doc, chapter, scene, representation)?.unwrap_or_else(|| "Own canvas".into()),
        holds,
        master_name: if instance { format!("{} 2", held.name) } else { held.name },
    }))
}

/// The two catalog documents New master makes: each is saved as a draft.
#[derive(Debug, Clone, PartialEq)]
pub struct NewMaster {
    pub master: CanvasDoc,
    pub bundle: Bundle,
}

/// Keep the slot's canvas as the master `generator:<id>` named `name` in `bundle` (rule 8): the weave as the use reads it,
/// overwrites and additions folded in, its home the Library. The slot becomes its first instance; its own values, its
/// live listeners, versions and pick stay. `others` are the universe's other bundles, `known` the masters there are.
/// Refused, `doc` untouched: no canvas, a taken or broken id, a bundle that takes none (a shipped one).
#[allow(clippy::too_many_arguments)]
pub fn new_master(
    doc: &mut Value,
    chapter: &str,
    (scene, representation): (&str, &str),
    (id, name): (&str, &str),
    bundle: &Bundle,
    others: &[Bundle],
    known: &[String],
) -> Result<NewMaster, String> {
    let read = use_canvas(doc, scene, representation)?.ok_or("The slot has no canvas.")?;
    let address = format!("{KIND}:{id}");
    let in_chapter = doc.get(CANVASES).and_then(Value::as_object).is_some_and(|map| map.keys().any(|key| key.split('@').next() == Some(address.as_str())));
    if in_chapter || builtin::ships(&address) || known.contains(&address) {
        return Err(format!("{address} is taken: give the master another id."));
    }
    let master = authoring::clone(&read, name, &address, LIBRARY)?;
    let problems = masters::master_problems(id, &serde_json::to_value(&master).map_err(|why| why.to_string())?);
    if !problems.is_empty() {
        return Err(problems.join("; "));
    }
    let mut bundle = bundle.clone();
    let known: Vec<String> = known.iter().cloned().chain([address.clone()]).collect();
    driver::bundle_master(&mut bundle, &address, true, others, Some(&known))?;
    let live = live_listeners(doc, chapter, scene, representation)?;
    let mut next = doc.clone();
    driver::take_master(&mut next, scene, representation, &master)?;
    for spore in live {
        switch_listener(&mut next, chapter, scene, representation, &spore)?;
    }
    *doc = next;
    Ok(NewMaster { master, bundle })
}
