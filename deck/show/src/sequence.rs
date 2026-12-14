//! A show as the sequence core reads it (unification U4): its rows in order, each a step; what fires a row is the step's
//! fire; a row points at the story scene whose pick by this show is the piece it plays. How a row fires (auto, suggest,
//! by hand), its hold and its moment stay the conductor's.
use crate::document::{Cell, Row, Show};
use deck_sequence::containers::chapter_address;
use deck_sequence::{Budget, Cursor, Driver, Sequence, Step, To};
use deck_space::story::StoryChapter;

/// `show:<id>`, one step per row; a row's story scene from `chapters` (`chapter:<n>.<story scene>`), the first its
/// cells name in column order.
pub fn sequence(show: &Show, chapters: &[StoryChapter]) -> Sequence {
    let by = format!("show:{}", show.id);
    let steps = show
        .rows
        .iter()
        .map(|row| {
            let picked = scene_of(row, &by, chapters);
            Step {
            scene: picked.as_ref().map(|(scene, _)| scene.clone()),
            picture: picked.and_then(|(_, picture)| picture),
            fire: fired_by(row),
            ..Step::new(&row.id)
            }
        })
        .collect();
    Sequence::new(by, steps)
}

/// What fires a row: the events its fire names, and the target events its canvas's listener spores hear (#1212). A
/// target listener stands on the row's canvas as an `event:address` spore whose address is the deck scene's own
/// (`deck_space::scene_targets::target_event_address`); the conductor hears that address as it hears a story event's id.
fn fired_by(row: &Row) -> Vec<String> {
    let mut fire = row.fire.event.as_slice().to_vec();
    // the one add stores an addressed listener as kind `event:address`, the listened address as its address
    for address in row.weave.spores.iter().filter(|spore| spore.kind == "event:address").map(|spore| spore.address.as_str()) {
        let Ok(listener) = deck_space::scene_targets::TargetListener::from_rig_address(address) else { continue };
        let address = listener.address();
        if !fire.contains(&address) {
            fire.push(address);
        }
    }
    // #1255: a wire from a motion spore's Shake outlet into the row's event inlet makes the row hear the phone's shake,
    // as the deck hands it to the conductor; a motion spore standing unwired fires nothing
    if crate::weave::shake_wired(row) {
        let shake = deck_space::world::MOTION_EVENTS[0].to_string();
        if !fire.contains(&shake) {
            fire.push(shake);
        }
    }
    fire
}

/// The row GO fires after `current` (none: the show has not started): what the core's `next()` names; none when nothing
/// follows.
pub fn next_row<'a>(seq: &'a Sequence, current: Option<&str>) -> Option<&'a str> {
    match seq.next_from(current.and_then(|c| seq.index(c))).to {
        To::Step(i) => Some(seq.steps[i].id.as_str()),
        To::Away(_) | To::End => None,
    }
}

/// Every row, from the show's start in the order the core's window prepares them – the order a deck fetches its pieces
/// in; a row no `next()` reaches (one only an event fires) after them, since a deck fetches every piece before GO.
pub fn fetch_order(seq: &Sequence) -> Vec<usize> {
    let all = Budget { ahead: seq.steps.len(), behind: 0 };
    let mut order = seq.window(&Cursor::new(Driver::Conductor, 0), all, &[]).prepare;
    let rest: Vec<usize> = (0..seq.steps.len()).filter(|i| !order.contains(i)).collect();
    order.extend(rest);
    order
}

/// The rows a story event fires, in the show's order: every one that listens.
pub fn listening<'a>(seq: &'a Sequence, event: &str) -> impl Iterator<Item = &'a str> {
    seq.fired(event).into_iter().map(|i| seq.steps[i].id.as_str())
}

fn scene_of(row: &Row, by: &str, chapters: &[StoryChapter]) -> Option<(String, Option<deck_sequence::ScenePick>)> {
    row.cells.values().find_map(|cell| {
        let piece = match cell {
            Cell::Play { piece: Some(p), .. } | Cell::Values { piece: p, .. } => p.as_str(),
            _ => return None,
        };
        chapters.iter().find_map(|chapter| {
            chapter.scenes.iter().find_map(|scene| {
                scene.picks.iter().filter(|p| p.by == by).find_map(|p| {
                    let rep = scene.representations.iter().find(|rep| rep.id() == p.rep)?;
                    (rep.reference() == Some(piece)).then(|| (
                        format!("{}.{}", chapter_address(chapter), scene.id),
                        deck_sequence::ScenePick::of(scene, p),
                    ))
                })
            })
        })
    })
}
