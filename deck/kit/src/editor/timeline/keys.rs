use super::{clipped, Layout, Rect, Timeline, Tokens};
mod draw;
use deck_core::curve::{
    tools::{retime, Selection},
    Curve, Key,
};
use deck_core::units::{convert, Unit};
pub(super) use draw::draw_fold;
use std::collections::BTreeMap;

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Default)]
pub struct KeyStyle {
    pub hollow: bool,
    pub marked: bool,
}

pub struct KeyRow {
    curve: Curve,
    styles: BTreeMap<u32, KeyStyle>,
    picked: Vec<u32>,
}

impl KeyRow {
    pub fn new(curve: Curve) -> Self {
        Self {
            curve,
            styles: BTreeMap::new(),
            picked: Vec::new(),
        }
    }

    pub fn curve(&self) -> &Curve {
        &self.curve
    }

    pub fn picked(&self) -> &[u32] {
        &self.picked
    }

    pub fn style(&self, id: u32) -> KeyStyle {
        self.styles.get(&id).copied().unwrap_or_default()
    }

    pub fn set_style(&mut self, id: u32, style: KeyStyle) {
        if self.curve.key(id).is_some() {
            self.styles.insert(id, style);
        }
    }

    pub(super) fn clear_selection(&mut self) {
        self.picked.clear();
    }
}

pub(super) enum KeyDrag {
    Move {
        original: Curve,
        anchor: f64,
        start_x: f32,
        previous: Vec<u32>,
    },
    Select {
        start: (f32, f32),
        end: (f32, f32),
        previous: Vec<u32>,
    },
}

impl Timeline {
    /// Attach an effective curve to a lane. The lane header opens its key row.
    pub fn set_key_row(&mut self, lane: usize, row: KeyRow) -> bool {
        if self.trim_only || lane >= self.lanes.len() || self.dragging() {
            return false;
        }
        self.key_rows.insert(lane, row);
        true
    }

    pub fn key_row(&self, lane: usize) -> Option<&KeyRow> {
        self.key_rows.get(&lane)
    }

    pub fn key_value(&self, lane: usize) -> Option<f64> {
        let row = self.key_row(lane)?;
        row.curve.value_at(self.playhead * self.key_scale(row))
    }

    fn key_scale(&self, row: &KeyRow) -> f64 {
        convert(
            1.0,
            Unit::Seconds,
            row.curve.time_base().unit(),
            &self.ruler.units(),
        )
        .expect("the timeline ruler supplies tempo and meter")
    }

    pub(super) fn toggle_keys(&mut self, l: Layout, area: Rect, x: f32, y: f32) -> bool {
        if x >= l.track.x || !l.body(area.x).has(x, y) {
            return false;
        }
        let Some(lane) = l.lane_at(y, self.lanes.len()) else {
            return false;
        };
        if !self.key_rows.contains_key(&lane) {
            return false;
        }
        self.clear_picked_keys();
        self.open_keys = (self.open_keys != Some(lane)).then_some(lane);
        true
    }

    pub(super) fn clear_picked_keys(&mut self) {
        if let Some(row) = self.open_keys.and_then(|lane| self.key_rows.get_mut(&lane)) {
            row.clear_selection();
        }
    }

    fn key_geometry(&self, l: Layout) -> Option<(usize, KeyGeometry)> {
        let lane = self.open_keys?;
        let row = self.key_row(lane)?;
        let rect = Rect {
            y: l.lane_y(lane) + l.row,
            h: l.row,
            ..l.track
        };
        let visible = clipped(rect, Some(l.body(l.track.x)))?;
        Some((
            lane,
            KeyGeometry {
                l,
                rect,
                visible,
                scale: self.key_scale(row),
            },
        ))
    }

    pub(super) fn begin_keys(&mut self, t: &Tokens, l: Layout, x: f32, y: f32) -> Option<KeyDrag> {
        let (lane, g) = self.key_geometry(l)?;
        if !g.visible.has(x, y) {
            return None;
        }
        let row = self.key_rows.get_mut(&lane)?;
        let previous = row.picked.clone();
        self.selected = None;
        Some(match g.hit(t, row, x, y) {
            Some(key) => {
                if !row.picked.contains(&key.id) {
                    row.picked = vec![key.id];
                }
                KeyDrag::Move {
                    original: row.curve.clone(),
                    anchor: key.time,
                    start_x: x,
                    previous,
                }
            }
            None => {
                row.picked.clear();
                KeyDrag::Select {
                    start: (x, y),
                    end: (x, y),
                    previous,
                }
            }
        })
    }

    pub(super) fn drag_keys(&mut self, t: &Tokens, l: Layout, x: f32, y: f32) -> bool {
        let Some((lane, g)) = self.key_geometry(l) else {
            return false;
        };
        let Some(super::input::Drag::Keys(drag)) = &mut self.drag else {
            return false;
        };
        let row = self.key_rows.get_mut(&lane).expect("open key row");
        match drag {
            KeyDrag::Select { start, end, .. } => {
                *end = (x, y);
                let area = marquee(*start, *end);
                row.picked = row
                    .curve
                    .keys()
                    .iter()
                    .filter_map(|key| {
                        let (x, y) = g.point(key);
                        (contains_key(g.visible, x, y) && contains_key(area, x, y))
                            .then_some(key.id)
                    })
                    .collect();
            }
            KeyDrag::Move {
                original,
                anchor,
                start_x,
                ..
            } => {
                let offset = if x == *start_x {
                    0.0
                } else {
                    let target = *anchor / g.scale + l.time(x) - l.time(*start_x);
                    self.ruler.snap(t, l, target) * g.scale - *anchor
                };
                if offset == 0.0 {
                    row.curve.clone_from(original);
                    return true;
                }
                let mut keys = original
                    .keys()
                    .iter()
                    .filter(|key| row.picked.contains(&key.id));
                let first = keys.next().expect("dragged key is picked");
                let last = keys.next_back().unwrap_or(first);
                let low = -first.time;
                let high = self.duration * g.scale - last.time;
                if low <= high {
                    if let Ok(curve) = retime(
                        original,
                        Selection::Ids(&row.picked),
                        1.0,
                        offset.clamp(low, high),
                    ) {
                        row.curve = curve;
                    }
                }
            }
        }
        true
    }

    pub(super) fn end_keys(&mut self, drag: KeyDrag, cancel: bool) {
        let Some(row) = self.open_keys.and_then(|lane| self.key_rows.get_mut(&lane)) else {
            return;
        };
        match drag {
            KeyDrag::Move {
                original, previous, ..
            } if cancel => {
                row.curve = original;
                row.picked = previous;
            }
            KeyDrag::Select { previous, .. } if cancel => row.picked = previous,
            KeyDrag::Move { original, .. } => {
                for id in &row.picked {
                    if row.curve.key(*id) != original.key(*id) {
                        if let Some(style) = row.styles.get_mut(id) {
                            style.hollow = false;
                        }
                    }
                }
            }
            KeyDrag::Select { .. } => {}
        }
    }

    pub(super) fn add_key_at(&mut self, t: &Tokens, l: Layout, x: f32, y: f32) -> bool {
        let Some((lane, g)) = self.key_geometry(l) else {
            return false;
        };
        let row = &self.key_rows[&lane];
        if !g.visible.has(x, y) || g.hit(t, row, x, y).is_some() {
            return false;
        }
        self.add_key(self.ruler.snap(t, l, l.time(x)))
    }

    pub(super) fn add_key(&mut self, seconds: f64) -> bool {
        let Some(lane) = self.open_keys else {
            return false;
        };
        let time = seconds.clamp(0.0, self.duration) * self.key_scale(&self.key_rows[&lane]);
        let row = self.key_rows.get_mut(&lane).expect("open key row");
        let value = row.curve.value_at(time).unwrap_or_default();
        let Some(id) = row.curve.insert(time, value) else {
            return false;
        };
        self.selected = None;
        row.picked = vec![id];
        true
    }

    pub(super) fn delete_keys(&mut self) -> bool {
        let Some(row) = self.open_keys.and_then(|lane| self.key_rows.get_mut(&lane)) else {
            return false;
        };
        let handled = !row.picked.is_empty();
        for id in row.picked.drain(..) {
            row.curve.remove(id);
            row.styles.remove(&id);
        }
        handled
    }
}

struct KeyGeometry {
    l: Layout,
    rect: Rect,
    visible: Rect,
    scale: f64,
}

impl KeyGeometry {
    fn point(&self, key: &Key) -> (f32, f32) {
        (
            self.l.x(key.time / self.scale),
            self.rect.y + self.rect.h * 0.5,
        )
    }

    fn hit(&self, t: &Tokens, row: &KeyRow, x: f32, y: f32) -> Option<Key> {
        let radius = t.size.rem(0.53);
        row.curve
            .keys()
            .iter()
            .filter_map(|key| {
                let (kx, ky) = self.point(key);
                let distance = (x - kx).abs() + (y - ky).abs();
                (distance <= radius).then_some((distance, key))
            })
            .min_by(|(a, _), (b, _)| a.total_cmp(b))
            .map(|(_, key)| *key)
    }
}

fn marquee((ax, ay): (f32, f32), (bx, by): (f32, f32)) -> Rect {
    Rect {
        x: ax.min(bx),
        y: ay.min(by),
        w: (bx - ax).abs(),
        h: (by - ay).abs(),
    }
}

fn contains_key(r: Rect, x: f32, y: f32) -> bool {
    x >= r.x && x <= r.x + r.w && y >= r.y && y <= r.y + r.h
}
