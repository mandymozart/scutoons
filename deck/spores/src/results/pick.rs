use super::{Artifact, Item, ItemId, Results};
use deck_space::story::Based;
use protocol::library::{FileOrigin, LibraryEntry};
use protocol::spore_checks::{check_pair, socket, WireKind};
use protocol::spore_network::{
    Direction, Driver, End, Family, Interface, InterfaceAccepts, InterfaceItem, Port, Signal,
    Spore, Weave,
};
use serde::{Deserialize, Serialize};

pub const EVENT: &str = "pick";
pub const TAKES: &str = "takes";
pub const OUTPUT: &str = "out";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trigger {
    Completion,
    Event,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Policy {
    #[default]
    Latest,
    Manual,
    Condition,
    /// A judge spore decides. Its choice arrives as an event (`event_pick` with `Rule::Judge`), so a
    /// completion pass picks nothing by itself.
    Judge,
}

impl Policy {
    pub fn is_latest(&self) -> bool {
        *self == Self::Latest
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Latest => "Pick latest",
            Self::Manual => "Pick by hand",
            Self::Condition => "Pick passing take",
            Self::Judge => "Pick by judge",
        }
    }

    pub fn rule(self) -> Rule<'static> {
        match self {
            Self::Latest => Rule::Latest,
            // Manual and Judge both wait: the hand's pick comes through `pick_by_hand`, the judge's
            // through `event_pick` on a wired pick inlet.
            Self::Manual | Self::Judge => Rule::Manual,
            Self::Condition => Rule::Condition(&|_| true),
        }
    }
}

impl Results {
    pub fn policy(&self) -> Policy {
        self.policy
    }
}

pub enum Rule<'a> {
    Latest,
    Manual,
    Judge(&'a dyn Fn(&[&Item]) -> Option<ItemId>),
    Condition(&'a dyn Fn(&Item) -> bool),
}

pub struct PickSpore<'a> {
    pub trigger: Trigger,
    pub rule: Rule<'a>,
}

impl Default for PickSpore<'_> {
    fn default() -> Self {
        Self {
            trigger: Trigger::Completion,
            rule: Rule::Latest,
        }
    }
}

impl<'a> PickSpore<'a> {
    pub fn in_weave(weave: &Weave, id: &str, rule: Rule<'a>) -> Option<Self> {
        let node = weave.spores.iter().find(|node| node.id == id)?;
        let inlet = socket(node, EVENT, Direction::In).ok()?;
        if inlet.signal != Signal::Event {
            return None;
        }
        let targets = |end: &End| end.spore == id && end.port == EVENT;
        // A broken or disconnected event source must not turn a wired picker into an automatic one.
        let wired = weave.threads.iter().any(|thread| targets(&thread.to))
            || weave
                .stubs
                .iter()
                .any(|stub| stub.side == Direction::In && stub.local.as_ref().is_some_and(targets));
        Some(PickSpore {
            trigger: if wired {
                Trigger::Event
            } else {
                Trigger::Completion
            },
            rule,
        })
    }

    pub(super) fn select(&self, batch: &[Item]) -> Option<ItemId> {
        let passed = batch.iter().filter(|item| item.take.passed());
        match self.rule {
            Rule::Manual => None,
            Rule::Latest => batch
                .iter()
                .rev()
                .find(|item| item.take.artifact().is_some())
                .map(|item| item.id),
            Rule::Condition(test) => passed.rev().find(|item| test(item)).map(|item| item.id),
            Rule::Judge(judge) => {
                let ready: Vec<_> = passed.collect();
                let id = judge(&ready)?;
                ready.iter().any(|item| item.id == id).then_some(id)
            }
        }
    }
}

/// A Pick carries the same exact kind through to the output, using H8's port rules.
pub fn spore(id: String, address: String, signal: Signal, kind: WireKind) -> Option<Spore> {
    let kinds = match kind {
        WireKind::Signal(_) => None,
        WireKind::Carried(kind) => Some(vec![kind]),
    };
    let item = |id: &str, label: &str, dir, signal, kinds, accepts| InterfaceItem {
        id: id.into(),
        label: label.into(),
        dir,
        signal,
        kinds,
        accepts,
        min: None,
        max: None,
        default: None,
        value: None,
        unit: None,
        text: None,
        optional: None,
        also: None,
    };
    let items = vec![
        item(
            TAKES,
            "Takes",
            Direction::In,
            signal,
            kinds.clone(),
            InterfaceAccepts::Many,
        ),
        item(
            EVENT,
            "Pick now",
            Direction::In,
            Signal::Event,
            None,
            InterfaceAccepts::Many,
        ),
        item(
            OUTPUT,
            "Result",
            Direction::Out,
            signal,
            kinds,
            InterfaceAccepts::One,
        ),
    ];
    let ports = items
        .iter()
        .map(|item| Port {
            id: item.id.clone(),
            label: item.label.clone(),
            dir: item.dir,
            signal: item.signal,
            many: Some(item.accepts == InterfaceAccepts::Many),
            hidden: None,
            matter: None,
        })
        .collect();
    let node = Spore {
        id,
        address,
        kind: "pick".into(),
        family: Family::Action,
        label: "Pick".into(),
        detail: None,
        clearance: None,
        driver: Driver::Editor,
        interface: Some(Interface { items }),
        faces: None,
        ports,
        enter: None,
        can_open_editor: None,
        picture: None,
        home: None,
    };
    let output = socket(&node, OUTPUT, Direction::Out).ok()?;
    (signal != Signal::Event
        && output.wire_kinds().eq([kind])
        && check_pair(output, socket(&node, TAKES, Direction::In).ok()?).is_ok())
    .then_some(node)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PickChange {
    pub previous: Option<ItemId>,
    pub current: ItemId,
}

/// A candidate for the existing Library publication path, scoped to this exact selection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Selected {
    owner: String,
    revision: u64,
    id: ItemId,
}

impl Results {
    pub fn picked(&self) -> Option<&Item> {
        self.item(self.picked?)
    }

    pub(super) fn set_pick(&mut self, id: ItemId) -> Option<PickChange> {
        if self.picked == Some(id) || self.item(id)?.take.artifact().is_none() {
            return None;
        }
        let previous = self.picked.replace(id);
        self.pick_revision += 1;
        Some(PickChange {
            previous,
            current: id,
        })
    }

    pub fn pick_by_hand(&mut self, id: ItemId) -> Option<PickChange> {
        self.set_pick(id)
    }

    /// Invoke on delivery into the current pick inlet. A judge can choose from the eligible takes of the latest batch.
    pub fn event_pick(&mut self, picker: &PickSpore<'_>) -> Option<PickChange> {
        if picker.trigger != Trigger::Event {
            return None;
        }
        let run = self.items.last()?.id.run;
        let start = self.items.partition_point(|item| item.id.run < run);
        let candidates = if matches!(picker.rule, Rule::Latest) {
            &self.items
        } else {
            &self.items[start..]
        };
        let id = picker.select(candidates)?;
        self.set_pick(id)
    }

    pub fn selection(&self) -> Option<(Selected, &Artifact)> {
        let item = self.picked()?;
        let key = Selected {
            owner: self.owner.clone(),
            revision: self.pick_revision,
            id: item.id,
        };
        Some((key, item.take.artifact()?))
    }

    /// Resolve only the live selection in the use's authorized asset/Library adapter.
    pub fn selected_artifact(&self, key: &Selected) -> Option<&Artifact> {
        let (current, artifact) = self.selection()?;
        (current == *key).then_some(artifact)
    }

    /// The resolver uses the existing authorized Library query for this work artifact's promoted file.
    pub fn library_file(
        &self,
        resolve: impl FnOnce(&Artifact) -> Option<LibraryEntry>,
    ) -> Option<LibraryEntry> {
        let (_, artifact) = self.selection()?;
        let entry = resolve(artifact)?;
        let (kind, path) = entry.address.split_once(':')?;
        (entry.r#type.is_none()
            && entry.origin == Some(FileOrigin::Generated)
            && !path.is_empty()
            && entry.kind.is_some_and(|file| file.as_str() == kind))
        .then_some(entry)
    }

    pub fn update_based(&self, based: &mut Based) -> bool {
        let Some(item) = self.picked() else {
            return false;
        };
        if based.made_by.as_ref() == Some(&item.made_by) {
            return false;
        }
        based.pick_made(item.made_by.clone());
        true
    }
}
