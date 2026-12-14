//! A weave (the spore contract: protocol::spore_network) as the graph the widget lays out and paints: a spore a node with
//! its ports as pins (inlets and outlets in their order), a thread a link between them, the canvas's groups as frames
//! and its folds on the nodes. The head's small word is the spore's family (its type stays in the detail).
use std::collections::HashSet;
use deck_kit::base::graph::{Graph, Link, Node, Pin};
use deck_kit::base::signal::Signal;
use protocol::spore_checks;
use protocol::spore_network::{self as sp, Direction, Weave};
use protocol::spore_text::Language;

/// a family's word: the card's small word and its icon
pub fn family(f: sp::Family) -> &'static str {
    match f {
        sp::Family::Event => "event",
        sp::Family::Rule => "rule",
        sp::Family::Action => "action",
        sp::Family::Variable => "variable",
        sp::Family::Entity => "entity",
        sp::Family::Scene => "scene",
        sp::Family::Plugin => "plugin",
        sp::Family::Container => "group",
        sp::Family::Sound => "sound",
        sp::Family::World => "world",
        sp::Family::Free => "free",
        sp::Family::Far => "far",
    }
}

/// Contract problems found when a weave is presented to the widget.
pub fn problems(w: &Weave) -> Vec<sp::Problem> {
    problems_with_language(w, Language::English)
}

fn problems_with_language(w: &Weave, language: Language) -> Vec<sp::Problem> {
    let mut problems: Vec<_> = w.spores.iter().flat_map(protocol::spore_checks::interface_problems).collect();
    // a condition's wrong expression says what is wrong on its card: what the engine refuses whatever the values
    for spore in &w.spores {
        let Some(text) = crate::builtin::condition_text(spore).filter(|text| !text.trim().is_empty()) else { continue };
        for problem in deck_space::variables::condition_syntax_problems(text).into_iter().take(1) {
            problems.push(sp::Problem { at: spore.id.clone(), severity: sp::Severity::Error, text: problem.text });
        }
    }
    for stub in &w.stubs {
        let mut report = |text: &str| problems.push(sp::Problem {
            at: stub.thread.clone(),
            severity: sp::Severity::Error,
            text: text.into(),
        });
        if local_end(w, stub).is_none() {
            report(language.text().unmatched_local_port);
        }
        if stub.signal != sp::Signal::Audio { continue; }
        if stub.bus.is_none() {
            report("Audio stub needs a bus.");
        }
        if stub.far.is_some() || w.threads.iter().any(|t| t.id == stub.thread && t.crosses == Some(sp::Transport::Relay)) {
            report("Audio stub cannot cross to a far end.");
        }
    }
    problems
}

/// The display target of a border row: an address target carries the far end's readable name ([`far_name`]).
pub enum StubTarget {
    Audio(Option<sp::StubBus>),
    Address { address: Option<String>, name: Option<String>, far: bool },
}

/// The far end of `address` as a person reads it (A14: the address is the identity, the label what is read): its port
/// and its home, `out · deck` for `toon:deck/out` – the port the far card's label where this weave carries that card. An
/// address the one parser does not take, or one without a home, stays as written.
pub fn far_name(w: &Weave, address: &str) -> String {
    let Ok(parsed) = deck_space::rig::address::Address::parse(address) else { return address.to_string() };
    let Some(home) = parsed.places.last() else { return address.to_string() };
    let card = w.spores.iter().find(|spore| spore.family == sp::Family::Far && spore.address == address && !spore.label.is_empty());
    let port = card.map_or_else(|| leaf_word(&parsed.leaf).to_string(), |spore| spore.label.clone());
    format!("{port} · {}", home.id)
}

/// the word a person reads of a leaf: a node's port (the node itself where the port is its `out`), a member, an input
fn leaf_word(leaf: &deck_space::rig::address::Leaf) -> &str {
    use deck_space::rig::address::Leaf;
    match leaf {
        Leaf::Port { node, port, .. } if port == "out" => node,
        Leaf::Port { port, .. } => port,
        Leaf::Member { member, .. } | Leaf::State(member) => member,
        Leaf::Being(name) | Leaf::Source(_, name) | Leaf::Policy(name) | Leaf::Spot(name) => name,
    }
}

pub struct BorderRow {
    pub stub: usize,
    pub side: Direction,
    pub label: String,
    pub signal: Signal,
    pub local: Option<sp::End>,
    pub target: StubTarget,
}

fn local_end<'a>(w: &'a Weave, stub: &'a sp::Stub) -> Option<&'a sp::End> {
    let thread = w.threads.iter().find(|thread| thread.id == stub.thread);
    let end = stub.local.as_ref().or_else(|| thread.map(|thread| match stub.side {
        Direction::In => &thread.to,
        Direction::Out => &thread.from,
    }))?;
    let spore = w.spores.iter().find(|spore| spore.id == end.spore)?;
    spore.ports.iter().any(|port| port.dir == stub.side && port.id == end.port).then_some(end)
}

pub fn border_rows(w: &Weave) -> Vec<BorderRow> {
    w.stubs.iter().enumerate().map(|(i, stub)| {
        let thread = w.threads.iter().find(|thread| thread.id == stub.thread);
        let local = local_end(w, stub);
        let label = local.and_then(|local| {
            let spore = w.spores.iter().find(|spore| spore.id == local.spore)?;
            spore.interface.as_ref().and_then(|interface| interface.items.iter().find(|item| item.id == local.port))
                .map(|item| &item.label)
                .or_else(|| spore.ports.iter().find(|port| port.id == local.port).map(|port| &port.label))
        }).unwrap_or(&stub.label);
        let target = if stub.signal == sp::Signal::Audio {
            StubTarget::Audio(stub.bus.clone())
        } else {
            StubTarget::Address {
                address: stub.far.clone(),
                name: stub.far.as_deref().map(|address| far_name(w, address)),
                far: stub.crosses.or_else(|| thread.and_then(|t| t.crosses)).is_some_and(|crosses| crosses != sp::Transport::Same),
            }
        };
        BorderRow { stub: i, side: stub.side, label: label.clone(), signal: stub.signal, local: local.cloned(), target }
    }).collect()
}

/// whether one document stores both levels: an inside the canvas's own home holds is edited there, as its own level
pub fn same_home(outer: &Weave, inside: &Weave) -> bool {
    outer.home.as_ref().zip(inside.home.as_ref()).is_some_and(|(a, b)| a.doc == b.doc)
}

/// the id of the frame an unfolded spore's inside is drawn in: `unfold:<spore>`; the inside's spores and threads are
/// `<spore>/<id>`
pub const UNFOLDED: &str = "unfold:";

/// `w` with each spore of `unfolded` (its id → the weave of its inside) drawn in place: the spore gives way to its inside's
/// spores, threads and stubs, framed by a group of its name; the threads that met the spore go in with it. Spores not in
/// `w` are left out.
pub fn with_unfolded(w: &Weave, unfolded: &std::collections::BTreeMap<String, Weave>) -> Weave {
    let mut out = w.clone();
    for (id, inner) in unfolded {
        let Some(at) = out.spores.iter().position(|spore| &spore.id == id) else { continue };
        let spore = out.spores.remove(at);
        let inside = |x: &str| format!("{id}/{x}");
        let end = |e: &sp::End| sp::End { spore: inside(&e.spore), port: e.port.clone() };
        let own_group = same_home(w, inner)
            && spore.kind == "group" && spore.enter.as_deref() == Some(inner.context.as_str());
        let project = |e: &mut sp::End, side| {
            if &e.spore != id {
                return true;
            }
            if own_group {
                let key = format!("group-interface:{}", e.port);
                if let Some(local) = inner.stubs.iter().find(|stub| stub.thread == key && stub.side == side)
                    .and_then(|stub| stub.local.as_ref())
                {
                    *e = end(local);
                    return true;
                }
            }
            false
        };
        let mut gone = HashSet::new();
        out.threads.retain_mut(|thread| {
            let keep = project(&mut thread.from, Direction::Out) && project(&mut thread.to, Direction::In);
            if !keep { gone.insert(thread.id.clone()); }
            keep
        });
        out.stubs.retain_mut(|stub| !gone.contains(&stub.thread) &&
            stub.local.as_mut().is_none_or(|local| project(local, stub.side)));
        out.spores.extend(inner.spores.iter().map(|s| sp::Spore { id: inside(&s.id), ..s.clone() }));
        out.threads.extend(inner.threads.iter().filter(|thread| !own_group ||
            !inner.stubs.iter().any(|stub| stub.thread == thread.id)).map(|t|
                sp::Thread { id: inside(&t.id), from: end(&t.from), to: end(&t.to), ..t.clone() }));
        if !own_group {
            out.stubs.extend(inner.stubs.iter().map(|s| sp::Stub { thread: inside(&s.thread), local: s.local.as_ref().map(end), ..s.clone() }));
        }
        out.problems.extend(inner.problems.iter().map(|p| sp::Problem { at: inside(&p.at), ..p.clone() }));
        let members = inner.spores.iter().filter(|s| s.family != sp::Family::Far).map(|s| inside(&s.id)).collect();
        let canvas = out.canvas.get_or_insert_with(sp::Canvas::default);
        if let Some(placed) = inner.canvas.as_ref().and_then(|canvas| canvas.placed.as_ref()) {
            canvas.placed.get_or_insert_with(Default::default)
                .extend(placed.iter().map(|(id, point)| (inside(id), point.clone())));
        }
        if let Some(groups) = canvas.groups.as_mut() {
            for group in groups.iter_mut() {
                group.spores.retain(|s| s != id);
            }
        }
        canvas.groups.get_or_insert_with(Vec::new).push(sp::Group { id: format!("{UNFOLDED}{id}"), label: spore.label.clone(), colour: None, spores: members, folded: None });
    }
    out
}

/// where a connection goes: a spore of this level (picked), a far address (followed), or nowhere to go (a bus)
#[derive(Debug, Clone, PartialEq)]
pub enum Go {
    Spore(String),
    Address(String),
    Nowhere,
}

/// one of a spore's connections as the Inspector lists it: in or out, the spore's own port, the far end as a person reads
/// it (`port · home`) and where it goes
#[derive(Debug, Clone, PartialEq)]
pub struct Connection {
    pub dir: Direction,
    pub port: String,
    pub far: String,
    pub go: Go,
}

fn port_label(spore: &sp::Spore, port: &str) -> String {
    spore.ports.iter().find(|p| p.id == port).filter(|p| !p.label.is_empty()).map_or_else(|| port.to_string(), |p| p.label.clone())
}

/// Spore `id`'s connections in `w`, the weave's reading: the threads leaving the level (stubs) with their far end's name,
/// the threads to a far card by its address, the others by the spore at their other end. None for a spore without any.
pub fn connections(w: &Weave, id: &str) -> Vec<Connection> {
    let Some(spore) = w.spores.iter().find(|s| s.id == id) else { return Vec::new() };
    let mut out = Vec::new();
    for stub in &w.stubs {
        let Some(local) = local_end(w, stub).filter(|local| local.spore == id) else { continue };
        let (far, go) = match (&stub.far, &stub.bus) {
            (Some(address), _) => (far_name(w, address), Go::Address(address.clone())),
            (None, Some(bus)) if !bus.label.is_empty() => (bus.label.clone(), Go::Nowhere),
            _ => (stub.label.clone(), Go::Nowhere),
        };
        out.push(Connection { dir: stub.side, port: port_label(spore, &local.port), far, go });
    }
    for thread in w.threads.iter().filter(|t| !w.stubs.iter().any(|stub| stub.thread == t.id)) {
        let (dir, here, there) = if thread.from.spore == id {
            (Direction::Out, &thread.from, &thread.to)
        } else if thread.to.spore == id {
            (Direction::In, &thread.to, &thread.from)
        } else {
            continue;
        };
        let (far, go) = match w.spores.iter().find(|s| s.id == there.spore) {
            Some(other) if other.family == sp::Family::Far && !other.address.is_empty() => (far_name(w, &other.address), Go::Address(other.address.clone())),
            Some(other) => (format!("{} · {}", port_label(other, &there.port), other.label), Go::Spore(other.id.clone())),
            None => (there.spore.clone(), Go::Nowhere),
        };
        out.push(Connection { dir, port: port_label(spore, &here.port), far, go });
    }
    out
}

/// The graph and the contract metadata used by the widget and its hosts.
pub struct Drawn {
    pub graph: Graph,
    pub frames: Vec<(usize, Vec<usize>)>,
    pub thread_ids: Vec<String>,
    pub weave: Weave,
    pub runtime: Option<sp::Driver>,
}

impl Drawn {
    pub fn with_ports(&self, opened: &HashSet<String>, language: Language) -> Self {
        graph_with_runtime(&self.weave, opened, language, self.runtime)
    }
}

const DEFAULT_FACE_ROWS: usize = 6;

/// The outlet an event spore's play presses (#1151: every event spore carries one): a Deck-driven event
/// spore's event-signal out port. A server-driven Library source carries it too: the server fires it where
/// it runs and a hand may start its run on the canvas. Rig world events say `world`; a stored canvas's
/// event spores keep their kind (`event:hand`, `event:changed`, `event:canvas:*`) so the stored type survives.
pub fn event_outlet(spore: &sp::Spore) -> Option<&sp::Port> {
    let driven = spore.driver == sp::Driver::Deck || spore.kind == spore_checks::LIBRARY_SOURCE;
    (spore.family == sp::Family::Event && driven && !spore_checks::stored_on_rig(spore)
        && (spore.kind == "world" || spore.kind.starts_with("event:"))).then(|| spore.ports.iter().find(|port|
        port.dir == sp::Direction::Out && port.signal == sp::Signal::Event)).flatten()
}

pub fn default_control(item: &sp::InterfaceItem) -> Option<sp::Control> {
    (item.dir == Direction::In && item.signal == sp::Signal::Control).then_some(sp::Control::Knob)
}

/// whether this item is a text a canvas card offers to set: Frame's or Render's look (#1224), and Render's preset
/// (#1225 unit 11 offers its names; without it drawn as a text no press reached that offer)
pub fn look_text(spore: &sp::Spore, item: &sp::InterfaceItem) -> bool {
    match spore.kind.as_str() {
        crate::builtin::FRAME => item.id == crate::builtin::FRAME_LOOK,
        crate::builtin::RENDER_SPORE => item.id == crate::builtin::FRAME_LOOK || item.id == crate::builtin::RENDER_PRESET,
        _ => false,
    }
}

fn unused_hidden(w: &Weave, spore: &sp::Spore, port: &sp::Port) -> bool {
    let is_port = |end: &sp::End| end.spore == spore.id && end.port == port.id;
    let item = spore.interface.as_ref().and_then(|interface| interface.items.iter().position(|item| item.dir == port.dir && item.id == port.id));
    let hidden_by_face = item.is_some_and(|index| spore.faces.as_ref().and_then(|face| face.spore.as_ref()).map_or(index >= DEFAULT_FACE_ROWS,
        |face| !face.iter().any(|row| row.item == port.id && row.port)));
    (port.hidden == Some(true) || hidden_by_face) && !w.threads.iter().any(|thread| is_port(&thread.from) || is_port(&thread.to))
        && !w.stubs.iter().any(|stub| stub.local.as_ref().is_some_and(is_port))
}

/// whether a port is an inlet its Interface declares optional (#1178): the canvas draws it open
pub fn optional_port(spore: &sp::Spore, port: &sp::Port) -> bool {
    spore.interface.as_ref().is_some_and(|interface| interface.items.iter()
        .any(|item| item.dir == port.dir && item.id == port.id && crate::inputs::is_optional(item)))
}

pub fn hidden_count(w: &Weave, spore: &sp::Spore) -> usize {
    spore.ports.iter().filter(|port| unused_hidden(w, spore, port)).count()
}

pub fn visible_ports<'a>(w: &'a Weave, spore: &'a sp::Spore, opened: bool) -> impl Iterator<Item = &'a sp::Port> {
    spore.ports.iter().filter(move |port| opened || !unused_hidden(w, spore, port))
}

#[cfg(feature = "widget")]
pub(crate) fn pin_port<'a>(
    w: &'a Weave, graph: &Graph, opened: &HashSet<String>, (node, out, pin): crate::At,
) -> Option<(&'a sp::Spore, &'a sp::Port)> {
    let id = &graph.nodes.get(node)?.id;
    let spore = w.spores.iter().find(|spore| &spore.id == id)?;
    let direction = if out { Direction::Out } else { Direction::In };
    let port = visible_ports(w, spore, opened.contains(id))
        .filter(|port| port.dir == direction).nth(pin)?;
    Some((spore, port))
}

/// The graph of `w`, and its canvas's groups as frames (a group's index, its spores' indices). A thread whose end is not
/// a port of its spore is left out.
pub fn graph(w: &Weave) -> Drawn {
    graph_with_hidden(w, &HashSet::new())
}

pub fn graph_with_hidden(w: &Weave, opened: &HashSet<String>) -> Drawn {
    graph_with_language(w, opened, Language::English, &crate::startup::read_only(w))
}

pub fn graph_with_language(w: &Weave, opened: &HashSet<String>, language: Language, startup: &sp::Startup) -> Drawn {
    graph_with_runtime(w, opened, language, crate::startup::runtime(startup))
}

fn graph_with_runtime(w: &Weave, opened: &HashSet<String>, language: Language, runtime: Option<sp::Driver>) -> Drawn {
    let stub_threads: HashSet<_> = w.stubs.iter().map(|stub| stub.thread.as_str()).collect();
    let mut used = HashSet::new();
    let mut outside = HashSet::new();
    for thread in &w.threads {
        if let Some(stub) = w.stubs.iter().find(|stub| stub.thread == thread.id) {
            let (local, remote) = match stub.side {
                Direction::In => (&thread.to, &thread.from),
                Direction::Out => (&thread.from, &thread.to),
            };
            used.insert(local.spore.as_str());
            outside.insert(remote.spore.as_str());
        } else {
            used.insert(thread.from.spore.as_str());
            used.insert(thread.to.spore.as_str());
        }
    }
    let folded = w.canvas.as_ref().and_then(|c| c.folded.as_ref());
    let groups = w.canvas.as_ref().and_then(|c| c.groups.as_deref()).unwrap_or_default();
    let group_of = |id: &str| groups.iter().position(|g| g.spores.iter().any(|s| s == id));
    let nodes: Vec<Node> = w
        .spores
        .iter()
        .filter(|s| s.family != sp::Family::Far || !outside.contains(s.id.as_str()) || used.contains(s.id.as_str()))
        .map(|s| {
            let pins = |dir: Direction| visible_ports(w, s, opened.contains(&s.id)).filter(|p| p.dir == dir).map(|p| Pin::new(p.label.clone(), p.signal).optional(optional_port(s, p))).collect();
            Node {
                id: s.id.clone(),
                title: s.label.clone(),
                kind: family(s.family),
                detail: if spore_checks::spore_runs_with(s, |driver| runtime == Some(driver)) {
                    crate::wildcard::word(s).or_else(|| s.detail.clone()).unwrap_or_else(|| s.kind.clone())
                } else {
                    language.text().not_running_here.into()
                },
                ins: pins(Direction::In),
                outs: pins(Direction::Out),
                far: s.family == sp::Family::Far || crate::menu::is_far_event(s) || crate::menu::is_unreachable(s),
                collapsed: folded.and_then(|f| f.get(&s.id)).copied().unwrap_or(false),
                picture: s.picture.clone(),
                group: group_of(&s.id),
            }
        })
        .collect();
    let end = |e: &sp::End, dir: Direction| -> Option<(usize, usize)> {
        let i = nodes.iter().position(|n| n.id == e.spore)?;
        let spore = w.spores.iter().find(|s| s.id == e.spore)?;
        let k = visible_ports(w, spore, opened.contains(&spore.id)).filter(|p| p.dir == dir).position(|p| p.id == e.port)?;
        Some((i, k))
    };
    let (links, thread_ids) = w
        .threads
        .iter()
        .filter(|t| !stub_threads.contains(t.id.as_str()))
        .filter_map(|t| {
            let mut l = Link::new(end(&t.from, Direction::Out)?, end(&t.to, Direction::In)?, t.signal);
            l.value = t.label.clone().filter(|v| !v.is_empty());
            Some((l, t.id.clone()))
        })
        .unzip();
    let frames = (0..groups.len()).map(|k| (k, nodes.iter().enumerate().filter(|(_, n)| n.group == Some(k)).map(|(i, _)| i).collect())).collect();
    let mut weave = w.clone();
    for problem in problems_with_language(w, language) {
        if !weave.problems.contains(&problem) {
            weave.problems.push(problem);
        }
    }
    for thread in w.threads.iter().filter(|thread| !stub_threads.contains(thread.id.as_str())) {
        let Err(why) = spore_checks::check_thread(w, thread) else { continue };
        let at = if nodes.iter().any(|node| node.id == thread.to.spore) { &thread.to.spore } else { &thread.from.spore };
        let problem = sp::Problem {
            at: at.clone(), severity: sp::Severity::Warning,
            text: format!("{} ({})", thread.id, why.sentence(language)),
        };
        if !weave.problems.contains(&problem) {
            weave.problems.push(problem);
        }
    }
    Drawn { graph: Graph { nodes, links }, frames, thread_ids, weave, runtime }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VECTORS: &str = include_str!("../../../server/schema/api/spore-network.vectors.json");

    fn weave(scope: &str) -> Weave {
        let file: serde_json::Value = serde_json::from_str(VECTORS).unwrap();
        let raw = file["weaves"].as_array().unwrap().iter().find(|w| w["scope"] == scope).unwrap().clone();
        serde_json::from_value(raw).unwrap()
    }

    #[test]
    fn render_offers_its_look_and_preset_as_texts_and_frame_its_look() {
        let shipped = crate::registry::shipped();
        let spore = |kind: &str| crate::builtin::candidate_spore(shipped.iter().find(|c| c.id == kind).unwrap(), kind, "generator:x");
        let texts = |spore: &sp::Spore| -> Vec<String> {
            spore.interface.as_ref().unwrap().items.iter().filter(|item| look_text(spore, item)).map(|item| item.id.clone()).collect()
        };
        assert_eq!(texts(&spore(crate::builtin::RENDER_SPORE)), ["look", "preset"]);
        assert_eq!(texts(&spore(crate::builtin::FRAME)), ["look"]);
    }

    #[test]
    fn an_optional_inlet_is_drawn_open_and_unwired_is_no_problem() {
        let item = |id: &str, optional: Option<bool>| serde_json::json!({"id": id, "label": id, "signal": "picture",
            "dir": "in", "kinds": ["still"], "accepts": "many", "optional": optional});
        let port = |id: &str| serde_json::json!({"id": id, "label": id, "signal": "picture", "dir": "in", "many": true});
        let w: Weave = serde_json::from_value(serde_json::json!({
            "scope": "creator", "context": "test", "levels": [], "problems": [], "stubs": [], "threads": [],
            "spores": [{"id": "draw", "kind": "draw", "family": "action", "label": "Draw", "address": "draw", "driver": "deck",
                "ports": [port("sketch"), port("still")],
                "interface": {"items": [item("sketch", Some(true)), item("still", None)]}}]
        })).unwrap();
        let drawn = graph(&w);
        let ins: Vec<(&str, bool)> = drawn.graph.nodes[0].ins.iter().map(|pin| (pin.label.as_str(), pin.optional)).collect();
        assert_eq!(ins, [("sketch", true), ("still", false)]);
        assert!(problems(&w).is_empty(), "an unwired inlet is no problem of the weave: {:?}", problems(&w));
    }

    #[test]
    fn a_sound_spore_on_a_canvas_without_its_driver_projects_the_not_running_words() {
        let port = |id: &str, dir: &str| serde_json::json!({"id": id, "label": id, "signal": "audio", "dir": dir, "many": true});
        let item = |id: &str, dir: &str| serde_json::json!({"id": id, "label": id, "signal": "audio", "dir": dir, "accepts": "many"});
        let w: Weave = serde_json::from_value(serde_json::json!({
            "scope": "show", "context": "test", "levels": [], "problems": [], "stubs": [], "threads": [],
            "spores": [{"id": "mixer", "kind": "mixer", "family": "sound", "label": "Mixer", "address": "mixer", "driver": "deck",
                "ports": [port("in", "in"), port("out", "out")],
                "interface": {"items": [item("in", "in"), item("out", "out")]}}]
        })).unwrap();
        let opened = HashSet::new();
        let mut startup = crate::startup::read_only(&w);
        assert_eq!(graph_with_language(&w, &opened, Language::English, &startup).graph.nodes[0].detail, "not running here");
        assert_eq!(graph_with_language(&w, &opened, Language::German, &startup).graph.nodes[0].detail, "läuft hier nicht");
        startup.on = "rig/track:test".into();
        let drawn = graph_with_language(&w, &opened, Language::English, &startup);
        assert_eq!(drawn.graph.nodes[0].detail, "mixer", "the rig runs its deck-driven sound");
        assert_eq!(drawn.with_ports(&opened, Language::English).graph.nodes[0].detail, "mixer");
    }

    #[test]
    fn a_library_source_on_a_canvas_without_the_server_driver_projects_the_not_running_words() {
        let item = serde_json::json!({"id": "events", "label": "Events", "signal": "event", "dir": "out", "accepts": "many"});
        let port = serde_json::json!({"id": "events", "label": "Events", "signal": "event", "dir": "out", "many": true});
        let w: Weave = serde_json::from_value(serde_json::json!({
            "scope": "show", "context": "test", "levels": [], "problems": [], "stubs": [], "threads": [],
            "spores": [{"id": "nave-listener", "kind": protocol::spore_checks::LIBRARY_SOURCE, "family": "event",
                "label": "catpope · Nave", "detail": "fires when the other toon's Library item says so",
                "address": "library:catpope/scene:nave", "driver": "server",
                "ports": [port], "interface": {"items": [item]}}]
        })).unwrap();
        let opened = HashSet::new();
        let mut startup = crate::startup::read_only(&w);
        assert_eq!(graph_with_language(&w, &opened, Language::English, &startup).graph.nodes[0].detail, "not running here");
        assert_eq!(graph_with_language(&w, &opened, Language::German, &startup).graph.nodes[0].detail, "läuft hier nicht");
        startup.home.doc = "chapter:test:1".into();
        assert_eq!(graph_with_language(&w, &opened, Language::English, &startup).graph.nodes[0].detail,
            "fires when the other toon's Library item says so", "the story canvas has the server driver");
        startup.on = "generator:test".into();
        assert_eq!(graph_with_language(&w, &opened, Language::English, &startup).graph.nodes[0].detail,
            "not running here", "a master has no slot to run in");
    }

    #[test]
    fn localized_spores_problem_for_an_unmatched_local_port_is_not_duplicated() {
        let mut w = weave("story");
        let stub = &mut w.stubs[0];
        stub.local = Some(sp::End { spore: "missing".into(), port: "ghost".into() });
        let id = stub.thread.clone();
        let opened = HashSet::new();
        let startup = crate::startup::read_only(&w);
        for (language, text) in [
            (Language::English, "Stub has no matching local port."),
            (Language::German, "Kein passender lokaler Anschluss für diese Verbindung."),
        ] {
            let drawn = graph_with_language(&w, &opened, language, &startup);
            assert!(border_rows(&drawn.weave)[0].local.is_none());
            assert!(drawn.weave.problems.iter().any(|problem|
                problem.at == id && problem.severity == sp::Severity::Error && problem.text == text));
            assert_eq!(drawn.with_ports(&opened, language).weave.problems, drawn.weave.problems);
        }
    }

    #[test]
    fn a_stub_names_its_far_port_and_home_and_an_unread_address_stays() {
        let mut w = weave("story");
        assert_eq!(far_name(&w, "toon:deck/out"), "out · deck");
        assert_eq!(far_name(&w, "show:sandbox-demo/row/4"), "show:sandbox-demo/row/4", "no home the parser reads");
        assert_eq!(far_name(&w, "out"), "out", "no home at all");
        assert_eq!(far_name(&w, "rig:catpope/analog:seq.notes"), "notes · catpope", "the leaf's port, without a far card");
        assert_eq!(far_name(&w, "experience:demo/scene:back"), "back · demo", "a bare node is its own word");
        w.spores.push(sp::Spore { family: sp::Family::Far, label: "Out".into(), address: "toon:deck/out".into(), ..w.spores[0].clone() });
        assert_eq!(far_name(&w, "toon:deck/out"), "Out · deck", "the far card's label where the weave carries it");
        w.stubs[0].far = Some("toon:deck/out".into());
        w.stubs[0].signal = sp::Signal::Event;
        assert!(matches!(&border_rows(&w)[0].target, StubTarget::Address { name: Some(name), .. } if name == "Out · deck"));
    }

    #[test]
    fn a_spores_connections_name_their_far_ends_and_where_they_go() {
        let file: serde_json::Value = serde_json::from_str(VECTORS).unwrap();
        let raw = file["weaves"].as_array().unwrap().iter().find(|w| w["context"] == "rig:catpope").unwrap();
        let w: Weave = serde_json::from_value(raw.clone()).unwrap();
        let read: Vec<_> = connections(&w, "cathedral_voice").into_iter().map(|c| (c.dir, c.far, c.go)).collect();
        assert_eq!(read, [
            (Direction::Out, "voice".into(), Go::Nowhere),
            (Direction::Out, "Duck gain · nave".into(), Go::Address("deck:left/scene:nave/duck.gain".into())),
            (Direction::In, "Sequencer · catpope".into(), Go::Address("rig:catpope/analog:seq.notes".into())),
        ]);
        let rig = weave("rig");
        let local = connections(&rig, "voice_osc");
        let midi = rig.spores.iter().find(|s| s.id == rig.threads[0].from.spore).unwrap();
        assert!(local.iter().any(|c| c.dir == Direction::In && c.go == Go::Spore(midi.id.clone()) && c.far.ends_with(&midi.label)), "{local:?}");
        let mut lonely = w.clone();
        lonely.spores[0].id = "alone".into();
        assert!(connections(&lonely, "alone").is_empty(), "an empty spore lists nothing");
        assert!(connections(&w, "missing").is_empty());
    }

    #[test]
    fn every_shared_weave_becomes_a_graph_with_all_its_threads() {
        let file: serde_json::Value = serde_json::from_str(VECTORS).unwrap();
        for raw in file["weaves"].as_array().unwrap() {
            let w: Weave = serde_json::from_value(raw.clone()).unwrap();
            let g = graph(&w).graph;
            let stubs = border_rows(&w);
            assert_eq!(g.links.len() + stubs.len(), w.threads.len(), "{}", w.context);
        }
    }

    #[test]
    fn the_graph_keeps_the_levels_entries_and_stubs_of_the_weave() {
        let w = weave("story");
        let drawn = graph(&w);
        assert!(!w.levels.is_empty());
        assert!(w.spores.iter().any(|spore| spore.enter.is_some()));
        assert!(!w.stubs.is_empty());
        assert_eq!(drawn.weave, w);
    }

    #[test]
    fn invalid_interface_items_and_face_entries_are_reported_at_the_spore() {
        let file: serde_json::Value = serde_json::from_str(VECTORS).unwrap();
        let case = &file["interfaceProblems"];
        let mut w = weave("rig");
        w.spores = vec![serde_json::from_value(case["spore"].clone()).unwrap()];
        let expected: Vec<sp::Problem> = serde_json::from_value(case["expected"].clone()).unwrap();
        assert_eq!(problems(&w), expected);
    }

    #[test]
    fn only_local_audio_stubs_with_a_bus_are_valid() {
        let file: serde_json::Value = serde_json::from_str(VECTORS).unwrap();
        let raw = file["weaves"].as_array().unwrap().iter().find(|w| w["context"] == "rig:catpope").unwrap();
        let mut w: Weave = serde_json::from_value(raw.clone()).unwrap();
        assert!(problems(&w).is_empty());
        for case in file["audioStubProblems"].as_array().unwrap() {
            w.stubs[0] = serde_json::from_value(case["stub"].clone()).unwrap();
            let actual = problems(&w);
            assert_eq!(actual.len(), 1);
            assert_eq!(actual[0].at, w.stubs[0].thread);
            assert_eq!(actual[0].severity, sp::Severity::Error);
            assert_eq!(actual[0].text, case["problem"].as_str().unwrap());
        }
    }

    #[test]
    fn a_rig_keeps_its_ports_in_order_its_group_and_its_signals() {
        let Drawn { graph: g, frames, .. } = graph(&weave("rig"));
        let osc = g.nodes.iter().find(|n| n.id == "voice_osc").unwrap();
        assert_eq!((osc.kind, osc.ins.len(), osc.outs.len(), osc.outs[0].signal), ("sound", 1, 1, Signal::Audio));
        assert_eq!(frames, vec![(0, vec![1, 2])], "the voice group frames osc and sum");
        let l = &g.links[0];
        assert_eq!((l.from, l.to), ((0, 0), (1, 0)), "midi's note into osc's note");
        assert_eq!(l.signal, Signal::Event);
    }
}

#[cfg(test)]
#[test]
fn unfolding_a_rig_group_retargets_its_saved_border_wire() {
    let bundle: deck_space::rig::Bundle = serde_json::from_str(
        include_str!("../../../server/tests/fixtures/rigs/unfolded-outlet.json"),
    ).unwrap();
    let bundle = bundle.group_spores("voices", &["first".into(), "second".into()]).unwrap();
    let before = bundle.spores("voices").unwrap();
    let original = before.threads.iter().find(|thread| thread.home.as_ref().is_some_and(|home| home.path == "/route/0")).unwrap();
    let member = sp::End { spore: "second".into(), port: "out".into() };
    let edited = bundle.connect_group_outlet("voices", "group-1", &member, &original.id, Language::English).unwrap();
    let point = sp::Point { x: 10.0, y: 8.0 };
    let edited = edited.move_spore_in_group("voices", "group-1", "second", point.clone()).unwrap();
    let reload = serde_json::from_str::<deck_space::rig::Bundle>(&serde_json::to_string(&edited).unwrap()).unwrap();
    let parent = reload.spores("voices").unwrap();
    let inside = reload.spores("group:group-1").unwrap();
    let view = with_unfolded(&parent, &[(String::from("group-1"), inside)].into());
    let saved = parent.threads.iter().find(|thread| thread.home.as_ref().is_some_and(|home| home.path == "/route/2")).unwrap();
    assert_eq!(saved.from.spore, "group-1");
    let unfolded = view.threads.iter().find(|thread| thread.id == saved.id).unwrap();
    let stub = view.stubs.iter().find(|stub| stub.thread == saved.id).unwrap();
    assert_eq!(unfolded.from.spore, "group-1/second");
    assert_eq!(unfolded.from.port, "out");
    assert_eq!(unfolded.home, saved.home);
    assert_eq!(stub.local.as_ref(), Some(&unfolded.from));
    assert_eq!(parent.stubs.len(), view.stubs.len());
    assert_eq!(view.canvas.unwrap().placed.unwrap()["group-1/second"], point);
    assert_eq!(with_unfolded(&parent, &Default::default()), parent);
    // an inside another document stores is drawn as it comes: its border wire is not taken as the canvas's own
    let mut elsewhere = reload.spores("group:group-1").unwrap();
    assert!(same_home(&parent, &elsewhere));
    elsewhere.home = Some(sp::Home { doc: "rig:other".into(), path: String::new() });
    assert!(!same_home(&parent, &elsewhere));
    let view = with_unfolded(&parent, &[(String::from("group-1"), elsewhere)].into());
    assert!(view.threads.iter().all(|thread| thread.id != saved.id));
}
