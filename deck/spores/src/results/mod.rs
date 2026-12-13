use deck_space::story::{MadeBy, Version};
use protocol::event_rules::{Trail, TrailEnd};
use protocol::spore_network::{Canvas, End, Point};
use serde::{Deserialize, Serialize};

pub mod canvas;
pub mod edit;
#[cfg(feature = "widget")]
pub mod gesture;
pub mod pick;
pub mod projection;
pub mod rig;
pub mod show;
pub mod story;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_prompt;
#[cfg(test)]
mod tests_condition;
#[cfg(test)]
mod tests_loop;
#[cfg(test)]
mod tests_loop_warning;
#[cfg(test)]
mod tests_by_hand;
#[cfg(test)]
mod tests_part;
#[cfg(test)]
mod tests_inherit;
#[cfg(test)]
mod tests_optional;
#[cfg(test)]
mod tests_driver;
#[cfg(test)]
mod tests_pinned;
#[cfg(test)]
mod tests_tab;
#[cfg(test)]
mod tests_start;
#[cfg(test)]
mod tests_script_scene;
#[cfg(test)]
mod tests_show;
#[cfg(test)]
mod tests_shot_picture;
#[cfg(test)]
mod tests_previs_video;
#[cfg(test)]
mod tests_far;

use pick::{PickChange, PickSpore, Trigger};

/// Identity within a canvas use. The run is a version, and a multi-output run adds take numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ItemId {
    pub run: u32,
    pub take: Option<u32>,
}

/// Reference to a durable, private work result supplied by the executing spore.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Artifact {
    pub work: String,
    pub preview: Option<String>,
}

/// One tool a producer ran with (#1225): its name and version, a fact of the run kept on the item to explain the file.
/// It is shown only and never compared: not part of the recipe, no reason to refuse a run or mark a version stale.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tool {
    pub name: String,
    pub version: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Take {
    Passed(Artifact),
    Rejected(Artifact),
    Failed(String),
}

impl Take {
    pub fn artifact(&self) -> Option<&Artifact> {
        match self {
            Self::Passed(artifact) | Self::Rejected(artifact) => Some(artifact),
            Self::Failed(_) => None,
        }
    }

    pub fn passed(&self) -> bool {
        matches!(self, Self::Passed(_))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    pub id: ItemId,
    pub made_by: MadeBy,
    pub producer: String,
    pub take: Take,
    /// a run for one part (#1182): the part it wrote and the version it took the rest from; none for a whole run
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<Part>,
    /// the tools the producer ran with (#1225): shown to explain the file, never compared
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tools: Vec<Tool>,
}

/// What a run for one part of an output made of parts wrote (MASTERS.md rule 11): the part by its name (a shot's id,
/// the name it keeps from run to run) and the version it took the rest from – the one picked when the run started.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Part {
    pub shot: String,
    pub rest: ItemId,
}

/// One slot-qualified wire end an event chain already fired. The slot is the results owner
/// (`story:<chapter>/<scene>/<representation>`), so the same end on another use is another entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrailEntry {
    pub slot: String,
    pub end: End,
}

impl TrailEnd for TrailEntry {
    fn spore(&self) -> &str {
        &self.end.spore
    }

    fn identity(&self) -> String {
        format!("{}\0{}\0{}", self.slot, self.end.spore, self.end.port)
    }
}

/// A loop the event trail stopped on this use, shown on the canvas.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventStop {
    pub spore: String,
    pub port: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunSpec {
    pub canvas: String,
    pub version: Version,
    pub from: Version,
    pub producer: String,
    /// The producer's bottom-left in canvas rems, as measured when the run starts.
    pub near: Point,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunTicket {
    owner: String,
    number: u32,
}

impl RunTicket {
    pub fn owner(&self) -> &str {
        &self.owner
    }

    pub fn number(&self) -> u32 {
        self.number
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Restart {
    pub started: Option<RunTicket>,
    pub cancelled: Option<RunTicket>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Running {
    ticket: RunTicket,
    spec: RunSpec,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    part: Option<Part>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    trail: Option<Trail<TrailEntry>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Finish {
    Stale,
    Failed,
    Finished {
        run: u32,
        picked: Option<PickChange>,
    },
}

/// Where a loop spore (#1198) stands for one use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LoopPhase {
    /// it let a round through and waits for the chain to come back (or, without an end, until it is stopped)
    Running,
    /// it ran all its rounds, or a condition on its chain ended it
    Done,
    /// stopped by hand: the next delivery through it is kept out
    Stopped,
}

/// One loop spore's state for a use: its id on the canvas, the round it let through last, its phase.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoopRun {
    pub spore: String,
    pub round: u32,
    pub phase: LoopPhase,
}

/// What a condition spore (#1199) decided on this use's last run: whether its expression held for every shot read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConditionRun {
    pub spore: String,
    pub holds: bool,
}

/// One stable use owns this document. The shared weave has its own lifecycle.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct Results {
    owner: String,
    issued: u32,
    items: Vec<Item>,
    layout: Canvas,
    next_group: u32,
    picked: Option<ItemId>,
    pick_revision: u64,
    #[serde(default, skip_serializing_if = "pick::Policy::is_latest")]
    policy: pick::Policy,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    running: Option<Running>,
    /// the base's version the use's `event:changed` listeners last heard (#1151): a draft version
    /// bump past it – and past what the use ran from or reviewed – fires them once
    #[serde(default, skip_serializing_if = "Option::is_none")]
    heard: Option<u32>,
    /// loops the event trail stopped on this use, shown as canvas warnings
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    event_stops: Vec<EventStop>,
    /// what each loop spore (#1198) on the canvas has done for this use: its round, and whether it still runs
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    loops: Vec<LoopRun>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    deferred_events: Vec<story::Deferred>,
    /// what each condition spore (#1199) on the canvas decided on this use's last run
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    conditions: Vec<ConditionRun>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    switched: std::collections::BTreeSet<String>,
    /// what this use, an instance, lays over its master (MASTERS.md rule 7): its overwrites and its additions, kept
    /// with the canvas they were made on, so a slot pointed at another canvas reads none of them
    #[serde(default, skip_serializing_if = "Option::is_none")]
    over: Option<OverMaster>,
}

/// What an instance lays over the canvas it was made on (`generator:<id>`): its overwrites in the shape a variant
/// keeps over its base (`deck_space::scene_based::Overwrite`), and the spores and wires it adds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OverMaster {
    pub canvas: String,
    #[serde(flatten)]
    pub own: crate::authoring::Over,
}

impl Results {
    /// The owner is the persisted identity of this use, independent of the shared weave.
    pub fn new(owner: impl Into<String>) -> Self {
        Self {
            owner: owner.into(),
            issued: 0,
            items: Vec::new(),
            layout: Canvas::default(),
            next_group: 0,
            picked: None,
            pick_revision: 0,
            policy: pick::Policy::Latest,
            running: None,
            heard: None,
            event_stops: Vec::new(),
            loops: Vec::new(),
            deferred_events: Vec::new(),
            conditions: Vec::new(),
            switched: Default::default(),
            over: None,
        }
    }

    /// What the use lays over `canvas`; nothing when it lays nothing, or lays it over another canvas.
    pub fn over(&self, canvas: &str) -> crate::authoring::Over {
        match &self.over {
            Some(over) if over.canvas == canvas => over.own.clone(),
            _ => Default::default(),
        }
    }

    /// What the use lays over `canvas` from now on; nothing drops it.
    pub fn set_over(&mut self, canvas: &str, own: crate::authoring::Over) {
        self.over = (!own.is_empty()).then(|| OverMaster { canvas: canvas.into(), own });
    }

    /// The base's version the use's `event:changed` listeners last heard, if any (#1151).
    pub fn heard(&self) -> Option<u32> {
        self.heard
    }

    /// The `event:changed` listeners heard the base at `version`; an older version leaves it.
    pub fn hear(&mut self, version: u32) {
        self.heard = Some(self.heard.map_or(version, |heard| heard.max(version)));
    }

    /// The loop spores' state for this use (#1198).
    pub fn loops(&self) -> &[LoopRun] {
        &self.loops
    }

    pub fn loop_run(&self, spore: &str) -> Option<&LoopRun> {
        self.loops.iter().find(|run| run.spore == spore)
    }

    pub(crate) fn set_loop(&mut self, spore: &str, round: u32, phase: LoopPhase) {
        self.loops.retain(|run| run.spore != spore);
        self.loops.push(LoopRun { spore: spore.into(), round, phase });
    }

    /// What the condition spores decided on this use's last run (#1199).
    pub fn conditions(&self) -> &[ConditionRun] {
        &self.conditions
    }

    /// A condition spore decided; true when that changes what was recorded.
    pub(crate) fn set_condition(&mut self, spore: &str, holds: bool) -> bool {
        match self.conditions.iter_mut().find(|run| run.spore == spore) {
            Some(run) if run.holds == holds => return false,
            Some(run) => run.holds = holds,
            None => self.conditions.push(ConditionRun { spore: spore.into(), holds }),
        }
        true
    }

    /// The loops the event trail stopped on this use.
    pub fn event_stops(&self) -> &[EventStop] {
        &self.event_stops
    }

    /// Record a stopped loop for its wire end, replacing an older stop there.
    pub(crate) fn stop_event(&mut self, end: &End, text: String) {
        self.event_stops
            .retain(|stop| !(stop.spore == end.spore && stop.port == end.port));
        self.event_stops.push(EventStop {
            spore: end.spore.clone(),
            port: end.port.clone(),
            text,
        });
    }

    /// Forget the stop at a wire end that is allowed to fire again.
    pub(crate) fn clear_event_stop(&mut self, end: &End) {
        self.event_stops
            .retain(|stop| !(stop.spore == end.spore && stop.port == end.port));
    }

    pub fn owner(&self) -> &str {
        &self.owner
    }

    pub fn items(&self) -> &[Item] {
        &self.items
    }

    pub fn item(&self, id: ItemId) -> Option<&Item> {
        self.items.iter().find(|item| item.id == id)
    }

    pub fn running(&self) -> Option<&RunTicket> {
        self.running.as_ref().map(|run| &run.ticket)
    }

    /// What the run still in flight was started with.
    pub fn running_spec(&self) -> Option<&RunSpec> {
        self.running.as_ref().map(|run| &run.spec)
    }

    /// The event trail stored with the run still in flight, when an event started it.
    pub fn running_trail(&self) -> Option<&Trail<TrailEntry>> {
        self.running.as_ref()?.trail.as_ref()
    }

    /// An unpicked version newer than the pick waits for review (TRANSFORMS §5: wired, but the pick
    /// spore is by hand – or a wired pick that has not fired). A pick that is already the newest
    /// artifact leaves nothing waiting; results without artifacts wait for nothing.
    pub fn waiting_review(&self) -> bool {
        let newest = self
            .items
            .iter()
            .rev()
            .find(|item| item.take.artifact().is_some())
            .map(|item| item.id);
        match newest {
            None => false,
            Some(newest) => self.picked != Some(newest),
        }
    }

    /// A refused start passes None and still supersedes the earlier run. The adapter cancels the returned ticket.
    pub fn restart(&mut self, spec: Option<RunSpec>) -> Restart {
        self.restart_for(spec, None)
    }

    /// The version the run for one part takes the rest from: the picked one, when it holds an artifact.
    pub fn rest(&self) -> Option<ItemId> {
        self.picked
            .filter(|id| self.item(*id).is_some_and(|item| item.take.artifact().is_some()))
    }

    /// `restart`, for one part of an output made of parts (`shot`, MASTERS.md rule 11) or for all (`None`): the run
    /// writes only that part and takes the rest from the version picked now. Refused – and the earlier run still
    /// superseded – while nothing with an artifact is picked: there is no rest to take.
    pub fn restart_for(&mut self, spec: Option<RunSpec>, shot: Option<String>) -> Restart {
        self.restart_for_trail(spec, shot, None)
    }

    /// `restart_for`, with the event trail that caused the run stored while it runs.
    pub fn restart_for_trail(
        &mut self,
        spec: Option<RunSpec>,
        shot: Option<String>,
        trail: Option<Trail<TrailEntry>>,
    ) -> Restart {
        let part = match shot {
            None => None,
            Some(shot) => match self.rest() {
                Some(rest) if !shot.trim().is_empty() => Some(Part { shot, rest }),
                _ => {
                    let cancelled = self.running.take().map(|run| run.ticket);
                    return Restart { started: None, cancelled };
                }
            },
        };
        let cancelled = self.running.take().map(|run| run.ticket);
        let started = spec.and_then(|spec| {
            let number = self.issued.checked_add(1)?;
            let provenance = MadeBy {
                canvas: spec.canvas.clone(),
                version: spec.version,
                run: number,
                from: spec.from,
                take: None,
            };
            let mut problems = Vec::new();
            provenance.problems(&spec.producer, &mut problems);
            if self.owner.is_empty()
                || spec.producer.is_empty()
                || !canvas::valid(&spec.near)
                || !problems.is_empty()
            {
                return None;
            }
            self.issued = number;
            let ticket = RunTicket {
                owner: self.owner.clone(),
                number,
            };
            self.running = Some(Running {
                ticket: ticket.clone(),
                spec,
                part,
                trail,
            });
            Some(ticket)
        });
        Restart { started, cancelled }
    }

    pub fn fail(&mut self, ticket: &RunTicket) -> Finish {
        if self.running() != Some(ticket) {
            return Finish::Stale;
        }
        self.running = None;
        Finish::Failed
    }

    /// Append real producer outputs atomically, then run an automatic pick on this batch.
    pub fn finish(
        &mut self,
        ticket: &RunTicket,
        takes: Vec<Take>,
        picker: &PickSpore<'_>,
    ) -> Finish {
        self.finish_with(ticket, takes, Vec::new(), picker)
    }

    /// `finish`, with the tools the producer ran with (#1225) written on each item it lands: a fact of the run, shown
    /// only, never compared.
    pub fn finish_with(
        &mut self,
        ticket: &RunTicket,
        takes: Vec<Take>,
        tools: Vec<Tool>,
        picker: &PickSpore<'_>,
    ) -> Finish {
        if self.running() != Some(ticket) {
            return Finish::Stale;
        }
        let Some(Running { spec, part, .. }) = self.running.take() else {
            return Finish::Stale;
        };
        let Ok(count) = u32::try_from(takes.len()) else {
            return Finish::Failed;
        };
        if count == 0
            || takes
                .iter()
                .filter_map(Take::artifact)
                .any(|a| a.work.trim().is_empty())
        {
            return Finish::Failed;
        }
        let start = self.items.len();
        for (index, take) in (1..=count).zip(takes) {
            let id = ItemId {
                run: ticket.number,
                take: (count > 1).then_some(index),
            };
            self.place_new(id, &spec.near);
            self.items.push(Item {
                id,
                made_by: MadeBy {
                    canvas: spec.canvas.clone(),
                    version: spec.version,
                    run: id.run,
                    take: id.take,
                    from: spec.from,
                },
                producer: spec.producer.clone(),
                take,
                part: part.clone(),
                tools: tools.clone(),
            });
        }
        let picked = if picker.trigger == Trigger::Completion {
            picker
                .select(&self.items[start..])
                .and_then(|id| self.set_pick(id))
        } else {
            None
        };
        if self.items[start..]
            .iter()
            .all(|item| item.take.artifact().is_none())
        {
            Finish::Failed
        } else {
            Finish::Finished {
                run: ticket.number,
                picked,
            }
        }
    }
}
