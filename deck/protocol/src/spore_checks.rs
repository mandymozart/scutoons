use std::collections::{HashMap, HashSet};

use crate::event_rules::reach;
use crate::spore_network::{
    CarriedKind, Direction, Driver, End, Family, InterfaceAccepts, InterfaceItem, Port, Problem, Scope, Severity,
    Signal, Spore, Thread, Transport, Weave,
};

/// The kind string of a Library source from another toon (#1208): an event spore whose stored
/// address names the source item (`library:<toon>/<item>`). The run-scope fact matches the string
/// here, this crate's one copy; deck-spores `builtin` stores it.
pub const LIBRARY_SOURCE: &str = "event:library";

pub const RIG_CANVAS_PATH: &str = "/spore_canvas";

/// A rig level can hold authored spores beside the instrument's compiled projection.
pub fn stored_on_rig(spore: &Spore) -> bool {
    spore.home.as_ref().is_some_and(|home| {
        home.doc.starts_with("rig:")
            && home.path.strip_prefix(RIG_CANVAS_PATH).is_some_and(|path| path.starts_with('/'))
    })
}

/// Whether `spore` runs on the canvas scope it is drawn in. The minimal fact is the sound engine's:
/// sound spores are deck-driven and a rig is the scope whose deck compiles and plays them; stored on
/// another canvas they only stand there until the ticket that makes them run. A Library source is the
/// server's source and a story canvas is the scope that has that driver. Other families keep the
/// driver's present meaning on their canvas.
pub fn spore_runs_in_scope(scope: Scope, spore: &Spore) -> bool {
    spore_runs_with(spore, |driver| matches!((scope, driver),
        (Scope::Story, Driver::Server) | (Scope::Rig, Driver::Deck)))
}

pub fn spore_runs_with(spore: &Spore, runs: impl Fn(Driver) -> bool) -> bool {
    if stored_on_rig(spore) {
        return false;
    }
    if spore.kind == LIBRARY_SOURCE {
        return spore.driver == Driver::Server && runs(Driver::Server);
    }
    spore.family != Family::Sound || (spore.driver == Driver::Deck && runs(Driver::Deck))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WireKind {
    Signal(Signal),
    Carried(CarriedKind),
}

impl WireKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Signal(signal) => signal.as_str(),
            Self::Carried(kind) => kind.as_str(),
        }
    }
}

impl CarriedKind {
    fn signal(self) -> Signal {
        match self {
            Self::Video | Self::Still => Signal::Picture,
            Self::Scene => Signal::Scene,
            Self::Text | Self::Reference => Signal::Address,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WireRefusal {
    MissingPort,
    Direction,
    InvalidDeclaration,
    Mismatch { output: WireKind, input: Vec<WireKind> },
    Duplicate,
    Occupied,
    Cycle,
}

/// The part of an Interface item that decides whether a wire can land.
#[derive(Clone, Copy)]
pub struct Socket<'a> {
    pub direction: Direction,
    pub signal: Signal,
    pub kinds: &'a [CarriedKind],
    pub also: &'a [Signal],
    pub accepts: InterfaceAccepts,
}

impl<'a> From<&'a InterfaceItem> for Socket<'a> {
    fn from(item: &'a InterfaceItem) -> Self {
        Self {
            direction: item.dir,
            signal: item.signal,
            kinds: item.kinds.as_deref().unwrap_or_default(),
            also: item.also.as_deref().unwrap_or_default(),
            accepts: item.accepts,
        }
    }
}

impl From<&Port> for Socket<'_> {
    fn from(port: &Port) -> Self {
        Self {
            direction: port.dir,
            signal: port.signal,
            kinds: &[],
            also: &[],
            accepts: if port.many == Some(true) { InterfaceAccepts::Many } else { InterfaceAccepts::One },
        }
    }
}

impl<'a> Socket<'a> {
    fn kinds_valid(self) -> bool {
        let media = |signal| matches!(signal, Signal::Picture | Signal::Scene);
        (self.direction == Direction::In || self.kinds.len() <= 1)
            && self.kinds.iter().all(|kind| {
                kind.signal() == self.signal
                    || (self.direction == Direction::In && media(self.signal) && media(kind.signal()))
            })
    }

    fn also_valid(self) -> bool {
        self.also.iter().all(|signal| self.direction == Direction::In && *signal != self.signal)
    }

    fn declaration_valid(self) -> bool {
        self.kinds_valid() && self.also_valid()
    }

    pub fn wire_kinds(self) -> impl Iterator<Item = WireKind> + 'a {
        let base = match self.signal {
            Signal::Scene => WireKind::Carried(CarriedKind::Scene),
            signal => WireKind::Signal(signal),
        };
        self.kinds.iter().copied().map(WireKind::Carried).chain(self.kinds.is_empty().then_some(base))
    }
}

/// A kind available for insertion, with the same declaration used by the created spore.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Candidate {
    pub id: String,
    pub label: String,
    pub family: Family,
    pub items: Vec<InterfaceItem>,
    pub relevance: Relevance,
    /// The clearance a member must hold to add it (a paid spore's); none: any member may.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clearance: Option<String>,
    /// Whether the place this list was made for runs the spore. True for candidates carried from
    /// before the fact was named and for places the unit has not opened yet.
    #[serde(default = "runs_here")]
    pub runs_here: bool,
}

fn runs_here() -> bool {
    true
}

impl Candidate {
    pub fn new(id: impl Into<String>, label: impl Into<String>, family: Family, items: Vec<InterfaceItem>) -> Self {
        Self { id: id.into(), label: label.into(), family, items, relevance: Relevance::Here, clearance: None, runs_here: true }
    }
}

/// How a candidate fits the place its canvas is opened on: guidance for a menu's order and filter. It refuses nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Relevance {
    Here,
    Elsewhere,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SporeAddition {
    pub spore_kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wire: Option<SporeJoin>,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SporeJoin {
    pub from: End,
    pub inlet: String,
}

pub fn check_thread(weave: &Weave, thread: &Thread) -> Result<(), WireRefusal> {
    check_pair(endpoint(weave, &thread.from, Direction::Out)?, endpoint(weave, &thread.to, Direction::In)?)
}

/// Resolve a real port. Face controls can refer to an Interface item without making it a socket.
pub fn socket<'a>(spore: &'a Spore, id: &str, direction: Direction) -> Result<Socket<'a>, WireRefusal> {
    let ports = || spore.ports.iter().filter(|port| port.id == id);
    let port = ports().find(|port| port.dir == direction).ok_or_else(|| {
        if ports().next().is_some() { WireRefusal::Direction } else { WireRefusal::MissingPort }
    })?;
    let Some(item) = spore.interface.iter().flat_map(|interface| &interface.items)
        .find(|item| item.id == id && item.dir == direction) else { return Ok(port.into()) };
    if item.signal != port.signal {
        return Err(WireRefusal::InvalidDeclaration);
    }
    Ok(item.into())
}

pub fn endpoint<'a>(weave: &'a Weave, end: &End, direction: Direction) -> Result<Socket<'a>, WireRefusal> {
    let spore = weave.spores.iter().find(|spore| spore.id == end.spore).ok_or(WireRefusal::MissingPort)?;
    socket(spore, &end.port, direction)
}

/// Exact kinds, including explicitly declared alternatives on an inlet.
pub fn check_pair(output: Socket<'_>, input: Socket<'_>) -> Result<(), WireRefusal> {
    if output.direction != Direction::Out || input.direction != Direction::In {
        return Err(WireRefusal::Direction);
    }
    if !output.declaration_valid() || !input.declaration_valid() {
        return Err(WireRefusal::InvalidDeclaration);
    }
    let kind = output.wire_kinds().next().expect("an outlet has one kind");
    if !input.wire_kinds().any(|candidate| candidate == kind) {
        // a signal-level alternative the inlet names takes the wire in place of its own signal
        if input.also.contains(&output.signal) {
            return Ok(());
        }
        return Err(WireRefusal::Mismatch { output: kind, input: input.wire_kinds().collect() });
    }
    Ok(())
}

/// Check a proposed edit against one canonical canvas. Exclusions name the exact lifted or
/// replaceable threads. A boundary stub may occupy an inlet, but cannot supply a return path.
pub fn check_wire(
    weave: &Weave, from: &End, to: &End, excluded: impl Fn(&str) -> bool,
) -> Result<(), WireRefusal> {
    let input = endpoint(weave, to, Direction::In)?;
    check_pair(endpoint(weave, from, Direction::Out)?, input)?;
    if weave.threads.iter().any(|thread| &thread.from == from && &thread.to == to && !excluded(&thread.id)) {
        return Err(WireRefusal::Duplicate);
    }
    let occupied = || weave.threads.iter().any(|thread| &thread.to == to && !excluded(&thread.id))
        || weave.stubs.iter().any(|stub| stub.side == Direction::In && stub.local.as_ref() == Some(to)
            && !excluded(&stub.thread));
    if input.accepts == InterfaceAccepts::One && occupied() {
        return Err(WireRefusal::Occupied);
    }
    if from.spore == to.spore {
        return Err(WireRefusal::Cycle);
    }
    let spores: HashMap<_, _> = weave.spores.iter().map(|spore| (spore.id.as_str(), spore)).collect();
    let stubs: HashSet<_> = weave.stubs.iter().map(|stub| stub.thread.as_str()).collect();
    let mut links = HashMap::<&str, Vec<&str>>::new();
    for thread in &weave.threads {
        if excluded(&thread.id) || stubs.contains(thread.id.as_str())
            || !matches!(thread.crosses, None | Some(Transport::Same))
        {
            continue;
        }
        let (Some(a), Some(b)) = (spores.get(thread.from.spore.as_str()), spores.get(thread.to.spore.as_str()))
            else { continue };
        if a.family == Family::Far || b.family == Family::Far {
            continue;
        }
        if socket(a, &thread.from.port, Direction::Out).and_then(|output| {
            check_pair(output, socket(b, &thread.to.port, Direction::In)?)
        }).is_ok() {
            links.entry(&thread.from.spore).or_default().push(&thread.to.spore);
        }
    }
    if reach(&to.spore.as_str(), &from.spore.as_str(), |node| {
        links.get(*node).into_iter().flatten().copied()
    }) {
        return Err(WireRefusal::Cycle);
    }
    Ok(())
}

/// Validate a spore's Interface and the choices its faces make from it.
pub fn interface_problems(spore: &Spore) -> Vec<Problem> {
    let mut problems = Vec::new();
    let mut report = |text| problems.push(Problem { at: spore.id.clone(), severity: Severity::Error, text });
    let items = spore.interface.as_ref().map_or(&[][..], |interface| interface.items.as_slice());
    for item in items {
        if !Socket::from(item).kinds_valid() {
            report(format!("{}: invalid carried kinds for this Interface item.", item.id));
        }
        if !Socket::from(item).also_valid() && item.dir == Direction::In {
            report(format!("{}: lists its own signal.", item.id));
        }
        // only an inlet can go without (#1178): an outlet always gives what it gives
        if item.optional == Some(true) && item.dir != Direction::In {
            report(format!("{}: only an inlet can be optional.", item.id));
        }
        if item.also.as_deref().is_some_and(|also| !also.is_empty()) {
            if item.dir != Direction::In {
                report(format!("{}: only an inlet can list alternatives.", item.id));
            } else if item.also.as_deref().is_some_and(|also| also.contains(&item.signal)) {
                report(format!("{}: lists its own signal.", item.id));
            }
        }
        if matches!((item.min, item.max), (Some(min), Some(max)) if min > max) {
            report(format!("{}: minimum is above maximum.", item.id));
        }
        if let Some(value) = item.default {
            if item.min.is_some_and(|min| value < min) || item.max.is_some_and(|max| value > max) {
                report(format!("{}: default is outside its range.", item.id));
            }
        }
    }
    if let Some(faces) = &spore.faces {
        for entry in faces.spore.iter().flatten().chain(faces.inspector.iter().flatten()).chain(&faces.body) {
            match items.iter().find(|item| item.id == entry.item) {
                None => report(format!("{}: face item is missing from the Interface.", entry.item)),
                Some(item) if item.signal == Signal::Audio && entry.control.is_some() => {
                    report(format!("{}: audio cannot have a face control.", entry.item));
                }
                Some(_) => {}
            }
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn socket_of(signal: Signal, kinds: &[CarriedKind], direction: Direction) -> Socket<'_> {
        Socket { signal, kinds, also: &[], direction, accepts: InterfaceAccepts::One }
    }

    #[test]
    fn wire_kinds_are_exact_and_an_inlet_can_declare_alternatives() {
        let out = |signal, kinds| socket_of(signal, kinds, Direction::Out);
        let into = |signal, kinds| socket_of(signal, kinds, Direction::In);
        let video = out(Signal::Picture, &[CarriedKind::Video]);
        let scene = out(Signal::Scene, &[]);
        let frame = into(Signal::Picture, &[CarriedKind::Video, CarriedKind::Scene]);
        let still = into(Signal::Picture, &[CarriedKind::Still]);
        assert_eq!(check_pair(video, frame), Ok(()));
        assert_eq!(check_pair(scene, frame), Ok(()));
        assert_eq!(check_pair(video, still), Err(WireRefusal::Mismatch {
            output: WireKind::Carried(CarriedKind::Video), input: vec![WireKind::Carried(CarriedKind::Still)],
        }));
        for (from, to) in [
            (out(Signal::Picture, &[]), still),
            (out(Signal::Address, &[CarriedKind::Text]), into(Signal::Address, &[CarriedKind::Reference])),
            (out(Signal::Vote, &[]), into(Signal::Control, &[])),
            (out(Signal::Job, &[]), into(Signal::Event, &[])),
        ] {
            assert!(matches!(check_pair(from, to), Err(WireRefusal::Mismatch { .. })));
        }
        assert_eq!(check_pair(video, scene), Err(WireRefusal::Direction));
        assert_eq!(check_pair(out(Signal::Audio, &[CarriedKind::Still]), frame), Err(WireRefusal::InvalidDeclaration));
    }

    #[test]
    fn an_inlet_naming_an_alternative_signal_takes_it_in_place_of_its_own() {
        // #1206: the two looser wires declared on the inlet – an answer's vote feeds a value, a job ends a run
        let answer = socket_of(Signal::Vote, &[], Direction::Out);
        let job = socket_of(Signal::Job, &[], Direction::Out);
        let value = Socket { signal: Signal::Control, kinds: &[], also: &[Signal::Vote], direction: Direction::In, accepts: InterfaceAccepts::One };
        let on_event = Socket { signal: Signal::Event, kinds: &[], also: &[Signal::Job], direction: Direction::In, accepts: InterfaceAccepts::Many };
        assert_eq!(check_pair(answer, value), Ok(()), "a vote into the value inlet it feeds");
        assert_eq!(check_pair(job, on_event), Ok(()), "a job into the event inlet it ends");
        // its own signal still goes in, another does not
        assert_eq!(check_pair(socket_of(Signal::Control, &[], Direction::Out), value), Ok(()));
        assert!(matches!(check_pair(job, value), Err(WireRefusal::Mismatch { .. })));
        // only an inlet may name one, and never its own signal
        let misdeclared = Socket { direction: Direction::Out, signal: Signal::Control, kinds: &[], also: &[Signal::Vote], accepts: InterfaceAccepts::One };
        assert_eq!(check_pair(misdeclared, value), Err(WireRefusal::InvalidDeclaration));
        assert_eq!(check_pair(answer, Socket { signal: Signal::Vote, kinds: &[], also: &[Signal::Vote], direction: Direction::In, accepts: InterfaceAccepts::One }), Err(WireRefusal::InvalidDeclaration));
        let item: InterfaceItem = serde_json::from_value(serde_json::json!({
            "id": "answer", "label": "Answer", "signal": "control", "dir": "in", "also": ["vote"], "accepts": "one"
        })).unwrap();
        assert_eq!(serde_json::to_value(&item).unwrap()["also"], serde_json::json!(["vote"]));
        assert!(interface_problems(&optional_spore(serde_json::json!([item]))).is_empty());
        let bad = serde_json::from_value::<InterfaceItem>(serde_json::json!({
            "id": "out", "label": "Out", "signal": "control", "dir": "out", "also": ["vote"], "accepts": "one"
        })).unwrap();
        let problems = interface_problems(&optional_spore(serde_json::json!([bad])));
        assert_eq!(problems.iter().map(|p| p.text.as_str()).collect::<Vec<_>>(), ["out: only an inlet can list alternatives."]);
    }

    fn end(spore: &str, port: &str) -> End {
        End { spore: spore.into(), port: port.into() }
    }

    fn thread(id: &str, from: &str, to: &str) -> Thread {
        Thread {
            id: id.into(), from: end(from, "out"), to: end(to, "in"), signal: Signal::Event,
            label: None, home: None, crosses: None, count: None,
        }
    }

    fn canvas() -> Weave {
        let spores: Vec<_> = ["a", "b", "c", "outside", "old1", "old2"].into_iter().map(|id| json!({
            "id": id, "kind": "test", "family": if id == "outside" { "far" } else { "event" },
            "label": id, "address": id, "driver": "editor",
            "ports": [
                {"id": "in", "label": "in", "signal": "event", "dir": "in", "many": true, "hidden": true},
                {"id": "out", "label": "out", "signal": "event", "dir": "out"}
            ]
        })).collect();
        serde_json::from_value(json!({
            "scope": "creator", "context": "test", "levels": [], "spores": spores,
            "threads": [], "stubs": [], "problems": []
        })).unwrap()
    }

    #[test]
    fn only_a_new_local_return_path_refuses_a_proposal() {
        let mut weave = canvas();
        weave.threads = vec![thread("ab", "a", "b"), thread("bc", "b", "c"),
            thread("old-a", "old1", "old2"), thread("old-b", "old2", "old1"),
            thread("far-out", "c", "outside"), thread("far-in", "outside", "a")];
        let check = |from, to| check_wire(&weave, &end(from, "out"), &end(to, "in"), |_| false);
        assert_eq!(check("a", "c"), Ok(()));
        assert_eq!(check("a", "a"), Err(WireRefusal::Cycle));
        assert_eq!(check("c", "a"), Err(WireRefusal::Cycle));
        assert_eq!(check_wire(&weave, &end("c", "out"), &end("a", "in"), |id| id == "bc"), Ok(()));
        weave.threads[1].crosses = Some(Transport::Relay);
        assert_eq!(check_wire(&weave, &end("c", "out"), &end("a", "in"), |_| false), Ok(()));
    }

    fn optional_spore(items: serde_json::Value) -> Spore {
        serde_json::from_value(json!({
            "id": "s", "kind": "test", "family": "action", "label": "s", "address": "s", "driver": "deck",
            "ports": [], "interface": {"items": items}
        })).unwrap()
    }

    #[test]
    fn an_optional_inlet_is_stored_only_when_set_and_only_an_inlet_may_be_optional() {
        let sketch = json!({"id": "sketch", "label": "Sketch", "signal": "picture", "dir": "in", "kinds": ["still"], "accepts": "many"});
        // absent is required: an old document reads and writes back unchanged
        let item: InterfaceItem = serde_json::from_value(sketch.clone()).unwrap();
        assert_eq!(item.optional, None);
        assert_eq!(serde_json::to_value(&item).unwrap(), sketch);
        let mut optional = sketch.clone();
        optional["optional"] = json!(true);
        let item: InterfaceItem = serde_json::from_value(optional.clone()).unwrap();
        assert_eq!(item.optional, Some(true));
        assert_eq!(serde_json::to_value(&item).unwrap(), optional);
        assert!(interface_problems(&optional_spore(json!([optional]))).is_empty());
        // an outlet cannot be optional
        let out = json!({"id": "out", "label": "Video", "signal": "picture", "dir": "out", "kinds": ["video"], "accepts": "one", "optional": true});
        let problems = interface_problems(&optional_spore(json!([out])));
        assert_eq!(problems.iter().map(|p| p.text.as_str()).collect::<Vec<_>>(), ["out: only an inlet can be optional."]);
        // an optional inlet's kinds are still checked
        let wrong = json!({"id": "sketch", "label": "Sketch", "signal": "picture", "dir": "in", "kinds": ["text"], "accepts": "many", "optional": true});
        let problems = interface_problems(&optional_spore(json!([wrong])));
        assert_eq!(problems.iter().map(|p| p.text.as_str()).collect::<Vec<_>>(), ["sketch: invalid carried kinds for this Interface item."]);
    }

    #[test]
    fn an_optional_inlet_takes_only_its_kinds_like_a_required_one() {
        let video = Socket { signal: Signal::Picture, kinds: &[CarriedKind::Video], also: &[], direction: Direction::Out, accepts: InterfaceAccepts::One };
        let still = Socket { signal: Signal::Picture, kinds: &[CarriedKind::Still], also: &[], direction: Direction::Out, accepts: InterfaceAccepts::One };
        let sketch: InterfaceItem = serde_json::from_value(json!({"id": "sketch", "label": "Sketch", "signal": "picture",
            "dir": "in", "kinds": ["still"], "accepts": "one", "optional": true})).unwrap();
        assert_eq!(check_pair(still, Socket::from(&sketch)), Ok(()));
        assert_eq!(check_pair(video, Socket::from(&sketch)), Err(WireRefusal::Mismatch {
            output: WireKind::Carried(CarriedKind::Video), input: vec![WireKind::Carried(CarriedKind::Still)],
        }));
    }

    #[test]
    fn occupied_inlets_only_ignore_the_exact_excluded_edge() {
        let mut weave = canvas();
        weave.spores[1].ports[0].many = None;
        weave.threads = vec![thread("ab", "a", "b")];
        weave.stubs.push(serde_json::from_value(json!({
            "thread": "incoming", "side": "in", "local": {"spore": "b", "port": "in"},
            "label": "outside", "signal": "event"
        })).unwrap());
        let from = end("c", "out");
        let to = end("b", "in");
        assert_eq!(check_wire(&weave, &from, &to, |id| id == "ab"), Err(WireRefusal::Occupied));
        weave.stubs.clear();
        assert_eq!(check_wire(&weave, &from, &to, |_| false), Err(WireRefusal::Occupied));
        assert_eq!(check_wire(&weave, &from, &to, |id| id == "ab"), Ok(()));
    }
}
