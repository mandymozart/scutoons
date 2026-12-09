//! The sequence core (scenes/CONCEPT.md §3, §5; unification U4): one definition of moving through a sequence. A chapter,
//! a show and an experience give it their steps; the reader's next step, the conductor's GO, the experience's prepared
//! scenes and the editor's playhead all ask `next()` and `window()` here. No screen, no IO: the caller hands in what it
//! has and does what comes back.
use deck_story::story::StoryChapter;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub mod containers;
pub mod playhead;
#[cfg(feature = "vectors")]
pub mod vectors;

/// An ordered list of steps owned by one document, addressed as `<address>.<step id>`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sequence {
    /// `chapter:3`, `show:<id>`, `experience:<id>`
    pub address: String,
    pub steps: Vec<Step>,
    /// false for an experience: whichever target is found wins, and the order only says what lies near for preparing
    #[serde(default = "yes")]
    pub ordered: bool,
    /// what follows the last step: a step here, or another sequence's step (the next chapter)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<End>,
}

/// One step: what a driver stands on and a player draws its own lane of.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    /// stable, never reused: the container's unit – a webtoon scene's id (its group's address), a show's row, an
    /// experience's picked representation
    pub id: String,
    /// the story scene this step stands for: its id in a chapter, `chapter:<n>.<id>` from a show or an experience
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scene: Option<String>,
    /// The scene selected by this pick, including its rendering on this storyfront.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<ScenePick>,
    /// flows into the next step on the same page: one chain, one loading unit
    #[serde(default, skip_serializing_if = "is_false")]
    pub chained: bool,
    /// the authored end, decided after the chain's last step
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<End>,
    /// the story events that bring a cursor here
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fire: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScenePick {
    pub reference: String,
    pub look: deck_story::story::Look,
}

impl ScenePick {
    pub fn of(scene: &deck_story::story::StoryScene, pick: &deck_story::story::Pick) -> Option<Self> {
        let rep = scene.representations.iter().find(|rep| rep.id() == pick.rep)?;
        let deck_story::story::Representation::Scene { reference, .. } = rep else { return None };
        Some(Self { reference: reference.clone(), look: pick.look.clone()? })
    }
}

/// Where an end leads: a step id of this sequence, `<address>.<step>`, or another sequence's address.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct End {
    pub to: String,
    /// goes on by itself, without the driver's word
    #[serde(default, skip_serializing_if = "is_false")]
    pub auto: bool,
}

/// What moves a cursor (CONCEPT.md §3); each has a cursor of its own on the same sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Driver {
    /// the reader's scroll: continuous, reaching a step
    Reader,
    /// GO, a hand fire, an event, a moment on the clock
    Conductor,
    /// a found target: random access
    Tracker,
    /// the editor's playhead: time or beats on the timeline
    Playhead,
}

/// Where one driver stands: a step and a place inside it, in the driver's own unit (a slice, seconds, beats).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cursor {
    pub driver: Driver,
    pub step: usize,
    pub at: f64,
}

/// What `next()` leads to; on the wire `{"step": 3}`, `{"away": "chapter:4"}` or `"end"`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum To {
    /// a step of this sequence, by index
    Step(usize),
    /// a step of another sequence, by address
    Away(String),
    /// nothing follows
    End,
}

/// Which of the three rules answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Why {
    Authored,
    Order,
    SequenceEnd,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Next {
    pub to: To,
    pub why: Why,
    pub auto: bool,
}

/// The player's budget, in chains (loading units): how many ahead to prepare, how many behind to keep.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Budget {
    pub ahead: usize,
    pub behind: usize,
}

/// What a player does around a cursor: load `prepare` (nearest first), hold `keep`, free `release`; `away` is another
/// sequence's step that lies within the budget (the next chapter), for the caller to fetch.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct Window {
    pub prepare: Vec<usize>,
    pub keep: Vec<usize>,
    pub release: Vec<usize>,
    pub away: Option<String>,
}

fn yes() -> bool {
    true
}

fn is_false(b: &bool) -> bool {
    !*b
}

impl Sequence {
    pub fn new(address: impl Into<String>, steps: Vec<Step>) -> Self {
        Self { address: address.into(), steps, ordered: true, end: None }
    }

    /// A chapter's reading for one storyfront (`webtoon`, `show:<id>`, `experience:<id>`): its story scenes in reading
    /// order, each step one of their picks by that storyfront, in pick order. Chains, ends and fires are the
    /// container's to add.
    pub fn of_picks(address: impl Into<String>, chapter: &StoryChapter, by: &str) -> Self {
        let steps = chapter
            .scenes
            .iter()
            .flat_map(|scene| {
                scene.picks.iter().filter(|p| p.by == by).map(|p| Step { picture: ScenePick::of(scene, p), ..Step::new(&p.rep).of_scene(&scene.id) })
            })
            .collect();
        Self::new(address, steps)
    }

    pub fn index(&self, id: &str) -> Option<usize> {
        self.steps.iter().position(|s| s.id == id)
    }

    /// A target as an end names it: a step here (by id or by its full address) or a step elsewhere.
    pub fn resolve(&self, target: &str) -> To {
        let local = target.strip_prefix(self.address.as_str()).and_then(|r| r.strip_prefix('.')).unwrap_or(target);
        match self.index(local) {
            Some(i) => To::Step(i),
            None => To::Away(target.to_string()),
        }
    }

    /// The chain holding step `i`: its first and last index (a lone step is its own chain).
    pub fn chain(&self, i: usize) -> (usize, usize) {
        if i >= self.steps.len() {
            return (i, i);
        }
        let links = |k: usize| self.steps[k].chained && k + 1 < self.steps.len();
        let mut start = i;
        while start > 0 && links(start - 1) {
            start -= 1;
        }
        let mut end = i;
        while links(end) {
            end += 1;
        }
        (start, end)
    }

    /// The authored end of the chain's last step, else the next step in order, else the sequence's own end.
    pub fn next(&self, from: usize) -> Next {
        let last = if self.ordered { self.chain(from).1 } else { from };
        if let Some(end) = self.steps.get(last).and_then(|s| s.end.as_ref()) {
            return Next { to: self.resolve(&end.to), why: Why::Authored, auto: end.auto };
        }
        if self.ordered && last + 1 < self.steps.len() {
            return Next { to: To::Step(last + 1), why: Why::Order, auto: false };
        }
        match &self.end {
            Some(end) => Next { to: self.resolve(&end.to), why: Why::SequenceEnd, auto: end.auto },
            None => Next { to: To::End, why: Why::SequenceEnd, auto: false },
        }
    }

    /// What follows `at`; `None` is a cursor on no step yet (a show before its first GO): the first step in order, an
    /// empty sequence its own end.
    pub fn next_from(&self, at: Option<usize>) -> Next {
        match at {
            Some(from) => self.next(from),
            None if !self.steps.is_empty() => Next { to: To::Step(0), why: Why::Order, auto: false },
            None => self.next(0),
        }
    }

    /// Every step a story event fires, in order: a conductor fires each of them; a cursor's jump lands on the first.
    pub fn fired(&self, event: &str) -> Vec<usize> {
        (0..self.steps.len()).filter(|&i| self.steps[i].fire.iter().any(|f| f == event)).collect()
    }

    /// Moves the cursor to what `next()` names when that is a step here; returns what it named.
    pub fn go(&self, cursor: &mut Cursor) -> Next {
        let next = self.next(cursor.step);
        if let To::Step(i) = next.to {
            cursor.step = i;
            cursor.at = 0.0;
        }
        next
    }

    /// Random access (a found target, a click on the strip, a link): false when no such step.
    pub fn seek(&self, cursor: &mut Cursor, id: &str) -> bool {
        self.index(id).map(|i| {
            cursor.step = i;
            cursor.at = 0.0;
        }).is_some()
    }

    /// A jump by a story event, to the first step it fires: false when it fires none.
    pub fn fire(&self, cursor: &mut Cursor, event: &str) -> bool {
        self.fired(event).first().map(|&i| {
            cursor.step = i;
            cursor.at = 0.0;
        }).is_some()
    }

    /// What to prepare, keep and release around the cursor, given what the player `held`. Ordered: the cursor's chain,
    /// then `ahead` chains along `next()` (an authored jump is followed, not the order); `behind` chains before it are
    /// kept if held, never prepared. Unordered: the steps nearest by position on both sides, `ahead` each way.
    pub fn window(&self, cursor: &Cursor, budget: Budget, held: &[usize]) -> Window {
        let mut wanted: Vec<usize> = Vec::new();
        let mut away = None;
        let add = |i: usize, wanted: &mut Vec<usize>| {
            if !wanted.contains(&i) {
                wanted.push(i);
            }
        };
        let mut kept_behind: Vec<usize> = Vec::new();
        if cursor.step < self.steps.len() {
            let (start, end) = self.chain(cursor.step);
            add(cursor.step, &mut wanted);
            (cursor.step + 1..=end).chain((start..cursor.step).rev()).for_each(|i| add(i, &mut wanted));
            if self.ordered {
                let mut from = cursor.step;
                let mut seen: HashSet<usize> = (start..=end).collect();
                for _ in 0..budget.ahead {
                    match self.next(from).to {
                        To::Step(i) if seen.insert(i) => {
                            let (s, e) = self.chain(i);
                            (i..=e).chain((s..i).rev()).for_each(|k| {
                                seen.insert(k);
                                add(k, &mut wanted);
                            });
                            from = i;
                        }
                        To::Away(address) => {
                            away = Some(address);
                            break;
                        }
                        _ => break,
                    }
                }
                let mut before = start;
                for _ in 0..budget.behind {
                    if before == 0 {
                        break;
                    }
                    let (s, e) = self.chain(before - 1);
                    kept_behind.extend((s..=e).rev());
                    before = s;
                }
            } else {
                for d in 1..=budget.ahead {
                    for i in [cursor.step.checked_add(d), cursor.step.checked_sub(d)].into_iter().flatten() {
                        if i < self.steps.len() {
                            add(i, &mut wanted);
                        }
                    }
                }
            }
        }
        let prepare = wanted.iter().copied().filter(|i| !held.contains(i)).collect();
        let mut keep: Vec<usize> = wanted.iter().copied().filter(|i| held.contains(i)).collect();
        keep.extend(kept_behind.into_iter().filter(|i| held.contains(i) && !wanted.contains(i)));
        let release = held.iter().copied().filter(|i| !keep.contains(i)).collect();
        Window { prepare, keep, release, away }
    }
}

impl Step {
    pub fn new(id: impl Into<String>) -> Self {
        Self { id: id.into(), scene: None, picture: None, chained: false, end: None, fire: Vec::new() }
    }

    pub fn of_scene(mut self, scene: impl Into<String>) -> Self {
        self.scene = Some(scene.into());
        self
    }
}

impl Cursor {
    pub fn new(driver: Driver, step: usize) -> Self {
        Self { driver, step, at: 0.0 }
    }
}
