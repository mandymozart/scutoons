use std::collections::HashSet;

use deck_kit::base::graph::Graph;
use protocol::spore_network::{Canvas, Point};

use super::canvas::{Target, GROUP};
use super::pick::PickChange;
use super::{ItemId, Results};
use crate::{Hit, State};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Pick(ItemId),
    Delete(ItemId),
    Fold(u32, bool),
    Ungroup(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edit {
    Unchanged,
    Layout,
    Picked(PickChange),
    Deleted { cleared_pick: bool },
}

impl Results {
    pub fn hit_target(&self, hit: Hit, graph: &Graph, canvas: &Canvas) -> Option<Target> {
        let id = match hit {
            Hit::Node(index) | Hit::NodeAlso(index) | Hit::More(index) | Hit::Fold(index) => {
                &graph.nodes.get(index)?.id
            }
            Hit::GroupName(index) | Hit::GroupColour(index) | Hit::GroupFold(index) => {
                &canvas.groups.as_ref()?.get(index)?.id
            }
            _ => return None,
        };
        self.target(id)
    }

    pub fn actions(&self, target: Target) -> Vec<Action> {
        match target {
            Target::Item(id) => {
                let Some(item) = self.item(id) else {
                    return Vec::new();
                };
                let mut actions = Vec::new();
                if self.picked != Some(id) && item.take.artifact().is_some() {
                    actions.push(Action::Pick(id));
                }
                actions.push(Action::Delete(id));
                actions
            }
            Target::Group(id) => self.group_of(id).map_or_else(Vec::new, |group| {
                vec![
                    Action::Fold(id, group.folded != Some(true)),
                    Action::Ungroup(id),
                ]
            }),
        }
    }

    pub fn apply(&mut self, action: Action) -> Edit {
        match action {
            Action::Pick(id) => self.pick_by_hand(id).map_or(Edit::Unchanged, Edit::Picked),
            Action::Delete(id) => {
                let cleared_pick = self.picked == Some(id);
                self.delete(id)
                    .map_or(Edit::Unchanged, |_| Edit::Deleted { cleared_pick })
            }
            Action::Fold(id, folded) if self.fold_group(id, folded) => Edit::Layout,
            Action::Ungroup(id) if self.ungroup(id) => Edit::Layout,
            _ => Edit::Unchanged,
        }
    }
}

impl Action {
    pub fn label(self) -> &'static str {
        match self {
            Self::Pick(_) => "Pick",
            Self::Delete(_) => "Delete",
            Self::Fold(_, true) => "Fold",
            Self::Fold(_, false) => "Open",
            Self::Ungroup(_) => "Ungroup",
        }
    }
}

/// A widget drag starts on a result or group body after selection. Commit once on release.
pub struct Drag {
    owner: String,
    targets: Vec<Target>,
    from: (f32, f32),
    pixels_per_rem: f32,
}

impl Drag {
    pub fn begin(
        results: &Results,
        state: &State,
        target: Target,
        cursor: (f32, f32),
        pixels_per_rem: f32,
    ) -> Self {
        let mut targets = vec![target];
        if let Target::Item(current) = target {
            let selected: Vec<_> = state
                .selected
                .iter()
                .filter_map(|id| results.target(id))
                .collect();
            if selected.contains(&Target::Item(current)) {
                targets = selected;
            }
        }
        Self {
            owner: results.owner.clone(),
            targets,
            from: cursor,
            pixels_per_rem,
        }
    }

    pub fn delta(&self, cursor: (f32, f32)) -> Option<Point> {
        let d = (cursor.0 - self.from.0, cursor.1 - self.from.1);
        (d.0.hypot(d.1) >= crate::pick::DRAG
            && self.pixels_per_rem.is_finite()
            && self.pixels_per_rem > 0.0)
            .then(|| Point {
                x: f64::from(d.0 / self.pixels_per_rem),
                y: f64::from(d.1 / self.pixels_per_rem),
            })
    }

    pub fn release(self, results: &mut Results, cursor: (f32, f32)) -> bool {
        if results.owner != self.owner {
            return false;
        }
        self.delta(cursor)
            .is_some_and(|delta| results.translate(&self.targets, delta.x, delta.y))
    }
}

/// Convert the selected widget nodes into a stable, duplicate-free list of members of this use.
pub fn selected_items(results: &Results, selected: &[String]) -> Vec<ItemId> {
    let mut seen = HashSet::new();
    selected
        .iter()
        .filter_map(|id| {
            if id.starts_with(GROUP) {
                return None;
            }
            let Target::Item(id) = results.target(id)? else {
                return None;
            };
            seen.insert(id).then_some(id)
        })
        .collect()
}
