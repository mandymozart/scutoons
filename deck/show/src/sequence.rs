//! A show as the sequence core reads it (unification U4): its rows in order, each a step; what fires a row is the step's
//! fire; a row points at the story scene whose pick by this show is the piece it plays. How a row fires (auto, suggest,
//! by hand), its hold and its moment stay the conductor's.
use crate::document::{Cell, Row, Show};
use deck_sequence::containers::chapter_address;
use deck_sequence::{Sequence, Step};
use deck_space::story::StoryChapter;

/// `show:<id>`, one step per row; a row's story scene from `chapters` (`chapter:<n>.<story scene>`), the first its
/// cells name in column order.
pub fn sequence(show: &Show, chapters: &[StoryChapter]) -> Sequence {
    let by = format!("show:{}", show.id);
    let steps = show
        .rows
        .iter()
        .map(|row| Step {
            scene: scene_of(row, &by, chapters),
            fire: row.fire.event.as_slice().to_vec(),
            ..Step::new(&row.id)
        })
        .collect();
    Sequence::new(by, steps)
}

fn scene_of(row: &Row, by: &str, chapters: &[StoryChapter]) -> Option<String> {
    row.cells.values().find_map(|cell| {
        let piece = match cell {
            Cell::Play { piece: Some(p), .. } | Cell::Values { piece: p, .. } => p.as_str(),
            _ => return None,
        };
        chapters.iter().find_map(|chapter| {
            chapter.scenes.iter().find_map(|scene| {
                let mut picked = scene.picks.iter().filter(|p| p.by == by).filter_map(|p| scene.representations.iter().find(|r| r.id() == p.rep));
                picked.any(|r| r.reference() == Some(piece)).then(|| format!("{}.{}", chapter_address(chapter), scene.id))
            })
        })
    })
}
