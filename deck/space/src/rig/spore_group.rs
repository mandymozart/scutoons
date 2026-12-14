use protocol::spore_network as sp;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GroupItem {
    pub id: String,
    pub member: String,
    pub item: String,
}

/// An authored group belongs to this rig's canvas at one level.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SporeGroup {
    pub id: String,
    pub label: String,
    pub context: String,
    pub members: Vec<String>,
    pub interface: Vec<GroupItem>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub faces: Option<super::spore_face::AuthoredFaces>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[cfg_attr(feature = "schema", schemars(with = "BTreeMap<String, SporePosition>"))]
    pub placed: BTreeMap<String, sp::Point>,
}

#[cfg(feature = "schema")]
#[allow(dead_code)]
#[derive(schemars::JsonSchema)]
struct SporePosition {
    x: f64,
    y: f64,
}

impl SporeGroup {
    pub(super) fn contains(&self, id: &str) -> bool {
        self.members.iter().any(|member| member == id)
    }

    pub(super) fn port(&self, end: &sp::End) -> Option<sp::End> {
        self.interface.iter().find(|entry| entry.member == end.spore && entry.item == end.port)
            .map(|entry| sp::End { spore: self.id.clone(), port: entry.id.clone() })
    }

    pub(super) fn card(&self, base: &sp::Weave) -> (sp::Spore, Vec<sp::Problem>) {
        let mut issues = Vec::new();
        let items: Vec<_> = self.interface.iter().map(|entry| {
            let resolved = base.spores.iter().find(|node| node.id == entry.member)
                .and_then(|node| node.interface.as_ref()?.items.iter().find(|item| item.id == entry.item));
            if let Some(item) = resolved {
                let mut item = item.clone();
                item.id.clone_from(&entry.id);
                return item;
            }
            issues.push(sp::Problem { at: self.id.clone(), severity: sp::Severity::Warning,
                text: format!("Missing Interface item {}.{}.", entry.member, entry.item) });
            let end = sp::End { spore: entry.member.clone(), port: entry.item.clone() };
            let (dir, signal) = base.threads.iter().find_map(|wire| {
                if wire.from == end { Some((sp::Direction::Out, wire.signal)) }
                else if wire.to == end { Some((sp::Direction::In, wire.signal)) } else { None }
            }).or_else(|| base.stubs.iter().find(|stub| stub.local.as_ref() == Some(&end)).map(|stub| (stub.side, stub.signal)))
                .unwrap_or((sp::Direction::In, sp::Signal::Far));
            sp::InterfaceItem { id: entry.id.clone(), label: format!("Missing: {}.{}", entry.member, entry.item),
                dir, signal, kinds: None, accepts: sp::InterfaceAccepts::One, min: None, max: None, default: None, value: None, unit: None, text: None, optional: None, also: None }
        }).collect();
        let ports = items.iter().map(|item| sp::Port {
            id: item.id.clone(), label: item.label.clone(), signal: item.signal, dir: item.dir,
            hidden: None, many: Some(item.accepts == sp::InterfaceAccepts::Many), matter: None,
        }).collect();
        let address = format!("rig/group:{}", self.id);
        let spore = sp::Spore {
            id: self.id.clone(), kind: "group".into(), family: sp::Family::Container, label: self.label.clone(),
            address: address.clone(), enter: Some(address), can_open_editor: None, driver: sp::Driver::Deck, ports, detail: None,
            clearance: None,
            picture: None, interface: Some(sp::Interface { items }), faces: self.faces.as_ref().map(sp::Faces::from), home: None,
        };
        (spore, issues)
    }

    fn fold(&self, weave: &mut sp::Weave) {
        let (card, mut issues) = self.card(weave);
        let mut crossing = |end: &sp::End, id: &str| {
            let port = self.port(end);
            if port.is_none() {
                issues.push(sp::Problem { at: self.id.clone(), severity: sp::Severity::Warning,
                    text: format!("Crossing cable '{id}' has no group binding for {}.{}.", end.spore, end.port) });
            }
            port
        };
        let mut internal = HashSet::new();
        weave.threads.retain_mut(|thread| {
            let from = self.contains(&thread.from.spore);
            let to = self.contains(&thread.to.spore);
            if from && to {
                internal.insert(thread.id.clone());
                return false;
            }
            if from {
                let Some(port) = crossing(&thread.from, &thread.id) else { return false };
                thread.from = port;
            }
            if to {
                let Some(port) = crossing(&thread.to, &thread.id) else { return false };
                thread.to = port;
            }
            true
        });
        weave.stubs.retain_mut(|stub| {
            if internal.contains(&stub.thread) { return false; }
            if let Some(local) = stub.local.as_mut().filter(|end| self.contains(&end.spore)) {
                let Some(port) = crossing(local, &stub.thread) else { return false };
                *local = port;
            }
            true
        });
        weave.spores.retain(|node| !self.contains(&node.id));
        weave.spores.push(card);
        weave.problems.extend(issues);
    }

    fn inside(&self, mut weave: sp::Weave, view: &super::wiring::View) -> sp::Weave {
        let (card, mut issues) = self.card(&weave);
        let context = card.address.clone();
        for item in card.interface.iter().flat_map(|interface| &interface.items) {
            let binding = self.interface.iter().find(|entry| entry.id == item.id).expect("a projected Interface item has a binding");
            let local = sp::End { spore: binding.member.clone(), port: binding.item.clone() };
            let bus = (item.signal == sp::Signal::Audio).then(|| {
                weave.stubs.iter().find(|stub| stub.local.as_ref() == Some(&local)).and_then(|stub| stub.bus.clone())
                    .or_else(|| view.links.iter().find_map(|link| {
                        let (node, pin) = if item.dir == sp::Direction::In { (link.to, &link.input) } else { (link.from, &link.out) };
                        if view.nodes.get(node)?.id != local.spore || *pin != local.port { return None; }
                        Some(sp::StubBus { label: view.context.clone(), channels: Some(u64::from(link.channels?)) })
                    }))
                    .or_else(|| {
                        let node = view.nodes.iter().find(|node| node.id == local.spore)?;
                        let kind = crate::graph::Kind::parse(&node.kind)?;
                        let pins = if item.dir == sp::Direction::In { kind.inputs() } else { kind.outputs() };
                        let pin = pins.iter().find(|pin| pin.name == local.port)?;
                        match pin.channels {
                            Some(deck_catalog::Channels::Count(channels)) => Some(sp::StubBus { label: view.context.clone(), channels: Some(u64::from(channels)) }),
                            None => Some(sp::StubBus { label: view.context.clone(), channels: Some(2) }),
                            Some(deck_catalog::Channels::Any(_)) => None,
                        }
                    })
            }).flatten();
            let bus = if item.signal == sp::Signal::Audio && bus.is_none() {
                issues.push(sp::Problem {
                    at: local.spore.clone(), severity: sp::Severity::Warning,
                    text: format!("Audio width is unresolved for '{}'.", item.label),
                });
                Some(sp::StubBus { label: view.context.clone(), channels: None })
            } else {
                bus
            };
            weave.stubs.push(sp::Stub {
                thread: format!("group-interface:{}", item.id), side: item.dir,
                far: None, label: item.label.clone(), signal: item.signal, bus, local: Some(local), crosses: None,
            });
        }
        weave.spores.retain(|node| self.contains(&node.id));
        weave.threads.retain(|thread| self.contains(&thread.from.spore) && self.contains(&thread.to.spore));
        weave.stubs.retain(|stub| stub.local.as_ref().is_some_and(|local| self.contains(&local.spore)));
        weave.problems.extend(issues);
        if !self.placed.is_empty() {
            weave.canvas.get_or_insert_with(sp::Canvas::default).placed = Some(
                self.placed.iter().filter(|(id, _)| self.contains(id))
                    .map(|(id, point)| (id.clone(), point.clone())).collect(),
            );
        }
        weave.context = context.clone();
        weave.levels.push(sp::Level { address: context, label: self.label.clone() });
        weave
    }
}

impl super::Bundle {
    pub(super) fn group_context<'a>(&'a self, context: &'a str) -> &'a str {
        context.strip_prefix("group:").and_then(|id| self.rig.spore_groups.iter().find(|group| group.id == id))
            .map_or(context, |group| group.context.as_str())
    }

    pub(super) fn member_end(&self, context: &str, end: &sp::End) -> sp::End {
        self.rig.spore_groups.iter().find(|group| group.context == context && group.id == end.spore)
            .and_then(|group| group.interface.iter().find(|item| item.id == end.port))
            .map_or_else(|| end.clone(), |item| sp::End { spore: item.member.clone(), port: item.item.clone() })
    }

    /// Project a rig level and its canvas-local groups from authored data.
    pub fn spores(&self, context: &str) -> anyhow::Result<sp::Weave> {
        self.spores_with_language(context, protocol::spore_text::Language::English)
    }

    pub fn spores_with_language(&self, context: &str, language: protocol::spore_text::Language) -> anyhow::Result<sp::Weave> {
        self.spores_with_language_parts(context, language, &super::no_parts)
    }

    /// `spores_with_language` with the rigs it carries (#1226 U2): the canvas projects the same play, so the parts are
    /// its spores and routes too – not a second fold.
    pub fn spores_with_language_parts(&self, context: &str, language: protocol::spore_text::Language, parts: super::Parts) -> anyhow::Result<sp::Weave> {
        let played = self.play_parts(None, None, parts)?;
        let project = |level| {
            let view = played.wire_view_with_language(level, None, language)?;
            let weave = super::weave::rig_weave_with_language(&view, language);
            Ok::<_, anyhow::Error>((view, weave))
        };
        let home = |path: String| Some(sp::Home { doc: format!("rig:{}", self.rig.subject), path });
        if let Some(id) = context.strip_prefix("group:") {
            let (at, group) = self.rig.spore_groups.iter().enumerate().find(|(_, group)| group.id == id)
                .ok_or_else(|| anyhow::anyhow!("Unknown Spores group '{id}'."))?;
            let (view, base) = project(&group.context)?;
            let mut inside = group.inside(base, &view);
            inside.home = home(format!("/spore_groups/{at}"));
            self.project_stored_canvas(context, &mut inside);
            return Ok(inside);
        }
        let (_, mut weave) = project(context)?;
        // #1226 U9: the rigs this one carries are spores of their own on its canvas, one card at each spot, with the
        // carrier's cables into them – the play already has their nodes and routes (U2, U6)
        if context.trim().is_empty() {
            let carried: Vec<(String, String)> = self.rig.attached.iter()
                .filter_map(|a| a.subject().map(|subject| (a.spot.clone(), subject.to_string())))
                .collect();
            if !carried.is_empty() {
                super::weave::fold_carried(&mut weave, &carried);
            }
        }
        for group in self.rig.spore_groups.iter().filter(|group| group.context == context) {
            group.fold(&mut weave);
        }
        weave.home = home(String::new());
        self.project_stored_canvas(context, &mut weave);
        Ok(weave)
    }

    fn project_stored_canvas(&self, context: &str, weave: &mut sp::Weave) {
        let Some(stored) = self.rig.spore_canvas.get(context) else { return };
        let doc = format!("rig:{}", self.rig.subject);
        let key = context.replace('~', "~0").replace('/', "~1");
        let placed = weave.canvas.get_or_insert_with(Default::default).placed.get_or_insert_with(Default::default);
        for (index, spore) in stored.spores.iter().enumerate() {
            let mut spore = spore.clone();
            let point = stored.placed.get(&spore.id);
            spore.id = format!("stored:{}", spore.id);
            spore.home = Some(sp::Home {
                doc: doc.clone(),
                path: format!("{}/{key}/spores/{index}", protocol::spore_checks::RIG_CANVAS_PATH),
            });
            if let Some(point) = point {
                placed.insert(spore.id.clone(), point.clone());
            }
            weave.spores.push(spore);
        }
    }

    pub fn move_spore_in_group(&self, context: &str, group: &str, member: &str, point: sp::Point) -> Result<Self, String> {
        if [point.x, point.y].into_iter().any(|value| !value.is_finite() || !(value as f32 * 64.0).is_finite()) {
            return Err("Invalid canvas position.".into());
        }
        let mut next = self.clone();
        let group = next.rig.spore_groups.iter_mut().find(|entry| entry.context == context && entry.id == group)
            .filter(|entry| entry.contains(member)).ok_or("This spore is not in an authored group on this canvas.")?;
        let view = self.spores(&format!("group:{}", group.id)).map_err(|why| format!("{why:#}"))?;
        if !view.spores.iter().any(|spore| spore.id == member) {
            return Err("This spore is no longer projected.".into());
        }
        group.placed.insert(member.into(), point);
        Ok(next)
    }

    /// Create one canvas-local group from selected spores and their current public items.
    pub fn group_spores(&self, context: &str, members: &[String]) -> Result<Self, String> {
        if context.starts_with("group:") { return Err("Create a group at its owning canvas level.".into()); }
        let weave = self.spores(context).map_err(|why| format!("{why:#}"))?;
        let selected: HashSet<_> = members.iter().collect();
        if selected.iter().any(|id| id.starts_with("stored:")) {
            return Err("Stored spores cannot join a rig group.".into());
        }
        if selected.len() < 2 { return Err("Select at least two spores.".into()); }
        let nodes: Vec<_> = weave.spores.iter().filter(|node| selected.contains(&node.id)).collect();
        if nodes.len() != selected.len() || nodes.iter().any(|node| node.kind == "group" || node.family == sp::Family::Far) {
            return Err("Every selected spore must belong to this canvas.".into());
        }
        let id = (1..).map(|i| format!("group-{i}"))
            .find(|id| !self.rig.spore_groups.iter().any(|group| group.id == *id) && !weave.spores.iter().any(|node| node.id == *id))
            .expect("a finite canvas has a free group ID");
        let interface = nodes.iter().flat_map(|node| {
            node.interface.iter().flat_map(|interface| &interface.items).map(move |item| (node, item))
        }).enumerate().map(|(index, (node, item))| GroupItem {
            id: format!("item-{}", index + 1), member: node.id.clone(), item: item.id.clone(),
        }).collect();
        let group = SporeGroup { label: id.clone(), id, context: context.into(),
            members: nodes.iter().map(|node| node.id.clone()).collect(), interface, faces: None, placed: BTreeMap::new() };
        for thread in &weave.threads {
            if group.contains(&thread.from.spore) != group.contains(&thread.to.spore) {
                let selected_end = if group.contains(&thread.from.spore) { &thread.from } else { &thread.to };
                if group.port(selected_end).is_none() {
                    return Err("A crossing cable needs a public group Interface item.".into());
                }
            }
        }
        let mut next = self.clone();
        next.rig.spore_groups.push(group);
        Ok(next)
    }
}

#[cfg(test)]
#[test]
fn a_local_group_keeps_its_interface_and_outside_wires_when_reloaded() {
    use super::Bundle;
    let bundle = Bundle::core("character.catpope").unwrap().unwrap();
    let edited = bundle.group_spores("drone", &["drone".into(), "fifth".into()]).unwrap();
    let item = edited.rig.spore_groups[0].interface[0].id.clone();
    let face = super::spore_face::AuthoredFaces {
        spore: Some(vec![sp::FaceEntry { item, port: true, control: None, anchor: None }]),
        inspector: None,
        body: Vec::new(),
    };
    let edited = edited.set_spore_face("drone", "group-1", Some(face.clone())).unwrap();
    let reload: Bundle = toml::from_str(&toml::to_string(&edited).unwrap()).unwrap();
    assert_eq!(reload.rig.spore_groups[0].faces.as_ref(), Some(&face));
    let parent = reload.spores("drone").unwrap();
    let group = parent.spores.iter().find(|spore| spore.kind == "group").unwrap();
    assert_eq!(parent.spores.len(), 2);
    assert_eq!(parent.threads.iter().filter(|thread| thread.from.spore == group.id).count(), 2);
    let inside = reload.spores("group:group-1").unwrap();
    assert_eq!(inside.spores.len(), 2);
    assert_eq!(inside.context, group.address);
    let items = &group.interface.as_ref().unwrap().items;
    assert!(items.iter().all(|item| inside.stubs.iter().any(|stub| stub.thread == format!("group-interface:{}", item.id))));
}

#[cfg(test)]
#[test]
fn a_group_reports_unresolved_audio_instead_of_borrowing_the_parent_bus() {
    let bundle = super::Bundle::core("character.catpope").unwrap().unwrap();
    let mut grouped = bundle.group_spores("drone", &["mix".into(), "fifth".into()]).unwrap();
    let inside = grouped.spores("group:group-1").unwrap();
    let inlet = inside.stubs.iter().find(|stub| stub.local.as_ref().is_some_and(|end| end.spore == "mix" && end.port == "in3")).unwrap();
    assert_eq!(inlet.bus.as_ref().unwrap().channels, Some(2));

    let mut view = grouped.play(None, None).unwrap().wire_view("drone").unwrap();
    let mut base = super::weave::rig_weave(&view);
    view.nodes.iter_mut().find(|node| node.id == "mix").unwrap().kind = "bus".into();
    let mixer = base.spores.iter_mut().find(|node| node.id == "mix").unwrap();
    mixer.ports.iter_mut().find(|port| port.id == "in3").unwrap().id = "in".into();
    mixer.interface.as_mut().unwrap().items.iter_mut().find(|item| item.id == "in3").unwrap().id = "in".into();
    let group = &mut grouped.rig.spore_groups[0];
    group.interface.iter_mut().find(|item| item.member == "mix" && item.item == "in3").unwrap().item = "in".into();
    let inside = group.inside(base, &view);
    let inlet = inside.stubs.iter().find(|stub| stub.local.as_ref().is_some_and(|end| end.spore == "mix" && end.port == "in")).unwrap();
    let item = group.interface.iter().find(|item| item.member == "mix" && item.item == "in").unwrap();
    assert_eq!(inlet.thread, format!("group-interface:{}", item.id));
    assert_eq!(inlet.bus.as_ref().unwrap().channels, None);
    assert!(inside.problems.iter().any(|problem| problem.at == "mix" && problem.text.contains("Audio width is unresolved")));
    // A stale member interface can coexist with a crossing thread from its former port.
    let group = &grouped.rig.spore_groups[0];
    let mut base = super::weave::rig_weave(&view);
    let edge = base.threads.iter().find(|t| group.contains(&t.from.spore) != group.contains(&t.to.spore)).unwrap().clone();
    let local = if group.contains(&edge.from.spore) { &edge.from } else { &edge.to };
    let group_port = group.port(local).unwrap();
    let member = base.spores.iter_mut().find(|s| s.id == local.spore).unwrap();
    member.interface.as_mut().unwrap().items.retain(|i| i.id != local.port);
    let mut unbound = group.clone();
    unbound.interface.retain(|e| e.id != group_port.port);
    let mut without = base.clone();
    unbound.fold(&mut without);
    assert!(without.problems.iter().any(|p| p.text.contains(&edge.id) && p.text.contains("no group binding")));
    group.fold(&mut base);
    assert!(base.spores.iter().find(|s| s.id == group.id).unwrap().ports.iter().any(|p| p.id == group_port.port && p.label.starts_with("Missing:")));
    assert!(base.threads.iter().any(|t| t.id == edge.id && (t.from == group_port || t.to == group_port)));
    grouped.rig.spore_groups[0].interface[0].member = "missing".into();
    assert!(grouped.spores("drone").unwrap().problems.iter().any(|problem| problem.at == "group-1" && problem.text.contains("Missing Interface item")));
}

#[cfg(test)]
#[test]
fn stored_rig_spores_survive_bad_neighbors_and_cannot_join_a_group() {
    let bundle = super::Bundle::core("character.catpope").unwrap().unwrap();
    let mut rig = serde_json::to_value(&bundle.rig).unwrap();
    rig["spore_canvas"] = serde_json::json!({"drone": {"spores": [
        {"id": "bad", "kind": "condition"},
        {"id": "good", "kind": "condition", "family": "rule", "label": "Condition",
         "address": "rig:character.catpope/drone/good", "driver": "server", "ports": []}
    ]}});
    let mut edited = bundle;
    edited.rig = serde_json::from_value(rig).unwrap();
    let weave = edited.spores("drone").unwrap();
    assert!(weave.spores.iter().any(|spore| spore.id == "stored:good"));
    assert!(!weave.spores.iter().any(|spore| spore.id == "stored:bad"));
    let refusal = edited.group_spores("drone", &["drone".into(), "stored:good".into()]).unwrap_err();
    assert_eq!(refusal, "Stored spores cannot join a rig group.");
    assert!(edited.rig.spore_groups.is_empty());
}
