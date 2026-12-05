use super::{keys::KeyDrag, Clip, Layout, Rect, Timeline, Tokens};
use super::cut::{CutEdit, OrderedDrag};

pub enum Event<'a> {
    Press(f32, f32),
    PressAt {
        at: (f32, f32),
        now_ns: u64,
    },
    Key {
        key: &'a str,
        shift: bool,
        command: bool,
    },
    Blur,
    Leave,
    Move(f32, f32),
    Release,
    Cancel,
    AddKey,
    AddKeyAt(f32, f32),
    DeleteKeys,
    Wheel {
        at: (f32, f32),
        delta: (f32, f32),
        zoom: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrimEdge {
    Start,
    End,
}

#[derive(Clone, Copy)]
pub(super) enum Handle {
    Body,
    Start,
    End,
}

pub(super) enum Drag {
    Scrub(f64),
    Keys(KeyDrag),
    Ordered(OrderedDrag),
    Media { index: usize, start: f64, grab: f64 },
    Clip {
        index: usize,
        handle: Handle,
        grab_time: f64,
        original: Clip,
    },
}

impl Timeline {
    /// Returns whether the widget took the input. Wheel deltas are in logical pixels.
    pub fn input(&mut self, t: &Tokens, area: Rect, event: Event<'_>) -> bool {
        let l = self.layout(t, area);
        match event {
            Event::Press(x, y) => self.press(t, area, l, (x, y), 0),
            Event::PressAt { at, now_ns } => self.press(t, area, l, at, now_ns),
            Event::Key {
                key,
                shift,
                command,
            } => {
                if self.typing() {
                    self.number_key(key, shift, command)
                } else if !command && self.drag.is_none() {
                    match key {
                        "Insert" => self.add_key(self.playhead),
                        "Delete" => self.delete_keys(),
                        _ => false,
                    }
                } else {
                    false
                }
            }
            Event::Blur => {
                let typing = self.typing();
                self.finish_number();
                typing
            }
            Event::Leave => self.head.hover(area, None),
            Event::Move(x, y) if self.drag.is_none() => self.head.hover(area, Some((x, y))),
            Event::Move(x, y) if l.track.w > 0.0 && x.is_finite() && y.is_finite() => {
                if matches!(self.drag, Some(Drag::Keys(_))) {
                    self.drag_keys(t, l, x, y)
                } else {
                    self.drag_to(t, l, x, y)
                }
            }
            Event::Release => match self.drag.take() {
                Some(Drag::Keys(keys)) => {
                    self.end_keys(keys, false);
                    true
                }
                Some(Drag::Ordered(drag)) => {
                    if let Some(CutEdit::Move { to, .. }) = drag.edit {
                        self.selected = Some(to);
                    }
                    self.cut.edit = drag.edit;
                    true
                }
                Some(Drag::Media { index, start, .. }) => {
                    let moved = self.media[index].start;
                    self.cut.edit = ((moved - start).abs() > 1e-8)
                        .then_some(CutEdit::Media { lane: index, start: moved });
                    true
                }
                other => other.is_some(),
            },
            Event::Cancel => match self.drag.take() {
                Some(Drag::Ordered(drag)) => {
                    self.clips = drag.original;
                    self.selected = Some(drag.index);
                    true
                }
                Some(Drag::Media { index, start, .. }) => {
                    self.media[index].start = start;
                    true
                }
                Some(Drag::Scrub(original)) => {
                    self.playhead = original;
                    true
                }
                Some(Drag::Clip {
                    index, original, ..
                }) => {
                    self.clips[index] = original;
                    true
                }
                Some(Drag::Keys(keys)) => {
                    self.end_keys(keys, true);
                    true
                }
                None => false,
            },
            Event::AddKey if self.drag.is_none() => self.add_key(self.playhead),
            Event::AddKeyAt(x, y) if l.span > 0.0 && self.drag.is_none() => {
                self.add_key_at(t, l, x, y)
            }
            Event::DeleteKeys if self.drag.is_none() => self.delete_keys(),
            Event::Wheel {
                at: (x, y),
                delta: (dx, dy),
                zoom,
            } if y >= l.track.y
                && y < l.track.y + l.track.h
                && area.has(x, y)
                && l.track.w > 0.0
                && self.drag.is_none()
                && dx.is_finite()
                && dy.is_finite() =>
            {
                self.wheel(l, x, dx, dy, zoom)
            }
            _ => false,
        }
    }

    fn press(
        &mut self,
        t: &Tokens,
        area: Rect,
        l: Layout,
        (x, y): (f32, f32),
        now_ns: u64,
    ) -> bool {
        if self.dragging() {
            return false;
        }
        self.head.hover(area, Some((x, y)));
        let committed_number = self.typing() && area.has(x, y);
        if self.head_press((x, y), now_ns) {
            return true;
        }
        if l.span <= 0.0 || l.track.w <= 0.0 {
            return committed_number;
        }
        if self.toggle_graph(l, x, y) || self.toggle_keys(l, area, x, y) {
            self.head.clear_curve();
            self.scroll_y = self.layout(t, area).scroll_y;
            return true;
        }
        if !l.track.has(x, y) {
            return committed_number;
        }
        if let Some(index) = (0..self.media.len())
            .find(|&i| self.media_grip(l, i).is_some_and(|r| r.has(x, y)))
        {
            self.drag = Some(Drag::Media { index, start: self.media[index].start, grab: l.time(x) });
            return true;
        }
        if let Some(keys) = self.begin_keys(t, l, x, y) {
            self.drag = Some(Drag::Keys(keys));
        } else {
            self.begin(l, x, y);
        }
        true
    }

    fn clip_at(&self, l: Layout, x: f32, y: f32) -> Option<(usize, Handle)> {
        if !l.body(l.track.x).has(x, y) {
            return None;
        }
        self.selected
            .into_iter()
            .chain((0..self.clips.len()).rev())
            .find_map(|i| {
                let r = l.clip(&self.clips[i]);
                if !r.has(x, y) {
                    return None;
                }
                let grip = l.grip.min(r.w / 3.0);
                let handle = if x < r.x + grip && r.x >= l.track.x {
                    Handle::Start
                } else if x > r.x + r.w - grip && r.x + r.w <= l.track.x + l.track.w {
                    Handle::End
                } else if self.trim_only {
                    return None;
                } else {
                    Handle::Body
                };
                Some((i, handle))
            })
    }

    fn begin(&mut self, l: Layout, x: f32, y: f32) {
        let hit = self.clip_at(l, x, y);
        if hit.is_some() {
            self.clear_picked_keys();
        }
        let grab_time = l.time(x);
        self.selected = hit.map(|(i, _)| i);
        self.drag = Some(match hit {
            Some((index, handle)) if self.cut.ordered && self.cut.editable_clips => {
                Drag::Ordered(OrderedDrag { original: self.clips.clone(), index, handle, grab: grab_time, edit: None })
            }
            Some(_) if self.cut.read_only_clips || self.cut.ordered => {
                let previous = self.playhead;
                self.set_playhead(grab_time);
                Drag::Scrub(previous)
            }
            Some((index, handle)) => Drag::Clip {
                index,
                handle,
                grab_time,
                original: self.clips[index].clone(),
            },
            None => {
                let previous = self.playhead;
                self.set_playhead(grab_time);
                Drag::Scrub(previous)
            }
        });
    }

    fn drag_to(&mut self, t: &Tokens, l: Layout, x: f32, y: f32) -> bool {
        let now = l.time(x);
        let now = if self.trim_only {
            now.clamp(l.first, l.first + l.span)
        } else {
            now
        };
        if let Some(Drag::Ordered(drag)) = &mut self.drag {
            let ruler = &self.ruler;
            drag.preview(now, |time| ruler.snap(t, l, time), &mut self.clips);
            return true;
        }
        if let Some(Drag::Media { index, start, grab }) = self.drag.as_ref() {
            let delta = now - grab;
            self.media[*index].start = if delta.abs() < 1e-8 { *start } else {
                self.ruler.snap(t, l, *start + delta).clamp(0.0, self.duration)
            };
            return true;
        }
        match &self.drag {
            Some(Drag::Scrub(_)) => self.set_playhead(now),
            Some(Drag::Clip {
                index,
                handle,
                grab_time,
                original,
            }) => {
                let delta = now - grab_time;
                let target = |time| {
                    if delta == 0.0 {
                        time
                    } else if self.trim_only {
                        time + delta
                    } else {
                        self.ruler.snap(t, l, time + delta)
                    }
                };
                let length = original.end - original.start;
                let min_length = if self.trim_only {
                    0.0
                } else {
                    length.min(0.001)
                };
                let index = *index;
                let (left, right) = self.neighbours(index);
                match handle {
                    Handle::Body => {
                        let destination = l
                            .lane_at(y, self.lanes.len())
                            .unwrap_or(self.clips[index].lane);
                        let start = target(original.start).clamp(0.0, self.duration - length);
                        let end = (start + length).min(self.duration);
                        let lane_is_clear = destination != self.clips[index].lane
                            && !self.clips.iter().any(|clip| {
                                clip.lane == destination && clip.start < end && clip.end > start
                            });
                        let clip = &mut self.clips[index];
                        if lane_is_clear {
                            clip.lane = destination;
                            clip.start = start;
                            clip.end = end;
                        } else {
                            clip.start = start.clamp(left, (right - length).max(left));
                            clip.end = (clip.start + length).min(right);
                        }
                    }
                    Handle::Start => {
                        self.clips[index].start = target(original.start)
                            .clamp(left, (original.end - min_length).max(left));
                    }
                    Handle::End => {
                        self.clips[index].end = target(original.end)
                            .clamp((original.start + min_length).min(right), right);
                    }
                }
            }
            _ => return false,
        }
        true
    }

    fn neighbours(&self, index: usize) -> (f64, f64) {
        let clip = &self.clips[index];
        let (mut left, mut right) = (0.0_f64, self.duration);
        for (i, other) in self.clips.iter().enumerate() {
            if i == index || other.lane != clip.lane {
                continue;
            }
            if other.end <= clip.start {
                left = left.max(other.end);
            }
            if other.start >= clip.end {
                right = right.min(other.start);
            }
        }
        (left, right)
    }

    fn wheel(&mut self, l: Layout, x: f32, dx: f32, dy: f32, zoom: bool) -> bool {
        let max_y = (l.content_h - l.body(l.track.x).h).max(0.0);
        let mut delta = dx;
        let mut first = l.first;
        let mut scroll_y = l.scroll_y;
        if zoom && l.span > 0.0 {
            let at = x.clamp(l.track.x, l.track.x + l.track.w);
            let fraction = f64::from((at - l.track.x) / l.track.w);
            // At maximum zoom the view shows about ten frames at 60 fps.
            let min_span = self.duration.min(10.0 / 60.0);
            let max_zoom = self.duration / min_span;
            self.zoom = (self.zoom * (-f64::from(dy) / 300.0).exp()).clamp(1.0, max_zoom);
            first = l.time(at) - fraction * self.duration / self.zoom;
            delta = 0.0;
        } else if max_y > 0.0 {
            scroll_y = (l.scroll_y + dy).clamp(0.0, max_y);
        } else {
            delta += dy;
        }
        let max_first = self.duration - self.duration / self.zoom;
        self.first = (first + f64::from(delta / l.track.w) * l.span).clamp(0.0, max_first);
        self.scroll_y = scroll_y;
        zoom || self.first != l.first || scroll_y != l.scroll_y
    }
}
