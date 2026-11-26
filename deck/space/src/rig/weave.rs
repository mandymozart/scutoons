//! Read-only projection of the core's rig wiring as one level of the Spores contract.
use super::{address::Address, wiring::View};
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
        let ports = [(sp::Direction::In, &node.inputs), (sp::Direction::Out, &node.outputs)].into_iter()
            .flat_map(|(dir, ports)| ports.iter().filter_map(move |port| {
                Some(sp::Port { id: port.name.clone(), label: port.name.clone(), signal: signal(port.ty)?, dir, hidden: None, matter: None, many: None })
            })).collect();
        let family = if is_track { sp::Family::Container } else if node.world.is_some() { sp::Family::World } else { sp::Family::Sound };
        sp::Spore { id: node.id.clone(), kind: node.kind.clone(), family, label: node.id.clone(),
            address, driver: sp::Driver::Deck, ports, enter, detail: None, picture: None, interface: None, faces: None }
    }).collect();
    let end = |i: usize, port: &str| Some(sp::End { spore: view.nodes.get(i)?.id.clone(), port: port.into() });
    let threads = view.links.iter().filter_map(|link| {
        Some(sp::Thread { id: link.id.to_string(), from: end(link.from, &link.out)?, to: end(link.to, &link.input)?,
            signal: signal(link.ty)?, label: None, home: None, crosses: None, count: None })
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
        Some(sp::Stub { thread, side, far, label: stub.port.clone(), signal, bus: stub.bus.clone(), local: Some(local), crosses })
    }).collect();
    sp::Weave { scope: sp::Scope::Rig, context, levels, spores, threads, stubs, problems, canvas: None }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rig::Bundle;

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
        let stub = &track.stubs[0];
        assert_eq!((stub.signal, stub.far.as_deref()), (sp::Signal::Audio, None));
        assert_eq!(stub.bus.as_ref().map(|bus| (bus.label.as_str(), bus.channels)), Some(("voice", 2)));
        assert_eq!(stub.local.as_ref().map(|end| end.spore.as_str()), Some("voice"));
    }
}
