//! The canvas document's edit commands (#1153, TRANSFORMS §6a): what changes a stored canvas's weave –
//! spores moved, added and removed, wires drawn, cut and moved – applied at the canvas's home, where every
//! change bumps `version` and reaches every instance sharing the weave. An instance refuses a change with
//! "Clone it first" (§6a.1; the host offers `clone_for_slot`). `check` is the canvas's authored weave for the
//! use the edit comes from (`authoring::author` with the slot's source injected) – the socket rules of
//! `spore_checks` decide what may be wired; a stored wire whose end is no spore stays as the broken wire it
//! is (§types), never silently dropped.
use serde::{Deserialize, Serialize};

use super::{slug, CanvasDoc};
use crate::builtin;
use protocol::spore_checks::{self, SporeJoin};
use protocol::spore_network as sp;
use protocol::spore_text::Language;

/// an instance's answer to a weave change (§6a.1: prompted "Clone it first")
pub const CLONE_FIRST: &str = "Clone it first.";

/// One change of a stored canvas's weave, as `results::edit::Command` is one change of a use's results.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    /// spores carried to these places (canvas rems): the carry's end, a group moves by its members
    Move { at: Vec<(String, sp::Point)> },
    /// a spore made of a candidate (`builtin::candidates`), placed at `at`; `join` wires the outlet the
    /// add grew from into the chosen inlet at once
    Add {
        spore: sp::Spore,
        at: sp::Point,
        join: Option<SporeJoin>,
    },
    /// spores taken off the canvas; wires that end at them stay as broken wires (§types), groups and
    /// placed places let them go
    Remove { ids: Vec<String> },
    /// a wire drawn from an outlet to an inlet
    Connect { from: sp::End, to: sp::End },
    /// a wire cut, by its thread id
    Cut { thread: String },
    /// a wire's inlet end moved onto another inlet
    Reconnect { thread: String, to: sp::End },
    /// a prompt spore's text set (#1177): the prompt the master's weave holds, variables in braces
    SetText { spore: String, text: String },
    /// one of the master's own prompt variables declared or taken back (#1177): the names each use sets a value for
    Declare { name: String, declared: bool },
}

/// a place the canvas keeps: finite and inside the canvas's reach, as `results::canvas::valid` says
fn valid(point: &sp::Point) -> bool {
    point.x.abs() <= f64::from(i32::MAX) && point.y.abs() <= f64::from(i32::MAX)
}

/// a thread id the canvas does not use yet: `wire`, `wire-2`, `wire-3` …
fn free_thread_id(doc: &CanvasDoc) -> String {
    let mut n = 0;
    loop {
        let id = if n == 0 {
            "wire".to_string()
        } else {
            format!("wire-{}", n + 1)
        };
        if !doc.threads.iter().any(|thread| thread.id == id) {
            return id;
        }
        n += 1;
    }
}

impl CanvasDoc {
    /// A spore id the canvas does not use yet: the name's slug, numbered `-2`, `-3` … when taken.
    /// `source` stays free for the use's own injected source.
    pub fn free_spore_id(&self, name: &str) -> String {
        let taken = |id: &str| {
            id == builtin::SOURCE || self.spores.iter().any(|spore| spore.id == id)
        };
        let base = slug(name);
        let base = if base.is_empty() { "spore" } else { base.as_str() };
        let mut n = 1;
        loop {
            let id = if n == 1 {
                base.to_string()
            } else {
                format!("{base}-{n}")
            };
            if !taken(&id) {
                return id;
            }
            n += 1;
        }
    }

    /// One canvas command at this use's home (`slot` is the use's owner, `story:<chapter>/<level>`):
    /// the weave change applied and `version` bumped. Refused on an instance with "Clone it first";
    /// `false` = the command changed nothing, as `results::edit::Command` says.
    pub fn edit(&mut self, slot: &str, check: &sp::Weave, command: &Command) -> Result<bool, String> {
        if self.use_at(slot).locked() {
            return Err(CLONE_FIRST.into());
        }
        let refusal = |why: spore_checks::WireRefusal| why.sentence(Language::English);
        let changed = match command {
            Command::Move { at } => {
                let mut placed = Vec::new();
                for (id, point) in at {
                    if !valid(point) {
                        return Err("That place is off the canvas.".into());
                    }
                    if self.spores.iter().any(|spore| spore.id == *id) || id == builtin::SOURCE {
                        placed.push((id.clone(), point.clone()));
                    }
                }
                if placed.is_empty() {
                    false
                } else {
                    self.layout
                        .get_or_insert_with(Default::default)
                        .placed
                        .get_or_insert_with(Default::default)
                        .extend(placed);
                    true
                }
            }
            Command::Add { spore, at, join } => {
                if spore.id.is_empty() || spore.id == builtin::SOURCE {
                    return Err("The spore needs an id of its own.".into());
                }
                if self.spores.iter().any(|known| known.id == spore.id) {
                    return Err("The canvas has a spore of this id.".into());
                }
                if !valid(at) {
                    return Err("That place is off the canvas.".into());
                }
                if let Some(problem) = spore_checks::interface_problems(spore).into_iter().next() {
                    return Err(problem.text);
                }
                let wire = join
                    .as_ref()
                    .map(|join| -> Result<sp::Thread, String> {
                        let output =
                            spore_checks::endpoint(check, &join.from, sp::Direction::Out)
                                .and_then(|output| {
                                    spore_checks::check_pair(
                                        output,
                                        spore_checks::socket(spore, &join.inlet, sp::Direction::In)?,
                                    )
                                    .map(|_| output)
                                })
                                .map_err(refusal)?;
                        Ok(sp::Thread {
                            id: free_thread_id(self),
                            from: join.from.clone(),
                            to: sp::End {
                                spore: spore.id.clone(),
                                port: join.inlet.clone(),
                            },
                            signal: output.signal,
                            label: None,
                            home: None,
                            crosses: None,
                            count: None,
                        })
                    })
                    .transpose()?;
                self.layout
                    .get_or_insert_with(Default::default)
                    .placed
                    .get_or_insert_with(Default::default)
                    .insert(spore.id.clone(), at.clone());
                self.spores.push(spore.clone());
                self.threads.extend(wire);
                true
            }
            Command::Remove { ids } => {
                if ids.iter().any(|id| id == builtin::OUTPUT) {
                    return Err("The slot's output stays on the canvas.".into());
                }
                let gone: std::collections::HashSet<&str> = ids.iter().map(String::as_str).collect();
                if self.spores.iter().all(|spore| !gone.contains(spore.id.as_str())) {
                    return Ok(false);
                }
                self.spores
                    .retain(|spore| !gone.contains(spore.id.as_str()));
                if let Some(layout) = self.layout.as_mut() {
                    if let Some(placed) = layout.placed.as_mut() {
                        placed.retain(|id, _| !gone.contains(id.as_str()));
                    }
                    if let Some(groups) = layout.groups.as_mut() {
                        for group in groups.iter_mut() {
                            group.spores.retain(|id| !gone.contains(id.as_str()));
                        }
                        groups.retain(|group| !group.spores.is_empty());
                    }
                }
                // the wires stay: a wire whose end is no spore is the broken wire it is (§types)
                true
            }
            Command::Connect { from, to } => {
                spore_checks::check_wire(check, from, to, |_| false).map_err(refusal)?;
                if self
                    .threads
                    .iter()
                    .any(|thread| &thread.from == from && &thread.to == to)
                {
                    return Ok(false);
                }
                let signal = spore_checks::endpoint(check, from, sp::Direction::Out)
                    .map_err(refusal)?
                    .signal;
                self.threads.push(sp::Thread {
                    id: free_thread_id(self),
                    from: from.clone(),
                    to: to.clone(),
                    signal,
                    label: None,
                    home: None,
                    crosses: None,
                    count: None,
                });
                true
            }
            Command::Cut { thread } => {
                let before = self.threads.len();
                self.threads.retain(|known| known.id != *thread);
                self.threads.len() != before
            }
            Command::Reconnect { thread, to } => {
                let Some(index) = self.threads.iter().position(|known| known.id == *thread) else {
                    return Ok(false);
                };
                if &self.threads[index].to == to {
                    return Ok(false);
                }
                let from = self.threads[index].from.clone();
                let lifted = self.threads[index].id.clone();
                spore_checks::check_wire(check, &from, to, |id| id == lifted.as_str())
                    .map_err(refusal)?;
                self.threads[index].to = to.clone();
                true
            }
            Command::SetText { spore, text } => {
                let item = self
                    .spores
                    .iter_mut()
                    .find(|known| known.id == *spore && known.kind == builtin::PROMPT)
                    .and_then(|known| known.interface.as_mut())
                    .and_then(|interface| interface.items.iter_mut().find(|item| item.id == builtin::PROMPT_ITEM))
                    .ok_or("This spore holds no prompt.")?;
                if item.text.as_deref() == Some(text.as_str()) {
                    return Ok(false);
                }
                // what the engine cannot read is refused here, not at the run: a broken brace, a function, a list
                if let Some(problem) = deck_space::variables::syntax_problems(text).into_iter().next() {
                    return Err(problem.text);
                }
                item.text = Some(text.clone());
                true
            }
            Command::Declare { name, declared } => {
                if *declared {
                    deck_space::variables::declarable(name)?;
                    self.variables.insert(name.clone())
                } else {
                    self.variables.remove(name)
                }
            }
        };
        if changed {
            self.version = self.version.saturating_add(1);
        }
        Ok(changed)
    }
}

/// The layout as a spore carry previews it: the carried spores' places laid over `doc` for this frame.
pub fn preview(doc: &sp::Canvas, at: &[(String, sp::Point)]) -> sp::Canvas {
    let mut next = doc.clone();
    let placed = next.placed.get_or_insert_with(Default::default);
    for (id, point) in at {
        placed.insert(id.clone(), point.clone());
    }
    next
}
