//! The node graph core (CYBERDECKS.md §8, ossia score's model): nodes with typed ports – video (a GPU texture), audio
//! (a stereo block), control (one f32 per frame), event (#430: timed events, many to many, the event host's) – checked and ordered once at load. Each kind runs in one domain:
//! video nodes on the render thread per frame, audio nodes in the realtime callback per block, control nodes on the
//! frame thread. Control links into audio nodes cross threads as atomics (audio::Param); the FFT is an audio node with
//! control outputs (its samples cross through a lock-free ring).
use crate::modreg::{self, ModuleKind};
use crate::problem::Problems;
use crate::rig::address::{node_port, Address, Leaf};
use crate::scene::{LinkDef, Scene};
use anyhow::{bail, Result};
use protocol::event_rules::reach;
use protocol::spore_checks::{check_pair, Socket};
use protocol::spore_network::{CarriedKind, Direction, InterfaceAccepts, Signal};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortType {
    Video,
    Audio,
    Control,
    /// #430: a cable the engine's event host joins – many to many, one block late between modules, so it orders nothing
    Event,
}

impl PortType {
    pub(crate) fn from_wiring_name(name: &str) -> Option<Self> {
        [Self::Video, Self::Audio, Self::Control, Self::Event].into_iter()
            .find(|ty| ty.wiring_name() == name)
    }

    pub(crate) fn wiring_name(self) -> &'static str {
        match self {
            Self::Video => "video",
            Self::Audio => "audio",
            Self::Control => "control",
            Self::Event => "event",
        }
    }

    pub(crate) fn socket(self, direction: Direction) -> Socket<'static> {
        let (signal, kinds): (_, &[_]) = match self {
            Self::Video => (Signal::Picture, &[CarriedKind::Video]),
            Self::Audio => (Signal::Audio, &[]),
            Self::Control => (Signal::Control, &[]),
            Self::Event => (Signal::Event, &[]),
        };
        let accepts = match self {
            Self::Audio | Self::Event => InterfaceAccepts::Many,
            Self::Video | Self::Control => InterfaceAccepts::One,
        };
        Socket { direction, signal, kinds, also: &[], accepts }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Domain {
    Video,
    Audio,
    Control,
}

#[derive(Debug, Clone, Copy)]
pub struct Port {
    pub name: &'static str,
    pub ty: PortType,
    /// an audio port's channel count from the catalog (`any` = what the links carry, plan 2.6); None = not declared (a
    /// module's ports: the stereo pair of ABI v1)
    pub channels: Option<deck_catalog::Channels>,
    /// an event port's names: what its cables can carry (none for a built-in's port: a world node's filter is its `listen`)
    pub names: &'static [&'static str],
}

/// Every node kind the stage knows, built or not – a kind's implementation lives in its module (a cargo feature, #185:
/// modules.rs, deck-core's stage.rs table). A new kind = a variant here + its name + its ports + its block
/// (render.rs / audio / control.rs) + its line in that table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// procedural colour bars, rings and a grid – the S1 picture
    TestPattern,
    /// a fragment shader over its input (a built-in effect or a WGSL file)
    Shader,
    /// the window – the video sink
    Screen,
    /// a chapter's slices from the library API, one after the other (its dialog set in), over its `in` (or a dark,
    /// stretched copy of the slice); `text` = the current slice's caption on transparent, for an overlay
    Chapter,
    /// `top` over `in` (alpha), the top popping in when it changes, shaken by `shake`
    Overlay,
    /// a 3D space (space/, #188): a set's glTF and the deck's being – the running graph as a floating body – seen by an
    /// orbit camera; its inputs colour the being (hue, glow), light the set and kick its breath
    Space,
    /// a Live outlet (live/, #186): this deck's outlet's cells from the relay, drawn natively – the flat layers (slices,
    /// panels, pictures, text, colour) as one plane over `in` (the backdrop: a space node, where a cell has a 3D set),
    /// cross-faded on each cell change; `opacity` dims it
    Outlet,
    /// a video clip on the deck's own playback (deck-media, the `media` feature): `src`, looped, cover-fit
    Video,
    /// a low-frequency oscillator (control)
    Lfo,
    /// the tempo clock (tempo/, #181): bpm, beat, bar, phase, bar_phase, pulse – one per scene, its params set the
    /// clock (bpm, beats per bar, the source, the click, MIDI / OSC ports)
    Tempo,
    /// a metronome on the tempo clock: a short tick per beat, higher on the bar's first (while the click is on)
    Click,
    /// a band-limited oscillator (sine / saw / square / triangle), pitched by its `cv` input or `freq`
    Osc,
    /// white or pink noise through a lowpass
    Noise,
    /// two-operator FM
    Fm,
    /// a singing voice: a band-limited glottal source and breath noise through four formant filters, the vowel
    /// interpolated across a fixed table (engine voice.rs)
    Voice,
    /// a step sequencer: `cv` = pitch in Hz on the left channel, gate 0 / 1 on the right (modular CV in an audio port)
    Seq,
    /// a generated melody (#236, deck-events): a seeded random walk on a continuous pitch scale, on the tempo clock,
    /// written as seq's cv (pitch left, gate right) – `spread` 0 = the base held, 1 = ±`octaves`; `rate` = steps a
    /// beat; `glide` rides along for the voice. The same seed plays the same melody on every deck.
    Walk,
    /// generators rigged together (#236, deck-events' patch): its params hold the patch (`generator`, `edge`, `out`,
    /// `knobs`) – an arp on a walk, a pulse … –, its inputs a–d are the patch's knobs (unset = the patch's own values),
    /// its notes are written as seq's cv
    Events,
    /// a chapter's music track from the library API (cached, decoded with symphonia)
    ChapterMusic,
    /// four stereo inputs, a gain each
    Mixer,
    /// sound → control values: level, bass, mid, high (0–1)
    Fft,
    /// the device output – the audio sink
    AudioOut,
    /// a bus (plan 2.6): sums its inputs, a fader, mute / solo; sends are links out of `pre` / `out`, a folder bus sums its children
    Bus,
    /// an outlet: writes its input to an outlet group's / the device's channels
    Out,
    /// a panner: a mono source onto a speaker layout (equal power, VBAP, DBAP)
    Pan,
    /// a gain matrix between channel layouts (ITU-R BS.775 / Web Audio tables, or a custom matrix)
    Downmix,
    /// the explicit loop: `in` one block late
    Feedback,
    /// #430: a source from outside as a node (world.rs): its `source`, its name filter `listen`, one event output
    World,
    /// control helpers (the catalog's `internal` scope, #319): a one-pole smoother over `time` s, a product, a sum – what
    /// the rig lowering writes (a mixer strip's gain is a `mul`); no author places them, so they are not in `ALL`
    Smooth,
    Mul,
    Add,
    /// #492: one being on a stage of several holders (scene_resolve.rs writes it per character holder, internal like the
    /// helpers): the space draws it at the holder's spot, its inputs (hue, glow, pulse, bounce) are what its own rig maps
    /// to the being
    Look,
    /// a compiled module from the library (#280, modreg.rs): its ports come from its descriptor, not from this table;
    /// its scene name is `module:<name>`. Not in `ALL` – those are the kinds graph.rs defines.
    Module(ModuleKind),
}

impl Kind {
    /// every kind with its name in a scene: the `graph` kinds (`ALL`), then the internal control helpers
    const NAMES: [(&'static str, Kind); 32] = [
        ("test_pattern", Kind::TestPattern),
        ("shader", Kind::Shader),
        ("screen", Kind::Screen),
        ("chapter", Kind::Chapter),
        ("overlay", Kind::Overlay),
        ("space", Kind::Space),
        ("outlet", Kind::Outlet),
        ("video", Kind::Video),
        ("lfo", Kind::Lfo),
        ("tempo", Kind::Tempo),
        ("click", Kind::Click),
        ("osc", Kind::Osc),
        ("noise", Kind::Noise),
        ("fm", Kind::Fm),
        ("voice", Kind::Voice),
        ("seq", Kind::Seq),
        ("walk", Kind::Walk),
        ("events", Kind::Events),
        ("chapter_music", Kind::ChapterMusic),
        ("mixer", Kind::Mixer),
        ("fft", Kind::Fft),
        ("audio_out", Kind::AudioOut),
        ("bus", Kind::Bus),
        ("out", Kind::Out),
        ("pan", Kind::Pan),
        ("downmix", Kind::Downmix),
        ("feedback", Kind::Feedback),
        ("world", Kind::World),
        ("smooth", Kind::Smooth),
        ("mul", Kind::Mul),
        ("add", Kind::Add),
        ("look", Kind::Look),
    ];
    /// the `graph` kinds – what an author places (the catalog's `graph` scope, in its order)
    pub const ALL: [Kind; 28] = {
        let mut all = [Kind::Screen; 28];
        let mut i = 0;
        while i < 28 {
            all[i] = Kind::NAMES[i].1;
            i += 1;
        }
        all
    };

    pub fn parse(s: &str) -> Option<Kind> {
        match Kind::NAMES.iter().find(|(n, _)| *n == s) {
            Some(&(_, k)) => Some(k),
            None if s.starts_with(modreg::PREFIX) => modreg::lookup(s).map(Kind::Module),
            None => None,
        }
    }

    /// the kind's name in a scene
    pub fn name(self) -> &'static str {
        if let Kind::Module(m) = self {
            return m.spec().kind;
        }
        Kind::NAMES.iter().find(|&&(_, k)| k == self).map(|&(n, _)| n).expect("every kind has a name")
    }

    /// the kind's catalog entry (deck-catalog, #315): its domain, ports and parameters are the catalog's
    pub fn descriptor(self) -> Option<&'static deck_catalog::Descriptor> {
        match self {
            Kind::Module(_) => None,
            _ => deck_catalog::builtin(self.name()),
        }
    }

    pub fn domain(self) -> Domain {
        if let Kind::Module(m) = self {
            return m.spec().domain;
        }
        match self.descriptor().map(|d| d.domain) {
            Some(deck_catalog::Domain::Video) => Domain::Video,
            Some(deck_catalog::Domain::Control) => Domain::Control,
            _ => Domain::Audio,
        }
    }

    /// both port lists of every kind, built once from the catalog (indexed like `NAMES`)
    fn port_lists() -> &'static [(Vec<Port>, Vec<Port>)] {
        static LISTS: std::sync::OnceLock<Vec<(Vec<Port>, Vec<Port>)>> = std::sync::OnceLock::new();
        LISTS.get_or_init(|| {
            use deck_catalog::{static_str, Dir, PortType as T};
            let list = |d: &'static deck_catalog::Descriptor, dir: Dir| -> Vec<Port> {
                d.ports
                    .iter()
                    .filter(|p| p.dir == dir && p.ty != T::Instances)
                    .map(|p| Port {
                        name: static_str(&p.name),
                        channels: p.channels,
                        ty: match p.ty {
                            T::Audio | T::Cv => PortType::Audio,
                            T::Control => PortType::Control,
                            T::Event => PortType::Event,
                            T::Video => PortType::Video,
                            T::Instances => unreachable!("filtered: a table is drawn, not cabled"),
                        },
                        names: &[],
                    })
                    .collect()
            };
            Kind::NAMES
                .iter()
                .map(|(name, _)| {
                    let d = deck_catalog::builtin(name).unwrap_or_else(|| panic!("kind '{name}' is not in the catalog (deck-catalog)"));
                    (list(d, Dir::In), list(d, Dir::Out))
                })
                .collect()
        })
    }

    fn index(self) -> usize {
        Kind::NAMES.iter().position(|&(_, k)| k == self).expect("every built-in kind has a name")
    }

    pub fn inputs(self) -> &'static [Port] {
        match self {
            Kind::Module(m) => m.spec().inputs,
            _ => &Kind::port_lists()[self.index()].0,
        }
    }

    pub fn outputs(self) -> &'static [Port] {
        match self {
            Kind::Module(m) => m.spec().outputs,
            _ => &Kind::port_lists()[self.index()].1,
        }
    }

    pub fn input(self, name: &str) -> Option<usize> {
        self.inputs().iter().position(|p| p.name == name)
    }

    pub fn output(self, name: &str) -> Option<usize> {
        self.outputs().iter().position(|p| p.name == name)
    }

    /// the group a module's parameter `port` belongs to (deck_catalog::groups); a built-in's ports have none
    pub fn group(self, port: &str) -> Option<&'static str> {
        match self {
            Kind::Module(m) => m.spec().groups.iter().find(|(p, _)| *p == port).map(|&(_, g)| g),
            _ => None,
        }
    }

    /// a module's sections' pages in order; none without sections (and for a built-in)
    pub fn pages(self) -> &'static [crate::modreg::PageSpec] {
        match self {
            Kind::Module(m) => m.spec().pages,
            _ => &[],
        }
    }

    /// the page (`area/page`) a module's parameter `port` sits on
    pub fn page(self, port: &str) -> Option<&'static str> {
        self.pages().iter().find(|p| p.slots.contains(&Some(port))).map(|p| p.key)
    }
}

#[derive(Debug, Clone)]
pub struct Node {
    pub id: String,
    pub kind: Kind,
    pub params: toml::Table,
}

impl Node {
    pub fn f32(&self, key: &str, default: f32) -> f32 {
        match self.params.get(key) {
            Some(toml::Value::Float(f)) => *f as f32,
            Some(toml::Value::Integer(i)) => *i as f32,
            _ => default,
        }
    }

    pub fn str(&self, key: &str) -> Option<&str> {
        self.params.get(key).and_then(|v| v.as_str())
    }

    pub fn bool(&self, key: &str, default: bool) -> bool {
        self.params.get(key).and_then(|v| v.as_bool()).unwrap_or(default)
    }

    /// a list of strings (`hide = ["SM_Weihrauch"]`); anything else = empty
    pub fn strs(&self, key: &str) -> Vec<String> {
        let Some(toml::Value::Array(a)) = self.params.get(key) else { return Vec::new() };
        a.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect()
    }

    pub fn f32s(&self, key: &str) -> Vec<f32> {
        let Some(toml::Value::Array(a)) = self.params.get(key) else { return Vec::new() };
        a.iter()
            .filter_map(|v| v.as_float().map(|f| f as f32).or_else(|| v.as_integer().map(|i| i as f32)))
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    pub from: (usize, usize),
    pub to: (usize, usize),
    pub ty: PortType,
    pub scale: f32,
    pub offset: f32,
    /// an audio link's channel map as 0-based (source, target) pairs; empty = channel n to channel n (the scene's
    /// `map`, counted from 1)
    pub map: Vec<(u8, u8)>,
}

/// the most channels a port carries (plan 2.6)
pub const MAX_CHANNELS: usize = 32;

/// Audio and event inlets accept multiple cables; other inlets accept one.
pub fn accepts_multiple(ty: PortType) -> bool {
    ty.socket(Direction::In).accepts == InterfaceAccepts::Many
}

/// A checked graph: every link joins an output to an input of the same type, a control input has at most one link, an
/// audio input sums its links (in the scene's order), an event input takes any number of event cables (#430: each once,
/// with a name in common – world.rs), no cycles but through a `feedback` node; `order` is a topological order (sources first).
/// A module's control outputs with a `path` (ABI-V2 §5) are bound here: a path that names a node of the scene –
/// `<node>.<port>`, or `<track>:<node>.<port>` for the flattened rig's `<track>_<node>` – becomes a control link from the
/// output to that input (mode `set`: the output alone; `add`: the target's own value + the output; `mul`: its own value ×
/// the output), and the output holds a value until the module first writes it (`Graph::holds`: set → the target's own
/// value, add → 0, mul → 1). `<track>:@gain` binds to the strip input the module node's `@gain` table names (a code
/// rig's flatten writes it, #408); `@preset` (the deck applies it, #410) and a node the scene does not have stay
/// unbound – the rig's check refuses what does not resolve. A port the node lacks, or a target that already has a link,
/// is an error.
#[derive(Debug, Clone)]
pub struct Graph {
    pub nodes: Vec<Node>,
    pub links: Vec<Link>,
    pub order: Vec<usize>,
    /// ((node, output port), value): what a module's bound path output holds before the module writes it
    pub holds: Vec<((usize, usize), f32)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum GraphUse {
    Playback,
    Being,
}

impl Graph {
    /// A deck.graph describes the visible topology. It carries no executable world
    /// sources, patch definitions or subscriptions.
    #[cfg(feature = "being")]
    pub(crate) fn from_being_topology(g: &protocol::DeckGraph) -> Result<Graph> {
        use crate::scene::NodeDef;
        let mut scene = Scene::parse("")?;
        scene.nodes = g.nodes.iter().map(|n| NodeDef { id: n.id.clone(), kind: n.kind.clone(), params: toml::Table::new() }).collect();
        scene.links = g
            .links
            .iter()
            .map(|l| LinkDef { from: l.from.clone(), to: l.to.clone(), scale: l.scale.unwrap_or(1.0) as f32, offset: l.offset.unwrap_or(0.0) as f32, map: Vec::new() })
            .collect();
        Self::build_for(&scene, GraphUse::Being)
    }

    /// The scene's graph, checked as a graph. Whether a build carries the modules its kinds need is deck-native's check
    /// (its modules.rs, before it builds a scene); the space draws any kind. Every problem is listed at its node or
    /// link (problem.rs `Problems`), not the first alone (#432).
    pub fn build(scene: &Scene) -> Result<Graph> {
        Self::build_for(scene, GraphUse::Playback)
    }

    fn build_for(scene: &Scene, usage: GraphUse) -> Result<Graph> {
        let mut problems = Problems::default();
        let mut nodes = Vec::new();
        let mut by_id = HashMap::new();
        for n in &scene.nodes {
            let Some(kind) = Kind::parse(&n.kind) else {
                problems.push(format!("node '{}'", n.id), format!("unknown kind '{}'", n.kind));
                continue;
            };
            if by_id.contains_key(&n.id) {
                problems.push(format!("node '{}'", n.id), "its id is used twice");
                continue;
            }
            by_id.insert(n.id.clone(), nodes.len());
            nodes.push(Node { id: n.id.clone(), kind, params: n.params.clone() });
        }
        for n in nodes.iter().filter(|n| n.params.contains_key(crate::node_assets::PARAM)) {
            let slots = match n.kind {
                Kind::Module(k) => k.spec().assets,
                _ => {
                    problems.push(format!("node '{}'", n.id), "only a module node has asset slots");
                    continue;
                }
            };
            if let Err(says) = crate::node_assets::of(&n.params, slots) {
                for s in says {
                    problems.push(format!("node '{}'", n.id), s);
                }
            }
        }
        for n in nodes.iter().filter(|n| usage == GraphUse::Playback && n.kind == Kind::World) {
            if let Err(e) = crate::world::World::of(n) {
                problems.note(e);
            }
        }
        for sink in [Kind::Screen, Kind::AudioOut, Kind::Tempo, Kind::Space, Kind::Outlet] {
            if nodes.iter().filter(|n| n.kind == sink).count() > 1 {
                problems.push("", format!("a scene has at most one {sink:?} node"));
            }
        }
        let mut links = Vec::new();
        for l in &scene.links {
            match link_of(l, &nodes, &by_id, &links, usage) {
                Ok(link) => links.push(link),
                Err(says) => problems.push(format!("link {} → {}", l.from, l.to), says),
            }
        }
        if let Err(why) = check_lifecycle(&nodes, &links) {
            problems.push("canvas events", why);
        }
        let holds = bind_targets(&nodes, &by_id, &mut links, &mut problems);
        let order = match topo_order(nodes.len(), &links, &nodes) {
            Ok(order) => order,
            Err(e) => {
                problems.note(e);
                Vec::new()
            }
        };
        problems.into_result()?;
        Ok(Graph { nodes, links, order, holds })
    }

    /// the link into `node`'s input `port`, if any
    pub fn link_into(&self, node: usize, port: usize) -> Option<&Link> {
        self.links.iter().find(|l| l.to == (node, port))
    }

    pub fn first(&self, kind: Kind) -> Option<usize> {
        self.nodes.iter().position(|n| n.kind == kind)
    }
}

impl Link {
    /// Whether the link orders its two nodes. A control link out of an audio node (the FFT) or into one (a synth's
    /// param) crosses threads a frame late – the analyzer runs before the frame's control nodes, params are written
    /// after them – so it never orders, and feedback through it (FFT → synth → mix → FFT) is allowed, like a patch cable.
    pub fn orders(&self, nodes: &[Node]) -> bool {
        // an event arrives one block late at its frame: an event cable orders nothing, a loop through two modules is fine
        if self.ty == PortType::Event {
            return false;
        }
        // a link into a `feedback` node is read one block late: it orders nothing, so it closes a loop
        if self.ty == PortType::Audio && nodes[self.to.0].kind == Kind::Feedback {
            return false;
        }
        self.ty != PortType::Control
            || (nodes[self.from.0].kind.domain() != Domain::Audio && nodes[self.to.0].kind.domain() != Domain::Audio)
    }
}

/// a port's type in a sentence
fn type_words(ty: PortType) -> &'static str {
    match ty {
        PortType::Video => "video",
        PortType::Audio => "audio",
        PortType::Control => "a control value",
        PortType::Event => "an event port",
    }
}

/// One of the scene's links checked and resolved to ports (see `Graph`); `Err` says what is wrong, the caller names the link.
fn link_of(l: &LinkDef, nodes: &[Node], by_id: &HashMap<String, usize>, links: &[Link], usage: GraphUse) -> Result<Link, String> {
    let (fnode, fport) = node_port(&l.from);
    let (tnode, tport) = node_port(&l.to);
    let Some(&fi) = by_id.get(fnode) else { return Err(format!("no node '{fnode}'")) };
    let Some(&ti) = by_id.get(tnode) else { return Err(format!("no node '{tnode}'")) };
    let Some(fp) = nodes[fi].kind.output(fport) else { return Err(format!("{:?} has no output '{fport}'", nodes[fi].kind)) };
    let Some(tp) = nodes[ti].kind.input(tport) else { return Err(format!("{:?} has no input '{tport}'", nodes[ti].kind)) };
    let (fty, tty) = (nodes[fi].kind.outputs()[fp].ty, nodes[ti].kind.inputs()[tp].ty);
    if check_pair(fty.socket(Direction::Out), tty.socket(Direction::In)).is_err() {
        if fty == PortType::Event || tty == PortType::Event {
            return Err(format!(
                "'{fport}' is {} and '{tport}' is {} – an event cable joins two event ports; a level becoming an event (or the reverse) needs a node of its own",
                type_words(fty),
                type_words(tty)
            ));
        }
        return Err(format!("a {fty:?} output cannot feed a {tty:?} input"));
    }
    if fty == PortType::Event {
        event_cable(l, nodes, (fi, fp), (ti, tp), links, usage)?;
    }
    // several audio links into one input are summed (a bus, a mixer's channel), an event input hears all its
    // cables; a control input takes one
    if !accepts_multiple(fty) && links.iter().any(|x: &Link| x.to == (ti, tp)) {
        return Err("the input already has a link".into());
    }
    if !l.map.is_empty() && fty != PortType::Audio {
        return Err("only an audio link has a channel map".into());
    }
    let mut map = Vec::with_capacity(l.map.len());
    for &[s, t] in &l.map {
        if s == 0 || t == 0 || usize::from(s) > MAX_CHANNELS || usize::from(t) > MAX_CHANNELS {
            return Err(format!("the channel map names channels 1..={MAX_CHANNELS}, not {s} → {t}"));
        }
        map.push((s - 1, t - 1));
    }
    Ok(Link { from: (fi, fp), to: (ti, tp), ty: fty, scale: l.scale, offset: l.offset, map })
}

// The sound canvas publishes when an opted-in patch starts or refuses. Subscribing
// adds an implicit dependency between tracks, outside the ordinary signal graph.
fn check_lifecycle(nodes: &[Node], links: &[Link]) -> Result<(), String> {
    use crate::world::{Source, World, CANVAS_TRACK};
    let mut edges = Vec::new();
    for link in links.iter().filter(|l| l.ty == PortType::Event) {
        let source = &nodes[link.from.0];
        if source.kind != Kind::World || source.str("source") != Some("canvas") { continue; }
        let world = World::of(source).map_err(|why| why.to_string())?;
        let Source::Canvas(origin) = world.source else { continue };
        let target = &nodes[link.to.0];
        if target.kind != Kind::Events {
            return Err("A sound canvas notification needs a patch start inlet.".into());
        }
        // An instrument in isolation has no track assignment. Its compiled rig is checked again.
        if let Some(owner) = target.str(CANVAS_TRACK) {
            if !nodes.iter().any(|n| n.str(CANVAS_TRACK) == Some(&origin)
                && crate::world::sound_events(n.kind.name(), &n.params).contains(&world.listen[0].as_str())) {
                return Err(format!("The canvas track:{origin} has no active event source."));
            }
            edges.push((origin, owner.to_string()));
        }
    }
    for (origin, target) in &edges {
        if reach(&target.as_str(), &origin.as_str(), |at| {
            edges.iter()
                .filter_map(|(from, to)| (from.as_str() == *at).then_some(to.as_str()))
                .collect::<Vec<_>>()
        }) {
            return Err(format!("This listener would close a canvas loop through {origin} and {target}."));
        }
    }
    Ok(())
}

/// An event cable checked (#430): one link per pair, not into itself, no scale or offset, and a name both ends share – a
/// cable nothing can pass on is the core's refusal, not a silent input.
fn event_cable(l: &LinkDef, nodes: &[Node], from: (usize, usize), to: (usize, usize), links: &[Link], usage: GraphUse) -> Result<(), String> {
    if from.0 == to.0 {
        return Err("a node does not hear its own events (an echo would feed itself forever)".into());
    }
    if links.iter().any(|x| x.from == from && x.to == to) {
        return Err("this event cable is there already".into());
    }
    if l.scale != 1.0 || l.offset != 0.0 {
        return Err("an event cable has no scale or offset".into());
    }
    // A world's event names and a patch's start are absent from deck.graph.
    // The body can draw this typed cable without resolving either one.
    if usage == GraphUse::Being && nodes[from.0].kind == Kind::World {
        return Ok(());
    }
    // An opted-in start can receive a local press, a filtered MIDI note, a DMX threshold crossing, a motion
    // shake or a sound canvas event. It is never a relay inlet.
    if nodes[to.0].kind == Kind::Events {
        let source = &nodes[from.0];
        if source.kind != Kind::World {
            return Err("This patch start takes By hand, local MIDI, a DMX threshold, a motion shake or a sound canvas event.".into());
        }
        let world = crate::world::World::of(source).map_err(|why| why.to_string())?;
        let dmx = matches!(&world.source, crate::world::Source::Dmx { .. })
            && world.listen.iter().any(|name| name == deck_events::adapters::dmx::CROSS);
        if !world.local_note_start() && !dmx {
            return Err("This patch start takes By hand, local MIDI, a DMX threshold, a motion shake or a sound canvas event.".into());
        }
        let target = &nodes[to.0];
        let start = target.str("start").ok_or("This patch has no start input configured.")?;
        let patch = deck_events::patch::Patch::from_table(&target.params)?;
        let mut names = deck_events::Names::new();
        let notes = deck_events::patch::NoteNames::new(&mut names);
        let built = patch.build(notes, &mut names)?;
        patch.start_input(start, &built)?;
        return Ok(());
    }
    let names = |n: &Node, port: &Port| -> Result<Vec<String>, String> {
        Ok(if n.kind == Kind::World { crate::world::World::of(n).map_err(|e| format!("{e:#}"))?.listen } else { port.names.iter().map(|s| s.to_string()).collect() })
    };
    let (out, inp) = (&nodes[from.0], &nodes[to.0]);
    let (sends, takes) = (names(out, &out.kind.outputs()[from.1])?, names(inp, &inp.kind.inputs()[to.1])?);
    if !crate::world::shares_a_name(&sends, &takes) {
        return Err(format!("it sends {} and the input takes {} – no event can pass", sends.join(", "), takes.join(", ")));
    }
    Ok(())
}

/// The module path outputs bound to the scene's inputs (see `Graph`): links appended, the holds returned, a target that
/// does not fit listed in `problems` at its node.
fn bind_targets(nodes: &[Node], by_id: &HashMap<String, usize>, links: &mut Vec<Link>, problems: &mut Problems) -> Vec<((usize, usize), f32)> {
    let mut holds = Vec::new();
    for (mi, m) in nodes.iter().enumerate() {
        let Kind::Module(kind) = m.kind else { continue };
        // #492: a code rig among several on one stage – its slots carry its holder's prefix (`<holder>_`)
        let slots = m.params.get(crate::rig::policy::SLOTS).and_then(|v| v.as_str()).unwrap_or_default();
        for &(out, path, mode) in kind.spec().targets {
            // the descriptor's target is an address (rig/address.rs): `<track>:<node>.<port>` → the flattened
            // `<track>_<node>`; `<track>:@gain` → the strip the node's `@gain` table names (a code rig's flatten writes
            // it, #408); `<node>.<port>` a node of the scene. Another member (`@preset`, the deck's, #410), the being, the
            // policy or no address at all bind nothing here – the rig's check judges the path.
            let (id, port) = match Address::leaf(path) {
                Ok(Leaf::Member { track, member }) if member == "gain" => {
                    let strip = m.params.get(crate::rig::policy::GAIN_TABLE).and_then(|t| t.get(track.as_str())).and_then(|v| v.as_str());
                    let Some((node, port)) = strip.map(node_port) else { continue };
                    (node.to_owned(), port.to_owned())
                }
                Ok(Leaf::Port { track: Some(track), node, port }) => (format!("{slots}{track}_{node}"), port),
                // a node of the scene: the rig's own under its prefix, else one the holders share (out, tempo)
                Ok(Leaf::Port { track: None, node, port }) if by_id.contains_key(&format!("{slots}{node}")) => (format!("{slots}{node}"), port),
                Ok(Leaf::Port { track: None, node, port }) => (node, port),
                _ => continue,
            };
            let Some(&ti) = by_id.get(&id) else { continue };
            let t = &nodes[ti];
            let Some(tp) = t.kind.input(&port).filter(|&k| t.kind.inputs()[k].ty == PortType::Control) else {
                problems.push(format!("node '{}'", m.id), format!("its output '{}' drives '{path}' – '{}' has no control input '{port}'", kind.spec().outputs[out].name, t.id));
                continue;
            };
            if links.iter().any(|l| l.to == (ti, tp)) {
                problems.push(format!("node '{}'", m.id), format!("its output '{}' drives '{path}', which already has a link", kind.spec().outputs[out].name));
                continue;
            }
            let own = t.f32(&port, crate::params::default_for(t.kind, &port));
            let (scale, offset, hold) = match mode {
                deck_catalog::Mode::Set => (1.0, 0.0, own),
                deck_catalog::Mode::Add => (1.0, own, 0.0),
                deck_catalog::Mode::Mul => (own, 0.0, 1.0),
            };
            links.push(Link { from: (mi, out), to: (ti, tp), ty: PortType::Control, scale, offset, map: Vec::new() });
            holds.push(((mi, out), hold));
        }
    }
    holds
}

/// Kahn's algorithm over the ordering links, stable by declaration order (the scene's order wins among independent nodes)
fn topo_order(n: usize, links: &[Link], nodes: &[Node]) -> Result<Vec<usize>> {
    let links: Vec<&Link> = links.iter().filter(|l| l.orders(nodes)).collect();
    let mut indeg = vec![0usize; n];
    for l in &links {
        indeg[l.to.0] += 1;
    }
    let mut order = Vec::with_capacity(n);
    let mut done = vec![false; n];
    while order.len() < n {
        let Some(next) = (0..n).find(|&i| !done[i] && indeg[i] == 0) else {
            // name the loop: from a node that waits, walk back along waiting predecessors until one repeats
            let mut walk = vec![(0..n).find(|&i| !done[i]).expect("a node is left")];
            let ring = loop {
                let cur = *walk.last().expect("not empty");
                let before = links.iter().find(|l| l.to.0 == cur && !done[l.from.0]).map(|l| l.from.0).expect("a waiting node has a waiting predecessor");
                if let Some(at) = walk.iter().position(|&w| w == before) {
                    break walk[at..].to_vec();
                }
                walk.push(before);
            };
            let ids: Vec<&str> = ring.iter().rev().map(|&i| nodes[i].id.as_str()).collect();
            bail!("the graph has a cycle: {} → {} (a loop on purpose goes through a `feedback` node)", ids.join(" → "), ids[0]);
        };
        done[next] = true;
        order.push(next);
        for l in links.iter().filter(|l| l.from.0 == next) {
            indeg[l.to.0] -= 1;
        }
    }
    Ok(order)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn graph(text: &str) -> Result<Graph> {
        Graph::build(&Scene::parse(text)?)
    }

    /// #252: the default scene idles – a picture, no sound
    #[test]
    fn the_idle_scene_has_no_audio() {
        let g = Graph::build(&Scene::parse(crate::scene::IDLE_SCENE).unwrap()).unwrap();
        assert!(g.nodes.iter().all(|n| n.kind.domain() != Domain::Audio));
        assert!(g.nodes.iter().any(|n| n.str("effect") == Some("fireflies")));
    }

    #[test]
    fn the_madness_scene_builds_in_order() {
        let g = Graph::build(&Scene::parse(crate::scene::MADNESS_SCENE).unwrap()).unwrap();
        assert!(g.links.iter().any(|l| !l.orders(&g.nodes)), "the scene's FFT feedback");
        for l in g.links.iter().filter(|l| l.orders(&g.nodes)) {
            let pos = |i| g.order.iter().position(|&x| x == i).unwrap();
            assert!(pos(l.from.0) < pos(l.to.0), "{l:?}");
        }
    }

    #[test]
    fn type_mismatch_is_an_error() {
        let e = graph(
            "[[node]]\nid=\"o\"\nkind=\"osc\"\n[[node]]\nid=\"s\"\nkind=\"screen\"\n[[link]]\nfrom=\"o\"\nto=\"s.in\"\n",
        )
        .unwrap_err();
        assert!(e.to_string().contains("cannot feed"), "{e}");
    }

    #[test]
    fn a_canvas_lifecycle_loop_is_an_error() {
        use crate::world::CANVAS_TRACK;

        let world = |track: &str| {
            let mut params = toml::Table::new();
            params.insert("source".into(), "canvas".into());
            params.insert("address".into(), format!("track:{track}").into());
            params.insert("listen".into(), toml::Value::Array(vec![protocol::canvas_events::STARTED.into()]));
            Node { id: format!("canvas-{track}"), kind: Kind::World, params }
        };
        let events = |track: &str| {
            let mut params = toml::Table::new();
            params.insert("start".into(), "notes.notes".into());
            params.insert(CANVAS_TRACK.into(), track.into());
            Node { id: format!("events-{track}"), kind: Kind::Events, params }
        };
        let nodes = vec![world("a"), events("b"), world("b"), events("a")];
        let link = |from, to| Link { from: (from, 0), to: (to, 0), ty: PortType::Event, scale: 1.0, offset: 0.0, map: vec![] };
        let links = vec![link(0, 1), link(2, 3)];
        let why = check_lifecycle(&nodes, &links).unwrap_err();
        assert_eq!(why, "This listener would close a canvas loop through a and b.");
    }

    #[test]
    fn cycles_are_errors() {
        let e = graph(
            "[[node]]\nid=\"a\"\nkind=\"lfo\"\n[[node]]\nid=\"b\"\nkind=\"lfo\"\n\
             [[link]]\nfrom=\"a\"\nto=\"b.rate\"\n[[link]]\nfrom=\"b\"\nto=\"a.rate\"\n",
        )
        .unwrap_err();
        assert!(e.to_string().contains("cycle"), "{e}");
    }

    #[test]
    fn unknown_ports_and_double_links_are_errors() {
        let two = "[[node]]\nid=\"a\"\nkind=\"lfo\"\n[[node]]\nid=\"b\"\nkind=\"lfo\"\n";
        assert!(graph(&format!("{two}[[link]]\nfrom=\"a.nope\"\nto=\"b.rate\"\n")).is_err());
        assert!(graph(&format!("{two}[[link]]\nfrom=\"a\"\nto=\"b.rate\"\n[[link]]\nfrom=\"a\"\nto=\"b.rate\"\n")).is_err());
        assert!(graph("[[node]]\nid=\"a\"\nkind=\"blender\"\n").is_err());
    }

    /// #432: a build lists every problem at its link or node, not the first alone; one problem reads as before
    #[test]
    fn every_problem_is_listed_at_its_link_or_node() {
        let two = "[[node]]\nid=\"a\"\nkind=\"lfo\"\n[[node]]\nid=\"b\"\nkind=\"lfo\"\n[[node]]\nid=\"c\"\nkind=\"blender\"\n";
        let e = graph(&format!("{two}[[link]]\nfrom=\"a.nope\"\nto=\"b.rate\"\n[[link]]\nfrom=\"a\"\nto=\"nobody.rate\"\n")).unwrap_err();
        let listed = crate::problem::listed(&e);
        let ats: Vec<&str> = listed.iter().map(|p| p.at.as_str()).collect();
        assert_eq!(ats, ["node 'c'", "link a.nope → b.rate", "link a → nobody.rate"], "{listed:?}");
        assert_eq!(listed[0].says, "unknown kind 'blender'");
        assert_eq!(listed[2].says, "no node 'nobody'");
        assert_eq!(e.to_string(), "node 'c': unknown kind 'blender'; link a.nope → b.rate: Lfo has no output 'nope'; link a → nobody.rate: no node 'nobody'");
        let one = graph(&format!("{two}[[link]]\nfrom=\"a\"\nto=\"b.rate\"\n[[link]]\nfrom=\"a\"\nto=\"b.rate\"\n").replace("[[node]]\nid=\"c\"\nkind=\"blender\"\n", "")).unwrap_err();
        assert_eq!(one.to_string(), "link a → b.rate: the input already has a link");
    }

    #[test]
    fn params_read_ints_as_floats() {
        let g = graph("[[node]]\nid=\"s\"\nkind=\"seq\"\nbpm=120\nsteps=[60, 0, 62.5]\n").unwrap();
        assert_eq!(g.nodes[0].f32("bpm", 0.0), 120.0);
        assert_eq!(g.nodes[0].f32s("steps"), vec![60.0, 0.0, 62.5]);
    }
}
