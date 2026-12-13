//! Cells wired to cells by their ports, within one row: a cell's ports come from what it holds and carry a signal
//! (deck-kit signal.rs, the one table); a wire runs from one cell's outlet into another's inlet. Which ends connect is
//! the shared check's, run on the row's projected weave (protocol spore_checks.rs `check_wire`; the two looser wires –
//! an answer's vote into a value, a job into an event – are declared on the inlet by the projector, weave.rs). The node
//! view and the rows band draw the same ports and wires. A busy row is shown simplified: the wires between two cells
//! hang as one bundle with their count, every wire shows on its own only for the cell in focus.
use crate::document::{Cell, OutletKind, Row, Show};
use deck_kit::base::graph::Pin;
use deck_kit::base::signal::Signal;
use protocol::spore_checks::{self, WireRefusal};
use protocol::spore_network as sp;

pub const FIRE: &str = "fire";
pub const ENDS: &str = "ends";
pub const MIRRORS: &str = "mirrors";

/// One wire drawn by hand between two cells of a row, as the contract's thread: from `from`'s outlet `out` into `to`'s
/// inlet `in` (the cells' spores are named by their outlet ids, the ports as `ports` gives them). The signal is the
/// outlet's; `home` is the projector's (the row's place in the document).
pub fn thread(from: &str, out: &str, to: &str, into: &str, signal: Signal) -> sp::Thread {
    sp::Thread {
        id: format!("{from}.{out}>{to}.{into}"),
        from: sp::End { spore: from.into(), port: out.into() },
        to: sp::End { spore: to.into(), port: into.into() },
        signal,
        label: None,
        home: None,
        crosses: None,
        count: None,
    }
}

/// the wire a person reads: "wall ends → floor fire"
pub fn words(t: &sp::Thread) -> String {
    format!("{} {} → {} {}", t.from.spore, t.from.port, t.to.spore, t.to.port)
}

/// The core's sentence for a hand wire the shared check refused, in the show's words.
pub fn says(w: &sp::Weave, t: &sp::Thread, why: WireRefusal) -> String {
    let words = words(t);
    let stands = |end: &sp::End, dir: sp::Direction| w.spores.iter().any(|s| s.id == end.spore && s.ports.iter().any(|p| p.id == end.port && p.dir == dir));
    match why {
        WireRefusal::MissingPort => {
            let (spore, port, outlet) = if stands(&t.from, sp::Direction::Out) { (&t.to.spore, &t.to.port, false) } else { (&t.from.spore, &t.from.port, true) };
            format!("{words}: {spore} has no {} '{port}' in this row", if outlet { "outlet" } else { "inlet" })
        }
        WireRefusal::Direction => format!("{words}: a wire runs from an outlet into an inlet"),
        WireRefusal::InvalidDeclaration => format!("{words}: its ends do not stand in this row"),
        WireRefusal::Mismatch { output, input } => format!(
            "{words}: {} does not feed {}",
            output.as_str(),
            input.iter().map(|k| k.as_str()).collect::<Vec<_>>().join(" or ")
        ),
        WireRefusal::Duplicate => format!("{words} is wired already"),
        WireRefusal::Occupied => format!("{words}: its inlet is wired already"),
        WireRefusal::Cycle => {
            if t.from.spore == t.to.spore {
                format!("{words}: a cell is not wired to itself")
            } else {
                format!("{words}: those cells already run into each other")
            }
        }
    }
}

/// A cell's ports: its inlets and its outlets. A kept cell has none; a far node's inlet is the node view's (nodes.rs).
pub fn ports(show: &Show, column: &str, cell: &Cell) -> (Vec<Pin>, Vec<Pin>) {
    let mut ins = Vec::new();
    if matches!(cell, Cell::Keep) {
        return (ins, Vec::new());
    }
    ins.push(Pin::new(FIRE, Signal::Event));
    if let Cell::Play { values, .. } | Cell::Values { values, .. } = cell {
        ins.extend(values.iter().map(|(k, v)| Pin::new(k.clone(), Signal::Control).valued(v.as_str().map_or_else(|| v.to_string(), String::from))));
    }
    if let Cell::Mirror { .. } = cell {
        ins.push(Pin::new(MIRRORS, Signal::Scene));
    }
    let Some(kind) = show.outlet(column).map(|o| o.kind) else { return (ins, Vec::new()) };
    let mut outs = match (cell, kind) {
        (Cell::Ask { .. }, _) => vec![Pin::new("answer", Signal::Vote)],
        (Cell::Black | Cell::Go { .. } | Cell::Free, _) => Vec::new(),
        (_, OutletKind::Device) => vec![Pin::new("sends", Signal::Address)],
        (_, OutletKind::Stage) => vec![Pin::new("plays", Signal::Scene)],
    };
    if matches!(cell, Cell::Play { .. } | Cell::Look { .. } | Cell::Ask { .. }) {
        outs.push(Pin::new(ENDS, Signal::Event));
    }
    (ins, outs)
}

pub(crate) fn ports_of(show: &Show, row: &Row, column: &str) -> (Vec<Pin>, Vec<Pin>) {
    match row.cells.get(column) {
        Some(cell) => ports(show, column, cell),
        None => (Vec::new(), Vec::new()),
    }
}

/// where a stored wire stands on its cells' ports: its outlet's and inlet's place and the signal the outlet carries;
/// none when an end no longer stands (a cell changed its mode, kept, lost a value)
pub(crate) fn placed_at(show: &Show, row: &Row, t: &sp::Thread) -> Option<(usize, usize, Signal)> {
    let (_, outs) = ports_of(show, row, &t.from.spore);
    let (ins, _) = ports_of(show, row, &t.to.spore);
    let out_at = outs.iter().position(|p| p.label == t.from.port)?;
    let in_at = ins.iter().position(|p| p.label == t.to.port)?;
    Some((out_at, in_at, outs[out_at].signal))
}

/// A wire of a row as drawn: which of its ends' ports it joins and the signal it carries.
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    pub thread: sp::Thread,
    pub out_at: usize,
    pub in_at: usize,
    pub signal: Signal,
}

/// The row's wires whose ends stand, placed on their ports.
pub fn placed(show: &Show, row: &Row) -> Vec<Placed> {
    row.weave.threads
        .iter()
        .filter_map(|t| {
            let (out_at, in_at, signal) = placed_at(show, row, t)?;
            Some(Placed { thread: t.clone(), out_at, in_at, signal })
        })
        .collect()
}

/// Every wire that no longer stands under the shared check goes – an end that went, a twin, a second wire on an inlet
/// that takes one, a wire that would run in a circle; the words of what went. The check is the shared one, run on the
/// row's projected weave.
pub fn prune(show: &mut Show) -> Vec<String> {
    let mut gone = Vec::new();
    for i in 0..show.rows.len() {
        let w = crate::weave::show_weave(show, i);
        let row = show.rows[i].clone();
        let mut kept: Vec<&str> = Vec::new();
        let keep: Vec<bool> = row
            .weave.threads
            .iter()
            .map(|t| {
                let twice = kept.contains(&t.id.as_str());
                kept.push(&t.id);
                let ok = !twice && spore_checks::check_wire(&w, &t.from, &t.to, |id| id == t.id).is_ok();
                if !ok {
                    gone.push(words(t));
                }
                ok
            })
            .collect();
        let mut k = keep.iter();
        show.rows[i].weave.threads.retain(|_| *k.next().unwrap_or(&true));
    }
    gone
}

/// How many wires make a row busy: from here on a pair of cells' wires hang as one bundle.
pub const BUSY: usize = 3;

/// What the band draws of a row's wires.
#[derive(Debug, Clone, PartialEq)]
pub enum Shown {
    /// one wire on its typed ports (its index in `placed`)
    One(usize),
    /// the wires between two cells (column ids, in the row's order) as one, with their count; one signal or mixed
    Bundle { a: String, b: String, wires: Vec<usize>, signal: Option<Signal> },
}

/// The simplified view of a row's placed wires: in a busy row (`BUSY` wires or more) the wires between two cells are one
/// bundle; every wire touching `focus` (the selected or hovered cell) shows on its own. `order` = the columns in
/// the band's order.
pub fn simplified(placed: &[Placed], order: &[String], focus: &[&str]) -> Vec<Shown> {
    let mut out = Vec::new();
    let busy = placed.len() >= BUSY;
    let at = |c: &str| order.iter().position(|x| x == c).unwrap_or(usize::MAX);
    let mut bundles: Vec<(String, String, Vec<usize>)> = Vec::new();
    for (i, p) in placed.iter().enumerate() {
        let (from, to) = (p.thread.from.spore.as_str(), p.thread.to.spore.as_str());
        if !busy || focus.contains(&from) || focus.contains(&to) {
            out.push(Shown::One(i));
            continue;
        }
        let (a, b) = if at(from) <= at(to) { (from, to) } else { (to, from) };
        match bundles.iter_mut().find(|(x, y, _)| x == a && y == b) {
            Some((_, _, v)) => v.push(i),
            None => bundles.push((a.into(), b.into(), vec![i])),
        }
    }
    for (a, b, wires) in bundles {
        if let [one] = wires[..] {
            out.push(Shown::One(one));
            continue;
        }
        let first = placed[wires[0]].signal;
        let signal = wires.iter().all(|i| placed[*i].signal == first).then_some(first);
        out.push(Shown::Bundle { a, b, wires, signal });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::parse;

    const SHOW: &str = r#"{ "id": "w", "version": 1, "toons": ["catpope"],
        "outlets": [{ "id": "wall" }, { "id": "floor" }, { "id": "lights", "kind": "device" }],
        "rows": [{ "id": "one", "cells": {
            "wall": { "mode": "play", "piece": "character:keys", "values": { "speed": 0.5 } },
            "floor": { "mode": "play", "piece": "character:bells", "values": { "glow": 1.0, "speed": 0.2 } } } }] }"#;

    fn show() -> Show {
        parse(SHOW).unwrap()
    }

    #[test]
    fn a_cell_has_typed_ports_and_a_kept_cell_none() {
        let s = show();
        let (ins, outs) = ports(&s, "floor", &s.rows[0].cells["floor"]);
        assert_eq!(ins.iter().map(|p| (p.label.as_str(), p.signal)).collect::<Vec<_>>(), [("fire", Signal::Event), ("glow", Signal::Control), ("speed", Signal::Control)]);
        assert_eq!(outs.iter().map(|p| (p.label.as_str(), p.signal)).collect::<Vec<_>>(), [("plays", Signal::Scene), ("ends", Signal::Event)]);
        let (_, outs) = ports(&s, "lights", &Cell::Look { look: "warm".into(), fade: None });
        assert_eq!(outs.iter().map(|p| p.signal).collect::<Vec<_>>(), [Signal::Address, Signal::Event]);
        assert_eq!(ports(&s, "wall", &Cell::Keep), (vec![], vec![]));
    }

    #[test]
    fn a_wire_the_shared_check_refuses_is_pruned_with_its_words_and_a_twin_too() {
        let mut s = show();
        let e = Signal::Event;
        s.rows[0].weave.threads = vec![
            thread("wall", "ends", "floor", "glow", e),
            thread("wall", "ends", "floor", "fire", e),
            thread("wall", "ends", "floor", "fire", e),
            thread("wall", "ends", "wall", "fire", e),
        ];
        assert_eq!(prune(&mut s), ["wall ends → floor glow", "wall ends → floor fire", "wall ends → wall fire"], "an event feeds no value, the twin goes, a cell is not wired to itself");
        assert_eq!(s.rows[0].weave.threads, [thread("wall", "ends", "floor", "fire", e)]);
        s.rows[0].cells.insert("floor".into(), Cell::Keep);
        assert_eq!(prune(&mut s), ["wall ends → floor fire"]);
        assert!(s.rows[0].weave.threads.is_empty());
    }

    #[test]
    fn the_node_view_draws_the_same_ports_and_wire() {
        let mut s = show();
        s.rows[0].weave.threads.push(thread("wall", "ends", "floor", "fire", Signal::Event));
        let g = crate::nodes::row_graph(&s, 0, &[]);
        let (wall, floor) = (g.node("wall").unwrap(), g.node("floor").unwrap());
        let l = g.links.iter().find(|l| l.from.0 == wall && l.to.0 == floor).expect("the wire in the node view");
        assert_eq!((g.nodes[wall].outs[l.from.1].label.as_str(), g.nodes[floor].ins[l.to.1].label.as_str(), l.signal), ("ends", "fire", Signal::Event));
        assert_eq!(g.nodes[floor].ins.len(), ports(&s, "floor", &s.rows[0].cells["floor"]).0.len());
    }

    #[test]
    fn a_wire_round_trips_through_the_document_as_the_contracts_thread() {
        let mut s = show();
        s.rows[0].weave.threads.push(thread("wall", "ends", "floor", "fire", Signal::Event));
        s.stamp();
        let text = serde_json::to_string(&s).unwrap();
        assert!(
            text.contains(r#""weave":{"threads":[{"id":"wall.ends>floor.fire","from":{"spore":"wall","port":"ends"},"to":{"spore":"floor","port":"fire"},"signal":"event"}]"#),
            "{text}"
        );
        assert_eq!(parse(&text).unwrap(), s);
    }

    #[test]
    fn a_busy_row_bundles_the_wires_between_two_cells_and_the_focus_shows_its_own() {
        let p = |from: &str, to: &str, signal: Signal| Placed { thread: thread(from, "o", to, "i", signal), out_at: 0, in_at: 0, signal };
        let order: Vec<String> = ["a", "b", "c"].iter().map(|s| s.to_string()).collect();
        let quiet = [p("a", "b", Signal::Event), p("b", "a", Signal::Event)];
        assert_eq!(simplified(&quiet, &order, &[]), [Shown::One(0), Shown::One(1)], "a quiet row shows every wire");
        let busy = [p("a", "b", Signal::Event), p("b", "a", Signal::Event), p("a", "c", Signal::Control), p("a", "b", Signal::Control)];
        let s = simplified(&busy, &order, &[]);
        assert_eq!(s, [Shown::Bundle { a: "a".into(), b: "b".into(), wires: vec![0, 1, 3], signal: None }, Shown::One(2)]);
        let s = simplified(&busy[..3], &order, &[]);
        assert!(matches!(&s[0], Shown::Bundle { signal: Some(Signal::Event), wires, .. } if wires.len() == 2), "one signal: its colour");
        assert_eq!(simplified(&busy, &order, &["b"]).iter().filter(|x| matches!(x, Shown::One(_))).count(), 4, "b's wires on their own, a → c alone anyway");
    }
}
