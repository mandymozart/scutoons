use std::collections::{HashMap, HashSet};

use deck_kit::base::graph::Metrics;
use protocol::spore_network::{Group, Point};

use super::{Item, ItemId, Results};

pub(crate) const ITEM: &str = "result.";
pub(super) const GROUP: &str = "result-group.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Item(ItemId),
    Group(u32),
}

pub fn key(id: ItemId) -> String {
    match id.take {
        Some(take) => format!("{ITEM}{}.{take}", id.run),
        None => format!("{ITEM}{}", id.run),
    }
}

fn group_key(id: u32) -> String {
    format!("{GROUP}{id}")
}

pub(super) fn valid(point: &Point) -> bool {
    point.x.abs() <= f64::from(i32::MAX) && point.y.abs() <= f64::from(i32::MAX)
}

impl Results {
    pub fn target(&self, visual_id: &str) -> Option<Target> {
        if let Some(id) = visual_id.strip_prefix(GROUP).and_then(|id| id.parse().ok()) {
            return self.group_of(id).map(|_| Target::Group(id));
        }
        let mut parts = visual_id.strip_prefix(ITEM)?.split('.');
        let run = parts.next()?.parse().ok()?;
        let take = parts.next().map(str::parse).transpose().ok()?;
        let id = ItemId { run, take };
        (parts.next().is_none() && self.item(id).is_some()).then_some(Target::Item(id))
    }

    pub fn position(&self, id: ItemId) -> Option<&Point> {
        self.layout.placed.as_ref()?.get(&key(id))
    }

    pub(super) fn place_new(&mut self, id: ItemId, near: &Point) {
        let placed = self.layout.placed.get_or_insert_with(HashMap::new);
        let metrics = Metrics::of(1.0);
        let horizontal = f64::from(metrics.width + metrics.spacing);
        // Allow for the preview and status rows, even when previews are off.
        let vertical = f64::from(metrics.head + metrics.spacing) + 10.0;
        let mut start = near.clone();
        let limit = f64::from(i32::MAX);
        start.x = start.x.clamp(-limit, limit - 3.0 * horizontal);
        let depth = (placed.len() / 4 + 2) as f64 * vertical;
        start.y = start.y.clamp(-limit, (limit - depth).max(-limit));
        let bits = |value: f64| (value + 0.0).to_bits();
        let at = |point: &Point| (bits(point.x), bits(point.y));
        let occupied: HashSet<_> = placed.values().map(at).collect();
        let point = (0..=placed.len())
            .map(|slot| Point {
                x: start.x + (slot % 4) as f64 * horizontal,
                y: start.y + f64::from(metrics.spacing) + (slot / 4) as f64 * vertical,
            })
            .find(|point| !occupied.contains(&at(point)));
        if let Some(point) = point {
            placed.insert(key(id), point);
        }
    }

    pub fn move_item(&mut self, id: ItemId, point: Point) -> bool {
        if !valid(&point) || self.item(id).is_none() {
            return false;
        }
        self.layout
            .placed
            .get_or_insert_with(HashMap::new)
            .insert(key(id), point);
        true
    }

    pub fn translate(&mut self, targets: &[Target], dx: f64, dy: f64) -> bool {
        let Some(placed) = self.layout.placed.as_mut() else {
            return false;
        };
        let mut keys = HashSet::new();
        for target in targets {
            match target {
                Target::Item(id) => {
                    keys.insert(key(*id));
                }
                Target::Group(id) => {
                    let Some(group) = self
                        .layout
                        .groups
                        .iter()
                        .flatten()
                        .find(|g| g.id == group_key(*id))
                    else {
                        return false;
                    };
                    keys.extend(group.spores.iter().cloned());
                }
            }
        }
        let moves: Option<Vec<_>> = keys
            .into_iter()
            .map(|key| {
                let from = placed.get(&key)?;
                let to = Point {
                    x: from.x + dx,
                    y: from.y + dy,
                };
                valid(&to).then_some((key, to))
            })
            .collect();
        let Some(moves) = moves.filter(|moves| !moves.is_empty()) else {
            return false;
        };
        placed.extend(moves);
        true
    }

    pub fn group(&mut self, name: &str, members: &[ItemId]) -> Option<u32> {
        let label = name.trim();
        if label.is_empty()
            || members.is_empty()
            || members.iter().any(|id| self.item(*id).is_none())
        {
            return None;
        }
        let id = self.next_group.checked_add(1)?;
        let mut seen = HashSet::new();
        let spores: Vec<_> = members
            .iter()
            .map(|&id| key(id))
            .filter(|key| seen.insert(key.clone()))
            .collect();
        let groups = self.layout.groups.get_or_insert_with(Vec::new);
        for group in groups.iter_mut() {
            group.spores.retain(|member| !seen.contains(member));
        }
        groups.retain(|group| !group.spores.is_empty());
        groups.push(Group {
            id: group_key(id),
            label: label.into(),
            colour: None,
            spores,
            folded: None,
        });
        self.next_group = id;
        Some(id)
    }

    pub fn group_of(&self, id: u32) -> Option<&Group> {
        self.layout
            .groups
            .as_ref()?
            .iter()
            .find(|group| group.id == group_key(id))
    }

    pub fn rename_group(&mut self, id: u32, name: &str) -> bool {
        let Some(group) = self
            .layout
            .groups
            .iter_mut()
            .flatten()
            .find(|group| group.id == group_key(id))
        else {
            return false;
        };
        let name = name.trim();
        if name.is_empty() {
            return false;
        }
        group.label = name.into();
        true
    }

    pub fn fold_group(&mut self, id: u32, folded: bool) -> bool {
        let Some(group) = self
            .layout
            .groups
            .iter_mut()
            .flatten()
            .find(|group| group.id == group_key(id))
        else {
            return false;
        };
        group.folded = folded.then_some(true);
        true
    }

    pub fn ungroup(&mut self, id: u32) -> bool {
        let Some(groups) = self.layout.groups.as_mut() else {
            return false;
        };
        let len = groups.len();
        groups.retain(|group| group.id != group_key(id));
        groups.len() != len
    }

    /// Keep the slot's canvas when the selected result is deleted. The host can clear that slot's output.
    pub fn delete(&mut self, id: ItemId) -> Option<Item> {
        let i = self.items.iter().position(|item| item.id == id)?;
        let key = key(id);
        if let Some(placed) = self.layout.placed.as_mut() {
            placed.remove(&key);
        }
        if let Some(groups) = self.layout.groups.as_mut() {
            for group in groups.iter_mut() {
                group.spores.retain(|member| member != &key);
            }
            groups.retain(|group| !group.spores.is_empty());
        }
        if self.picked == Some(id) {
            self.picked = None;
            self.pick_revision += 1;
        }
        Some(self.items.remove(i))
    }
}
