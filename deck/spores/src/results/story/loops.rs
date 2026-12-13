//! The loop warning (#1197): the core walks who listens to whom across the chapter's canvases without running a spore,
//! and says when a loop would close. A hint, not the guard: the trail (#1196) stays the guard at run time, and this walk
//! cannot see an offline deck or a toon without rights. It is the same walk delivery takes (`targets`), with no value
//! read: a condition passes unread, and a loop spore (#1198) is a loop on purpose and is no warning.
//!
//! A canvas that runs may publish any of its own events, so each wire end a listener fires leads to every listener of
//! every event of its slot. A cycle in that graph is a loop. The three moments a person changes it (wiring, picking a
//! canvas into a slot, switching an outside listener on) each ask the same question of the document as it would be
//! after the change, and get the warnings the change brings.

use std::collections::{HashMap, HashSet};

use protocol::canvas_events;
use protocol::spore_network::End;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{level, slots, targets, Published, Slot, StoryTrail};
use crate::authoring::edit::Command;

/// One wire end on a loop: the canvas in its slot, the spore whose inlet the wire ends at, and the wire itself (the
/// canvas thread's id, #1197) – what the editor marks where the loop would close.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoopStep {
    pub scene: String,
    pub representation: String,
    /// the canvas's name as the Library shows it
    pub canvas: String,
    pub spore: String,
    pub wire: String,
}

/// A loop that would close: its steps in the order the event goes round, and the sentence naming the canvases.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoopWarning {
    pub steps: Vec<LoopStep>,
    pub text: String,
}

type Node = (String, String, End);

/// A walk step: the wire end and the thread of the canvas that lands on it.
type Step = (Node, String);

fn key(node: &Node) -> String {
    format!("{}/{}#{}.{}", node.0, node.1, node.2.spore, node.2.port)
}

struct Walk<'a> {
    doc: &'a Value,
    chapter: &'a str,
    after: HashMap<(String, String), Vec<Step>>,
    done: HashSet<String>,
    path: Vec<Step>,
    seen: HashSet<Vec<String>>,
    found: Vec<Vec<Step>>,
}

impl Walk<'_> {
    /// The wire ends the events of one slot's canvas reach: every listener of every event it may publish, each with the
    /// thread that lands on it.
    fn after(&mut self, scene: &str, representation: &str) -> Result<Vec<Step>, String> {
        let at = (scene.to_string(), representation.to_string());
        if let Some(known) = self.after.get(&at) {
            return Ok(known.clone());
        }
        let by = Slot::new(self.chapter, scene, representation);
        let mut nodes: Vec<Step> = Vec::new();
        for name in canvas_events::ALL {
            let event = Published { by: by.clone(), name: name.into(), trail: StoryTrail::new() };
            for target in targets(self.doc, &event, true)? {
                let node = (target.slot.scene.clone(), target.slot.representation.clone(), target.to.clone());
                let wire = target.wire.clone().unwrap_or_default();
                if !nodes.iter().any(|(known, _)| *known == node) {
                    nodes.push((node, wire));
                }
            }
        }
        self.after.insert(at, nodes.clone());
        Ok(nodes)
    }

    fn visit(&mut self, node: Node, wire: String) -> Result<(), String> {
        if let Some(at) = self.path.iter().position(|(known, _)| *known == node) {
            let mut cycle: Vec<Step> = self.path[at..].to_vec();
            // the loop starts at its smallest end, so the same loop found from another side reads the same
            let first = (0..cycle.len()).min_by_key(|index| key(&cycle[*index].0)).unwrap_or(0);
            cycle.rotate_left(first);
            let mut id: Vec<String> = cycle.iter().map(|(node, _)| key(node)).collect();
            if self.seen.insert(std::mem::take(&mut id)) {
                self.found.push(cycle);
            }
            return Ok(());
        }
        if self.done.contains(&key(&node)) {
            return Ok(());
        }
        self.path.push((node.clone(), wire));
        for (next, wire) in self.after(&node.0, &node.1)? {
            self.visit(next, wire)?;
        }
        self.path.pop();
        self.done.insert(key(&node));
        Ok(())
    }
}

/// The canvas a slot holds, by the name the Library shows; the ref itself when it names no stored canvas.
fn named(doc: &Value, scene: &str, representation: &str) -> String {
    super::pinned::master(doc, scene, representation)
        .ok()
        .flatten()
        .map(|held| held.name)
        .or_else(|| super::canvas(doc, scene, representation).map(str::to_string))
        .unwrap_or_else(|| level(scene, representation))
}

/// Every loop the chapter's canvases would close, found without running a spore.
pub fn loop_warnings(doc: &Value, chapter: &str) -> Result<Vec<LoopWarning>, String> {
    let mut walk = Walk {
        doc,
        chapter,
        after: HashMap::new(),
        done: HashSet::new(),
        path: Vec::new(),
        seen: HashSet::new(),
        found: Vec::new(),
    };
    for (scene, representation) in slots(doc) {
        for (node, wire) in walk.after(&scene, &representation)? {
            walk.visit(node, wire)?;
        }
    }
    Ok(walk
        .found
        .into_iter()
        .map(|cycle| {
            let steps: Vec<LoopStep> = cycle
                .iter()
                .map(|((scene, representation, end), wire)| LoopStep {
                    scene: scene.clone(),
                    representation: representation.clone(),
                    canvas: named(doc, scene, representation),
                    spore: end.spore.clone(),
                    wire: wire.clone(),
                })
                .collect();
            let mut names: Vec<String> = steps.iter().map(|step| format!("{} at {}/{}", step.canvas, step.scene, step.representation)).collect();
            names.push(names[0].clone());
            LoopWarning { text: format!("this would close a loop: {}", names.join(" > ")), steps }
        })
        .collect())
}

/// The wires of the loops `found` that lie in the slot `scene`/`representation`'s canvas, in the loops' order, each
/// once: what the editor marks where a loop would close. A wire of another slot's canvas shows there, not here.
pub fn wires(found: &[LoopWarning], scene: &str, representation: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for step in found.iter().flat_map(|warning| &warning.steps) {
        if step.scene == scene && step.representation == representation && !step.wire.is_empty() && !out.contains(&step.wire) {
            out.push(step.wire.clone());
        }
    }
    out
}

/// The loops `change` would close that the chapter does not already have: the document is copied, changed there, and
/// walked again. A change that is refused is the caller's to show, as it is without a warning.
pub fn new_loop_warnings(
    doc: &Value,
    chapter: &str,
    change: impl FnOnce(&mut Value) -> Result<bool, String>,
) -> Result<Vec<LoopWarning>, String> {
    let before = loop_warnings(doc, chapter)?;
    let mut changed = doc.clone();
    if !change(&mut changed)? {
        return Ok(Vec::new());
    }
    Ok(loop_warnings(&changed, chapter)?.into_iter().filter(|warning| !before.contains(warning)).collect())
}

/// First moment: a command on the slot's canvas (a wire drawn, a listener added) and the loops it would close.
pub fn wiring(doc: &Value, chapter: &str, scene: &str, representation: &str, command: &Command) -> Result<Vec<LoopWarning>, String> {
    new_loop_warnings(doc, chapter, |changed| super::canvas_edit(changed, chapter, scene, representation, command))
}

/// Second moment: a canvas picked into a slot and the loops it would close.
pub fn picking(doc: &Value, chapter: &str, scene: &str, representation: &str, canvas: &str) -> Result<Vec<LoopWarning>, String> {
    new_loop_warnings(doc, chapter, |changed| super::use_as_instance(changed, scene, representation, canvas))
}

/// Third moment: an outside listener switched on at a slot and the loops it would close.
pub fn listening(doc: &Value, chapter: &str, scene: &str, representation: &str, spore: &str) -> Result<Vec<LoopWarning>, String> {
    new_loop_warnings(doc, chapter, |changed| super::switch_listener(changed, chapter, scene, representation, spore))
}
