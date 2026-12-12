//! The run gate of the condition spores (#1199): which ends a fired outlet reaches once each condition on the way is
//! read through the core's one text engine (`variables::holds`, the same names a prompt reads), and what the ends a
//! condition keeps the event from say.
use std::collections::HashMap;

use deck_space::variables;
use protocol::event_rules;
use protocol::spore_network::{self as sp, End, Weave};
use serde_json::Value;

use super::{declared, own_values, part_contexts, Slot};
use crate::builtin;

/// What one fired outlet reaches through the canvas's condition spores.
#[derive(Debug, Default)]
pub(super) struct Gate {
    /// the inlet ends the event reaches
    pub ends: Vec<End>,
    /// the thread that lands on each reached end (#1197: the wire on the canvas)
    pub wires: Vec<(End, String)>,
    /// the loop spores (#1198) each end was reached through, outermost first
    pub via: Vec<(End, Vec<String>)>,
    /// the ends a condition kept the event from, each with the sentence its canvas keeps and the loops on
    /// the event's exact path to that condition (#1198 unit 4)
    pub stops: Vec<Stop>,
    /// a broken expression's problems as the canvas says them: the run is refused
    pub refusals: Vec<String>,
    /// each condition the event met on its way, with whether it holds
    pub met: Vec<(String, bool)>,
}

/// One end a condition kept the event from: its wire end, the sentence the canvas keeps, and the loop
/// spores the event passed on its way to the condition that refused it — the exact path whose running
/// loops end (#1198 unit 4), not every loop the canvas holds.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Stop {
    pub end: End,
    pub sentence: String,
    pub through: Vec<String>,
}

enum Verdict {
    Holds,
    Stops(String),
    Broken(String),
}

/// The gate `fire` passes on the slot's canvas. `only` = one shot of the slot's story scene: a condition is read for
/// that shot alone; `None` reads it for every shot, and it holds only when it holds for each of them.
pub(super) fn gate(doc: &Value, slot: &Slot, weave: &Weave, fire: &End, only: Option<&str>) -> Result<Gate, String> {
    let mut gate = decide(doc, slot, weave, fire, only)?;
    // a loop of no rounds lets nothing through, not even the first pass by hand; a loop that holds a paid
    // spore is refused, never cleared per round (#1198 unit 4)
    for (end, through) in std::mem::take(&mut gate.via) {
        let zero = through.iter().find(|id| super::loop_limit(weave, id) == Some(0)).map(|id| id.as_str().to_string());
        let paid = paid_on(weave, &through);
        if let Some(id) = zero {
            gate.ends.retain(|reached| *reached != end);
            gate.stops.push(Stop { end, sentence: event_rules::loop_sentence(&id, 0), through });
        } else if let Some((id, paid)) = paid {
            gate.ends.retain(|reached| *reached != end);
            gate.stops.push(Stop { end, sentence: event_rules::paid_loop_sentence(&id, &paid), through });
        } else {
            gate.via.push((end, through));
        }
    }
    Ok(gate)
}

/// The first loop on `through` that holds a paid spore, with the loop's id and the spore's label.
fn paid_on(weave: &Weave, through: &[String]) -> Option<(String, String)> {
    through.iter().find_map(|id| {
        let paid = crate::builtin::paid_in_loop(weave, id)?;
        let label = if paid.label.trim().is_empty() { paid.id.clone() } else { paid.label.clone() };
        Some((id.clone(), label))
    })
}

/// The gate `fire` passes when no value is read (#1197): every condition passes whatever its expression says, and the
/// ends reached through a loop spore are left out, a loop on purpose counts its own rounds and is no loop to warn of.
pub(super) fn unread(weave: &Weave, fire: &End) -> Gate {
    let mut gate = split(event_rules::walk_with(weave, fire, |_| true).reached);
    let through: Vec<End> = gate.via.iter().map(|(end, _)| end.clone()).collect();
    gate.ends.retain(|end| !through.contains(end));
    gate.via.clear();
    gate
}

fn decide(doc: &Value, slot: &Slot, weave: &Weave, fire: &End, only: Option<&str>) -> Result<Gate, String> {
    let verdicts = verdicts(doc, slot, weave, only)?;
    if verdicts.is_empty() {
        return Ok(split(event_rules::walk_with(weave, fire, |_| true).reached));
    }
    let holds = |spore: &sp::Spore| matches!(verdicts.get(&spore.id), Some(Verdict::Holds) | None);
    let mut met: Vec<(String, bool)> = Vec::new();
    let walk = event_rules::walk_with(weave, fire, |spore| {
        let passes = holds(spore);
        if !met.iter().any(|(id, _)| *id == spore.id) && matches!(verdicts.get(&spore.id), Some(Verdict::Holds | Verdict::Stops(_))) {
            met.push((spore.id.clone(), passes));
        }
        passes
    });
    let event_rules::Walk { reached, refused: refused_gates } = walk;
    let mut gate = split(reached);
    gate.met = met;
    for refused in &refused_gates {
        let Some(spore) = weave.spores.iter().find(|spore| spore.id == refused.spore) else { continue };
        let sentence = match verdicts.get(&spore.id) {
            Some(Verdict::Stops(sentence)) => sentence.clone(),
            Some(Verdict::Broken(problem)) => {
                gate.refusals.push(problem.clone());
                problem.clone()
            }
            _ => continue,
        };
        for outlet in event_outlets(spore) {
            for end in event_rules::ends_reached_with(weave, &outlet, holds) {
                if !gate.ends.contains(&end) && !gate.stops.iter().any(|stop| stop.end == end) {
                    gate.stops.push(Stop { end, sentence: sentence.clone(), through: refused.through.clone() });
                }
            }
        }
    }
    Ok(gate)
}

/// what the canvas calls the spore: its label, else its id
fn label_of(weave: &Weave, id: &str) -> String {
    weave.spores.iter().find(|spore| spore.id == id).map(|spore| spore.label.trim()).filter(|label| !label.is_empty()).unwrap_or(id).to_string()
}

fn split(reached: Vec<event_rules::Reached>) -> Gate {
    let mut gate = Gate::default();
    for found in reached {
        let through = found.through;
        if !through.is_empty() {
            gate.via.push((found.end.clone(), through));
        }
        gate.wires.push((found.end.clone(), found.thread));
        gate.ends.push(found.end);
    }
    gate
}

fn event_outlets(spore: &sp::Spore) -> impl Iterator<Item = End> + '_ {
    spore
        .ports
        .iter()
        .filter(|port| port.signal == sp::Signal::Event && port.dir == sp::Direction::Out)
        .map(|port| End { spore: spore.id.clone(), port: port.id.clone() })
}

/// Each condition spore's verdict for the parts the run reads: a problem in any part refuses, a part where it does
/// not hold stops it.
fn verdicts(doc: &Value, slot: &Slot, weave: &Weave, only: Option<&str>) -> Result<HashMap<String, Verdict>, String> {
    let texts: Vec<(&str, &str)> = weave
        .spores
        .iter()
        .filter_map(|spore| builtin::condition_text(spore).map(|text| (spore.id.as_str(), text)))
        .collect();
    let mut found = HashMap::new();
    if texts.is_empty() {
        return Ok(found);
    }
    let own = own_values(doc, &slot.scene, &slot.representation)?;
    let declared = declared(doc, &slot.scene, &slot.representation)?;
    let parts = part_contexts(doc, slot, only);
    for (spore, text) in texts {
        let mut problems: Vec<String> = Vec::new();
        let mut stops = false;
        for (part, context) in &parts {
            match variables::holds(text, context, &own, &declared, part.as_deref()) {
                Ok(holds) => stops |= !holds,
                Err(found) => {
                    for problem in found {
                        if !problems.contains(&problem.text) {
                            problems.push(problem.text);
                        }
                    }
                }
            }
        }
        let verdict = if !problems.is_empty() {
            Verdict::Broken(format!("{spore}: {}", problems.join(" ")))
        } else if stops {
            Verdict::Stops(event_rules::condition_sentence(&label_of(weave, spore), text))
        } else {
            Verdict::Holds
        };
        found.insert(spore.to_string(), verdict);
    }
    Ok(found)
}
