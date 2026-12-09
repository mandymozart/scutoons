//! A show row as one level of the spore network (#1206 unit 1, ONE-CANVAS §7): the weave its node view will be drawn
//! from. Read-only projection of the document – the show stays the truth (spore_network.rs:2: show and rig projectors
//! live in the Rust core). `show_weave` mirrors the document's own graph of the row spore for spore and wire for wire: the reader (the
//! story events of far) and the clock, the row that fires (its fire inlet takes the Find lines, inlet.rs), the cells as
//! its out spores with the ports of `wiring::ports`, the sends node; threads are the row's own wires plus the wires
//! drawn by hand (`row.wires`, each with its `Home` in the document); the canvas is the row's own – the contract's
//! `Canvas`, stored on the row as it is (#1206 unit 4). The row's far nodes (far.rs) are placed by `show_weave_far`
//! from the links the editor's loader hands in (#1206 unit 5: the node view is drawn from the weave alone).
use crate::canvas;
use crate::document::{Cell, Moment, Show};
use crate::far::{Holder, Link as FarLink};
use crate::nodes::{self, CLOCK, READER, ROW, SENDS};
use crate::view;
use crate::wiring;
use deck_kit::base::graph::Pin;
use deck_kit::base::signal::Signal;
use protocol::spore_network as sp;

/// the row node's event inlet ("on event"), the port the fire's events come in on
const ON_EVENT: &str = "on event";

fn port(pin: &Pin, dir: sp::Direction) -> sp::Port {
    sp::Port { id: pin.label.clone(), label: pin.label.clone(), signal: pin.signal, dir, many: None, hidden: None, matter: None }
}

/// a pin as the contract's interface item: a control's value is its number, an event inlet takes any of its events –
/// and the two looser wires are declared here, on the inlet: an event inlet also takes a job (a run's change of state
/// makes something happen), a value inlet an answer's vote (#1206)
fn item(pin: &Pin, dir: sp::Direction) -> sp::InterfaceItem {
    sp::InterfaceItem {
        id: pin.label.clone(),
        label: pin.label.clone(),
        signal: pin.signal,
        dir,
        kinds: None,
        min: None,
        max: None,
        default: None,
        value: pin.value.as_deref().and_then(|v| v.parse::<f64>().ok()),
        unit: None,
        text: None,
        optional: None,
        also: match (dir, pin.signal) {
            (sp::Direction::In, Signal::Event) => Some(vec![Signal::Job]),
            (sp::Direction::In, Signal::Control) => Some(vec![Signal::Vote]),
            _ => None,
        },
        accepts: if dir == sp::Direction::In && pin.signal == Signal::Event { sp::InterfaceAccepts::Many } else { sp::InterfaceAccepts::One },
    }
}

#[allow(clippy::too_many_arguments)]
fn spore(id: &str, kind: &str, family: sp::Family, label: String, detail: String, driver: sp::Driver, ins: &[Pin], outs: &[Pin], context: &str, picture: Option<String>) -> sp::Spore {
    let ports: Vec<sp::Port> = [(sp::Direction::In, ins), (sp::Direction::Out, outs)].into_iter().flat_map(|(dir, pins)| pins.iter().map(move |p| port(p, dir))).collect();
    let items: Vec<sp::InterfaceItem> = [(sp::Direction::In, ins), (sp::Direction::Out, outs)].into_iter().flat_map(|(dir, pins)| pins.iter().map(move |p| item(p, dir))).collect();
    sp::Spore {
        id: id.into(),
        kind: kind.into(),
        family,
        label,
        detail: Some(detail),
        address: format!("{context}/{id}"),
        driver,
        interface: (!items.is_empty()).then_some(sp::Interface { items }),
        faces: None,
        ports,
        enter: None,
        can_open_editor: None,
        picture,
    }
}

fn thread(from: (&str, &str), to: (&str, &str), signal: Signal, home: Option<sp::Home>) -> sp::Thread {
    sp::Thread {
        id: format!("{}.{}>{}.{}", from.0, from.1, to.0, to.1),
        from: sp::End { spore: from.0.into(), port: from.1.into() },
        to: sp::End { spore: to.0.into(), port: to.1.into() },
        signal,
        label: None,
        home,
        crosses: None,
        count: None,
    }
}

/// a cell spore's family: what its piece is on stage
fn family_of(kind: &str) -> sp::Family {
    match kind {
        "scene" => sp::Family::Scene,
        "character" | "item" => sp::Family::Entity,
        "device" => sp::Family::Plugin,
        _ => sp::Family::Scene,
    }
}

/// The weave of row `row` of `show`: one level of the spore network, scope `show`, context the row's level address
/// (`show:<id>/<row>`). Without far links it draws the row alone; `show_weave_far` places the row's far nodes too.
pub fn show_weave(show: &Show, row: usize) -> sp::Weave {
    let doc = format!("show:{}", show.id);
    let levels = |context: &str| vec![sp::Level { address: doc.clone(), label: show.id.clone() }, sp::Level { address: context.into(), label: show.rows.get(row).map_or_else(|| show.id.clone(), |r| r.id.clone()) }];
    let Some(r) = show.rows.get(row) else {
        return sp::Weave { scope: sp::Scope::Show, context: doc.clone(), levels: levels(&doc), spores: Vec::new(), threads: Vec::new(), stubs: Vec::new(), problems: Vec::new(), canvas: None, home: None };
    };
    let context = format!("{doc}/{}", r.id);
    let mut spores: Vec<sp::Spore> = Vec::new();
    let mut threads: Vec<sp::Thread> = Vec::new();

    // the reader: one outlet per event any row of the show fires on
    let events: Vec<&str> = {
        let mut e: Vec<&str> = Vec::new();
        for x in show.rows.iter().flat_map(|r| r.fire.event.iter()) {
            if !e.contains(&x) {
                e.push(x);
            }
        }
        e
    };
    if !events.is_empty() {
        let outs: Vec<Pin> = events.iter().map(|e| Pin::new(*e, Signal::Event)).collect();
        spores.push(spore(READER, "reader", sp::Family::World, READER.into(), "from far".into(), sp::Driver::Reader, &[], &outs, &context, None));
        for e in r.fire.event.iter() {
            if let Some(k) = events.iter().position(|x| *x == e) {
                threads.push(thread((READER, events[k]), (ROW, ON_EVENT), Signal::Event, None));
            }
        }
    }
    // the clock
    spores.push(spore(CLOCK, "clock", sp::Family::World, CLOCK.into(), "show".into(), sp::Driver::Conductor, &[], &[Pin::new("beat", Signal::Clock), Pin::new("bar", Signal::Clock)], &context, None));
    // the row: its fire inlet takes the Find lines (inlet.rs), plus the moment inlet
    let mut ins: Vec<Pin> = Vec::new();
    if !r.fire.event.is_empty() {
        ins.push(Pin::new(ON_EVENT, Signal::Event));
    }
    if r.fire.moment != Moment::Now {
        ins.push(Pin::new(format!("on {}", view::moment_text(r.fire.moment)), Signal::Clock));
    }
    let title = if r.fire.event.is_empty() { r.id.clone() } else { r.fire.event.words() };
    spores.push(spore(ROW, "event", sp::Family::Event, title, view::how_text(r.fire.how).into(), sp::Driver::Conductor, &ins, &[Pin::new(wiring::FIRE, Signal::Event)], &context, None));
    if r.fire.moment != Moment::Now {
        let on = ins.len() - 1;
        threads.push(thread((CLOCK, "bar"), (ROW, ins[on].label.as_str()), Signal::Clock, None));
    }
    // the cells: one out spore per outlet, with the ports of wiring::ports
    for o in &show.outlets {
        let cell = r.cells.get(&o.id).cloned().unwrap_or(Cell::Keep);
        let (ins, outs) = wiring::ports(show, &o.id, &cell);
        let kind = nodes::kind_of(o.kind, &cell);
        let picture = match r.cells.get(&o.id) {
            Some(Cell::Play { piece: Some(p), .. } | Cell::Values { piece: p, .. }) => Some(p.clone()),
            _ => None,
        };
        spores.push(spore(&o.id, kind, family_of(kind), o.name().to_string(), view::cell_text(&cell), sp::Driver::Deck, &ins, &outs, &context, picture));
        if !matches!(cell, Cell::Keep) {
            threads.push(thread((ROW, wiring::FIRE), (&o.id, wiring::FIRE), Signal::Event, None));
        }
    }
    // a mirror's wire: from the cell it shows
    for o in &show.outlets {
        if let Some(Cell::Mirror { of }) = r.cells.get(&o.id) {
            let Some(from) = spores.iter().find(|s| &s.id == of) else { continue };
            let Some(out) = from.ports.iter().find(|p| p.dir == sp::Direction::Out) else { continue };
            threads.push(thread((&from.id, &out.id), (&o.id, wiring::MIRRORS), Signal::Scene, None));
        }
    }
    // the wires drawn by hand, each with its home in the document; the signal is the outlet's (the one owner of the
    // number), an end that no longer stands is not projected – the validator names it
    for (i, t) in r.wires.iter().enumerate() {
        let Some((_, _, signal)) = wiring::placed_at(show, r, t) else { continue };
        threads.push(sp::Thread { signal, home: Some(sp::Home { doc: doc.clone(), path: format!("/rows/{row}/wires/{i}") }), ..t.clone() });
    }
    // the sends node: one address outlet per address the row sends to
    if !r.addresses.is_empty() {
        let outs: Vec<Pin> = r.addresses.iter().map(|a| Pin::new(view::address_text(a), Signal::Address)).collect();
        spores.push(spore(SENDS, "row", sp::Family::Action, format!("this row sends · {}", r.addresses.len()), format!("{} sends", r.addresses.len()), sp::Driver::Conductor, &[Pin::new(wiring::FIRE, Signal::Event)], &outs, &context, None));
        threads.push(thread((ROW, wiring::FIRE), (SENDS, wiring::FIRE), Signal::Event, None));
    }
    sp::Weave {
        scope: sp::Scope::Show,
        levels: levels(&context),
        context,
        spores,
        threads,
        stubs: Vec::new(),
        problems: Vec::new(),
        canvas: (!canvas::is_empty(&r.nodes)).then(|| r.nodes.clone()),
        home: Some(sp::Home { doc, path: format!("/rows/{row}") }),
    }
}

/// The row's weave with its far nodes placed (far.rs `links`, the editor's loader): a far node an inlet on the cell
/// whose piece listens – after the cell's own inlets, before a mirror's – its holder in its words (`node ← this piece`,
/// `node ← <outlet>`, `node ← not in this row`); the outlet of the row that holds it gives it a wire, from an outlet
/// of its own named for the node. Pins only, never interface items: a far node is the view's, not a socket a wire can
/// be drawn to (#1206 unit 5).
pub fn show_weave_far(show: &Show, row: usize, far: &[FarLink]) -> sp::Weave {
    let mut w = show_weave(show, row);
    if w.spores.is_empty() {
        return w;
    }
    let words = |l: &FarLink| match &l.holder {
        Holder::Here => "this piece".to_string(),
        Holder::Outlet(h) => h.clone(),
        Holder::Away => "not in this row".to_string(),
    };
    // a far pin on each cell that listens, in the outlets' order (far.rs gives the links per piece)
    for o in &show.outlets {
        for l in far.iter().filter(|l| l.from == o.id) {
            let Some(spore) = w.spores.iter_mut().find(|s| s.id == o.id) else { continue };
            let label = format!("{} ← {}", l.node, words(l));
            let pin = Pin::new(label, Signal::Far);
            let at = {
                let ins = || spore.ports.iter().filter(|p| p.dir == sp::Direction::In);
                let mirrors = ins().position(|p| p.signal == Signal::Scene).unwrap_or_else(|| ins().count());
                mirrors + ins().filter(|p| p.signal == Signal::Far).count()
            };
            spore.ports.insert(at, port(&pin, sp::Direction::In));
        }
    }
    // the wire from the outlet that holds it
    for o in &show.outlets {
        for l in far.iter().filter(|l| l.from == o.id) {
            let Holder::Outlet(h) = &l.holder else { continue };
            let Some(from) = w.spores.iter_mut().find(|s| s.id == *h) else { continue };
            from.ports.push(port(&Pin::new(&l.node, Signal::Far), sp::Direction::Out));
            let label = format!("{} ← {}", l.node, words(l));
            w.threads.push(thread((h, &l.node), (&o.id, &label), Signal::Far, None));
        }
    }
    w
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::parse;
    use crate::far::tests::SHOW as FAR_OUTLETS;
    use crate::nodes::row_graph;
    use deck_kit::base::graph::Graph;

    const TOP_TOY: &str = include_str!("../fixtures/top-toy.show.json");
    const STAGE_CAST: &str = include_str!("../fixtures/stage-cast.show.json");
    const VOTE_CELL: &str = include_str!("../fixtures/vote-cell.show.json");
    const ASKED: &str = include_str!("../fixtures/asked-by-right-click.show.json");
    const CAMERA: &str = include_str!("../fixtures/camera-shot.show.json");
    const FIRST_ROW: &str = include_str!("../fixtures/first-row.show.json");
    const FOYER: &str = include_str!("../fixtures/foyer-loop.show.json");
    const WIRED: &str = r#"{ "id": "w", "version": 1, "toons": ["catpope"],
        "outlets": [{ "id": "wall" }, { "id": "floor" }],
        "rows": [{ "id": "one", "cells": {
            "wall": { "mode": "play", "piece": "character:keys", "values": { "speed": 0.5 } },
            "floor": { "mode": "play", "piece": "character:bells" } } }] }"#;

    /// one end quadruple: from spore, from port, to spore, to port, signal
    type Ends = Vec<(String, String, String, String, &'static str)>;

    /// the weave's threads as end quadruples, sorted: the graph's links the same way
    fn ends_of(w: &sp::Weave, g: &Graph) -> (Ends, Ends) {
        let mut tw: Vec<_> = w
            .threads
            .iter()
            .map(|t| (t.from.spore.clone(), t.from.port.clone(), t.to.spore.clone(), t.to.port.clone(), t.signal.as_str()))
            .collect();
        let mut tl: Vec<_> = g
            .links
            .iter()
            .map(|l| {
                (
                    g.nodes[l.from.0].id.clone(),
                    g.nodes[l.from.0].outs[l.from.1].label.clone(),
                    g.nodes[l.to.0].id.clone(),
                    g.nodes[l.to.0].ins[l.to.1].label.clone(),
                    l.signal.as_str(),
                )
            })
            .collect();
        tw.sort();
        tl.sort();
        (tw, tl)
    }

    /// the weave is the row's graph: same spores (id, kind, ports) in the same order, same wires
    #[test]
    fn the_weave_is_the_row_graph_as_spores_and_threads() {
        for text in [FAR_OUTLETS, TOP_TOY, STAGE_CAST, VOTE_CELL, ASKED, CAMERA, FIRST_ROW, FOYER, WIRED] {
            let show = parse(text).unwrap();
            for row in 0..show.rows.len() {
                let w = show_weave(&show, row);
                let g = row_graph(&show, row, &[]);
                assert_eq!(w.scope, sp::Scope::Show);
                assert_eq!(w.context, format!("show:{}/{}", show.id, show.rows[row].id), "row {row} of {}", show.id);
                assert_eq!(w.levels.len(), 2);
                assert_eq!(
                    w.spores.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(),
                    g.nodes.iter().map(|n| n.id.as_str()).collect::<Vec<_>>(),
                    "row {row} of {}: the same spores in the same order",
                    show.id
                );
                for (s, n) in w.spores.iter().zip(&g.nodes) {
                    assert_eq!(s.kind, n.kind, "{} of row {row}", s.id);
                    assert_eq!(s.label, n.title, "{} of row {row}", s.id);
                    let pins: Vec<(String, Signal, sp::Direction)> = [(sp::Direction::In, &n.ins), (sp::Direction::Out, &n.outs)]
                        .into_iter()
                        .flat_map(|(dir, ps)| ps.iter().map(move |p| (p.label.clone(), p.signal, dir)))
                        .collect();
                    assert_eq!(
                        s.ports.iter().map(|p| (p.id.clone(), p.signal, p.dir)).collect::<Vec<_>>(),
                        pins,
                        "{} of row {row}: the same ports",
                        s.id
                    );
                    let items: Vec<(String, Signal, sp::Direction)> = s.interface.as_ref().map(|i| i.items.iter().map(|x| (x.id.clone(), x.signal, x.dir)).collect()).unwrap_or_default();
                    assert_eq!(items, pins, "{} of row {row}: the interface from its ports", s.id);
                }
                let (tw, tl) = ends_of(&w, &g);
                assert_eq!(tw, tl, "row {row} of {}: the same wires", show.id);
                assert!(w.problems.is_empty() && w.stubs.is_empty());
            }
        }
    }

    /// a hand-drawn wire is a thread whose home points into the show document
    #[test]
    fn a_hand_wire_is_a_thread_with_its_home_in_the_document() {
        let mut s = parse(WIRED).unwrap();
        s.rows[0].wires.push(wiring::thread("wall", "ends", "floor", "fire", Signal::Event));
        let w = show_weave(&s, 0);
        let t = w.threads.iter().find(|t| t.home.is_some()).expect("the hand wire as a thread");
        assert_eq!((t.from.spore.as_str(), t.from.port.as_str(), t.to.spore.as_str(), t.to.port.as_str(), t.signal), ("wall", "ends", "floor", "fire", Signal::Event));
        assert_eq!(t.home, Some(sp::Home { doc: "show:w".into(), path: "/rows/0/wires/0".into() }));
        // the row's own wires are derived: no home
        let own = w.threads.iter().filter(|t| t.home.is_none()).count();
        assert_eq!(own, w.threads.len() - 1);
    }

    /// the two looser wires are declared on the inlet: an answer's vote feeds a value, a job ends a run (#1206)
    #[test]
    fn the_looser_wires_are_declared_on_the_inlet() {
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
        let w = show_weave(&s, 0);
        let item = |spore: &str, id: &str, dir: sp::Direction| {
            w.spores
                .iter()
                .find(|x| x.id == spore)
                .and_then(|x| x.interface.as_ref())
                .and_then(|i| i.items.iter().find(|x| x.id == id && x.dir == dir))
                .unwrap_or_else(|| panic!("{spore} has no item {id}"))
        };
        assert_eq!(item("stage", "fire", sp::Direction::In).also, Some(vec![Signal::Job]), "an event inlet takes a job in its place");
        assert_eq!(item("stage", "speed", sp::Direction::In).also, Some(vec![Signal::Vote]), "a value inlet takes an answer's vote");
        assert_eq!(item("ask", "answer", sp::Direction::Out).also, None, "an outlet declares nothing");
        // the shared check takes the looser wire and still refuses what does not feed
        assert_eq!(protocol::spore_checks::check_thread(&w, &wiring::thread("ask", "answer", "stage", "speed", Signal::Vote)), Ok(()));
        assert!(matches!(
            protocol::spore_checks::check_thread(&w, &wiring::thread("ask", "ends", "stage", "speed", Signal::Event)),
            Err(protocol::spore_checks::WireRefusal::Mismatch { .. })
        ));
        assert_eq!(protocol::spore_checks::check_thread(&w, &wiring::thread("ask", "ends", "stage", "fire", Signal::Event)), Ok(()), "the exact wire still goes");
    }

    /// the canvas is the row's own: the contract's shape stored on the row, not a mapping; an empty canvas is not written
    #[test]
    fn the_canvas_is_the_row_s_own_shape() {
        let s = parse(TOP_TOY).unwrap();
        let w = show_weave(&s, 0);
        if canvas::is_empty(&s.rows[0].nodes) {
            assert!(w.canvas.is_none());
        }
        let row = s.rows[0].id.clone();
        let s = canvas::edit(&s, &row, &canvas::Edit::Group { nodes: vec![READER.into(), CLOCK.into()] }).unwrap().show;
        let s = canvas::edit(&s, &row, &canvas::Edit::Note { node: Some(ROW.into()), author: "Tilman".into() }).unwrap().show;
        let s = canvas::edit(&s, &s.rows[0].id.clone(), &canvas::Edit::NoteText { note: canvas::notes(&s.rows[0].nodes)[0].id.clone(), to: "louder here".into() }).unwrap().show;
        let s = canvas::edit(&s, &row, &canvas::Edit::Fold { node: ROW.into() }).unwrap().show;
        let w = show_weave(&s, 0);
        assert_eq!(w.canvas, Some(s.rows[0].nodes.clone()), "the row's canvas, unchanged");
        assert!(w.canvas.as_ref().unwrap().placed.is_none(), "hand placement is not kept today");
    }

    /// a row without events has no reader; a row out of range is an empty weave of the show's scope
    #[test]
    fn the_edge_rows_project_too() {
        let s = parse(WIRED).unwrap();
        let w = show_weave(&s, 0);
        assert!(!w.spores.iter().any(|x| x.id == READER), "no row fires on an event: no reader");
        assert!(w.threads.iter().all(|t| t.from.spore != READER));
        let empty = show_weave(&s, 9);
        assert_eq!(empty.scope, sp::Scope::Show);
        assert_eq!(empty.context, "show:w");
        assert!(empty.spores.is_empty() && empty.threads.is_empty() && empty.canvas.is_none());
        let s = parse(TOP_TOY).unwrap();
        let at = s.rows.iter().position(|r| r.fire.moment != Moment::Now);
        if let Some(row) = at {
            let w = show_weave(&s, row);
            assert!(w.threads.iter().any(|t| t.from.spore == CLOCK && t.signal == Signal::Clock), "the moment wire from the clock");
        }
    }

    /// the row's far nodes are placed in the weave (#1206 unit 5): a pin on the cell that listens, a wire from the
    /// outlet that holds it — pins only, never interface items
    #[test]
    fn the_row_s_far_nodes_are_placed_in_the_weave() {
        let s = parse(FAR_OUTLETS).unwrap();
        let together = s.rows.iter().position(|r| r.id == "together").unwrap();
        let far = crate::far::links(&s, "together", crate::far::tests::reach);
        let w = show_weave_far(&s, together, &far);
        let left = w.spores.iter().find(|x| x.id == "left").expect("the cell that listens");
        let pin = left.ports.iter().find(|p| p.dir == sp::Direction::In && p.id == "far_in ← right").expect("the far pin on the cell that listens");
        assert_eq!(pin.signal, Signal::Far);
        assert!(left.interface.as_ref().unwrap().items.iter().all(|i| i.id != "far_in ← right"), "a far node is a pin, never an interface item");
        assert!(left.ports.iter().any(|p| p.dir == sp::Direction::Out && p.id == "far_in"), "the outlet that holds it gives it an outlet of its own");
        let t = w.threads.iter().find(|t| t.signal == Signal::Far && t.to.spore == "left").expect("the far wire");
        assert_eq!((t.from.spore.as_str(), t.from.port.as_str(), t.to.port.as_str()), ("right", "far_in", "far_in ← right"));
        // an away holder: the pin says where it is, nobody in the row holds it, no wire
        let alone = s.rows.iter().position(|r| r.id == "keys-alone").unwrap();
        let far = crate::far::links(&s, "keys-alone", crate::far::tests::reach);
        let w = show_weave_far(&s, alone, &far);
        let left = w.spores.iter().find(|x| x.id == "left").expect("the cell that listens");
        assert!(left.ports.iter().any(|p| p.dir == sp::Direction::In && p.id == "far_in ← not in this row"), "the away pin");
        assert!(w.threads.iter().all(|t| t.signal != Signal::Far), "nothing in the row holds it");
        // and without far links the weave draws the row alone
        assert!(!show_weave(&s, together).spores.iter().any(|x| x.ports.iter().any(|p| p.signal == Signal::Far)));
    }
}
