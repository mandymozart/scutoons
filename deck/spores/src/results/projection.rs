use std::collections::{HashMap, HashSet};

use deck_kit::base::graph::{self, Direction, Graph, Metrics, Placed};
use protocol::spore_network::{Driver, Family, Point, Problem, Severity, Spore, Weave};

use super::canvas::{key, GROUP, ITEM};
use super::{Item, Results};

#[cfg(feature = "widget")]
pub fn producer_anchor(state: &crate::State, producer: &str, rem: f32) -> Option<Point> {
    if !rem.is_finite() || rem <= 0.0 {
        return None;
    }
    let (_, rect) = state.drawn.iter().find(|(id, _)| id == producer)?;
    let near = Point {
        x: f64::from(rect.x / rem),
        y: f64::from((rect.y + rect.h) / rem),
    };
    super::canvas::valid(&near).then_some(near)
}

impl Results {
    pub(super) fn project_picker(&self, weave: &mut Weave) -> Result<(), String> {
        let id = super::edit::PICKER;
        if weave.spores.iter().any(|spore| spore.id == id) {
            return Err("The result picker ID is already in use.".into());
        }
        let mut picker = card(
            id.into(),
            id,
            Family::Action,
            self.policy().label().into(),
            None,
            None,
            &weave.context,
        );
        picker.can_open_editor = None;
        weave.spores.push(picker);
        Ok(())
    }

    /// Add authoring-only cards to the existing widget projection for this use.
    /// Hosts should start from a fresh projection of the authored weave each time.
    pub fn project(&self, weave: &mut Weave) -> Result<(), String> {
        let groups = self.layout.groups.as_deref().unwrap_or_default();
        let owned: HashSet<_> = self
            .items
            .iter()
            .map(|item| key(item.id))
            .chain(groups.iter().map(|g| g.id.clone()))
            .collect();
        if weave.spores.iter().any(|spore| owned.contains(&spore.id))
            || weave.canvas.as_ref().is_some_and(|doc| {
                doc.groups
                    .iter()
                    .flatten()
                    .any(|group| owned.contains(&group.id))
                    || doc
                        .placed
                        .iter()
                        .flat_map(|placed| placed.keys())
                        .any(|key| owned.contains(key))
            })
        {
            return Err("A result card or group already has this canvas ID.".into());
        }
        for run in self.loops() {
            let Some(spore) = weave.spores.iter_mut().find(|spore| spore.id == run.spore) else { continue };
            let of = crate::builtin::loop_text(spore).and_then(protocol::event_rules::loop_rounds);
            spore.detail = Some(match (run.phase, of) {
                (super::LoopPhase::Running, Some(rounds)) => format!("round {} of {rounds}", run.round),
                (super::LoopPhase::Running, None) => format!("round {}, running", run.round),
                (super::LoopPhase::Done, _) => format!("ran {} rounds", run.round),
                (super::LoopPhase::Stopped, _) => format!("stopped by hand after {} rounds", run.round),
            });
            // a running loop offers its Stop on the card (#1198, unit 3): the host draws the button, the app stops it
            if run.phase == super::LoopPhase::Running {
                crate::builtin::show_stop(spore);
            }
        }
        for run in self.conditions() {
            let Some(spore) = weave.spores.iter_mut().find(|spore| spore.id == run.spore && spore.kind == crate::builtin::CONDITION) else { continue };
            spore.detail = Some(if run.holds { "holds" } else { "does not hold" }.into());
        }
        if owned.is_empty() && self.event_stops().is_empty() {
            return Ok(());
        }
        for stop in self.event_stops() {
            weave.problems.push(Problem {
                at: stop.spore.clone(),
                severity: Severity::Warning,
                text: stop.text.clone(),
            });
        }
        let doc = weave.canvas.get_or_insert_with(Default::default);
        let placed = doc.placed.get_or_insert_with(HashMap::new);
        let mut hidden = HashSet::new();
        for group in groups {
            if group.folded == Some(true) {
                let points = group
                    .spores
                    .iter()
                    .filter_map(|key| self.layout.placed.as_ref()?.get(key));
                if let Some(point) = points.cloned().reduce(|a, b| Point {
                    x: a.x.min(b.x),
                    y: a.y.min(b.y),
                }) {
                    placed.insert(group.id.clone(), point.clone());
                }
                hidden.extend(group.spores.iter());
                let card = card(
                    group.id.clone(),
                    "result-group",
                    Family::Container,
                    group.label.clone(),
                    None,
                    None,
                    &weave.context,
                );
                weave.spores.push(card);
                doc.folded
                    .get_or_insert_with(HashMap::new)
                    .insert(group.id.clone(), true);
            } else {
                doc.groups.get_or_insert_with(Vec::new).push(group.clone());
            }
        }
        for item in &self.items {
            let id = key(item.id);
            if hidden.contains(&id) {
                continue;
            }
            if let Some(point) = self.position(item.id) {
                placed.insert(id.clone(), point.clone());
            }
            let mut label = label(item);
            if !item.take.passed() {
                weave.problems.push(Problem {
                    at: id.clone(),
                    severity: Severity::Warning,
                    text: "Take failed".into(),
                });
            }
            if self.picked == Some(item.id) {
                label.push_str(" (picked)");
            }
            let detail = Some(format!(
                "Canvas v{}, from v{}",
                item.made_by.version, item.made_by.from
            ));
            let preview = item.take.artifact().and_then(|a| a.preview.clone());
            weave.spores.push(card(
                id,
                if self.picked == Some(item.id) {
                    "picked-result"
                } else if item.take.artifact().is_some() {
                    "result"
                } else {
                    "failed-result"
                },
                Family::Free,
                label,
                detail,
                preview,
                &item.made_by.canvas,
            ));
        }
        Ok(())
    }
}

pub(crate) fn label(item: &Item) -> String {
    match item.id.take {
        Some(take) => format!("Run {}, take {take}", item.id.run),
        None => format!("Version {}", item.id.run),
    }
}

fn card(
    id: String,
    kind: &str,
    family: Family,
    label: String,
    detail: Option<String>,
    picture: Option<String>,
    address: &str,
) -> Spore {
    Spore {
        id,
        kind: kind.into(),
        family,
        label,
        detail,
        clearance: None,
        picture,
        address: address.into(),
        driver: Driver::Editor,
        interface: None,
        faces: None,
        ports: Vec::new(),
        enter: None,
        can_open_editor: None,
        home: None,
    }
}

/// Keep result cards out of the weave's auto-layout. Their fixed positions apply in both flow directions.
pub fn layout(
    graph: &Graph,
    dir: Direction,
    metrics: &Metrics,
    footers: &[f32],
    doc: &protocol::spore_network::Canvas,
) -> Vec<Placed> {
    let Some(points) = doc.placed.as_ref() else {
        return graph::layout_with_extra(graph, dir, metrics, footers);
    };
    let result_point = |node: &graph::Node| {
        if node.id.starts_with(ITEM) || node.id.starts_with(GROUP) {
            points.get(&node.id)
        } else {
            None
        }
    };
    if graph.nodes.iter().all(|node| result_point(node).is_none()) {
        return graph::layout_with_extra(graph, dir, metrics, footers);
    }
    let mut regular = Graph::default();
    let mut regular_footers = Vec::new();
    let mut map = Vec::new();
    for (i, node) in graph.nodes.iter().enumerate() {
        let index = result_point(node).is_none().then(|| {
            let index = regular.nodes.len();
            regular.nodes.push(node.clone());
            regular_footers.push(footers.get(i).copied().unwrap_or_default());
            index
        });
        map.push(index);
    }
    for link in &graph.links {
        if let (Some(Some(from)), Some(Some(to))) = (map.get(link.from.0), map.get(link.to.0)) {
            let mut shifted = link.clone();
            shifted.from.0 = *from;
            shifted.to.0 = *to;
            regular.links.push(shifted);
        }
    }
    let mut regular =
        graph::layout_with_extra(&regular, dir, metrics, &regular_footers).into_iter();
    graph
        .nodes
        .iter()
        .enumerate()
        .map(|(i, node)| {
            if let Some(point) = result_point(node) {
                let card = Graph {
                    nodes: vec![node.clone()],
                    links: Vec::new(),
                };
                let mut placed = graph::layout_with_extra(
                    &card,
                    dir,
                    metrics,
                    &[footers.get(i).copied().unwrap_or_default()],
                )
                .remove(0);
                placed.rect.x = point.x as f32 * metrics.unit;
                placed.rect.y = point.y as f32 * metrics.unit;
                placed
            } else {
                regular.next().expect("each ordinary node was laid out")
            }
        })
        .collect()
}
