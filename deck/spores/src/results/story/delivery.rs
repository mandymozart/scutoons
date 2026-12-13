use std::time::Duration;

use super::{
    far, fire_targets, loop_key, loop_limit, owner, read, same_use, slots, store, targets,
    trail_entry, Published, Results, Slot, Target,
};
use protocol::event_rules;
use protocol::spore_network::End;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Let the host take input and save the draft between rounds of a synchronous loop.
pub const LOOP_TURN_INTERVAL: Duration = Duration::from_millis(250);

fn repeats_endlessly(event: &Published, target: &Target) -> bool {
    target.stop.is_none()
        && target
            .via
            .iter()
            .any(|id| loop_limit(&target.weave, id).is_none())
        && event.trail.fires(&trail_entry(&target.slot, &target.to))
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub(in crate::results) struct Deferred {
    event: Published,
    route: Route,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Route {
    slot: Slot,
    canvas: String,
    fire: End,
    to: End,
    through: Vec<String>,
}

impl Route {
    fn reaches(&self, target: &Target) -> bool {
        same_use(&self.slot, &target.slot)
            && self.canvas == target.canvas
            && self.fire == target.fire
            && self.to == target.to
    }
}

impl Deferred {
    pub(super) fn passes_any(&self, ids: &[&str]) -> bool {
        self.route
            .through
            .iter()
            .any(|id| ids.contains(&id.as_str()))
    }
}

fn defer(doc: &mut Value, event: &Published, target: Target) -> Result<(), String> {
    let level = target.slot.level();
    let chapter = &target.slot.chapter;
    let mut results =
        read(doc, chapter, &level)?.unwrap_or_else(|| Results::new(owner(chapter, &level)));
    let same_arrival = |pending: &Deferred| {
        same_use(&pending.event.by, &event.by)
            && pending.event.name == event.name
            && pending.route.reaches(&target)
    };
    if let Some(index) = results.deferred_events.iter().position(same_arrival) {
        // A fan-out may return the same event twice. Keep the trail furthest along this route.
        let progress = |published: &Published| {
            target
                .via
                .iter()
                .map(|id| published.trail.rounds(&loop_key(&target.slot, id)))
                .max()
                .unwrap_or(0)
        };
        if progress(&results.deferred_events[index].event) > progress(event) {
            return Ok(());
        }
        results.deferred_events.remove(index);
    }
    results.deferred_events.push(Deferred {
        event: event.clone(),
        route: Route {
            slot: target.slot,
            canvas: target.canvas,
            fire: target.fire,
            to: target.to,
            through: target.via,
        },
    });
    store(doc, &level, &results)
}

/// Deliver the work of one turn. An intentional repeat yields to the host before firing again.
/// The ordinary hop budget still bounds the work between turns.
pub(super) fn deliver(doc: &mut Value, mut queue: Vec<Published>) -> Result<(), String> {
    let mut hops = 0;
    while let Some(event) = queue.pop() {
        let (repeats, listeners): (Vec<_>, Vec<_>) = targets(doc, &event, false)?
            .into_iter()
            .partition(|target| repeats_endlessly(&event, target));
        let can_deliver = event_rules::can_deliver(hops);
        if !can_deliver && repeats.is_empty() {
            continue;
        }
        far::left(&event.by, &event.name, &event.trail);
        for target in repeats {
            defer(doc, &event, target)?;
        }
        if can_deliver && !listeners.is_empty() {
            hops += 1;
            queue.extend(fire_targets(doc, listeners, &event.trail)?);
        }
    }
    Ok(())
}

#[derive(Deserialize)]
struct Pending {
    #[serde(default)]
    deferred_events: Vec<serde::de::IgnoredAny>,
}

fn pending(doc: &Value, level: &str) -> bool {
    doc.get("spore_results")
        .and_then(|results| results.get(level))
        .and_then(Value::as_str)
        .and_then(|text| serde_json::from_str::<Pending>(text).ok())
        .is_some_and(|pending| !pending.deferred_events.is_empty())
}

/// Whether the chapter has a waiting loop arrival for the host's next turn.
pub fn loops_due(doc: &Value) -> bool {
    slots(doc)
        .into_iter()
        .any(|(scene, rep)| pending(doc, &super::level(&scene, &rep)))
}

/// Resume the events that yielded before this turn. Read the wires, Stop state and conditions
/// from the current draft. An arrival that yields again waits for the following turn.
pub fn advance_loops(doc: &mut Value, chapter: &str) -> Result<bool, String> {
    let mut due = Vec::new();
    for (scene, rep) in slots(doc) {
        let level = super::level(&scene, &rep);
        if !pending(doc, &level) {
            continue;
        }
        let Some(mut results) = read(doc, chapter, &level)? else {
            continue;
        };
        due.append(&mut results.deferred_events);
        store(doc, &level, &results)?;
    }
    let mut arrivals: Vec<(Published, Vec<Route>)> = Vec::new();
    for pending in due {
        if let Some((_, routes)) = arrivals
            .iter_mut()
            .find(|(event, _)| *event == pending.event)
        {
            routes.push(pending.route);
        } else {
            arrivals.push((pending.event, vec![pending.route]));
        }
    }
    let advanced = !arrivals.is_empty();
    for (event, routes) in arrivals {
        let listeners = targets(doc, &event, false)?
            .into_iter()
            .filter_map(|mut target| {
                let route = routes.iter().find(|route| route.reaches(&target))?;
                if target.stop.is_some() {
                    // A condition before the loop can stop the round that was already waiting on this path.
                    for id in &route.through {
                        if !target.via.contains(id) {
                            target.via.push(id.clone());
                        }
                    }
                }
                Some(target)
            })
            .collect();
        let produced = fire_targets(doc, listeners, &event.trail)?;
        deliver(doc, produced)?;
    }
    Ok(advanced)
}
