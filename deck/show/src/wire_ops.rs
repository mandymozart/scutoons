//! The wiring gestures as row edits, for the rows band and the node view alike: a press on a port takes a wire in the
//! hand (new from an outlet, lifted off a wired inlet), the hand's wire lands on an inlet or says why not, letting go
//! wires, moves or removes it, a cut takes the crossed wires, a cell dropped on a wire stands between its ends. The wire
//! is the contract's thread (wiring.rs `thread`); whether it stands is the shared check's, run on the row's projected
//! weave (protocol spore_checks.rs `check_wire`) – the two looser wires an inlet names on itself (weave.rs). Every
//! change is `rows::Edit::Wire` / `Unwire` (several as one step: `rows::edit_all`); a view only says which port, wire
//! or node the pointer is on – the node view by its place in the graph it shows (`*_at`).
use crate::document::Row;
use crate::rows::Edit;
use crate::wiring;
use deck_kit::base::graph::Graph;
use deck_kit::base::signal::{Signal, SignalTable};
use protocol::spore_checks;
use protocol::spore_network as sp;

/// a wire in the hand: from `from`'s outlet `out` (its signal), new or lifted off the inlet of `lifted`
#[derive(Debug, Clone, PartialEq)]
pub struct Held {
    pub from: String,
    pub out: String,
    pub signal: Signal,
    pub lifted: Option<Box<sp::Thread>>,
}

/// A press on `column`'s port `pin`: an outlet gives a new wire, a wired inlet its wire (the last made), lifted; else
/// why nothing is taken.
pub fn take(w: &sp::Weave, row: &Row, column: &str, out: bool, pin: &str) -> Result<Held, String> {
    let spore = w.spores.iter().find(|s| s.id == column).ok_or_else(|| format!("{column}: no cell of this row"))?;
    if out {
        let p = spore.ports.iter().find(|p| p.dir == sp::Direction::Out && p.id == pin).ok_or_else(|| format!("{column} {pin}: no outlet a wire is drawn from"))?;
        return Ok(Held { from: column.into(), out: p.id.clone(), signal: p.signal, lifted: None });
    }
    let p = spore.ports.iter().find(|p| p.dir == sp::Direction::In && p.id == pin).ok_or_else(|| format!("{column} {pin}: not wired by hand"))?;
    let t = row.weave.threads.iter().rev().find(|t| t.to.spore == column && t.to.port == pin).ok_or_else(|| format!("{column} {pin}: drag from an outlet into it to wire it"))?;
    let signal = w
        .spores
        .iter()
        .find(|s| s.id == t.from.spore)
        .and_then(|s| s.ports.iter().find(|p| p.dir == sp::Direction::Out && p.id == t.from.port))
        .map_or(p.signal, |o| o.signal);
    Ok(Held { from: t.from.spore.clone(), out: t.from.port.clone(), signal, lifted: Some(Box::new(t.clone())) })
}

/// The wire `held` makes into `column`'s inlet `pin`, or why it cannot stand there (the shared check's words).
pub fn lands(w: &sp::Weave, _row: &Row, held: &Held, column: &str, pin: &str) -> Result<sp::Thread, String> {
    let t = wiring::thread(&held.from, &held.out, column, pin, held.signal);
    if held.lifted.as_ref().is_some_and(|l| l.id == t.id) {
        return Ok(t);
    }
    match spore_checks::check_wire(w, &t.from, &t.to, |id| held.lifted.as_ref().is_some_and(|l| l.id == id)) {
        Ok(()) => Ok(t),
        Err(why) => Err(wiring::says(w, &t, why)),
    }
}

/// The hand lets go: over an inlet (`into`: column, inlet) the wire is made there, a lifted one moved; a lifted wire
/// let go on nothing goes. None: nothing changes.
pub fn let_go(row: &str, held: &Held, into: Option<(&str, &str)>) -> Option<Edit> {
    match (into, &held.lifted) {
        (Some((column, pin)), lifted) => {
            let t = wiring::thread(&held.from, &held.out, column, pin, held.signal);
            (lifted.as_ref().is_none_or(|l| l.id != t.id)).then(|| Edit::Wire { row: row.into(), thread: t, replaces: lifted.clone() })
        }
        (None, Some(lifted)) => Some(Edit::Unwire { row: row.into(), thread: (**lifted).clone() }),
        (None, None) => None,
    }
}

/// A cut across `crossed`: the row's wires among them go; only wires the row makes itself were crossed: why not.
pub fn cut(row: &Row, crossed: &[sp::Thread]) -> Result<Vec<Edit>, String> {
    let mut gone: Vec<&sp::Thread> = Vec::new();
    for t in crossed.iter().filter(|t| row.weave.threads.iter().any(|x| x.id == t.id)) {
        if !gone.iter().any(|g| g.id == t.id) {
            gone.push(t);
        }
    }
    if gone.is_empty() && !crossed.is_empty() {
        return Err("nothing cut: only a wire drawn by hand is cut – the row makes the others itself".into());
    }
    Ok(gone.into_iter().map(|t| Edit::Unwire { row: row.id.clone(), thread: t.clone() }).collect())
}

/// The cell of `column` dropped on the wire `on`: the wire goes, its outlet runs into the cell's first inlet it feeds
/// and the cell's first outlet that feeds the wire's inlet runs on into it; or why it does not fit.
pub fn insert(w: &sp::Weave, row: &Row, column: &str, on: &sp::Thread) -> Result<Vec<Edit>, String> {
    if !row.weave.threads.iter().any(|t| t.id == on.id) {
        return Err(format!("{column} is not put on {}: only on a wire drawn by hand", wiring::words(on)));
    }
    if column == on.from.spore || column == on.to.spore {
        return Err(format!("{column} is an end of {}", wiring::words(on)));
    }
    let port = |spore: &str, port: &str, dir: sp::Direction| {
        w.spores.iter().find(|s| s.id == spore).and_then(|s| s.ports.iter().find(|p| p.dir == dir && p.id == port)).map(|p| p.signal)
    };
    let (Some(carried), Some(wanted)) = (port(&on.from.spore, &on.from.port, sp::Direction::Out), port(&on.to.spore, &on.to.port, sp::Direction::In)) else {
        return Err(format!("{}: its ends do not stand", wiring::words(on)));
    };
    let held = Held { from: on.from.spore.clone(), out: on.from.port.clone(), signal: carried, lifted: None };
    let into = w
        .spores
        .iter()
        .find(|s| s.id == column)
        .map_or(&[][..], |s| &s.ports)
        .iter()
        .filter(|p| p.dir == sp::Direction::In)
        .find_map(|p| lands(w, row, &held, column, &p.id).ok())
        .ok_or_else(|| format!("{column} has no free inlet {} feeds", carried.word()))?;
    let from = |port: &str| sp::End { spore: column.into(), port: port.into() };
    let out = w
        .spores
        .iter()
        .find(|s| s.id == column)
        .map_or(&[][..], |s| &s.ports)
        .iter()
        .filter(|p| p.dir == sp::Direction::Out)
        .find(|o| spore_checks::check_wire(w, &from(&o.id), &on.to, |id| id == on.id).is_ok())
        .ok_or_else(|| format!("{column} has no outlet that feeds {}", wanted.word()))?;
    let on_from = wiring::thread(column, &out.id, &on.to.spore, &on.to.port, out.signal);
    let r = row.id.clone();
    Ok(vec![
        Edit::Unwire { row: r.clone(), thread: on.clone() },
        Edit::Wire { row: r.clone(), thread: into, replaces: None },
        Edit::Wire { row: r, thread: on_from, replaces: None },
    ])
}

/// a pin of the graph shown: its node, whether an outlet, which of them
pub type At = (usize, bool, usize);

/// the cell port behind a pin of the row's graph: its column and name; why not, when the node is no cell of the row
fn port<'a>(row: &Row, g: &'a Graph, (node, out, pin): At) -> Result<(&'a str, &'a str), String> {
    let n = g.nodes.get(node).ok_or("no such node")?;
    let p = if out { n.outs.get(pin) } else { n.ins.get(pin) }.ok_or("no such pin")?;
    if !row.cells.contains_key(&n.id) {
        return Err(format!("{} {}: not a cell's port – a wire is drawn between cells of the row", n.title, p.label));
    }
    Ok((&n.id, &p.label))
}

/// [`take`] by a pin of the graph shown
pub fn take_at(w: &sp::Weave, row: &Row, g: &Graph, at: At) -> Result<Held, String> {
    let (column, pin) = port(row, g, at)?;
    take(w, row, column, at.1, pin)
}

/// [`lands`] by a pin of the graph shown
pub fn lands_at(w: &sp::Weave, row: &Row, g: &Graph, held: &Held, at: At) -> Result<sp::Thread, String> {
    let (column, pin) = port(row, g, at)?;
    if at.1 {
        return Err(format!("{column} {pin}: a wire ends in an inlet"));
    }
    lands(w, row, held, column, pin)
}

/// the inlets of the graph shown (node, inlet) the wire in the hand may go into
pub fn targets(w: &sp::Weave, row: &Row, g: &Graph, held: &Held) -> Vec<(usize, usize)> {
    let pins = g.nodes.iter().enumerate().flat_map(|(i, n)| (0..n.ins.len()).map(move |k| (i, k)));
    pins.filter(|&(i, k)| lands_at(w, row, g, held, (i, false, k)).is_ok()).collect()
}

/// the wire a link of the graph shown would be as a thread (its ends by node and pin name); the row's own when it is
/// among the row's stored weave threads
pub fn link_thread(g: &Graph, link: usize) -> Option<sp::Thread> {
    let l = g.links.get(link)?;
    let (a, b) = (g.nodes.get(l.from.0)?, g.nodes.get(l.to.0)?);
    let (out, into) = (a.outs.get(l.from.1)?, b.ins.get(l.to.1)?);
    Some(wiring::thread(&a.id, &out.label, &b.id, &into.label, l.signal))
}

/// [`let_go`] over a pin of the graph shown (none: let go on nothing); an outlet under the pointer is nothing
pub fn let_go_at(row: &Row, g: &Graph, held: &Held, over: Option<At>) -> Result<Option<Edit>, String> {
    let into = match over.filter(|at| !at.1) {
        Some(at) => Some(port(row, g, at)?),
        None => None,
    };
    Ok(let_go(&row.id, held, into))
}

/// [`cut`] by the links of the graph shown the cut crossed
pub fn cut_at(row: &Row, g: &Graph, links: &[usize]) -> Result<Vec<Edit>, String> {
    let crossed: Vec<sp::Thread> = links.iter().filter_map(|&i| link_thread(g, i)).collect();
    cut(row, &crossed)
}

/// [`insert`] by the node dropped and the link it was dropped on
pub fn insert_at(w: &sp::Weave, row: &Row, g: &Graph, node: usize, link: usize) -> Result<Vec<Edit>, String> {
    let n = g.nodes.get(node).ok_or("no such node")?;
    let on = link_thread(g, link).ok_or("no such wire")?;
    if !row.cells.contains_key(&n.id) {
        return Err(format!("{} is not put on a wire: only a cell of the row is", n.title));
    }
    insert(w, row, &n.id, &on)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{parse, Show};
    use crate::nodes::{row_graph, ROW};
    use crate::rows::{edit, edit_all};
    use crate::weave::show_weave;

    const SHOW: &str = r#"{ "id": "w", "version": 1, "toons": ["catpope"],
        "outlets": [{ "id": "wall" }, { "id": "floor" }, { "id": "sky" }, { "id": "lights" }],
        "rows": [{ "id": "one", "fire": { "event": "ch1.enter" }, "cells": {
            "wall": { "mode": "play", "piece": "character:keys", "values": { "speed": 0.5 } },
            "floor": { "mode": "play", "piece": "character:bells", "values": { "glow": 1.0 } },
            "sky": { "mode": "play", "piece": "character:keys" },
            "lights": { "mode": "black" } } }] }"#;

    fn show() -> Show {
        parse(SHOW).unwrap()
    }

    fn wired(wires: &[sp::Thread]) -> Show {
        let mut s = show();
        s.rows[0].weave.threads = wires.to_vec();
        s
    }

    /// a pin of the row's graph by node id and pin name
    fn at(g: &Graph, node: &str, out: bool, pin: &str) -> At {
        let i = g.node(node).unwrap();
        let pins = if out { &g.nodes[i].outs } else { &g.nodes[i].ins };
        (i, out, pins.iter().position(|p| p.label == pin).unwrap())
    }

    fn link(g: &Graph, t: &sp::Thread) -> usize {
        (0..g.links.len()).find(|&i| link_thread(g, i).as_ref() == Some(t)).unwrap()
    }

    #[test]
    fn slot_rig_and_row_refuse_mismatched_wires_with_the_shared_check() {
        let doc = serde_json::json!({
            "scenes": [{ "id": "opening", "representations": [
                { "kind": "scene", "id": "blocking", "ref": "scene:blocking" },
                { "kind": "video", "id": "film", "ref": "generator:render", "based": { "on": "blocking", "seen": 1 } }
            ] }]
        });
        let slot = deck_spores::results::story::project(&doc, "chapter:catpope:1", "opening", "film", "Film").unwrap();
        let rig = deck_space::rig::Bundle::core("character.catpope").unwrap().unwrap();
        let (rig, node) = rig.node_added("drone", "add").unwrap();
        let rig_level = rig.spores("drone").unwrap();
        let show = show();
        let row = show_weave(&show, 0);
        let end = |spore: &str, port: &str| sp::End { spore: spore.into(), port: port.into() };
        let cases = [
            (&slot, end("by-hand", "events"), end("render", "scene")),
            (&rig_level, end("fifth", "out"), end(&node, "a")),
            (&row, end("wall", "ends"), end("floor", "glow")),
        ];
        for (weave, from, to) in cases {
            assert!(matches!(spore_checks::check_wire(weave, &from, &to, |_| false),
                Err(spore_checks::WireRefusal::Mismatch { .. })), "{from:?} > {to:?}");
        }
        let from = end("fifth", "out");
        let to = end(&node, "a");
        assert!(rig.connect_spore_wire("drone", &from, &to).is_err());
    }

    #[test]
    fn a_drag_from_an_outlet_into_an_inlet_wires_them_and_a_refused_one_says_why() {
        let s = show();
        let g = row_graph(&s, 0, &[]);
        let w = show_weave(&s, 0);
        let row = &s.rows[0];
        let held = take_at(&w, row, &g, at(&g, "wall", true, "ends")).unwrap();
        assert_eq!(held, Held { from: "wall".into(), out: "ends".into(), signal: Signal::Event, lifted: None });
        let lit = targets(&w, row, &g, &held);
        let fire = |n: &str| (g.node(n).unwrap(), 0);
        assert_eq!(lit, [fire("floor"), fire("sky"), fire("lights")], "only the inlets an event feeds, not its own cell's");
        let e = let_go_at(row, &g, &held, Some(at(&g, "floor", false, "fire"))).unwrap().unwrap();
        assert_eq!(e, Edit::Wire { row: "one".into(), thread: wiring::thread("wall", "ends", "floor", "fire", Signal::Event), replaces: None }, "the rows band's op");
        assert_eq!(edit(&s, &e).unwrap().show.rows[0].weave.threads, [wiring::thread("wall", "ends", "floor", "fire", Signal::Event)]);
        // a value takes no event: said while it is held over it, and refused in the same words when let go there
        let glow = at(&g, "floor", false, "glow");
        let why = lands_at(&w, row, &g, &held, glow).unwrap_err();
        assert_eq!(why, "wall ends → floor glow: event does not feed control");
        let e = let_go_at(row, &g, &held, Some(glow)).unwrap().unwrap();
        assert_eq!(edit(&s, &e).unwrap_err(), format!("not changed: row 'one': {why}"));
        // the row's own pins are no cell's
        assert!(take_at(&w, row, &g, (g.node(ROW).unwrap(), true, 0)).unwrap_err().contains("not a cell's port"));
        assert!(lands_at(&w, row, &g, &held, (g.node(ROW).unwrap(), false, 0)).unwrap_err().contains("not a cell's port"));
        assert_eq!(let_go_at(row, &g, &held, None), Ok(None), "a new wire let go on nothing: nothing");
    }

    #[test]
    fn a_wired_inlet_lifts_its_wire_to_plug_elsewhere_or_let_go_into_nothing() {
        let w0 = wiring::thread("wall", "ends", "floor", "fire", Signal::Event);
        let s = wired(std::slice::from_ref(&w0));
        let g = row_graph(&s, 0, &[]);
        let w = show_weave(&s, 0);
        let row = &s.rows[0];
        let held = take_at(&w, row, &g, at(&g, "floor", false, "fire")).unwrap();
        assert_eq!(held.lifted.as_deref(), Some(&w0));
        assert_eq!((held.from.as_str(), held.out.as_str(), held.signal), ("wall", "ends", Signal::Event));
        assert_eq!(let_go_at(row, &g, &held, Some(at(&g, "floor", false, "fire"))), Ok(None), "back where it was");
        let moved = let_go_at(row, &g, &held, Some(at(&g, "sky", false, "fire"))).unwrap().unwrap();
        assert_eq!(edit(&s, &moved).unwrap().show.rows[0].weave.threads, [wiring::thread("wall", "ends", "sky", "fire", Signal::Event)], "re-plugged, the old one gone");
        let gone = let_go_at(row, &g, &held, None).unwrap().unwrap();
        assert_eq!(gone, Edit::Unwire { row: "one".into(), thread: w0 });
        assert!(edit(&s, &gone).unwrap().show.rows[0].weave.threads.is_empty());
        assert!(take_at(&w, row, &g, at(&g, "sky", false, "fire")).unwrap_err().contains("drag from an outlet"), "an unwired inlet lifts nothing");
    }

    #[test]
    fn an_answers_vote_lands_on_the_value_inlet_it_feeds_and_only_there() {
        // the two looser wires, declared on the inlet (#1206): an ask cell's answer feeds another cell's value
        let s = parse(
            r#"{ "id": "a", "version": 1, "toons": ["catpope"],
        "outlets": [{ "id": "ask" }, { "id": "stage" }],
    "questions": [
        {
            "id": "q1",
            "typed": { "question": { "en": "Which way?", "de": "Welcher Weg?" }, "options": [{ "en": "Left" }, { "en": "Right", "de": "Rechts" }, { "en": "Stay" }] },
            "rule": "majority",
            "seconds": 30,
            "fallback": 2,
            "show": true
        }
    ],
        "rows": [{ "id": "one", "cells": {
            "ask": { "mode": "ask", "question": "q1" },
            "stage": { "mode": "play", "piece": "character:keys", "values": { "speed": 0.5 } } } }] }"#,
        )
        .unwrap();
        let g = row_graph(&s, 0, &[]);
        let w = show_weave(&s, 0);
        let row = &s.rows[0];
        let held = take_at(&w, row, &g, at(&g, "ask", true, "answer")).unwrap();
        assert_eq!(held.signal, Signal::Vote);
        let lit = targets(&w, row, &g, &held);
        assert_eq!(lit, [(g.node("stage").unwrap(), 1)], "the value inlet the answer feeds, not the fire");
        let e = let_go_at(row, &g, &held, Some(at(&g, "stage", false, "speed"))).unwrap().unwrap();
        let done = edit(&s, &e).unwrap();
        assert!(crate::validate(&done.show).is_empty(), "the looser wire stands under the shared check");
        // the same wire again: wired already; a fire takes no vote
        let again = let_go_at(row, &g, &held, Some(at(&g, "stage", false, "speed"))).unwrap().unwrap();
        assert!(edit(&done.show, &again).unwrap_err().contains("wired already"));
        let on_fire = let_go_at(row, &g, &held, Some(at(&g, "stage", false, "fire"))).unwrap().unwrap();
        assert!(edit(&done.show, &on_fire).unwrap_err().contains("vote does not feed event"));
    }

    #[test]
    fn a_cut_takes_the_hand_wires_it_crossed_in_one_step_and_leaves_the_rows_own() {
        let (a, b) = (wiring::thread("wall", "ends", "floor", "fire", Signal::Event), wiring::thread("floor", "ends", "sky", "fire", Signal::Event));
        let s = wired(&[a.clone(), b.clone()]);
        let g = row_graph(&s, 0, &[]);
        let row = &s.rows[0];
        let fires = (0..g.links.len()).find(|&i| g.links[i].from.0 == g.node(ROW).unwrap()).unwrap();
        let edits = cut_at(row, &g, &[link(&g, &a), fires, link(&g, &b), link(&g, &a)]).unwrap();
        assert_eq!(edits, [Edit::Unwire { row: "one".into(), thread: a.clone() }, Edit::Unwire { row: "one".into(), thread: b }]);
        let done = edit_all(&s, &edits).unwrap();
        assert!(done.show.rows[0].weave.threads.is_empty());
        assert_eq!(done.said, "row 1 one: unwired wall ends → floor fire; row 1 one: unwired floor ends → sky fire");
        assert!(cut_at(row, &g, &[fires]).unwrap_err().starts_with("nothing cut"), "the row fires its cells itself");
        assert_eq!(cut_at(row, &g, &[]), Ok(vec![]), "nothing crossed");
        let one = edit_all(&s, &cut_at(row, &g, &[link(&g, &a)]).unwrap()).unwrap();
        assert_eq!(one.show.rows[0].weave.threads.len(), 1);
    }

    #[test]
    fn a_cell_dropped_on_a_wire_stands_between_its_ends_in_one_step() {
        let w0 = wiring::thread("wall", "ends", "floor", "fire", Signal::Event);
        let s = wired(std::slice::from_ref(&w0));
        let g = row_graph(&s, 0, &[]);
        let w = show_weave(&s, 0);
        let row = &s.rows[0];
        let edits = insert_at(&w, row, &g, g.node("sky").unwrap(), link(&g, &w0)).unwrap();
        assert!(matches!(&edits[..], [Edit::Unwire { .. }, Edit::Wire { .. }, Edit::Wire { .. }]), "one unwire, two wires: {edits:?}");
        let done = edit_all(&s, &edits).unwrap();
        assert_eq!(
            done.show.rows[0].weave.threads,
            [wiring::thread("wall", "ends", "sky", "fire", Signal::Event), wiring::thread("sky", "ends", "floor", "fire", Signal::Event)]
        );
        assert!(crate::validate(&done.show).is_empty());
        // an end of the wire, a cell without a fitting outlet, the row's own wire, a node that is no cell
        assert!(insert_at(&w, row, &g, g.node("wall").unwrap(), link(&g, &w0)).unwrap_err().contains("is an end of"));
        assert_eq!(insert_at(&w, row, &g, g.node("lights").unwrap(), link(&g, &w0)).unwrap_err(), "lights has no outlet that feeds event");
        let fires = (0..g.links.len()).find(|&i| g.links[i].from.0 == g.node(ROW).unwrap()).unwrap();
        assert!(insert_at(&w, row, &g, g.node("sky").unwrap(), fires).unwrap_err().contains("only on a wire drawn by hand"));
        assert!(insert_at(&w, row, &g, g.node(ROW).unwrap(), link(&g, &w0)).unwrap_err().contains("only a cell of the row"));
    }

    #[test]
    fn several_edits_are_one_change_or_none() {
        let s = show();
        let wire = |to: &str| Edit::Wire { row: "one".into(), thread: wiring::thread("wall", "ends", to, "fire", Signal::Event), replaces: None };
        assert_eq!(edit_all(&s, &[wire("floor"), wire("sky")]).unwrap().show.rows[0].weave.threads.len(), 2);
        assert!(edit_all(&s, &[wire("floor"), wire("floor")]).unwrap_err().contains("wired already"), "the second refused: nothing made");
    }
}
