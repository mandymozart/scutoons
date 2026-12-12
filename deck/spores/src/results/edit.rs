use serde::{Deserialize, Serialize};

use super::{canvas, pick::Policy, Results};
#[cfg(feature = "widget")]
use crate::{Hit, State};
use protocol::spore_network::Weave;

pub const PICKER: &str = "result-picker";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    Move { ids: Vec<String>, dx: f64, dy: f64 },
    Group { ids: Vec<String> },
    Pick { id: String },
    Delete { id: String },
    Fold { id: String },
    Ungroup { id: String },
    Policy { policy: Policy },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Row {
    pub id: &'static str,
    pub label: &'static str,
    pub enabled: bool,
}

#[cfg(feature = "widget")]
#[derive(Default)]
pub struct Pointer {
    drag: Option<Drag>,
}

#[cfg(feature = "widget")]
struct Drag {
    ids: Vec<String>,
    from: (f32, f32),
    pixels_per_rem: f32,
}

fn node_kind<'a>(weave: &'a Weave, id: &str) -> Option<&'a str> {
    weave
        .spores
        .iter()
        .find(|node| node.id == id)
        .map(|node| node.kind.as_str())
}

fn item(weave: &Weave, id: &str) -> bool {
    matches!(
        node_kind(weave, id),
        Some("result" | "picked-result" | "failed-result")
    ) && id.starts_with(canvas::ITEM)
        && !id.contains('/')
}

fn group(weave: &Weave, id: &str) -> bool {
    id.starts_with(canvas::GROUP)
        && !id.contains('/')
        && (node_kind(weave, id) == Some("result-group")
            || weave
                .canvas
                .as_ref()
                .and_then(|doc| doc.groups.as_ref())
                .is_some_and(|groups| {
                    groups
                        .iter()
                        .any(|group| group.id == id && groupable(weave, &group.spores))
                }))
}

#[cfg(feature = "widget")]
pub fn target(state: &State, weave: &Weave, hit: Hit) -> Option<String> {
    let id = match hit {
        Hit::Node(i) | Hit::NodeAlso(i) | Hit::More(i) | Hit::Fold(i) => {
            state.graph.nodes.get(i)?.id.clone()
        }
        Hit::GroupName(i) | Hit::GroupFold(i) => {
            weave.canvas.as_ref()?.groups.as_ref()?.get(i)?.id.clone()
        }
        _ => return None,
    };
    (item(weave, &id)
        || group(weave, &id)
        || (id == PICKER && node_kind(weave, &id) == Some(PICKER)))
    .then_some(id)
}

fn groupable(weave: &Weave, ids: &[String]) -> bool {
    !ids.is_empty() && ids.iter().all(|id| item(weave, id))
}

pub fn group_command(weave: &Weave, ids: &[String]) -> Option<Command> {
    groupable(weave, ids).then(|| Command::Group { ids: ids.to_vec() })
}

pub fn rows(weave: &Weave, id: &str, selected: &[String]) -> Vec<Row> {
    let row = |id, label| Row {
        id,
        label,
        enabled: true,
    };
    match node_kind(weave, id) {
        Some(PICKER) if id == PICKER => vec![
            row("result_latest", "Latest"),
            row("result_manual", "By hand"),
            row("result_condition", "Condition"),
            row("result_judge", "Judge"),
        ],
        _ if group(weave, id) => vec![
            row(
                "result_fold",
                if node_kind(weave, id) == Some("result-group") {
                    "Open"
                } else {
                    "Fold"
                },
            ),
            row("result_ungroup", "Ungroup"),
        ],
        _ if item(weave, id) => {
            let ids = if selected.contains(&id.to_string()) {
                selected
            } else {
                &[]
            };
            let mut rows = Vec::new();
            if node_kind(weave, id) == Some("result") {
                rows.push(row("result_pick", "Pick"));
            }
            if ids.is_empty() || groupable(weave, ids) {
                rows.push(row("result_group", "Group"));
            }
            rows.push(row("result_delete", "Delete"));
            rows
        }
        _ => Vec::new(),
    }
}

pub fn command(weave: &Weave, id: &str, selected: &[String], action: &str) -> Option<Command> {
    rows(weave, id, selected)
        .iter()
        .find(|row| row.id == action && row.enabled)?;
    Some(match action {
        "result_latest" => Command::Policy {
            policy: Policy::Latest,
        },
        "result_manual" => Command::Policy {
            policy: Policy::Manual,
        },
        "result_condition" => Command::Policy {
            policy: Policy::Condition,
        },
        "result_judge" => Command::Policy {
            policy: Policy::Judge,
        },
        "result_pick" => Command::Pick { id: id.into() },
        "result_delete" => Command::Delete { id: id.into() },
        "result_group" => Command::Group {
            ids: if selected.iter().any(|s| s == id) {
                selected.to_vec()
            } else {
                vec![id.into()]
            },
        },
        "result_fold" => Command::Fold { id: id.into() },
        "result_ungroup" => Command::Ungroup { id: id.into() },
        _ => return None,
    })
}

/// Freeze the offered commands, including the selection used by Group.
pub fn menu(weave: &Weave, id: &str, selected: &[String]) -> Vec<(Row, Command)> {
    rows(weave, id, selected)
        .into_iter()
        .filter_map(|row| command(weave, id, selected, row.id).map(|op| (row, op)))
        .collect()
}

#[cfg(feature = "widget")]
impl Pointer {
    pub fn press(
        &mut self,
        state: &State,
        weave: &Weave,
        hit: Hit,
        from: (f32, f32),
        pixels_per_rem: f32,
    ) -> Option<Command> {
        self.drag = None;
        let id = target(state, weave, hit)?;
        if matches!(hit, Hit::GroupFold(_) | Hit::Fold(_)) && group(weave, &id) {
            return Some(Command::Fold { id });
        }
        if matches!(hit, Hit::Node(_) | Hit::NodeAlso(_) | Hit::GroupName(_))
            && (item(weave, &id) || group(weave, &id))
        {
            let ids = if item(weave, &id)
                && state.selected.contains(&id)
                && groupable(weave, &state.selected)
            {
                state.selected.clone()
            } else {
                vec![id]
            };
            self.drag = Some(Drag {
                ids,
                from,
                pixels_per_rem,
            });
        }
        None
    }

    pub fn cancel(&mut self) -> bool {
        self.drag.take().is_some()
    }

    pub fn preview(&self, at: (f32, f32)) -> Option<Command> {
        let drag = self.drag.as_ref()?;
        let (x, y) = (at.0 - drag.from.0, at.1 - drag.from.1);
        if !x.is_finite()
            || !y.is_finite()
            || x.hypot(y) < crate::pick::DRAG
            || !drag.pixels_per_rem.is_finite()
            || drag.pixels_per_rem <= 0.0
        {
            return None;
        }
        Some(Command::Move {
            ids: drag.ids.clone(),
            dx: (x / drag.pixels_per_rem).into(),
            dy: (y / drag.pixels_per_rem).into(),
        })
    }

    pub fn release(&mut self, at: (f32, f32)) -> Option<Command> {
        let edit = self.preview(at);
        self.cancel();
        edit
    }
}

impl Results {
    pub fn apply_command(&mut self, command: Command) -> bool {
        use canvas::Target::{Group, Item};
        match command {
            Command::Move { ids, dx, dy } => {
                let targets: Option<Vec<_>> = ids.iter().map(|id| self.target(id)).collect();
                targets.is_some_and(|targets| self.translate(&targets, dx, dy))
            }
            Command::Group { ids } => {
                let items: Option<Vec<_>> = ids
                    .iter()
                    .map(|id| match self.target(id)? {
                        Item(item) => Some(item),
                        Group(_) => None,
                    })
                    .collect();
                let name = format!("Group {}", self.next_group.saturating_add(1));
                items.is_some_and(|items| self.group(&name, &items).is_some())
            }
            Command::Pick { id } => {
                matches!(self.target(&id), Some(Item(item)) if self.pick_by_hand(item).is_some())
            }
            Command::Delete { id } => {
                matches!(self.target(&id), Some(Item(item)) if self.delete(item).is_some())
            }
            Command::Fold { id } => {
                matches!(self.target(&id), Some(Group(group)) if self.group_of(group)
                .map(|group| group.folded != Some(true)).is_some_and(|folded| self.fold_group(group, folded)))
            }
            Command::Ungroup { id } => {
                matches!(self.target(&id), Some(Group(group)) if self.ungroup(group))
            }
            Command::Policy { policy } => {
                if self.policy == policy {
                    return false;
                }
                self.policy = policy;
                true
            }
        }
    }
}

pub fn preview_canvas(weave: &Weave, command: Command) -> Option<protocol::spore_network::Canvas> {
    let Command::Move { ids, dx, dy } = command else {
        return None;
    };
    let mut doc = weave.canvas.clone()?;
    let placed = doc.placed.as_mut()?;
    let mut moved = std::collections::HashSet::new();
    for id in &ids {
        if let Some(group) = doc.groups.iter().flatten().find(|group| &group.id == id) {
            moved.extend(group.spores.iter());
        } else {
            moved.insert(id);
        }
    }
    for id in moved {
        if let Some(point) = placed.get_mut(id) {
            let next = protocol::spore_network::Point {
                x: point.x + dx,
                y: point.y + dy,
            };
            if !canvas::valid(&next) {
                return None;
            }
            *point = next;
        }
    }
    Some(doc)
}
