//! "By hand" on an output made of parts (MASTERS.md rule 11, U18): the press runs the shot picked on the timeline, or all
//! shots in order. The core says whether there is a choice, which of the two the press runs and why a run was refused;
//! the host passes the picked shot and shows the answer on the event spore's card. A file always runs whole, so there is
//! no choice; an event that is not "by hand" runs whole too.
use protocol::event_rules;
use protocol::spore_network::{Control, Direction, End, FaceEntry, Faces, Interface, InterfaceAccepts, InterfaceItem, Signal, Spore, Weave};
use serde_json::Value;

use super::{authored, canvas, driver, master_of, output_of, run_for, shots, Point};
use crate::results::pick;

/// the card's rows of the choice, by the interface item a press on one names
const SHOT: &str = "run-for:shot";
const ALL: &str = "run-for:all";

/// Which of the two the member chose: the shot picked on the timeline (the default), or all shots though one is picked.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RunFor {
    #[default]
    Picked,
    All,
}

impl RunFor {
    /// the choice a pressed card row names (`Gesture::Fire`'s item); `None` = the spore's own play
    pub fn of(item: &str) -> Option<Self> {
        match item {
            SHOT => Some(Self::Picked),
            ALL => Some(Self::All),
            _ => None,
        }
    }
}

/// What "By hand" offers on a slot whose output is made of parts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ByHand {
    /// the picked shot, when it is one of the slot's story scene
    pub picked: Option<String>,
    /// the shot the press runs; `None` = all of them in order
    pub shot: Option<String>,
}

/// What "By hand" offers on the slot with `picked` picked on the timeline (its story scene and shot) and `wanted` chosen.
/// `None` = no choice: the output is a file, the story scene has no shots, or the slot has no canvas.
pub fn offer(doc: &Value, scene: &str, representation: &str, picked: Option<(&str, &str)>, wanted: RunFor) -> Result<Option<ByHand>, String> {
    let Some(canvas) = canvas(doc, scene, representation) else { return Ok(None) };
    let shots = shots(doc, scene);
    if shots.is_empty() || deck_space::masters::part_run_problem(output_of(&master_of(doc, scene, representation, canvas)?).as_deref()).is_some() {
        return Ok(None);
    }
    let picked = picked.filter(|(of, shot)| *of == scene && shots.iter().any(|s| s == shot)).map(|(_, shot)| shot.to_string());
    let shot = picked.clone().filter(|_| wanted == RunFor::Picked);
    Ok(Some(ByHand { picked, shot }))
}

impl ByHand {
    /// The choice on the "by hand" cards of a projected weave: a row for the picked shot and one for all shots, the one
    /// the press runs marked. Only the projection carries the rows; the stored canvas has none.
    pub fn show(&self, weave: &mut Weave) {
        let starts: Vec<String> = weave.spores.iter().filter(|s| starts_run(weave, s)).map(|s| s.id.clone()).collect();
        for spore in weave.spores.iter_mut().filter(|s| starts.contains(&s.id)) {
            let interface = spore.interface.get_or_insert_with(|| Interface { items: Vec::new() });
            let mut face: Vec<FaceEntry> = interface.items.iter().map(|item| entry(&item.id, true, None)).collect();
            let one = self.picked.as_ref().map(|shot| row(SHOT, format!("shot {shot}"), self.shot.is_some()));
            for item in one.into_iter().chain([row(ALL, "all shots".into(), self.shot.is_none())]) {
                face.push(entry(&item.id, false, Some(Control::Button)));
                interface.items.push(item);
            }
            spore.faces = Some(Faces { spore: Some(face), inspector: None, body: Vec::new() });
        }
    }
}

fn entry(item: &str, port: bool, control: Option<Control>) -> FaceEntry {
    FaceEntry { item: item.into(), port, control, anchor: None }
}

fn row(id: &str, label: String, on: bool) -> InterfaceItem {
    InterfaceItem {
        id: id.into(),
        label,
        signal: Signal::Event,
        dir: Direction::Out,
        kinds: None,
        min: None,
        max: None,
        default: None,
        value: Some(f64::from(u8::from(on))),
        unit: None,
        text: None,
        optional: None,
        also: None,
        accepts: InterfaceAccepts::Many,
    }
}

/// the event with no address behind it: a woven canvas's own (`builtin::fresh`) or one added from the palette
fn is_by_hand(spore: &Spore) -> bool {
    crate::weave::event_outlet(spore).is_some() && matches!(spore.kind.as_str(), "world" | "event:hand")
}

/// a "by hand" spore whose play starts a run (not one wired to "Pick now" alone)
fn starts_run(weave: &Weave, spore: &Spore) -> bool {
    is_by_hand(spore) && weave.threads.iter().any(|t| t.from.spore == spore.id && t.to.port != pick::EVENT)
}

/// Why `fire`'s play does not run now, in the words the driver's run by hand gives (`driver::inputs`); empty = it runs.
/// `shot` counts when the event is "by hand"; any other runs whole, and one wired to "Pick now" runs nothing.
pub fn refusals(doc: &Value, chapter: &str, scene: &str, representation: &str, fire: &End, shot: Option<&str>) -> Result<Vec<String>, String> {
    let Some((shot, false)) = started(doc, chapter, scene, representation, fire, shot)? else { return Ok(Vec::new()) };
    let mut refusals = driver::inputs_for(doc, chapter, scene, representation, Some(fire), shot, false)?.refusals;
    refusals.extend(uncleared(doc, chapter, scene, representation, fire)?);
    Ok(refusals)
}

/// The paid spores `fire`'s run would start that the member is not cleared for (#1247), each its one line.
fn uncleared(doc: &Value, chapter: &str, scene: &str, representation: &str, fire: &End) -> Result<Vec<String>, String> {
    let Some(canvas) = canvas(doc, scene, representation) else { return Ok(Vec::new()) };
    let weave = authored(doc, chapter, scene, representation, canvas, representation)?;
    let roots: Vec<String> = event_rules::ends_reached(&weave, fire).into_iter().filter(|end| end.port != pick::EVENT).map(|end| end.spore).collect();
    Ok(super::run_order(&weave, &roots)
        .iter()
        .filter_map(|id| weave.spores.iter().find(|spore| &spore.id == id))
        .filter_map(crate::clearance::refusal)
        .collect())
}

/// the shot `fire`'s play runs for, and whether it starts a pick instead of a run; `None` = the slot has no canvas
fn started<'a>(doc: &Value, chapter: &str, scene: &str, representation: &str, fire: &End, shot: Option<&'a str>) -> Result<Option<(Option<&'a str>, bool)>, String> {
    let Some(canvas) = canvas(doc, scene, representation) else { return Ok(None) };
    let weave = authored(doc, chapter, scene, representation, canvas, representation)?;
    let shot = shot.filter(|_| weave.spores.iter().any(|s| s.id == fire.spore && starts_run(&weave, s)));
    let ends = event_rules::ends_reached(&weave, fire);
    let picks = !ends.is_empty() && ends.iter().all(|end| end.port == pick::EVENT);
    Ok(Some((shot, picks)))
}

/// An event spore's play on the slot's canvas: `run_for` the offered shot when the event is "by hand", else whole. Answers
/// why the run was refused (`refusals`); empty = it ran. A run for one shot that cannot be (`part_problem`) is an error
/// and changes nothing.
pub fn press(doc: &mut Value, chapter: &str, scene: &str, representation: &str, fire: &End, near: Point, shot: Option<&str>) -> Result<Vec<String>, String> {
    let refusals = refusals(doc, chapter, scene, representation, fire, shot)?;
    let shot = started(doc, chapter, scene, representation, fire, shot)?.and_then(|(shot, _)| shot);
    run_for(doc, chapter, scene, representation, fire, near, shot)?;
    Ok(refusals)
}
