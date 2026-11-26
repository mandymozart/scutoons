//! Read-only projection of the core's rig wiring as one level of the Spores contract.
use super::{address::Address, bundle::Played, wiring::{Level, View, Wiring}};
use crate::graph::{accepts_multiple, Kind, PortType};
use protocol::spore_network as sp;

fn signal(port_type: &str) -> Option<sp::Signal> {
    Some(match port_type {
        "audio" => sp::Signal::Audio,
        "control" => sp::Signal::Control,
        "event" => sp::Signal::Event,
        "video" => sp::Signal::Picture,
        _ => return None,
    })
}

pub(super) fn add_interfaces(played: &Played, wiring: &Wiring, level: &Level, view: &mut View) {
    for node in &mut view.nodes {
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
                let spec = crate::params::spec(kind, port.name);
                let (min, max) = exposed.map_or((spec.min, spec.max), |knob| (knob.min, knob.max));
                let default = spec.default.max(min).min(max);
                items.push(sp::InterfaceItem {
                    id: if node.kind == "track" { format!("{id}.{}", port.name) } else { port.name.into() },
                    label: exposed.and_then(|knob| super::bundle::pick_label(&knob.label, "en")).unwrap_or(port.name).into(),
                    signal: sp::Signal::Control, dir: sp::Direction::In,
                    min: min.is_finite().then_some(f64::from(min)), max: max.is_finite().then_some(f64::from(max)),
                    default: default.is_finite().then_some(f64::from(default)),
                    unit: None, accepts: multiplicity(PortType::Control),
                });
            }
        }
        items.extend(node.outputs.iter().filter(|port| port.ty == "audio").map(|port| sp::InterfaceItem {
            id: port.name.clone(), label: port.name.clone(), dir: sp::Direction::Out, signal: sp::Signal::Audio,
            min: None, max: None, default: None, unit: None, accepts: multiplicity(PortType::Audio),
        }));
        if !items.is_empty() {
            node.interface = Some(sp::Interface { items });
        }
    }
}

fn multiplicity(ty: PortType) -> sp::InterfaceAccepts {
    if accepts_multiple(ty) { sp::InterfaceAccepts::Many } else { sp::InterfaceAccepts::One }
}

fn level_address(level: &str) -> String {
    if level == "rig" {
        "rig".into()
    } else {
        format!("rig/{level}")
    }
}

pub fn rig_weave(view: &View) -> sp::Weave {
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
        let mut ports: Vec<_> = [(sp::Direction::In, &node.inputs), (sp::Direction::Out, &node.outputs)].into_iter()
            .flat_map(|(dir, ports)| ports.iter().filter_map(move |port| {
                Some(sp::Port { id: port.name.clone(), label: port.name.clone(), signal: signal(port.ty)?, dir, hidden: None, matter: None, many: None })
            })).collect();
        let interface = node.interface.clone();
        let faces = interface.as_ref().map(|interface| {
            for item in &interface.items {
                if !ports.iter().any(|p| p.id == item.id && p.dir == item.dir) {
                    ports.push(sp::Port { id: item.id.clone(), label: item.label.clone(), signal: item.signal,
                        dir: item.dir, many: Some(item.accepts == sp::InterfaceAccepts::Many), hidden: None, matter: None });
                }
            }
            let face = interface.items.iter().map(|item| sp::FaceEntry {
                item: item.id.clone(), port: true, anchor: None,
                control: (item.dir == sp::Direction::In && item.signal == sp::Signal::Control).then_some(sp::Control::Knob),
            }).collect();
            sp::Faces { spore: face, inspector: Vec::new(), body: Vec::new() }
        });
        let family = if is_track { sp::Family::Container } else if node.world.is_some() { sp::Family::World } else { sp::Family::Sound };
        sp::Spore { id: node.id.clone(), kind: node.kind.clone(), family, label: node.id.clone(),
            address, driver: sp::Driver::Deck, ports, enter, detail: None, picture: None, interface, faces }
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
                    text: "The incoming audio bus is unknown.".into() });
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
    sp::Weave { scope: sp::Scope::Rig, context, levels, spores, threads, stubs, problems, canvas: None }
}

fn wire_endpoint(view: &View, end: &sp::End, input: bool) -> Result<String, String> {
    let node = view.nodes.iter().find(|node| node.id == end.spore)
        .ok_or_else(|| format!("No spore '{}'.", end.spore))?;
    let ports = if input { &node.inputs } else { &node.outputs };
    if !ports.iter().any(|port| port.name == end.port) {
        return Err(format!("No wiring port '{}.{}'.", end.spore, end.port));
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

impl super::Bundle {
    /// Connect two projected ports on the current rig. A failed edit leaves this bundle untouched.
    pub fn connect_spore_wire(&self, context: &str, from: &sp::End, to: &sp::End) -> Result<Self, String> {
        let view = self.spore_wire_view(context)?;
        let candidate = self.connected(&wire_endpoint(&view, from, false)?, &wire_endpoint(&view, to, true)?)?;
        candidate.validate_spore_edit()
    }

    /// Cut the exact authored edge from the viewed snapshot, even when other cables have the same receiver.
    pub fn cut_spore_wire(&self, context: &str, expected: &sp::Thread) -> Result<Self, String> {
        let view = self.spore_wire_view(context)?;
        let home = self.current_spore_home(&view, expected)?;
        self.without_spore_wire(home)?.validate_spore_edit()
    }

    /// Move an authored cable within a single writable document, or leave the original bundle intact.
    pub fn reconnect_spore_wire(&self, context: &str, expected: &sp::Thread, to: &sp::End) -> Result<Self, String> {
        let view = self.spore_wire_view(context)?;
        let home = self.current_spore_home(&view, expected)?;
        if &expected.to == to {
            return Ok(self.clone());
        }
        let from = wire_endpoint(&view, &expected.from, false)?;
        let to = wire_endpoint(&view, to, true)?;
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

    fn spore_wire_view(&self, context: &str) -> Result<View, String> {
        self.play(None, None).and_then(|played| played.wire_view(context)).map_err(|why| format!("{why:#}"))
    }

    fn validate_spore_edit(self) -> Result<Self, String> {
        self.play(None, None).map_err(|why| format!("{why:#}"))?;
        Ok(self)
    }

    fn current_spore_home<'a>(&self, view: &View, expected: &'a sp::Thread) -> Result<&'a sp::Home, String> {
        let home = expected.home.as_ref().ok_or("This cable has no editable source edge.")?;
        if !rig_weave(view).threads.contains(expected) {
            return Err("The cable changed since it was selected.".into());
        }
        let id: usize = expected.id.parse().map_err(|_| "Invalid cable identity.")?;
        let readonly = view.links.iter().find(|link| link.id == id).map(|link| link.readonly)
            .or_else(|| view.stubs.iter().find(|stub| stub.id == id).map(|stub| stub.readonly))
            .ok_or("The cable is no longer projected.")?;
        if let Some(why) = readonly {
            return Err(format!("This cable is read-only ({why})."));
        }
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

fn authored_edge_index(path: &str, prefix: &str, count: usize) -> Result<usize, String> {
    path.strip_prefix(prefix).and_then(|index| index.parse().ok()).filter(|&index| index < count)
        .ok_or_else(|| "The authored cable is no longer at its projected home.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rig::Bundle;

    #[test]
    fn cathedral_voice_projects_its_exposed_parameters_from_the_core() {
        let played = Bundle::core("character.catpope").unwrap().unwrap().play(None, None).unwrap();
        let root = rig_weave(&played.wire_view("").unwrap());
        let voice = root.spores.iter().find(|spore| spore.id == "voice").unwrap();
        let interface = voice.interface.as_ref().unwrap();
        let index = interface.items.iter().find(|item| item.id == "voice.index").unwrap();
        assert_eq!((index.min, index.max, index.accepts), (Some(0.0), Some(8.0), sp::InterfaceAccepts::One));
        assert!(interface.items.iter().any(|item| item.dir == sp::Direction::Out && item.signal == sp::Signal::Audio));
        assert!(voice.faces.as_ref().unwrap().spore.iter().any(|entry| entry.item == index.id && entry.control == Some(sp::Control::Knob)));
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
        assert_eq!(stub.bus.as_ref().map(|bus| (bus.label.as_str(), bus.channels)), Some(("character.catpope", 2)));
        assert_eq!(stub.local.as_ref().map(|end| end.spore.as_str()), Some("voice"));
    }
    #[test]
    fn the_rig_border_names_its_scene_bus() {
        let played = Bundle::core("character.catpope").unwrap().unwrap().play(None, None).unwrap();
        for context in [None, Some("Cathedral")] {
            let weave = rig_weave(&played.wire_view_in_scene("", context).unwrap());
            let bus = weave.stubs.iter().find(|stub| stub.signal == sp::Signal::Audio && stub.side == sp::Direction::Out)
                .and_then(|stub| stub.bus.as_ref()).unwrap();
            assert_eq!(bus.label, context.unwrap_or("scene"));
        }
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
        assert!(unknown.bus.as_ref().is_some_and(|bus| bus.label.is_empty() && bus.channels == 2));
        assert!(sum.problems.iter().any(|problem| problem.at == unknown.thread && problem.text.contains("incoming audio bus")));
    }

}
