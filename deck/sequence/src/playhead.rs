//! A playhead over the chapter's ordered origins. Its caller supplies the spans
//! from the same cut shown in the editor and a reading from the deck clock.
use crate::{containers::chapter_address, Budget, Cursor, Driver, Sequence, Step};
use deck_story::story::StoryChapter;

pub struct Playhead {
    sequence: Sequence,
    cursor: Cursor,
    seconds: f64,
    anchor: Option<(f64, f64)>,
}

impl Playhead {
    pub fn new(chapter: &StoryChapter) -> Self {
        let steps = chapter
            .scenes
            .iter()
            .map(|scene| Step::new(&scene.canon).of_scene(&scene.id))
            .collect();
        Self {
            sequence: Sequence::new(chapter_address(chapter), steps),
            cursor: Cursor::new(Driver::Playhead, 0),
            seconds: 0.0,
            anchor: None,
        }
    }

    pub fn matches(&self, chapter: &StoryChapter) -> bool {
        self.sequence.steps.len() == chapter.scenes.len()
            && self
                .sequence
                .steps
                .iter()
                .zip(&chapter.scenes)
                .all(|(step, scene)| {
                    step.scene.as_deref() == Some(scene.id.as_str()) && step.id == scene.canon
                })
    }

    pub fn playing(&self) -> bool {
        self.anchor.is_some()
    }

    pub fn seconds(&self) -> f64 {
        self.seconds
    }

    pub fn toggle(&mut self, now: f64, duration: f64) {
        if self.anchor.take().is_none() {
            if self.seconds >= duration {
                self.seconds = 0.0;
            }
            self.anchor = Some((now, self.seconds));
        }
    }

    pub fn pause(&mut self) {
        self.anchor = None;
    }

    pub fn seek(&mut self, now: f64, seconds: f64) {
        self.seconds = seconds;
        if self.playing() {
            self.anchor = Some((now, seconds));
        }
    }

    pub fn frame(&mut self, now: f64, ranges: &[(f64, f64)]) -> Option<&Cursor> {
        let &(_, end) = ranges.last()?;
        if ranges.len() != self.sequence.steps.len() {
            return None;
        }
        if let Some((then, at)) = self.anchor {
            if now < then {
                self.anchor = Some((now, self.seconds));
            } else {
                self.seconds = (at + now - then).max(self.seconds);
            }
        }
        if self.seconds >= end {
            self.seconds = end;
            self.pause();
        }
        let i = ranges
            .partition_point(|&(_, end)| end <= self.seconds)
            .min(ranges.len() - 1);
        if i != self.cursor.step {
            self.sequence
                .seek(&mut self.cursor, &self.sequence.steps[i].id);
        }
        self.cursor.at = self.seconds - ranges[i].0;
        Some(&self.cursor)
    }

    pub fn scene(&self, i: usize) -> Option<&str> {
        self.sequence.steps.get(i)?.scene.as_deref()
    }

    pub fn prepare_next(&self) -> Option<&str> {
        let window = self.sequence.window(
            &self.cursor,
            Budget {
                ahead: 1,
                behind: 0,
            },
            &[self.cursor.step],
        );
        self.scene(*window.prepare.first()?)
    }
}
