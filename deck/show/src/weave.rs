//! A show row as one level of the spore network (#1206 unit 1, ONE-CANVAS §7): the weave its node view will be drawn
//! from. The row's weave is stored on it (#1207, [`Weave`]): the spores added on the row,
//! the threads drawn by hand and the canvas – the shapes are the contract's; this module also keeps the
//! canvas's edits (`Edit`, the fold and group and note gestures) and how a node comes folded. `show_weave` is the
//! read-only projection of the document – the show stays the truth (spore_network.rs:2: show and rig projectors
//! live in the Rust core). It mirrors the document's own graph of the row spore for spore and wire for wire: the reader (the
//! story events of far) and the clock, the row that fires (its fire inlet takes the Find lines, inlet.rs), the cells as
//! its out spores with the ports of `wiring::ports`, the sends node; threads are the row's own wires plus those
//! stored in its weave (each with its `Home` in the document); the canvas is the row's stored one, as it is. The
//! row's far nodes (far.rs) are placed by `show_weave_far` from the links the editor's loader hands in (#1206 unit
//! 5: the node view is drawn from the weave alone).
use crate::document::{Cell, Moment, Row, Show};
use crate::far::{Holder, Link as FarLink};
use crate::nodes::{self, CLOCK, READER, ROW, SENDS};
use crate::rows::Edited;
use crate::view;
use crate::wiring;
use deck_kit::base::graph::Pin;
use deck_kit::base::signal::Signal;
use protocol::spore_network as sp;
use serde::{Deserialize, Serialize};

/// The row's stored weave document (#1207): the spores added on the row by hand,
/// the threads drawn by hand (wiring.rs) and the canvas (groups, notes, folds, added spores' places) – the shapes are the contract's
/// (`protocol::spore_network`). An empty weave is not stored on the row.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Weave {
    /// spores added on the row by hand (the migration creates none)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spores: Vec<sp::Spore>,
    /// the wires drawn by hand between the row's cells' ports, as the contract's threads (wiring.rs); a stored thread
    /// carries no `home` – the projection adds it
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub threads: Vec<sp::Thread>,
    /// the node view's groups, notes, nodes folded by hand and added spores' places: the contract's canvas
    #[serde(default, skip_serializing_if = "canvas_is_empty")]
    pub canvas: sp::Canvas,
}

impl Weave {
    /// the canvas's groups; none kept: none
    pub fn groups(&self) -> &[sp::Group] {
        self.canvas.groups.as_deref().unwrap_or(&[])
    }

    /// the canvas's notes; none kept: none
    pub fn notes(&self) -> &[sp::Note] {
        self.canvas.notes.as_deref().unwrap_or(&[])
    }

    /// whether the weave holds nothing (an empty weave is not stored on the row)
    pub fn is_empty(&self) -> bool {
        self.spores.is_empty() && self.threads.is_empty() && canvas_is_empty(&self.canvas)
    }
}

/// whether the canvas holds nothing (an empty canvas is not stored in the weave)
pub fn canvas_is_empty(c: &sp::Canvas) -> bool {
    c.groups.as_deref().unwrap_or(&[]).is_empty()
        && c.notes.as_deref().unwrap_or(&[]).is_empty()
        && c.folded.as_ref().is_none_or(|f| f.is_empty())
        && c.placed.as_ref().is_none_or(|p| p.is_empty())
}

/// a group's colours, in the order new groups take them (the kit's `[groups]`)
pub fn colours() -> [String; 6] {
    deck_kit::base::tokens::Colors::default().groups.map(deck_kit::base::tokens::to_hex)
}

/// a folded group's pill in the graph: `group:<id>`
pub const GROUP: &str = deck_kit::base::graph::PILL;

/// drop what an edit emptied, so an empty canvas is not stored
fn tidy(c: &mut sp::Canvas) {
    if c.groups.as_deref().is_none_or(<[sp::Group]>::is_empty) {
        c.groups = None;
    }
    if c.notes.as_deref().is_none_or(<[sp::Note]>::is_empty) {
        c.notes = None;
    }
    if c.folded.as_ref().is_none_or(|f| f.is_empty()) {
        c.folded = None;
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Edit {
    /// a spore added on the row's canvas, placed at `at` (canvas rems); `join` wires the outlet the add grew from
    /// into the chosen inlet at once (the one `Command::Add` shape, protocol's `SporeAddition`)
    Add { spore: Box<sp::Spore>, at: sp::Point, join: Option<protocol::spore_checks::SporeJoin> },
    /// a node folded or opened; `group:<id>` folds or opens that group
    Fold { node: String },
    /// the nodes framed in a new group (each leaves the group it was in)
    Group { nodes: Vec<String> },
    /// the group's label; empty: the group goes, its nodes stay
    GroupLabel { group: String, to: String },
    /// the group takes the next colour
    GroupColour { group: String },
    /// a new empty note by `author`, beside `node`
    Note { node: Option<String>, author: String },
    /// the note's text; empty: the note goes
    NoteText { note: String, to: String },
}

/// whether a node stands folded when nobody folded or opened it: a kept cell (or an outlet the row leaves out)
pub fn folded_as_it_comes(show: &Show, row: &Row, node: &str) -> bool {
    show.outlet(node).is_some() && matches!(row.cells.get(node), None | Some(Cell::Keep))
}

/// whether `node` stands folded in `row`
pub fn is_folded(show: &Show, row: &Row, node: &str) -> bool {
    row.weave.canvas.folded.as_ref().and_then(|f| f.get(node).copied()).unwrap_or_else(|| folded_as_it_comes(show, row, node))
}

/// the first free id `<stem>-<n>`
fn free(stem: &str, taken: impl Fn(&str) -> bool) -> String {
    (1..).map(|n| format!("{stem}-{n}")).find(|id| !taken(id)).unwrap_or_default()
}

/// a place the canvas keeps: finite and inside the canvas's reach
fn valid_place(point: &sp::Point) -> bool {
    point.x.abs() <= f64::from(i32::MAX) && point.y.abs() <= f64::from(i32::MAX)
}

/// Edit `e` on row `row` of `show`: the new document and what happened, in words.
pub fn edit(show: &Show, row: &str, e: &Edit) -> Result<Edited, String> {
    let mut next = show.clone();
    let at = next.rows.iter().position(|r| r.id == row).ok_or_else(|| format!("no row '{row}'"))?;
    if let Edit::Add { spore, at: point, join } = e {
        if spore.id.is_empty() {
            return Err("The spore needs an id of its own.".into());
        }
        if show_weave(&next, at).spores.iter().any(|known| known.id == spore.id) {
            return Err("The canvas has a spore of this id.".into());
        }
        if !valid_place(point) {
            return Err("That place is off the canvas.".into());
        }
        if let Some(problem) = protocol::spore_checks::interface_problems(spore).into_iter().next() {
            return Err(problem.text);
        }
        let mut stored = spore.as_ref().clone();
        stored.home = None;
        let label = stored.label.clone();
        let id = stored.id.clone();
        let wire = if let Some(join) = join {
            let to = sp::End { spore: id.clone(), port: join.inlet.clone() };
            let mut check = show_weave(&next, at);
            check.spores.push(stored.clone());
            let signal = protocol::spore_checks::endpoint(&check, &join.from, sp::Direction::Out).map_or(Signal::Event, |out| out.signal);
            let thread = crate::wiring::thread(&join.from.spore, &join.from.port, &id, &join.inlet, signal);
            if next.rows[at].weave.threads.iter().any(|known| known.id == thread.id) {
                return Err(format!("{} is wired already", crate::wiring::words(&thread)));
            }
            protocol::spore_checks::check_wire(&check, &join.from, &to, |_| false).map_err(|why| crate::wiring::says(&check, &thread, why))?;
            Some(thread)
        } else {
            None
        };
        next.rows[at].weave.spores.push(stored);
        if let Some(thread) = wire {
            next.rows[at].weave.threads.push(thread);
        }
        next.rows[at].weave.canvas.placed.get_or_insert_with(Default::default).insert(id, point.clone());
        next.stamp();
        return Ok(Edited { show: next, said: format!("{label} added"), row: Some(row.into()) });
    }
    let r = &next.rows[at].clone();
    let c = &mut next.rows[at].weave.canvas;
    let group_at = |c: &sp::Canvas, id: &str| c.groups.as_deref().unwrap_or(&[]).iter().position(|g| g.id == id).ok_or_else(|| format!("no group '{id}'"));
    let said = match e {
        Edit::Add { .. } => unreachable!("an add returns before the canvas edits"),
        Edit::Fold { node } => match node.strip_prefix(GROUP) {
            Some(id) => {
                let i = group_at(c, id)?;
                let g = &mut c.groups.as_mut().unwrap()[i];
                g.folded = Some(!g.folded.unwrap_or(false));
                format!("group {} {}", g.label, if g.folded == Some(true) { "folded" } else { "opened" })
            }
            None => {
                let to = !is_folded(show, r, node);
                match to == folded_as_it_comes(show, r, node) {
                    true => {
                        if let Some(f) = c.folded.as_mut() {
                            f.remove(node);
                        }
                    }
                    false => {
                        c.folded.get_or_insert_with(Default::default).insert(node.clone(), to);
                    }
                }
                format!("{node} {}", if to { "folded" } else { "opened" })
            }
        },
        Edit::Group { nodes } => {
            if nodes.is_empty() {
                return Err("no node selected to group".into());
            }
            let c_groups = c.groups.get_or_insert_with(Vec::new);
            for g in c_groups.iter_mut() {
                g.spores.retain(|n| !nodes.contains(n));
            }
            c_groups.retain(|g| !g.spores.is_empty());
            let id = free("group", |id| c_groups.iter().any(|g| g.id == id));
            let all = colours();
            let colour = all.iter().find(|k| !c_groups.iter().any(|g| g.colour.as_deref() == Some(k.as_str()))).unwrap_or(&all[c_groups.len() % all.len()]).clone();
            let label = format!("group {}", c_groups.len() + 1);
            c_groups.push(sp::Group { id, label: label.clone(), colour: Some(colour), spores: nodes.clone(), folded: Some(false) });
            format!("{label}: {} grouped", nodes.len())
        }
        Edit::GroupLabel { group, to } => {
            let i = group_at(c, group)?;
            match to.trim() {
                "" => format!("{} ungrouped", c.groups.as_mut().unwrap().remove(i).label),
                to => {
                    c.groups.as_mut().unwrap()[i].label = to.into();
                    format!("group named {to}")
                }
            }
        }
        Edit::GroupColour { group } => {
            let i = group_at(c, group)?;
            let g = &mut c.groups.as_mut().unwrap()[i];
            let all = colours();
            let k = g.colour.as_deref().and_then(|c| all.iter().position(|k| *k == c)).map_or(0, |k| (k + 1) % all.len());
            g.colour = Some(all[k].clone());
            format!("{} recoloured", g.label)
        }
        Edit::Note { node, author } => {
            let id = free("note", |id| c.notes.as_deref().unwrap_or(&[]).iter().any(|n| n.id == id));
            c.notes.get_or_insert_with(Vec::new).push(sp::Note { id, text: String::new(), author: (!author.is_empty()).then(|| author.clone()), near: node.clone() });
            "note added".into()
        }
        Edit::NoteText { note, to } => {
            let i = c.notes.as_deref().unwrap_or(&[]).iter().position(|n| n.id == *note).ok_or_else(|| format!("no note '{note}'"))?;
            match to.trim() {
                "" => {
                    c.notes.as_mut().unwrap().remove(i);
                    "note removed".into()
                }
                to => {
                    c.notes.as_mut().unwrap()[i].text = to.into();
                    "note written".into()
                }
            }
        }
    };
    tidy(c);
    // the reader it needs, written with the change: a row with a stored weave needs 3, an older deck refuses it
    next.stamp();
    Ok(Edited { show: next, said, row: Some(row.into()) })
}

/// the row node's event inlet ("on event"), the port the fire's events come in on
pub(crate) const ON_EVENT: &str = "on event";
/// a motion spore's Shake outlet (deck-spores' `motion_event`)
pub(crate) const SHAKE_OUT: &str = "events";

/// #1255: whether a wire runs from a motion spore's Shake outlet on `row`'s canvas into the row's event inlet
pub(crate) fn shake_wired(row: &Row) -> bool {
    let motion = |id: &str| row.weave.spores.iter().any(|s| s.id == id && s.kind == deck_space::rig::weave::MOTION_KIND);
    row.weave.threads.iter().any(|t| t.from.port == SHAKE_OUT && motion(&t.from.spore) && t.to.spore == ROW && t.to.port == ON_EVENT)
}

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
        clearance: None,
        address: format!("{context}/{id}"),
        driver,
        interface: (!items.is_empty()).then_some(sp::Interface { items }),
        faces: None,
        ports,
        enter: None,
        can_open_editor: None,
        picture,
        home: None,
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
        return sp::Weave { scope: sp::Scope::Show, toons: Some(show.toons.clone()), context: doc.clone(), levels: levels(&doc), spores: Vec::new(), threads: Vec::new(), stubs: Vec::new(), problems: Vec::new(), canvas: None, home: None };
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
    // #1255: a motion spore on the row offers its Shake to this inlet as well
    if !r.fire.event.is_empty() || r.weave.spores.iter().any(|s| s.kind == deck_space::rig::weave::MOTION_KIND) {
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
    // the spores added on the row, each with its home in the document
    for (i, added) in r.weave.spores.iter().enumerate() {
        spores.push(sp::Spore { home: Some(sp::Home { doc: doc.clone(), path: format!("/rows/{row}/weave/spores/{i}") }), ..added.clone() });
    }
    // the wires drawn by hand, each with its home in the document; the signal is the outlet's (the one owner of the
    // number), an end that no longer stands is not projected – the validator names it
    let end = |end: &sp::End, dir: sp::Direction| {
        spores.iter().find(|s| s.id == end.spore).and_then(|s| s.ports.iter().find(|p| p.dir == dir && p.id == end.port))
    };
    for (i, t) in r.weave.threads.iter().enumerate() {
        let (Some(out), Some(_)) = (end(&t.from, sp::Direction::Out), end(&t.to, sp::Direction::In)) else { continue };
        threads.push(sp::Thread { signal: out.signal, home: Some(sp::Home { doc: doc.clone(), path: format!("/rows/{row}/weave/threads/{i}") }), ..t.clone() });
    }
    // the sends node: one address outlet per address the row sends to
    if !r.addresses.is_empty() {
        let outs: Vec<Pin> = r.addresses.iter().map(|a| Pin::new(view::address_text(a), Signal::Address)).collect();
        spores.push(spore(SENDS, "row", sp::Family::Action, format!("this row sends · {}", r.addresses.len()), format!("{} sends", r.addresses.len()), sp::Driver::Conductor, &[Pin::new(wiring::FIRE, Signal::Event)], &outs, &context, None));
        threads.push(thread((ROW, wiring::FIRE), (SENDS, wiring::FIRE), Signal::Event, None));
    }
    sp::Weave {
        scope: sp::Scope::Show,
        toons: Some(show.toons.clone()),
        levels: levels(&context),
        context,
        spores,
        threads,
        stubs: Vec::new(),
        problems: Vec::new(),
        canvas: (!canvas_is_empty(&r.weave.canvas)).then(|| r.weave.canvas.clone()),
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
        s.rows[0].weave.threads.push(wiring::thread("wall", "ends", "floor", "fire", Signal::Event));
        let w = show_weave(&s, 0);
        let t = w.threads.iter().find(|t| t.home.is_some()).expect("the hand wire as a thread");
        assert_eq!((t.from.spore.as_str(), t.from.port.as_str(), t.to.spore.as_str(), t.to.port.as_str(), t.signal), ("wall", "ends", "floor", "fire", Signal::Event));
        assert_eq!(t.home, Some(sp::Home { doc: "show:w".into(), path: "/rows/0/weave/threads/0".into() }));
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

    /// the canvas is the row's own: the contract's shape stored in its weave, not a mapping; an empty canvas is not written
    #[test]
    fn the_canvas_is_the_row_s_own_shape() {
        let s = parse(TOP_TOY).unwrap();
        let w = show_weave(&s, 0);
        if s.rows[0].weave.canvas.groups.as_deref().unwrap_or(&[]).is_empty() {
            assert!(w.canvas.is_none());
        }
        let row = s.rows[0].id.clone();
        let s = edit(&s, &row, &Edit::Group { nodes: vec![READER.into(), CLOCK.into()] }).unwrap().show;
        let s = edit(&s, &row, &Edit::Note { node: Some(ROW.into()), author: "Tilman".into() }).unwrap().show;
        let s = edit(&s, &s.rows[0].id.clone(), &Edit::NoteText { note: s.rows[0].weave.notes()[0].id.clone(), to: "louder here".into() }).unwrap().show;
        let s = edit(&s, &row, &Edit::Fold { node: ROW.into() }).unwrap().show;
        let w = show_weave(&s, 0);
        assert_eq!(w.canvas, Some(s.rows[0].weave.canvas.clone()), "the row's canvas, unchanged");
        assert!(w.canvas.as_ref().unwrap().placed.is_none(), "a canvas gesture places no generated node; an added spore's place is kept");
    }

    /// #1208 U1: an event spore added on the row's canvas is stored in its weave, saves and loads, and projects with
    /// its home in the row document; its place is the canvas's
    #[test]
    fn an_event_spore_added_on_a_row_saves_loads_and_projects() {
        let s = parse(WIRED).unwrap();
        let row = s.rows[0].id.clone();
        let hand = spore(
            "by-hand",
            "event:hand",
            sp::Family::Event,
            "By hand".into(),
            "the run starts here by hand".into(),
            sp::Driver::Deck,
            &[],
            &[Pin::new("events", Signal::Event)],
            "show:w/one",
            None,
        );
        let at = sp::Point { x: 3.5, y: 4.0 };
        let done = edit(&s, &row, &Edit::Add { spore: Box::new(hand), at: at.clone(), join: None }).unwrap();
        assert_eq!(done.said, "By hand added");
        let stored = &done.show.rows[0].weave.spores[0];
        assert_eq!((stored.id.as_str(), stored.kind.as_str(), stored.home.as_ref()), ("by-hand", "event:hand", None));
        assert_eq!(done.show.rows[0].weave.canvas.placed.as_ref().unwrap().get("by-hand"), Some(&at));
        assert_eq!(done.show.reads, Some(3), "a stored row weave needs reader 3");
        let json = serde_json::to_string(&done.show).unwrap();
        assert!(json.contains("\"spores\""), "{json}");
        let back = parse(&json).unwrap();
        assert_eq!(back, done.show, "read back the same");
        let w = show_weave(&back, 0);
        let projected = w.spores.iter().find(|s| s.id == "by-hand").expect("the stored spore projected");
        assert_eq!(projected.home, Some(sp::Home { doc: "show:w".into(), path: "/rows/0/weave/spores/0".into() }));
        assert!(projected.ports.iter().any(|p| p.dir == sp::Direction::Out && p.id == "events" && p.signal == Signal::Event));
        let graph = crate::nodes::graph(&w, &back, 0);
        assert_eq!(graph.nodes.iter().find(|n| n.id == "by-hand").map(|n| n.kind), Some("event"), "the added event draws as an event node");
        assert!(crate::validate::validate(&back).is_empty(), "the stored spore is valid: {:?}", crate::validate::validate(&back));
    }

    /// #1208 U2: a sound module may stand on a row although the row has no deck driver for it; the
    /// stored projection keeps the per-spore driver and the scope says the fact "not running here".
    #[test]
    fn a_sound_module_added_on_a_row_projects_as_not_running_here() {
        let s = parse(WIRED).unwrap();
        let row = s.rows[0].id.clone();
        let module = spore(
            "mixer-1",
            "mixer",
            sp::Family::Sound,
            "Mixer".into(),
            "mixes sound".into(),
            sp::Driver::Deck,
            &[Pin::new("in", Signal::Audio)],
            &[Pin::new("out", Signal::Audio)],
            "show:w/one",
            None,
        );
        let done = edit(&s, &row, &Edit::Add { spore: Box::new(module), at: sp::Point { x: 2.0, y: 2.0 }, join: None }).unwrap();
        assert_eq!(done.said, "Mixer added");
        let w = show_weave(&done.show, 0);
        let projected = w.spores.iter().find(|s| s.id == "mixer-1").expect("the stored module projected");
        assert_eq!((projected.family, projected.driver), (sp::Family::Sound, sp::Driver::Deck));
        assert!(!protocol::spore_checks::spore_runs_in_scope(w.scope, projected), "a row is the conductor's canvas, not the deck's sound engine");
        let graph = crate::nodes::graph(&w, &done.show, 0);
        assert!(graph.nodes.iter().any(|n| n.id == "mixer-1"), "the stored module stands on the row's canvas");
        assert!(crate::validate::validate(&done.show).is_empty(), "not running here is no refusal: {:?}", crate::validate::validate(&done.show));
    }

    /// #1208 U3: a Library source from another toon may stand on a row although the row has no server driver;
    /// the document edit validates it as a stored, not-running spore.
    #[test]
    fn a_library_source_added_on_a_row_validates_as_not_running_here() {
        let s = parse(WIRED).unwrap();
        let row = s.rows[0].id.clone();
        let mut source = spore(
            "nave-listener",
            protocol::spore_checks::LIBRARY_SOURCE,
            sp::Family::Event,
            "catpope · Nave".into(),
            "fires when the other toon's Library item says so".into(),
            sp::Driver::Server,
            &[],
            &[Pin::new("events", Signal::Event)],
            "show:w/one",
            None,
        );
        source.address = "library:catpope/scene:nave".into();
        let add = crate::rows::Edit::AddSpore { row, spore: Box::new(source), at: sp::Point { x: 5.0, y: 2.0 }, join: None };
        let done = crate::rows::edit(&s, &add).unwrap();
        assert_eq!(done.said, "catpope · Nave added");
        let stored = &done.show.rows[0].weave.spores[0];
        assert_eq!((stored.kind.as_str(), stored.address.as_str()), (protocol::spore_checks::LIBRARY_SOURCE, "library:catpope/scene:nave"));
        assert_eq!((stored.family, stored.driver), (sp::Family::Event, sp::Driver::Server));
        let json = serde_json::to_string(&done.show).unwrap();
        let back = parse(&json).unwrap();
        assert_eq!(back, done.show, "read back the same");
        let w = show_weave(&back, 0);
        let projected = w.spores.iter().find(|s| s.id == "nave-listener").expect("the stored source projected");
        assert!(!protocol::spore_checks::spore_runs_in_scope(w.scope, projected), "a row has no server driver");
        assert!(protocol::spore_checks::spore_runs_in_scope(sp::Scope::Story, projected), "a story canvas has it");
        assert!(crate::validate::validate(&back).is_empty(), "not running here is no refusal: {:?}", crate::validate::validate(&back));
    }

    /// #1212: a target's listener spore on a row's canvas makes the row hear that target: the stage's found starts it
    /// on the next tick, as a story event would; another target, another scene or a lost stays silent
    #[test]
    fn a_target_listener_on_a_row_fires_the_row_when_the_target_is_found() {
        use deck_space::scene_targets::{TargetEvent, TargetEventKind};
        let mut s = parse(WIRED).unwrap();
        s.rows[0].fire.how = crate::document::How::Auto;
        let address = "scene:poster-wall/targets/catpope#target.found";
        let mut listener = spore("poster-found", "event:address", sp::Family::Event, "poster-wall — catpope — target.found".into(),
            "fires when the listened target is found".into(), sp::Driver::Editor, &[], &[Pin::new("events", Signal::Event)], "show:w/one", None);
        listener.address = address.into();
        let add = crate::rows::Edit::AddSpore { row: "one".into(), spore: Box::new(listener), at: sp::Point { x: 5.0, y: 2.0 }, join: None };
        let show = crate::rows::edit(&s, &add).unwrap().show;
        let seq = crate::sequence::sequence(&show, &[]);
        assert_eq!(crate::sequence::listening(&seq, address).collect::<Vec<_>>(), ["one"]);

        let mut sub = crate::subtree::Subtree::new(show, crate::subtree::ClockChoice::Parent);
        let found = TargetEvent { scene: "poster-wall".into(), target: "catpope".into(), kind: TargetEventKind::Found };
        for silent in [
            TargetEvent { kind: TargetEventKind::Lost, ..found.clone() },
            TargetEvent { target: "other".into(), ..found.clone() },
            TargetEvent { scene: "elsewhere".into(), ..found.clone() },
        ] {
            assert!(sub.hear_target(&silent).is_empty(), "{silent:?}");
        }
        sub.tick(1_000);
        assert!(!sub.log().any(|e| matches!(&e.what, crate::conductor::Logged::Fired { .. })), "nothing fired yet");
        assert_eq!(sub.hear_target(&found), ["one"]);
        sub.tick(1_100);
        assert!(sub.log().any(|e| matches!(&e.what, crate::conductor::Logged::Fired { row, .. } if row == "one")), "the row fired: {:?}", sub.log().collect::<Vec<_>>());
    }

    /// #1255: a motion spore on a row's canvas makes the row hear the phone's shake, the event the deck hands the
    /// conductor; the row fires on it, a tilt alone does nothing
    #[test]
    fn a_motion_spore_on_a_row_fires_the_row_on_a_shake() {
        let mut s = parse(WIRED).unwrap();
        s.rows[0].fire.how = crate::document::How::Auto;
        let motion = spore("motion", deck_space::rig::weave::MOTION_KIND, sp::Family::Event, "Motion".into(),
            "the phone's shake".into(), sp::Driver::Deck, &[], &[Pin::new("events", Signal::Event)], "show:w/one", None);
        let add = crate::rows::Edit::AddSpore { row: "one".into(), spore: Box::new(motion), at: sp::Point { x: 5.0, y: 2.0 }, join: None };
        let standing = crate::rows::edit(&s, &add).unwrap().show;
        // standing unwired, the motion spore fires nothing
        let seq = crate::sequence::sequence(&standing, &[]);
        assert_eq!(crate::sequence::listening(&seq, "motion.shake").count(), 0);
        let wire = thread(("motion", SHAKE_OUT), (ROW, ON_EVENT), Signal::Event, None);
        let show = crate::rows::edit(&standing, &crate::rows::Edit::Wire { row: "one".into(), thread: wire, replaces: None }).unwrap().show;
        let seq = crate::sequence::sequence(&show, &[]);
        assert_eq!(crate::sequence::listening(&seq, "motion.shake").collect::<Vec<_>>(), ["one"]);
        let mut conductor = crate::conductor::Conductor::new(show);
        conductor.on_event("motion.shake", crate::conductor::Now::at(1_000));
        assert!(conductor.log().any(|e| matches!(&e.what, crate::conductor::Logged::Fired { row, .. } if row == "one")), "{:?}", conductor.log().collect::<Vec<_>>());
    }

    /// #1255 review 2: a shake fires its wired row and replaces none of the reader's standing events – a suggestion on
    /// another row still comes after its hold
    #[test]
    fn a_shake_leaves_another_rows_standing_reader_event() {
        let mut s = parse(include_str!("../fixtures/top-toy.show.json")).unwrap();
        let motion = spore("motion", deck_space::rig::weave::MOTION_KIND, sp::Family::Event, "Motion".into(),
            "the phone's shake".into(), sp::Driver::Deck, &[], &[Pin::new(SHAKE_OUT, Signal::Event)], "show:top-toy/dialog", None);
        let add = crate::rows::Edit::AddSpore { row: "dialog".into(), spore: Box::new(motion), at: sp::Point { x: 5.0, y: 2.0 }, join: None };
        s = crate::rows::edit(&s, &add).unwrap().show;
        let wire = thread(("motion", SHAKE_OUT), (ROW, ON_EVENT), Signal::Event, None);
        s = crate::rows::edit(&s, &crate::rows::Edit::Wire { row: "dialog".into(), thread: wire, replaces: None }).unwrap().show;
        let mut c = crate::conductor::Conductor::new(s);
        assert!(!c.fire("opening", crate::conductor::Now::at(0)).is_empty());
        // the reader's event stands on row yellowmouse-enters (suggest, held 1.5 s) ...
        c.on_event("ch3.yellowmouse-enters", crate::conductor::Now::at(1_000));
        // ... a shake fires dialog meanwhile ...
        c.on_event("motion.shake", crate::conductor::Now::at(1_500));
        assert_eq!(c.current(), Some("dialog"), "the shake fired its wired row");
        // ... and the reader's event still stands: its suggestion comes after the hold
        c.tick(crate::conductor::Now::at(2_500));
        assert_eq!(c.suggestion().map(|s| s.row.as_str()), Some("yellowmouse-enters"));
    }

    /// the one add's `join` wire stands in the stored threads and projects onto the added spore's inlet
    #[test]
    fn an_added_spore_can_be_joined_to_the_wire_it_grew_from() {
        let s = parse(WIRED).unwrap();
        let row = s.rows[0].id.clone();
        let listener = spore(
            "listener",
            "event:listener",
            sp::Family::Event,
            "Listener".into(),
            "listening".into(),
            sp::Driver::Deck,
            &[Pin::new("fire", Signal::Event)],
            &[],
            "show:w/one",
            None,
        );
        let join = protocol::spore_checks::SporeJoin { from: sp::End { spore: "wall".into(), port: "ends".into() }, inlet: "fire".into() };
        let done = edit(&s, &row, &Edit::Add { spore: Box::new(listener), at: sp::Point { x: 1.0, y: 2.0 }, join: Some(join) }).unwrap();
        let thread = wiring::thread("wall", "ends", "listener", "fire", Signal::Event);
        assert_eq!(done.show.rows[0].weave.threads.len(), 1);
        assert_eq!(done.show.rows[0].weave.threads[0], thread);
        let projected = show_weave(&done.show, 0);
        let wire = projected.threads.iter().find(|t| t.id == thread.id).expect("the join wire projected");
        assert_eq!(wire.home, Some(sp::Home { doc: "show:w".into(), path: "/rows/0/weave/threads/0".into() }));
        assert!(crate::validate::validate(&done.show).is_empty(), "the joined add is valid: {:?}", crate::validate::validate(&done.show));
    }

    /// a row's weave is saved as one document and read back as the same projection (#1207): the threads and the
    /// canvas round-trip, the reader it needs is 3, and a row that holds nothing writes no weave
    #[test]
    fn a_row_s_weave_round_trips_and_its_projection_stands() {
        let mut s = parse(WIRED).unwrap();
        s.rows[0].weave.threads.push(wiring::thread("wall", "ends", "floor", "fire", Signal::Event));
        let row = s.rows[0].id.clone();
        let mut s = edit(&s, &row, &Edit::Group { nodes: vec![READER.into(), CLOCK.into()] }).unwrap().show;
        s.stamp();
        assert_eq!(s.reads, Some(3), "a row with a stored weave needs reader 3");
        let before = show_weave(&s, 0);
        let json = serde_json::to_string(&s).unwrap();
        assert!(json.contains("\"weave\":{\"threads\":["), "{json}");
        let back = parse(&json).unwrap();
        assert_eq!(back, s, "read back the same");
        assert_eq!(show_weave(&back, 0), before, "the same projection");
        // a row that holds no weave writes none
        let plain = parse(WIRED).unwrap();
        assert!(!serde_json::to_string(&plain).unwrap().contains("\"weave\""), "an empty weave is not written");
    }

    /// the stored form moved (#1207): an old document's `wires` or `nodes` on a row is refused – the migration (unit
    /// 2) rewrites them before this deck reads one
    #[test]
    fn an_old_document_s_wires_and_nodes_are_refused() {
        let old = parse(WIRED).unwrap();
        let mut json = serde_json::to_value(&old).unwrap();
        json["rows"][0]["wires"] = serde_json::json!([{ "id": "wall.ends>floor.fire", "from": { "spore": "wall", "port": "ends" }, "to": { "spore": "floor", "port": "fire" }, "signal": "event" }]);
        assert!(crate::document::open(&json.to_string()).unwrap_err().contains("unknown field"), "the old `wires` field is refused");
        let mut json = serde_json::to_value(&old).unwrap();
        json["rows"][0]["nodes"] = serde_json::json!({ "groups": [] });
        assert!(crate::document::open(&json.to_string()).unwrap_err().contains("unknown field"), "the old `nodes` field is refused");
    }

    fn show() -> (Show, String) {
        let s = parse(FAR_OUTLETS).unwrap();
        let row = s.rows[0].id.clone();
        (s, row)
    }

    #[test]
    fn a_node_folds_and_opens_and_only_a_change_is_written() {
        let (s, row) = show();
        let kept = s.outlets.iter().find(|o| !s.rows[0].cells.contains_key(&o.id)).map(|o| o.id.clone());
        let e = edit(&s, &row, &Edit::Fold { node: "row".into() }).unwrap();
        assert_eq!(e.show.rows[0].weave.canvas.folded.as_ref().unwrap().get("row"), Some(&true));
        let back = edit(&e.show, &row, &Edit::Fold { node: "row".into() }).unwrap();
        assert!(canvas_is_empty(&back.show.rows[0].weave.canvas), "opened again: as it comes, nothing kept");
        if let Some(k) = kept {
            assert!(is_folded(&s, &s.rows[0], &k), "a kept cell comes folded");
            let open = edit(&s, &row, &Edit::Fold { node: k.clone() }).unwrap();
            assert_eq!(open.show.rows[0].weave.canvas.folded.as_ref().unwrap().get(&k), Some(&false));
        }
    }

    #[test]
    fn a_group_takes_its_nodes_from_another_and_a_colour_of_its_own() {
        let (s, row) = show();
        let a = edit(&s, &row, &Edit::Group { nodes: vec!["reader".into(), "clock".into()] }).unwrap();
        let b = edit(&a.show, &row, &Edit::Group { nodes: vec!["clock".into(), "row".into()] }).unwrap();
        let c = &b.show.rows[0].weave;
        assert_eq!(c.groups().len(), 2);
        assert_eq!(c.groups()[0].spores, ["reader"], "the clock left the first group");
        assert_ne!(c.groups()[0].colour, c.groups()[1].colour);
        assert_ne!(c.groups()[0].id, c.groups()[1].id);
        let gone = edit(&b.show, &row, &Edit::Group { nodes: vec!["reader".into()] }).unwrap();
        assert_eq!(gone.show.rows[0].weave.groups().len(), 2, "an emptied group goes");
        assert!(edit(&s, &row, &Edit::Group { nodes: vec![] }).is_err());
    }

    #[test]
    fn a_group_folds_is_named_recoloured_and_ungrouped_by_an_empty_name() {
        let (s, row) = show();
        let a = edit(&s, &row, &Edit::Group { nodes: vec!["reader".into()] }).unwrap().show;
        let id = a.rows[0].weave.groups()[0].id.clone();
        let f = edit(&a, &row, &Edit::Fold { node: format!("{GROUP}{id}") }).unwrap().show;
        assert_eq!(f.rows[0].weave.groups()[0].folded, Some(true));
        let n = edit(&f, &row, &Edit::GroupLabel { group: id.clone(), to: " sources ".into() }).unwrap().show;
        assert_eq!(n.rows[0].weave.groups()[0].label, "sources");
        let k = edit(&n, &row, &Edit::GroupColour { group: id.clone() }).unwrap().show;
        assert_eq!(k.rows[0].weave.groups()[0].colour.as_deref(), Some(colours()[1].as_str()));
        assert_eq!(colours()[0], "#5fb3ff", "the stored form stays the hex the documents hold");
        let u = edit(&k, &row, &Edit::GroupLabel { group: id, to: "".into() }).unwrap().show;
        assert!(canvas_is_empty(&u.rows[0].weave.canvas));
    }

    #[test]
    fn a_note_keeps_its_author_and_goes_when_emptied() {
        let (s, row) = show();
        let a = edit(&s, &row, &Edit::Note { node: Some("row".into()), author: "Tilman".into() }).unwrap().show;
        let id = a.rows[0].weave.notes()[0].id.clone();
        let w = edit(&a, &row, &Edit::NoteText { note: id.clone(), to: "louder here".into() }).unwrap().show;
        let n = &w.rows[0].weave.notes()[0];
        assert_eq!((n.text.as_str(), n.author.as_deref(), n.near.as_deref()), ("louder here", Some("Tilman"), Some("row")));
        let e = edit(&w, &row, &Edit::NoteText { note: id, to: " ".into() }).unwrap().show;
        assert!(canvas_is_empty(&e.rows[0].weave.canvas));
    }

    #[test]
    fn the_weave_is_stored_with_the_row() {
        let (s, row) = show();
        let a = edit(&s, &row, &Edit::Group { nodes: vec!["reader".into()] }).unwrap().show;
        let a = edit(&a, &row, &Edit::Note { node: None, author: "me".into() }).unwrap().show;
        let json = serde_json::to_string(&a).unwrap();
        assert!(json.contains("\"weave\":{\"canvas\":{\"groups\""), "{json}");
        assert_eq!(parse(&json).unwrap(), a, "read back the same");
        assert!(!serde_json::to_string(&s).unwrap().contains("\"weave\""), "an empty weave is not written");
        let bad = json.replacen("\"cells\"", "\"cels\"", 1);
        assert!(parse(&bad).is_err(), "an unknown field on the row is refused");
        let shared = json.replacen("\"folded\":false", "\"folded\":false,\"extra\":1", 1);
        assert_eq!(parse(&shared).unwrap(), a, "the canvas keeps the contract's shared shape: an unknown field inside it is ignored, not refused");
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
