use super::{clipped, input::Handle, Clip, Layout, Rect, Timeline, Tokens};

/// A finished edit on an ordered cut. Clip indices refer to the cut before the drag.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CutEdit {
    Move { from: usize, to: usize },
    Length { clip: usize, seconds: f64 },
    Media { lane: usize, start: f64 },
}

#[derive(Default)]
pub(super) struct Cut {
    pub ordered: bool,
    pub editable_clips: bool,
    pub read_only_clips: bool,
    pub editable_media: bool,
    pub edit: Option<CutEdit>,
}

pub(super) struct OrderedDrag {
    pub original: Vec<Clip>,
    pub index: usize,
    pub handle: Handle,
    pub grab: f64,
    pub edit: Option<CutEdit>,
}

impl OrderedDrag {
    pub fn preview(&mut self, time: f64, snap: impl FnOnce(f64) -> f64, clips: &mut Vec<Clip>) {
        let clip = &self.original[self.index];
        let delta = time - self.grab;
        clips.clone_from(&self.original);
        self.edit = if delta.abs() < 1e-8 {
            None
        } else {
            match self.handle {
                Handle::Body => {
                    let middle = snap((clip.start + clip.end) * 0.5 + delta);
                    let to = self
                        .original
                        .iter()
                        .enumerate()
                        .filter(|(i, other)| {
                            *i != self.index && (other.start + other.end) * 0.5 < middle
                        })
                        .count();
                    let moved = clips.remove(self.index);
                    clips.insert(to, moved);
                    (to != self.index).then_some(CutEdit::Move {
                        from: self.index,
                        to,
                    })
                }
                handle => {
                    let previous = clip.end - clip.start;
                    let length = match handle {
                        Handle::Start => clip.end - snap(clip.start + delta).max(0.0),
                        _ => snap(clip.end + delta) - clip.start,
                    }
                    .max(previous.min(0.001));
                    clips[self.index].end = clip.start + length;
                    ((previous - length).abs() > 1e-8).then_some(CutEdit::Length {
                        clip: self.index,
                        seconds: length,
                    })
                }
            }
        };
        let mut start = 0.0;
        for clip in clips {
            let length = clip.end - clip.start;
            clip.start = start;
            start += length;
            clip.end = start;
        }
    }
}

impl Timeline {
    /// Ordered, contiguous clips use ripple editing. Other kit users retain free clip placement.
    pub fn set_ordered_cut(&mut self, editable: bool) {
        self.cut.ordered = true;
        self.cut.editable_clips = editable;
    }

    pub fn set_clips_read_only(&mut self, read_only: bool) {
        self.cut.read_only_clips = read_only;
    }

    pub fn set_media_editable(&mut self, editable: bool) {
        self.cut.editable_media = editable;
    }

    pub fn take_cut_edit(&mut self) -> Option<CutEdit> {
        self.cut.edit.take()
    }

    pub fn media_grip_rects(&self, t: &Tokens, area: Rect) -> Vec<Option<Rect>> {
        let l = self.layout(t, area);
        (0..self.media.len())
            .map(|i| self.media_grip(l, i))
            .collect()
    }

    pub(super) fn media_grip(&self, l: Layout, i: usize) -> Option<Rect> {
        if !self.cut.editable_media || l.span <= 0.0 {
            return None;
        }
        let x = l.x(self.media[i].start);
        let y = l.lane_y(self.lanes.len()) + i as f32 * l.row * super::media::ROWS;
        let grip = Rect {
            x,
            y: y + l.pad,
            w: l.grip.max(3.0),
            h: l.row - l.pad,
        };
        clipped(grip, Some(l.body(l.track.x)))
    }
}
