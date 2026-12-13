//! Read-only projection of the core's rig wiring as one level of the Spores contract.
use super::{address::Address, bundle::{Knob, Played}, wiring::{Level, View, Wiring}};
use crate::graph::{Kind, PortType};
use crate::world::{camera_sensor, CAMERA_EVENTS, CAMERA_SENSOR};
use deck_module::Sensor;
use protocol::spore_checks::{self, Socket, SporeAddition, WireRefusal};
use protocol::spore_network as sp;
use protocol::spore_text::Language;

/// The motion spore's kind in the one add list (#1255): a world node that reads the phone's motion.
pub const MOTION_KIND: &str = "event:motion";

fn signal(port_type: &str) -> Option<sp::Signal> {
    Some(PortType::from_wiring_name(port_type)?.socket(sp::Direction::Out).signal)
}

fn interface_item(name: &str, socket: Socket<'_>) -> sp::InterfaceItem {
    sp::InterfaceItem {
        id: name.into(), label: name.into(), signal: socket.signal, dir: socket.direction,
        kinds: (!socket.kinds.is_empty()).then(|| socket.kinds.to_vec()),
        min: None, max: None, default: None, value: None, unit: None, text: None, optional: None, also: None, accepts: socket.accepts,
    }
}

fn control_item(kind: Kind, port: &str, id: &str, exposed: Option<&Knob>) -> sp::InterfaceItem {
    let mut item = interface_item(id, PortType::Control.socket(sp::Direction::In));
    let spec = crate::params::spec(kind, port);
    let (min, max) = exposed.map_or((spec.min, spec.max), |knob| (knob.min, knob.max));
    let default = spec.default.max(min).min(max);
    item.label = exposed.and_then(|knob| super::bundle::pick_label(&knob.label, "en")).unwrap_or(port).into();
    item.min = min.is_finite().then_some(f64::from(min));
    item.max = max.is_finite().then_some(f64::from(max));
    item.default = default.is_finite().then_some(f64::from(default));
    item.value = exposed.map(|knob| knob.value).filter(|value| value.is_finite()).map(f64::from);
    item
}

/// A sound node kind's Interface before it is placed in a rig: what its spore declares.
pub fn kind_items(kind: Kind) -> Vec<sp::InterfaceItem> {
    [(sp::Direction::In, kind.inputs()), (sp::Direction::Out, kind.outputs())]
        .into_iter().flat_map(|(dir, ports)| ports.iter().map(move |port| {
            if port.ty == PortType::Control && dir == sp::Direction::In {
                control_item(kind, port.name, port.name, None)
            } else {
                interface_item(port.name, port.ty.socket(dir))
            }
        }))
        .collect()
}

pub(super) fn add_interfaces(played: &Played, wiring: &Wiring, level: &Level, view: &mut View) {
    for node in &mut view.nodes {
        if let Some(world) = node.world.as_mut().filter(|world| world.source == "camera") {
            let id = match level {
                Level::Rig => node.id.clone(),
                Level::Track(track) => format!("{track}_{}", node.id),
                Level::Node(id) => id.clone(),
            };
            world.address = played.nodes.iter().find(|source| source.id == id)
                .and_then(|source| source.params.get(CAMERA_SENSOR)?.as_str())
                .map(str::to_owned);
        }
        let track = match level {
            Level::Rig if node.kind == "track" => node.id.as_str(),
            Level::Track(track) => track,
            Level::Node(id) => match wiring.nodes.iter().find(|n| &n.id == id) {
                Some(n) if !n.track.is_empty() => n.track.as_str(),
                _ => continue,
            },
            _ => continue,
        };
        let prefix = format!("{track}_");
        let sources = || wiring.nodes.iter().filter(|n| n.track == track);
        let has_exposed_items = sources().any(|n| played.knobs.iter().any(|k| {
            k.path.rsplit_once('.').is_some_and(|(id, _)| id == n.id)
        }));
        let mut items = Vec::new();
        for source in sources() {
            let id = source.id.strip_prefix(&prefix).unwrap_or(&source.id);
            if node.kind != "track" && id != node.id { continue; }
            let Some(kind) = Kind::parse(&source.kind) else { continue };
            for port in kind.inputs().iter().filter(|p| p.ty == PortType::Control) {
                let path = format!("{}.{}", source.id, port.name);
                let exposed = played.knobs.iter().find(|knob| knob.path == path);
                if has_exposed_items && exposed.is_none() { continue; }
                let id = (node.kind == "track").then(|| format!("{id}.{}", port.name));
                items.push(control_item(kind, port.name, id.as_deref().unwrap_or(port.name), exposed));
            }
        }
        for (dir, ports) in [(sp::Direction::In, &node.inputs), (sp::Direction::Out, &node.outputs)] {
            for port in ports {
                let Some(ty) = PortType::from_wiring_name(port.ty) else { continue };
                if ty == PortType::Control || items.iter().any(|item| item.id == port.name) { continue; }
                items.push(interface_item(&port.name, ty.socket(dir)));
            }
        }
        // #1255: a motion or camera spore's values are its control outlets, by deck-core's addresses (A6)
        if let Some(world) = &node.world {
            for address in world.sensor_values() {
                let mut item = interface_item(address, PortType::Control.socket(sp::Direction::Out));
                item.label = address.split_once(':').map_or(*address, |(_, name)| name).into();
                items.push(item);
            }
        }
        if !items.is_empty() {
            node.interface = Some(sp::Interface { items });
        }
    }
}

fn level_address(level: &str) -> String {
    if level == "rig" {
        "rig".into()
    } else {
        format!("rig/{level}")
    }
}

fn language_word(language: Language, en: &'static str, de: &'static str) -> &'static str {
    if matches!(language, Language::German) { de } else { en }
}

pub fn rig_weave(view: &View) -> sp::Weave {
    rig_weave_with_language(view, Language::English)
}

pub(super) fn rig_weave_with_language(view: &View, language: Language) -> sp::Weave {
    let levels: Vec<_> = view.levels.iter().map(|level| sp::Level {
        label: level.split_once(':').map_or(level.as_str(), |(_, label)| label).into(),
        address: level_address(level),
    }).collect();
    let context = levels.last().map_or_else(|| level_address("rig"), |level| level.address.clone());
    let spores = view.nodes.iter().map(|node| {
        let is_track = node.kind == "track";
        let enter = if is_track {
            Some(level_address(&format!("track:{}", node.id)))
        } else if node.kind != "space" && !view.levels.last().is_some_and(|level| level.starts_with("module:")) {
            let id = if view.context.is_empty() { node.id.clone() } else { format!("{}:{}", view.context, node.id) };
            Some(level_address(&format!("module:{id}")))
        } else { None };
        let address = enter.clone().unwrap_or_else(|| format!("{context}/{}", node.id));
        let mut interface = node.interface.clone();
        let camera = node.world.as_ref().filter(|world| world.source == "camera")
            .and_then(|world| world.address.as_deref()).and_then(camera_sensor);
        let motion = node.world.as_ref().is_some_and(|world| world.source == "motion");
        let mut ports = Vec::new();
        for (dir, pins) in [(sp::Direction::In, &node.inputs), (sp::Direction::Out, &node.outputs)] {
            for pin in pins {
                let Some(ty) = PortType::from_wiring_name(pin.ty) else { continue };
                // The engine fills the generic World value outlet only for far and DMX sources.
                if (camera.is_some() || motion) && dir == sp::Direction::Out && pin.name == "value" { continue; }
                let socket = ty.socket(dir);
                let threshold_port = dir == sp::Direction::Out && pin.name == "events"
                    && node.world.as_ref().is_some_and(|world| world.source == "dmx");
                let label = if threshold_port { "threshold".into() }
                    else if camera.is_some() && dir == sp::Direction::Out && pin.name == "events" {
                        language_word(language, "Blink", "Blinzeln").into()
                    } else if motion && dir == sp::Direction::Out && pin.name == "events" {
                        language_word(language, "Shake", "Schütteln").into()
                    } else { pin.name.clone() };
                ports.push(sp::Port { id: pin.name.clone(), label, signal: socket.signal, dir,
                    hidden: None, matter: None, many: (socket.accepts == sp::InterfaceAccepts::Many).then_some(true) });
                if !socket.kinds.is_empty() {
                    let items = &mut interface.get_or_insert_with(|| sp::Interface { items: Vec::new() }).items;
                    if !items.iter().any(|item| item.id == pin.name && item.dir == dir) {
                        items.push(interface_item(&pin.name, socket));
                    }
                }
            }
        }
        if let Some(interface) = &interface {
            for item in &interface.items {
                if !ports.iter().any(|p| p.id == item.id && p.dir == item.dir) {
                    ports.push(sp::Port { id: item.id.clone(), label: item.label.clone(), signal: item.signal,
                        dir: item.dir, many: Some(item.accepts == sp::InterfaceAccepts::Many), hidden: None, matter: None });
                }
            }
        }
        let family = if is_track { sp::Family::Container } else if node.world.is_some() { sp::Family::Event } else { sp::Family::Sound };
        let label = node.world.as_ref().map(|world| match world.source {
            "hand" => language_word(language, "By hand", "Von Hand").to_string(),
            "motion" => language_word(language, "Motion", "Bewegung").to_string(),
            "canvas" => format!("{} · {}", world.address.as_deref().unwrap_or(""), world.listen.join(", ")),
            "far" | "target" => world.address.clone().unwrap_or_else(|| node.id.clone()),
            "camera" => match camera {
                Some(Sensor::CameraFace) => language_word(language, "Camera · face", "Kamera · Gesicht").into(),
                Some(Sensor::CameraMotion) => language_word(language, "Camera · movement", "Kamera · Bewegung").into(),
                _ => format!("{} · {}", world.source, world.listen.join(", ")),
            },
            "midi" => world.channel.map_or_else(|| world.listen.join(", "), |channel|
                format!("{} · {} {channel}", world.listen.join(", "), language_word(language, "channel", "Kanal"))),
            "dmx" => {
                let channel = world.dmx_channel.map_or_else(|| "?".into(), |channel| channel.to_string());
                match world.universe {
                    Some(universe) => format!("dmx · universe {universe} · channel {channel}"),
                    None => format!("dmx · channel {channel}"),
                }
            }
            _ => format!("{} · {}", world.source, world.listen.join(", ")),
        }).unwrap_or_else(|| node.id.clone());
        sp::Spore { id: node.id.clone(), kind: node.kind.clone(), family, label,
            address, driver: sp::Driver::Deck, ports, enter, can_open_editor: None, detail: node.world.as_ref().map(|world| match world.source {
                "hand" => language_word(language, "Here · GUI", "Hier · GUI").into(),
                "far" => format!("{} · {}", language_word(language, "Network · no live relay input in this editor", "Netzwerk · kein Live-Relay-Eingang in diesem Editor"), world.listen.join(", ")),
                _ => format!("{} · {}", language_word(language, "Here", "Hier"), world.source),
            }), clearance: None, picture: None, interface, faces: view.authored_faces.get(&super::spore_face::face_key(view, node)).map(sp::Faces::from), home: None }
    }).collect();
    let end = |i: usize, port: &str| Some(sp::End { spore: view.nodes.get(i)?.id.clone(), port: port.into() });
    let home = |id| view.authored_homes.get(id).cloned().flatten();
    let mut threads: Vec<_> = view.links.iter().filter_map(|link| {
        Some(sp::Thread { id: link.id.to_string(), from: end(link.from, &link.out)?, to: end(link.to, &link.input)?,
            signal: signal(link.ty)?, label: None, home: home(link.id), crosses: None, count: None })
    }).collect();
    let mut problems = Vec::new();
    let stubs = view.stubs.iter().filter_map(|stub| {
        let signal = signal(stub.ty)?;
        let side = if stub.input { sp::Direction::In } else { sp::Direction::Out };
        let local = end(stub.node, &stub.port)?;
        let thread = stub.id.to_string();
        let (far, crosses) = if signal == sp::Signal::Audio {
            if stub.bus.is_none() {
                problems.push(sp::Problem { at: thread.clone(), severity: sp::Severity::Warning,
                    text: "The audio width is resolved when the bus is built.".into() });
            }
            if stub.input && stub.bus.as_ref().is_some_and(|bus| bus.label.is_empty()) {
                problems.push(sp::Problem { at: thread.clone(), severity: sp::Severity::Warning,
                    text: language.text().unknown_incoming_audio_bus.into() });
            }
            (None, None)
        } else {
            match Address::parse(&stub.other) {
                Ok(address) => {
                    let transport = if address.is_relative() { sp::Transport::Same } else { sp::Transport::Relay };
                    (Some(address.to_string()), Some(transport))
                }
                Err(why) => {
                    problems.push(sp::Problem { at: thread.clone(), severity: sp::Severity::Warning, text: why });
                    (None, None)
                }
            }
        };
        if let Some(home) = home(stub.id) {
            let remote = sp::End { spore: format!("far:{thread}"), port: stub.other.clone() };
            let (from, to) = if stub.input { (remote, local.clone()) } else { (local.clone(), remote) };
            threads.push(sp::Thread { id: thread.clone(), from, to, signal, label: None, home: Some(home), crosses, count: None });
        }
        Some(sp::Stub { thread, side, far, label: stub.port.clone(), signal, bus: stub.bus.clone(), local: Some(local), crosses })
    }).collect();
    sp::Weave { scope: sp::Scope::Rig, toons: None, context, levels, spores, threads, stubs, problems, canvas: None, home: None }
}

/// One of a carried rig's ports as its card names it: the played node without its spot's prefix and the port
/// (`tone_osc.freq`), deduplicated by identity and direction (#1226 U9).
fn carried_port(ports: &mut Vec<sp::Port>, prefix: &str, end: &sp::End, signal: sp::Signal, dir: sp::Direction) -> String {
    let local = end.spore.strip_prefix(prefix).unwrap_or(&end.spore);
    let id = format!("{local}.{}", end.port);
    if !ports.iter().any(|port| port.id == id && port.dir == dir) {
        ports.push(sp::Port { id: id.clone(), label: id.clone(), signal, dir, hidden: None, many: None, matter: None });
    }
    id
}

/// Fold each rig this one carries into one card on the carrier's canvas (#1226 U9): the part is a spore of its own at the
/// spot it hangs at (`part:<spot>`), the carrier's cables into it land on the card's ports, and a cable inside the part
/// stays inside it – the part's own inside is its bundle's canvas, not this one's. `carried` is (spot, subject) per
/// `attach`; a spot whose part did not play has no nodes here, so it gives no card (the play's note says why).
pub(super) fn fold_carried(weave: &mut sp::Weave, carried: &[(String, String)]) {
    for (spot, subject) in carried {
        let prefix = format!("{spot}_");
        let inside: std::collections::HashSet<String> = weave.spores.iter()
            .filter(|spore| spore.id.starts_with(&prefix))
            .map(|spore| spore.id.clone()).collect();
        if inside.is_empty() {
            continue;
        }
        let card = format!("part:{spot}");
        let mut ports: Vec<sp::Port> = Vec::new();
        let mut internal = std::collections::HashSet::new();
        weave.threads.retain_mut(|thread| {
            let from = inside.contains(&thread.from.spore);
            let to = inside.contains(&thread.to.spore);
            if from && to {
                internal.insert(thread.id.clone());
                return false;
            }
            if from {
                thread.from = sp::End { spore: card.clone(), port: carried_port(&mut ports, &prefix, &thread.from, thread.signal, sp::Direction::Out) };
            }
            if to {
                thread.to = sp::End { spore: card.clone(), port: carried_port(&mut ports, &prefix, &thread.to, thread.signal, sp::Direction::In) };
            }
            true
        });
        weave.stubs.retain_mut(|stub| {
            if internal.contains(&stub.thread) {
                return false;
            }
            let dir = stub.side;
            let port = match stub.local.as_ref().filter(|local| inside.contains(&local.spore)) {
                Some(local) => carried_port(&mut ports, &prefix, local, stub.signal, dir),
                None => return true,
            };
            stub.local = Some(sp::End { spore: card.clone(), port });
            true
        });
        weave.spores.retain(|spore| !inside.contains(&spore.id));
        if let Some(placed) = weave.canvas.as_mut().and_then(|canvas| canvas.placed.as_mut()) {
            placed.retain(|id, _| !inside.contains(id));
        }
        // a problem of a cable or a node that is inside the part is the part's own canvas's
        weave.problems.retain(|problem| !internal.contains(&problem.at) && !inside.contains(&problem.at));
        // #1226 U9: the card is named after the part it is (the subject's own name, D9's "Head", "Great bell"), and the
        // spot it hangs at is its detail – a card stays narrow on a canvas of many parts
        let name = subject.rsplit('.').next().filter(|name| !name.is_empty()).unwrap_or(subject);
        weave.spores.push(sp::Spore {
            id: card.clone(), kind: "part".into(), family: sp::Family::Container,
            label: name.to_string(), detail: Some(format!("hangs at {spot}")), clearance: None, address: format!("rig/part:{spot}"),
            driver: sp::Driver::Deck, ports, enter: None, can_open_editor: None, picture: None, interface: None, faces: None, home: None,
        });
    }
}

fn wire_endpoint(view: &View, end: &sp::End, input: bool) -> Result<String, String> {
    let node = view.nodes.iter().find(|node| node.id == end.spore)
        .ok_or_else(|| format!("No spore '{}'.", end.spore))?;
    let ports = if input { &node.inputs } else { &node.outputs };
    let direction = if input { sp::Direction::In } else { sp::Direction::Out };
    let exposed = node.interface.as_ref().is_some_and(|interface| interface.items.iter().any(|item| item.id == end.port && item.dir == direction));
    if !exposed && !ports.iter().any(|port| port.name == end.port) {
        return Err(format!("No wiring port '{}.{}'.", end.spore, end.port));
    }
    // #1255: a sensor value's outlet is the value's own address; its wire is a rig route the deck's controls carry
    if !input && node.world.as_ref().is_some_and(|world| world.reads_sensor(&end.port)) {
        return Ok(end.port.clone());
    }
    if node.kind == "track" {
        return Ok(format!("{}:{}", node.id, end.port));
    }
    if let Some((track, _)) = view.context.split_once(':') {
        return Ok(format!("{track}:{}.{}", node.id, end.port));
    }
    if view.levels.last().is_some_and(|level| level.starts_with("track:")) {
        return Ok(format!("{}:{}.{}", view.context, node.id, end.port));
    }
    if node.id == "policy" {
        return Ok(format!("policy:{}", end.port));
    }
    if node.id == "being" && input {
        return Ok(format!("being:{}", end.port));
    }
    Err(format!("Spore '{}' has no authored rig address.", end.spore))
}

/// One rig projection for a drag. Use the unfolded authored graph even when the canvas draws group cards.
pub struct SporeWireChecks<'a> {
    bundle: &'a super::Bundle,
    context: &'a str,
    view: View,
    weave: sp::Weave,
}

impl SporeWireChecks<'_> {
    pub fn check(&self, from: &sp::End, to: &sp::End, lifted: Option<&str>, language: Language) -> Result<(), String> {
        let (source, target) = self.addresses(from, to, lifted, language)?;
        let member = self.bundle.member_end(self.context, from);
        if lifted.is_none() && self.view.nodes.iter().any(|n| n.id == member.spore
            && n.world.as_ref().is_some_and(|w| w.source == "canvas")) {
            self.bundle.connected(&source, &target)?.validate_spore_edit()?;
        }
        Ok(())
    }

    pub fn bundle(&self) -> &super::Bundle {
        self.bundle
    }

    /// the track a sound node added here goes into
    pub fn add_track(&self) -> Option<&str> {
        let level = self.view.levels.last()?.strip_prefix("track:")?;
        (!self.context.starts_with("group:")).then_some(level)
    }

    /// whether the outlet `from` can start an Events patch
    pub fn starts_patch(&self, from: &sp::End) -> bool {
        self.local_note(&self.bundle.member_end(self.context, from))
    }

    fn local_note(&self, member: &sp::End) -> bool {
        self.view.nodes.iter().any(|n| n.id == member.spore && n.world.as_ref().is_some_and(|w| w.local_note_start))
    }

    fn addresses(&self, from: &sp::End, to: &sp::End, lifted: Option<&str>, language: Language) -> Result<(String, String), String> {
        let from = self.bundle.member_end(self.context, from);
        let to = self.bundle.member_end(self.context, to);
        let says = |why: WireRefusal| why.sentence(language);
        let output = spore_checks::endpoint(&self.weave, &from, sp::Direction::Out).map_err(says)?;
        let input = spore_checks::endpoint(&self.weave, &to, sp::Direction::In).map_err(says)?;
        spore_checks::check_pair(output, input).map_err(says)?;
        if to.port == "start" && self.view.nodes.iter().any(|n| n.id == to.spore && n.kind == "events")
            && !self.local_note(&from) {
            return Err(language_word(language, "This patch start takes By hand, local MIDI, a motion shake or a sound canvas event.", "Dieser Start braucht Hand, lokales MIDI, einen Motion-Shake oder ein Canvas-Ereignis.").into());
        }
        let source = wire_endpoint(&self.view, &from, false)?;
        let target = wire_endpoint(&self.view, &to, true)?;
        let doc = self.bundle.wire_document(&source, &target)?;
        if let Some(lifted) = lifted {
            let home = self.editable_home(lifted)
                .ok_or("This cable has no editable source edge.")?;
            if home.doc != doc {
                return Err("Reconnect needs both edges in the same document.".into());
            }
        }
        let replaced: Vec<_> = if input.signal == sp::Signal::Control {
            self.weave.threads.iter().filter(|thread| thread.to == to
                && self.editable_home(&thread.id).is_some_and(|home| home.doc == doc))
                .map(|thread| thread.id.as_str()).collect()
        } else {
            Vec::new()
        };
        let excluded = |id: &str| Some(id) == lifted || replaced.contains(&id);
        spore_checks::check_wire(&self.weave, &from, &to, excluded).map_err(says)?;
        Ok((source, target))
    }

    fn editable_home(&self, id: &str) -> Option<&sp::Home> {
        let index: usize = id.parse().ok()?;
        let home = self.view.authored_homes.get(index)?.as_ref()?;
        check_editable_home(&self.view, index, home).ok()?;
        Some(home)
    }
}

pub struct GroupOutlets<'a> {
    group: &'a super::spore_group::SporeGroup,
    track: String,
    view: View,
    local: sp::Weave,
    root: SporeWireChecks<'a>,
}

impl GroupOutlets<'_> {
    pub fn connect(&self, from: &sp::End, stub_thread: &str, language: Language) -> Result<super::Bundle, String> {
        let unavailable = "This border port has no editable receiver in this rig.";
        let bundle = self.root.bundle;
        let speaks = |why: WireRefusal| why.sentence(language);
        let source = spore_checks::endpoint(&self.local, from, sp::Direction::Out).map_err(speaks)?;
        let binding = self.group.port(from).filter(|_| self.group.contains(&from.spore))
            .ok_or("Expose this outlet on the group's Interface first.")?;
        let (card, _) = self.group.card(&self.local);
        spore_checks::socket(&card, &binding.port, sp::Direction::Out).map_err(speaks)?;
        let id: usize = stub_thread.parse().map_err(|_| unavailable)?;
        if !self.view.stubs.iter().any(|stub| stub.id == id && !stub.input) {
            return Err(unavailable.into());
        }
        let home = self.view.authored_homes.get(id).and_then(Option::as_ref)
            .filter(|home| home.doc == format!("rig:{}", bundle.rig.subject)).ok_or(unavailable)?;
        check_editable_home(&self.view, id, home)?;
        let route = &bundle.rig.routes[authored_edge_index(&home.path, "/route/", bundle.rig.routes.len())?];
        let edge = self.root.weave.threads.iter().find(|thread|
            thread.id == stub_thread && thread.home.as_ref() == Some(home)).ok_or(unavailable)?;
        let remote = &edge.to;
        let authored = Address::parse(&route.to)?;
        if !authored.is_relative() || remote.spore == self.track
            || Address::leaf(&wire_endpoint(&self.root.view, remote, true)?)? != Address::leaf(&route.to)?
        {
            return Err(unavailable.into());
        }
        let local = sp::End { spore: self.track.clone(), port: format!("{}.{}", from.spore, from.port) };
        let input = spore_checks::endpoint(&self.root.weave, remote, sp::Direction::In).map_err(speaks)?;
        spore_checks::check_pair(source, input).map_err(speaks)?;
        if self.root.weave.threads.iter().any(|thread| thread.from == local && &thread.to == remote) {
            return Err("This cable already exists.".into());
        }
        let (source, target) = self.root.addresses(&local, remote, None, language)?;
        if bundle.wire_document(&source, &target)? != home.doc {
            return Err(unavailable.into());
        }
        bundle.connected(&source, &target)?.validate_spore_edit()
    }
}

impl super::Bundle {
    pub fn spore_wire_checks<'a>(&'a self, context: &'a str) -> Result<SporeWireChecks<'a>, String> {
        let view = self.spore_wire_view(context)?;
        let weave = rig_weave(&view);
        Ok(SporeWireChecks { bundle: self, context, view, weave })
    }

    /// Resolve a local button against this projection. The compiled source identifies one node,
    /// even when another node listens to the same external address.
    pub fn event_button(&self, context: &str, end: &sp::End) -> Result<String, String> {
        let view = self.spore_wire_view(context)?;
        // Unfolded card IDs include the owning group. Resolve only its authored members.
        let mut end = self.member_end(context, end);
        if let Some((group, member)) = end.spore.split_once('/') {
            if !self.rig.spore_groups.iter().any(|g| g.context == context && g.id == group && g.contains(member)) {
                return Err("Select an event spore in this group.".into());
            }
            end.spore = member.to_owned();
        }
        if let Some(id) = context.strip_prefix("group:") {
            if !self.rig.spore_groups.iter().any(|g| g.id == id && g.contains(&end.spore)) {
                return Err("Select an event spore in this group.".into());
            }
        }
        let node = view.nodes.iter().find(|node| node.id == end.spore && node.world.is_some())
            .ok_or("Select an event spore.")?;
        if end.port != "events" || !node.outputs.iter().any(|port| port.name == end.port && port.ty == "event") {
            return Err("Select an event outlet.".into());
        }
        // Scene-owned world nodes keep their compiled ID at the root and in their own level.
        if (view.context.is_empty() || view.context == node.id)
            && !view.levels.iter().any(|level| level.starts_with("track:")) {
            return Ok(format!("{}.{}", node.id, end.port));
        }
        let address = Address::parse(&wire_endpoint(&view, &end, false)?)?;
        address.leaf.slot().ok_or_else(|| "The event has no local outlet.".into())
    }

    /// Only active sound canvases with a real publisher appear in the address chooser.
    pub fn sound_event_addresses(&self) -> std::collections::BTreeSet<(String, &'static str)> {
        let mut result = std::collections::BTreeSet::new();
        if let Ok(played) = self.play(None, None) {
            for node in &played.nodes {
                let Some(track) = node.params.get(crate::world::CANVAS_TRACK).and_then(|v| v.as_str()) else { continue };
                result.extend(crate::world::sound_events(&node.kind, &node.params).iter().map(|name| (track.to_owned(), *name)));
            }
        }
        result
    }

    /// Add a supported node and land the wire in one candidate bundle.
    pub fn add_and_connect_spore(&self, context: &str, from: &sp::End, kind: &str, inlet: &str) -> Result<Self, String> {
        let (candidate, id) = self.add_spore_node(context, kind)?;
        let to = sp::End { spore: id, port: inlet.into() };
        candidate.connect_spore_wire(context, from, &to)
    }

    pub fn add_spore(&self, context: &str, addition: &SporeAddition) -> Result<Self, String> {
        match &addition.wire {
            Some(wire) => self.add_and_connect_spore(context, &wire.from, &addition.spore_kind, &wire.inlet),
            None => self.add_spore_node(context, &addition.spore_kind)?.0.validate_spore_edit(),
        }
    }

    fn add_spore_node(&self, context: &str, kind: &str) -> Result<(Self, String), String> {
        let checks = self.spore_wire_checks(context)?;
        let track = checks.add_track().ok_or("This canvas has no instrument to add a node to.")?;
        let channel = kind.strip_prefix("event:midi:").map(|number|
            number.parse::<u8>().ok().filter(|channel| (1..=16).contains(channel)).ok_or("Select a MIDI channel from 1 to 16.")
        ).transpose()?;
        let dmx_channel = kind.strip_prefix("event:dmx:").map(|number|
            number.parse::<u16>().ok().filter(|channel| (1..=512).contains(channel)).ok_or("Select a DMX channel from 1 to 512.")
        ).transpose()?;
        if kind.starts_with("event:toon:") || kind.starts_with("event:universe:") {
            return Err("Listening across toons needs an admin grant on the sending and listening toons.".into());
        }
        if let Some(address) = kind.strip_prefix(protocol::canvas_events::KIND) {
            let (origin, name) = address.split_once(':').ok_or("Select a local canvas event.")?;
            if !self.sound_event_addresses().iter().any(|(track, event)| track == origin && *event == name) {
                return Err("This rig has no such lifecycle publisher.".into());
            }
            let mut params = toml::Table::new();
            params.insert("source".into(), "canvas".into());
            params.insert("address".into(), format!("track:{origin}").into());
            params.insert("listen".into(), toml::Value::Array(vec![name.into()]));
            return self.spore_node_added(track, "canvas", Kind::World, params);
        }
        if let Some(channel) = dmx_channel {
            let mut params = toml::Table::new();
            params.insert("source".into(), "dmx".into());
            params.insert("channel".into(), i64::from(channel).into());
            params.insert("threshold".into(), 128.into());
            params.insert("listen".into(), toml::Value::Array(vec![deck_events::adapters::dmx::CROSS.into()]));
            return self.spore_node_added(track, "dmx", Kind::World, params);
        }
        if let Some(address) = kind.strip_prefix("event:address:") {
            let listener = crate::scene_targets::TargetListener::from_rig_address(address)?;
            let mut params = toml::Table::new();
            params.insert("source".into(), "target".into());
            params.insert("address".into(), address.into());
            params.insert("listen".into(), toml::Value::Array(vec![listener.on.event_name().into()]));
            return self.spore_node_added(track, "target", Kind::World, params);
        }
        if let Some(name) = kind.strip_prefix("event:camera:") {
            let sensor = camera_sensor(&format!("camera.{name}")).ok_or("Select a camera sensor.")?;
            let mut params = toml::Table::new();
            params.insert("source".into(), "camera".into());
            params.insert(CAMERA_SENSOR.into(), sensor.name().into());
            params.insert("listen".into(), toml::Value::Array(vec![CAMERA_EVENTS[0].into()]));
            return self.spore_node_added(track, &format!("camera-{name}"), Kind::World, params);
        }
        if let Some((source, name)) = match kind {
            "event:hand" => Some(("hand", crate::world::HAND_START)),
            // #1255: the phone's motion: its shake the event outlet, its values the control outlets
            MOTION_KIND => Some(("motion", crate::world::MOTION_EVENTS[0])),
            "event:midi" => Some(("midi", "midi.note")),
            _ if channel.is_some() => Some(("midi", "midi.note")),
            _ => None,
        } {
            let mut params = toml::Table::new();
            if let Some(channel) = channel { params.insert("channel".into(), i64::from(channel).into()); }
            params.insert("source".into(), source.into());
            params.insert("listen".into(), toml::Value::Array(vec![name.into()]));
            return self.spore_node_added(track, source, Kind::World, params);
        }
        if kind == "events" {
            let params: toml::Table = toml::from_str(include_str!("event-start.toml")).map_err(|why| why.to_string())?;
            return self.spore_node_added(track, kind, Kind::Events, params);
        }
        if !super::edit::node_kinds().contains(&kind) {
            return Err("This spore is no longer available to add.".into());
        }
        self.node_added(track, kind)
    }

    /// Connect two projected ports on the current rig. A failed edit leaves this bundle untouched.
    pub fn connect_spore_wire(&self, context: &str, from: &sp::End, to: &sp::End) -> Result<Self, String> {
        let checks = self.spore_wire_checks(context)?;
        let (source, target) = checks.addresses(from, to, None, Language::English)?;
        self.connected(&source, &target)?.validate_spore_edit()
    }

    pub fn group_outlets(&self, context: &str, group: &str) -> Result<GroupOutlets<'_>, String> {
        let group = self.rig.spore_groups.iter().find(|entry| entry.id == group && entry.context == context)
            .ok_or("This inside is not an authored group on this canvas.")?;
        let played = self.play(None, None).map_err(|why| format!("{why:#}"))?;
        let view = played.wire_view(context).map_err(|why| format!("{why:#}"))?;
        let track = view.levels.last().and_then(|level| level.strip_prefix("track:"))
            .ok_or("This group has no editable track-level border.")?.to_string();
        let local = rig_weave(&view);
        let root_view = played.wire_view("").map_err(|why| format!("{why:#}"))?;
        let root = SporeWireChecks { bundle: self, context: "", weave: rig_weave(&root_view), view: root_view };
        Ok(GroupOutlets { group, track, view, local, root })
    }

    /// Join an exposed group member to the real receiver of a same-rig outlet stub.
    pub fn connect_group_outlet(
        &self, context: &str, group: &str, from: &sp::End, stub_thread: &str, language: Language,
    ) -> Result<Self, String> {
        self.group_outlets(context, group)?.connect(from, stub_thread, language)
    }

    /// Cut the exact authored edge from the viewed snapshot, even when other cables have the same receiver.
    pub fn cut_spore_wire(&self, context: &str, expected: &sp::Thread) -> Result<Self, String> {
        let view = self.spore_wire_view(context)?;
        let home = self.current_spore_home(context, &view, expected)?;
        self.without_spore_wire(home)?.validate_spore_edit()
    }

    /// Move an authored cable within a single writable document, or leave the original bundle intact.
    pub fn reconnect_spore_wire(&self, context: &str, expected: &sp::Thread, to: &sp::End) -> Result<Self, String> {
        let checks = self.spore_wire_checks(context)?;
        let home = self.current_spore_home(context, &checks.view, expected)?;
        if &expected.to == to {
            return Ok(self.clone());
        }
        let (from, to) = checks.addresses(&expected.from, to, Some(&expected.id), Language::English)?;
        let (scale, offset, map) = if home.doc == format!("rig:{}", self.rig.subject) {
            let edge = &self.rig.routes[authored_edge_index(&home.path, "/route/", self.rig.routes.len())?];
            (edge.scale, edge.offset, Vec::new())
        } else {
            let id = home.doc.strip_prefix("instrument:").ok_or("This cable has no editable document.")?;
            let instrument = self.instruments.iter().find(|instrument| instrument.id == id)
                .ok_or("The instrument has no editable document.")?;
            let edge = &instrument.links[authored_edge_index(&home.path, "/link/", instrument.links.len())?];
            (edge.scale, edge.offset, edge.map.clone())
        };
        let cut = self.without_spore_wire(home)?;
        let mut next = cut.connected_scaled(&from, &to, scale, offset)?;
        if home.doc == format!("rig:{}", self.rig.subject) && cut.instruments == next.instruments {
            return next.validate_spore_edit();
        }
        if let Some(id) = home.doc.strip_prefix("instrument:").filter(|_| cut.rig == next.rig) {
            let out_of_scope = cut.instruments.iter().zip(&next.instruments)
                .any(|(before, after)| before.id != id && before != after);
            if !out_of_scope {
                let edge = next.instruments.iter_mut().find(|instrument| instrument.id == id)
                    .and_then(|instrument| instrument.links.last_mut()).ok_or("No replacement instrument cable.")?;
                edge.map = map;
                return next.validate_spore_edit();
            }
        }
        Err("Reconnect needs both edges in the same document.".into())
    }

    /// Assign a checked Interface control value through the existing rig edit rules.
    pub fn set_spore_control(&self, context: &str, spore: &str, item: &str, value: f64) -> Result<Self, String> {
        let view = self.spore_wire_view(context)?;
        let end = self.member_end(context, &sp::End { spore: spore.into(), port: item.into() });
        let node = view.nodes.iter().find(|node| node.id == end.spore).ok_or("The spore no longer exists.")?;
        let spec = node.interface.as_ref().and_then(|interface| interface.items.iter().find(|entry| entry.id == end.port))
            .ok_or("The control no longer belongs to the Interface.")?;
        if spec.dir != sp::Direction::In || spec.signal != sp::Signal::Control || !value.is_finite()
            || spec.min.is_some_and(|min| value < min) || spec.max.is_some_and(|max| value > max) {
            return Err("The control value is outside its Interface range.".into());
        }
        let (track, path) = if node.kind == "track" {
            (node.id.as_str(), end.port)
        } else {
            let track = view.context.split(':').next().filter(|track| !track.is_empty()).ok_or("The control has no track.")?;
            (track, format!("{}.{}", node.id, end.port))
        };
        self.value_set(track, &path, value as f32)?.validate_spore_edit()
    }

    pub fn place_body_pore(&self, pore: super::body::BodyPore) -> Result<Self, String> {
        let weave = self.spores(&pore.context).map_err(|why| format!("{why:#}"))?;
        // a control input operates its control; an audio inlet or outlet anchors its socket (#1157)
        let valid = weave.spores.iter().find(|spore| spore.id == pore.spore)
            .is_some_and(|spore| spore.ports.iter().any(|port| port.id == pore.item
                && (port.signal == sp::Signal::Audio || (port.signal == sp::Signal::Control && port.dir == sp::Direction::In))));
        if !valid { return Err("A pore needs an addressable control input or audio socket.".into()); }
        let mut next = self.clone();
        let body = next.rig.body.as_mut().ok_or("This rig has no authored body model.")?;
        body.pores.retain(|existing| (existing.context.as_str(), existing.spore.as_str(), existing.item.as_str())
            != (pore.context.as_str(), pore.spore.as_str(), pore.item.as_str()));
        body.pores.push(pore);
        if let Some(problem) = body.problems().into_iter().next() { return Err(problem); }
        Ok(next)
    }

    /// The stage port a body pore anchors (#1157): its wiring address (the same end a Spores cable edits) and side.
    pub fn body_pore_port(&self, pore: &super::body::BodyPore) -> Result<(String, bool), String> {
        let view = self.spore_wire_view(&pore.context)?;
        let end = self.member_end(&pore.context, &sp::End { spore: pore.spore.clone(), port: pore.item.clone() });
        let node = view.nodes.iter().find(|node| node.id == end.spore)
            .ok_or("The pore's spore is not on this canvas.")?;
        let input = if node.inputs.iter().any(|port| port.name == end.port) {
            true
        } else if node.outputs.iter().any(|port| port.name == end.port) {
            false
        } else {
            match node.interface.as_ref()
                .and_then(|interface| interface.items.iter().find(|item| item.id == end.port))
                .map(|item| item.dir)
            {
                Some(sp::Direction::In) => true,
                Some(sp::Direction::Out) => false,
                None => return Err("The pore's socket is not on this canvas.".into()),
            }
        };
        Ok((wire_endpoint(&view, &end, input)?, input))
    }

    /// Change the presentation of one spore, leaving its Interface and sibling faces intact.
    pub fn set_spore_face(&self, context: &str, id: &str, face: Option<super::spore_face::AuthoredFaces>) -> Result<Self, String> {
        let view = self.spore_wire_view(context)?;
        let mut projected = self.spores(context).map_err(|why| format!("{why:#}"))?.spores.into_iter().find(|spore| spore.id == id)
            .ok_or("The spore no longer has a projection.")?;
        let mut next = self.clone();
        if let Some(face) = &face {
            projected.faces = Some(sp::Faces::from(face));
            let problems = protocol::spore_checks::interface_problems(&projected);
            if let Some(problem) = problems.first() {
                return Err(problem.text.clone());
            }
        }
        if projected.kind == "group" {
            let group = next.rig.spore_groups.iter_mut().find(|group| group.id == id)
                .ok_or("The group no longer exists.")?;
            group.faces = face;
        } else {
            let node = view.nodes.iter().find(|node| node.id == id).ok_or("The spore no longer exists.")?;
            let key = super::spore_face::face_key(&view, node);
            if let Some(face) = face {
                next.rig.spore_faces.insert(key, face);
            } else {
                next.rig.spore_faces.remove(&key);
            }
        }
        Ok(next)
    }

    fn spore_wire_view(&self, context: &str) -> Result<View, String> {
        self.play(None, None).and_then(|played| played.wire_view(self.group_context(context))).map_err(|why| format!("{why:#}"))
    }

    fn validate_spore_edit(self) -> Result<Self, String> {
        self.play(None, None).map_err(|why| format!("{why:#}"))?;
        Ok(self)
    }

    fn current_spore_home<'a>(&self, context: &str, view: &View, expected: &'a sp::Thread) -> Result<&'a sp::Home, String> {
        let home = expected.home.as_ref().ok_or("This cable has no editable source edge.")?;
        if !self.spores(context).map_err(|why| format!("{why:#}"))?.threads.contains(expected) {
            return Err("The cable changed since it was selected.".into());
        }
        let id: usize = expected.id.parse().map_err(|_| "Invalid cable identity.")?;
        check_editable_home(view, id, home)?;
        Ok(home)
    }

    fn without_spore_wire(&self, home: &sp::Home) -> Result<Self, String> {
        let mut candidate = self.clone();
        if home.doc == format!("rig:{}", self.rig.subject) {
            let index = authored_edge_index(&home.path, "/route/", candidate.rig.routes.len())?;
            candidate.rig.routes.remove(index);
        } else if let Some(id) = home.doc.strip_prefix("instrument:") {
            let instrument = candidate.instruments.iter_mut().find(|instrument| instrument.id == id)
                .ok_or("The instrument has no editable document.")?;
            let index = authored_edge_index(&home.path, "/link/", instrument.links.len())?;
            instrument.links.remove(index);
        } else {
            return Err("This cable has no editable rig or instrument document.".into());
        }
        Ok(candidate)
    }
}

fn check_editable_home(view: &View, id: usize, home: &sp::Home) -> Result<(), String> {
    if home.doc.starts_with("rig:") && view.authored_homes.iter().filter(|candidate| candidate.as_ref() == Some(home)).count() != 1 {
        return Err("This cable is one branch of a shared authored route.".into());
    }
    let readonly = view.links.iter().find(|link| link.id == id).map(|link| link.readonly)
        .or_else(|| view.stubs.iter().find(|stub| stub.id == id).map(|stub| stub.readonly))
        .ok_or("The cable is no longer projected.")?;
    if let Some(why) = readonly {
        return Err(format!("This cable is read-only ({why})."));
    }
    Ok(())
}

fn authored_edge_index(path: &str, prefix: &str, count: usize) -> Result<usize, String> {
    path.strip_prefix(prefix).and_then(|index| index.parse().ok()).filter(|&index| index < count)
        .ok_or_else(|| "The authored cable is no longer at its projected home.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rig::Bundle;

    fn end(spore: &str, port: &str) -> sp::End {
        sp::End { spore: spore.into(), port: port.into() }
    }

    #[test]
    fn control_replacement_uses_the_authored_home_and_a_new_loop_is_refused() {
        let bundle = Bundle::core("character.catpope").unwrap().unwrap();
        let (bundle, a) = bundle.node_added("drone", "add").unwrap();
        let (bundle, b) = bundle.node_added("drone", "add").unwrap();
        let (bundle, c) = bundle.node_added("drone", "add").unwrap();
        let into_b = end(&b, "a");
        let bundle = bundle.connect_spore_wire("drone", &end(&a, "out"), &into_b).unwrap();
        let close = bundle.connect_spore_wire("drone", &end(&b, "out"), &end(&a, "a"));
        assert_eq!(close.err().as_deref(), Some("This wire would close a loop on this canvas."));
        let replaced = bundle.connect_spore_wire("drone", &end(&c, "out"), &into_b).unwrap();
        let weave = replaced.spores("drone").unwrap();
        let incoming: Vec<_> = weave.threads.iter().filter(|thread| thread.to == into_b).collect();
        assert_eq!(incoming.len(), 1);
        assert_eq!(incoming[0].from, end(&c, "out"));
        assert!(incoming[0].home.as_ref().unwrap().doc.starts_with("instrument:"));
    }

    #[test]
    fn adding_and_wiring_a_registered_candidate_is_one_bundle_change() {
        let bundle = Bundle::core("character.catpope").unwrap().unwrap();
        let from = end("fifth", "out");
        assert!(kind_items(Kind::parse("mixer").unwrap()).iter().any(|item| item.id == "in1" && item.signal == sp::Signal::Audio));
        let before = bundle.spores("drone").unwrap();
        assert!(bundle.add_and_connect_spore("drone", &from, "mixer", "missing").is_err());
        assert_eq!(bundle.spores("drone").unwrap(), before);
        let after = bundle.add_and_connect_spore("drone", &from, "mixer", "in1").unwrap().spores("drone").unwrap();
        let added = after.spores.iter().find(|spore| !before.spores.iter().any(|prior| prior.id == spore.id)).unwrap();
        assert!(after.threads.iter().any(|thread| thread.from == from && thread.to == end(&added.id, "in1")));
    }

    #[test]
    fn camera_candidates_add_distinct_blink_sources_to_a_rig_track() {
        let bundle = Bundle::core("character.catpope").unwrap().unwrap();
        let (bundle, patch) = bundle.add_spore_node("drone", "events").unwrap();
        let start = end(&patch, "start");
        for (kind, sensor, label, values) in [
            ("event:camera:face", Sensor::CameraFace, "Camera · face", deck_core::sensors::CAMERA_FACE_ORDER.as_slice()),
            ("event:camera:motion", Sensor::CameraMotion, "Camera · movement", deck_core::sensors::CAMERA_MOTION_ORDER.as_slice()),
        ] {
            let added = bundle.add_spore("drone", &SporeAddition { spore_kind: kind.into(), wire: None }).unwrap();
            let weave = added.spores("drone").unwrap();
            let camera = weave.spores.iter().find(|spore| spore.label == label).unwrap();
            let camera_port = camera.ports.iter().find(|port| port.id == "events").unwrap();
            assert_eq!((camera_port.label.as_str(), camera_port.signal), ("Blink", sp::Signal::Event));
            // #1255: the blink and one control outlet per value, by its address
            assert_eq!(camera.ports.len(), 1 + values.len());
            assert!(values.iter().all(|address| camera.ports.iter().any(|port| port.id == *address && port.signal == sp::Signal::Control)));

            let blink = end(&camera.id, "events");
            let wired = added.connect_spore_wire("drone", &blink, &start).unwrap();
            assert!(wired.spores("drone").unwrap().threads.iter().any(|wire| wire.from == blink && wire.to == start));
            let played = wired.play(None, None).unwrap();
            let camera_id = format!("drone_{}", camera.id);
            let authored = played.nodes.iter().find(|node| node.id == camera_id).unwrap();
            assert_eq!(authored.params[CAMERA_SENSOR].as_str(), Some(sensor.name()));
            assert_eq!(crate::world::sound_events(&authored.kind, &authored.params), CAMERA_EVENTS);
        }
    }

    #[test]
    fn a_folded_group_outlet_checks_and_writes_its_member_port() {
        let bundle = Bundle::core("character.catpope").unwrap().unwrap()
            .group_spores("drone", &["drone".into(), "fifth".into()]).unwrap();
        let group = &bundle.rig.spore_groups[0];
        let item = group.interface.iter().find(|item| item.member == "fifth" && item.item == "out").unwrap();
        let from = end(&group.id, &item.id);
        let to = end("mix", "in1");
        bundle.spore_wire_checks("drone").unwrap().check(&from, &to, None, Language::English).unwrap();
        let changed = bundle.connect_spore_wire("drone", &from, &to).unwrap();
        let canonical = rig_weave(&changed.play(None, None).unwrap().wire_view("drone").unwrap());
        assert!(canonical.threads.iter().any(|thread| thread.from == end("fifth", "out") && thread.to == to));
    }

    #[test]
    fn cathedral_voice_projects_its_exposed_parameters_from_the_core() {
        let played = Bundle::core("character.catpope").unwrap().unwrap().play(None, None).unwrap();
        let root = rig_weave(&played.wire_view("").unwrap());
        let voice = root.spores.iter().find(|spore| spore.id == "voice").unwrap();
        let interface = voice.interface.as_ref().unwrap();
        let index = interface.items.iter().find(|item| item.id == "voice.index").unwrap();
        assert_eq!((index.min, index.max, index.accepts), (Some(0.0), Some(8.0), sp::InterfaceAccepts::One));
        assert!(interface.items.iter().any(|item| item.dir == sp::Direction::Out && item.signal == sp::Signal::Audio));
        assert!(voice.faces.is_none(), "the widget presents the Interface when a spore has no authored face");
        assert!(protocol::spore_checks::interface_problems(voice).is_empty());
    }

    #[test]
    fn the_same_rig_projects_a_track_and_its_inside_with_an_audio_bus() {
        let played = Bundle::core("character.catpope").unwrap().unwrap().play(None, None).unwrap();
        let root = rig_weave(&played.wire_view("").unwrap());
        let track = rig_weave(&played.wire_view("voice").unwrap());
        let voice = root.spores.iter().find(|spore| spore.id == "voice").unwrap();
        assert_eq!(voice.enter.as_deref(), Some(track.context.as_str()));
        assert_eq!(track.levels[0].address, root.context);
        assert_eq!(track.levels.last().unwrap().address, track.context);
        assert_eq!(track.threads[0].signal, sp::Signal::Audio);
        let instrument_home = track.threads.iter().find_map(|thread| thread.home.as_ref()).unwrap();
        assert!(instrument_home.doc.starts_with("instrument:"));
        assert!(instrument_home.path.starts_with("/link/"));
        let stub = &track.stubs[0];
        assert_eq!((stub.signal, stub.far.as_deref()), (sp::Signal::Audio, None));
        assert_eq!(stub.bus.as_ref().map(|bus| (bus.label.as_str(), bus.channels)), Some(("character.catpope", Some(2))));
        assert_eq!(stub.local.as_ref().map(|end| end.spore.as_str()), Some("voice"));
    }
    #[test]
    fn localized_spores_buses_keep_authored_names() {
        let mut played = Bundle::core("character.catpope").unwrap().unwrap().play(None, None).unwrap();
        for (language, fallback) in [(Language::English, "scene"), (Language::German, "Szene")] {
            for scene in [None, Some(""), Some("scene"), Some("Cathedral")] {
                let view = played.wire_view_with_language("", scene, language).unwrap();
                let weave = rig_weave_with_language(&view, language);
                let bus = weave.stubs.iter().find(|stub| stub.signal == sp::Signal::Audio && stub.side == sp::Direction::Out)
                    .and_then(|stub| stub.bus.as_ref()).unwrap();
                assert_eq!(bus.label, scene.filter(|name| !name.is_empty()).unwrap_or(fallback));
            }
        }
        played.rig_subject = "rig".into();
        let view = played.wire_view_with_language("voice", None, Language::German).unwrap();
        assert!(view.stubs.iter().any(|stub| !stub.input && stub.bus.as_ref().is_some_and(|bus| bus.label == "rig")));
    }

    #[test]
    fn audio_into_a_node_names_its_source_track() {
        let played = Bundle::core("character.catpope").unwrap().unwrap().play(None, None).unwrap();
        let weave = rig_weave(&played.wire_view("mix1").unwrap());
        let labels: Vec<_> = weave.stubs.iter().filter(|stub| stub.signal == sp::Signal::Audio && stub.side == sp::Direction::In)
            .filter_map(|stub| stub.bus.as_ref().map(|bus| bus.label.as_str())).collect();
        assert!(labels.contains(&"voice"));
        let sum = rig_weave(&played.wire_view("fft").unwrap());
        let unknown = sum.stubs.iter().find(|stub| stub.side == sp::Direction::In && stub.signal == sp::Signal::Audio).unwrap();
        assert!(unknown.bus.as_ref().is_some_and(|bus| bus.label.is_empty() && bus.channels == Some(2)));
        assert!(sum.problems.iter().any(|problem| problem.at == unknown.thread && problem.text.contains("incoming audio bus")));
    }

    /// #1157: an audio inlet or outlet anchors a socket on the body mesh; the hose and the card edit the one cable
    #[test]
    fn a_body_pore_anchors_an_audio_socket_and_the_mesh_edits_the_same_cable() {
        use crate::rig::body::{Body, BodyPore};
        let mut bundle = Bundle::core("character.catpope").unwrap().unwrap();
        bundle.rig.body = Some(Body { model: "coat.glb".into(), height: None, pores: Vec::new() });
        let pore = |spore: &str, item: &str| BodyPore {
            context: "drone".into(), spore: spore.into(), item: item.into(), triangle: 0, weights: [0.2, 0.3, 0.5],
        };
        // the plugged socket, the spare inlet and the outlet's own anchor; a control input still takes
        let bundle = bundle.place_body_pore(pore("mix", "in2")).unwrap();
        let bundle = bundle.place_body_pore(pore("mix", "in3")).unwrap();
        let bundle = bundle.place_body_pore(pore("fifth", "out")).unwrap();
        let bundle = bundle.place_body_pore(pore("fifth", "cv")).unwrap();
        assert_eq!(bundle.rig.body.as_ref().unwrap().pores.len(), 4);
        assert_eq!(bundle.place_body_pore(pore("mix", "no-such")).err().as_deref(),
            Some("A pore needs an addressable control input or audio socket."));
        let pores = &bundle.rig.body.as_ref().unwrap().pores;
        assert_eq!(bundle.body_pore_port(&pores[0]).unwrap(), ("drone:mix.in2".to_string(), true));
        assert_eq!(bundle.body_pore_port(&pores[1]).unwrap(), ("drone:mix.in3".to_string(), true));
        assert_eq!(bundle.body_pore_port(&pores[2]).unwrap(), ("drone:fifth.out".to_string(), false));
        // the anchor survives a TOML round trip
        let bundle: Bundle = toml::from_str(&toml::to_string(&bundle).unwrap()).unwrap();
        assert_eq!(bundle.body_pore_port(&bundle.rig.body.as_ref().unwrap().pores[2]).unwrap().0, "drone:fifth.out");
        // the cable ending at the pore's socket: the same reconnect Spores uses moves it, once
        let thread = bundle.spores("drone").unwrap().threads.iter()
            .find(|thread| thread.from == end("fifth", "out") && thread.to == end("mix", "in2")).unwrap().clone();
        let moved = bundle.reconnect_spore_wire("drone", &thread, &end("mix", "in3")).unwrap();
        let weave = moved.spores("drone").unwrap();
        assert!(weave.threads.iter().all(|thread| thread.to != end("mix", "in2")), "the old endpoint is gone");
        assert_eq!(weave.threads.iter().filter(|thread| thread.to == end("mix", "in3")).count(), 1, "the new endpoint exactly once");
        assert_eq!(moved.body_pore_port(&moved.rig.body.as_ref().unwrap().pores[1]).unwrap().0, "drone:mix.in3");
        // the wrong type is still refused through the typed routing rules
        assert!(bundle.reconnect_spore_wire("drone", &thread, &end("fifth", "cv")).is_err());
    }

}

#[cfg(test)]
#[test]
fn a_spore_face_round_trips_without_changing_the_interface_or_its_siblings() {
    use super::spore_face::AuthoredFaces;
    let bundle = super::Bundle::core("character.catpope").unwrap().unwrap();
    let before = rig_weave(&bundle.play(None, None).unwrap().wire_view("").unwrap());
    let face = AuthoredFaces {
        spore: Some(vec![sp::FaceEntry { item: "voice.index".into(), port: true, control: Some(sp::Control::Knob), anchor: None }]),
        inspector: Some(vec![sp::FaceEntry { item: "voice.ratio".into(), port: false, control: Some(sp::Control::Scrub), anchor: None }]),
        body: Vec::new(),
    };
    let edited = bundle.set_spore_face("", "voice", Some(face.clone())).unwrap();
    let restored: super::Bundle = toml::from_str(&toml::to_string(&edited).unwrap()).unwrap();
    let after = rig_weave(&restored.play(None, None).unwrap().wire_view("").unwrap());
    assert_eq!(after.spores[0].faces, Some(sp::Faces::from(&face)));
    assert_eq!(after.spores[0].interface, before.spores[0].interface);
    assert_eq!(after.spores[1..], before.spores[1..]);
    assert_eq!(restored.set_spore_face("", "voice", None).unwrap(), bundle);
}
