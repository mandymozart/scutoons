use super::{clipped, Layout, Rect, Timeline, Tokens};
mod draw;
mod graph;
use deck_core::curve::{
    tools::{retime, Selection},
    Curve, Handle, Key,
};
use deck_core::units::{convert, Unit};
pub(super) use draw::draw_fold;
pub use graph::CurveEdit;
use graph::{GraphScale, HandleSide};
use std::collections::BTreeMap;

#[cfg(test)]
mod tests;

/// How a key stands to the curve under its row's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KeyStyle {
    /// the base's key, read through
    pub hollow: bool,
    /// the base's key changed or went under this one
    pub marked: bool,
}

/// A marked key's answer: take the base's, or keep mine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MarkChoice {
    pub lane: usize,
    pub key: u32,
    pub take: bool,
}

pub struct KeyRow {
    curve: Curve,
    value_unit: Option<Unit>,
    empty_value: f64,
    editable: bool,
    styles: BTreeMap<u32, KeyStyle>,
    base: Option<Curve>,
    picked: Vec<u32>,
}

impl KeyRow {
    pub fn new(curve: Curve) -> Self {
        Self {
            curve,
            value_unit: None,
            empty_value: 0.0,
            editable: true,
            styles: BTreeMap::new(),
            base: None,
            picked: Vec::new(),
        }
    }

    pub fn with_value_unit(mut self, unit: Unit) -> Self {
        self.value_unit = Some(unit);
        self
    }

    pub fn with_empty_value(mut self, value: f64) -> Self {
        self.empty_value = value;
        self
    }

    pub fn sync_curve(&mut self, curve: Curve) {
        if self.curve != curve {
            self.picked.retain(|id| curve.key(*id).is_some());
            self.curve = curve;
        }
    }

    pub(super) fn value_unit(&self) -> Option<Unit> {
        self.value_unit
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

    pub fn base(&self) -> Option<&Curve> {
        self.base.as_ref()
    }

    fn show(&self, value: f64) -> String {
        self.value_unit.map_or_else(
            || format!("{value:.2}"),
            |unit| deck_core::units::show(value, unit),
        )
    }

    /// What the one picked key is over the base's curve; none without a base or with another selection.
    pub(super) fn standing(&self) -> Option<String> {
        let (base, &[id]) = (self.base.as_ref()?, self.picked.as_slice()) else {
            return None;
        };
        let KeyStyle { hollow, marked } = self.style(id);
        let now = base.key(id);
        Some(match now.map(|key| self.show(key.value)) {
            Some(_) if hollow && now == self.curve.key(id) => "from the base".into(),
            Some(value) if hollow => format!("from the base, now {value}"),
            Some(value) => format!("overwritten, the base's {value}"),
            None if hollow || marked => "the base dropped this key".into(),
            None => "own key".into(),
        })
    }

    /// The marked key that offers its two answers: the picked one, or in the open graph the first one.
    fn answering(&self, graph: bool) -> Option<&Key> {
        let mut marked = self.curve.keys().iter().filter(|key| self.style(key.id).marked);
        match self.picked.as_slice() {
            &[id] => marked.find(|key| key.id == id),
            [] if graph => marked.next(),
            _ => None,
        }
        .filter(|_| self.editable)
    }

    pub(super) fn clear_selection(&mut self) {
        self.picked.clear();
    }

    fn finish_edit(&mut self, original: &Curve) {
        self.picked.retain(|id| self.curve.key(*id).is_some());
        self.styles.retain(|id, style| {
            let key = self.curve.key(*id);
            if key != original.key(*id) {
                style.hollow = false;
            }
            key.is_some()
        });
    }
}

pub(super) enum KeyDrag {
    Move {
        original: Curve,
        anchor: f64,
        start_x: f32,
        start_y: f32,
        graph: Option<GraphScale>,
        previous: Vec<u32>,
    },
    Handle {
        original: Curve,
        id: u32,
        side: HandleSide,
        handle: Handle,
        start: (f32, f32),
        graph: GraphScale,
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

    pub fn key_input_rect(&self, t: &Tokens, area: Rect) -> Option<Rect> {
        self.key_geometry(self.layout(t, area)).map(|(_, geometry)| geometry.visible)
    }

    /// Where the open row's keys are drawn, for a host replay of ordinary input.
    pub fn key_points(&self, t: &Tokens, area: Rect) -> BTreeMap<u32, (f32, f32)> {
        let Some((lane, g)) = self.key_geometry(self.layout(t, area)) else {
            return BTreeMap::new();
        };
        self.key_rows[&lane].curve.keys().iter().map(|key| (key.id, g.point(key))).collect()
    }

    pub fn sync_key_row(&mut self, lane: usize, curve: Curve, unit: Option<Unit>, empty: Option<f64>, editable: bool) {
        if self.trim_only || lane >= self.lanes.len() || self.dragging() {
            return;
        }
        let row = self.key_rows.entry(lane).or_insert_with(|| KeyRow::new(curve.clone()));
        row.value_unit = unit;
        row.empty_value = empty.unwrap_or_default();
        row.editable = editable;
        row.sync_curve(curve);
    }

    /// The curve under a lane's, drawn dashed, and how each key stands to it; a key not named is the lane's own.
    pub fn sync_key_base(&mut self, lane: usize, base: Option<Curve>, styles: BTreeMap<u32, KeyStyle>) {
        if self.dragging() {
            return;
        }
        if let Some(row) = self.key_rows.get_mut(&lane) {
            row.base = base.filter(|base| base.time_base() == row.curve.time_base());
            row.styles = styles;
        }
    }

    /// Opens a lane's key row as its header does.
    pub fn open_key_row(&mut self, lane: usize) {
        if self.dragging() || !self.key_rows.contains_key(&lane) {
            return;
        }
        self.clear_picked_keys();
        self.head.clear_curve();
        self.graph_open = false;
        self.open_keys = Some(lane);
    }

    pub fn take_mark_choice(&mut self) -> Option<MarkChoice> {
        self.mark_choice.take()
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
        self.graph_open = false;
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
            h: l.keys_h,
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
                graph: self.graph_open.then(|| match &self.drag {
                    Some(super::input::Drag::Keys(
                        KeyDrag::Move {
                            graph: Some(graph), ..
                        }
                        | KeyDrag::Handle { graph, .. },
                    )) => *graph,
                    _ => GraphScale::for_curves(&row.curve, row.base.as_ref()),
                }),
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
        let hit = g.hit(t, row, x, y);
        if hit.is_none() {
            if let Some((graph, id, side, handle)) = g.hit_handle(t, row, x, y) {
                return Some(KeyDrag::Handle {
                    original: row.curve.clone(),
                    id,
                    side,
                    handle,
                    start: (x, y),
                    graph,
                });
            }
        }
        Some(match hit {
            Some(key) => {
                if !row.picked.contains(&key.id) {
                    row.picked = vec![key.id];
                }
                KeyDrag::Move {
                    original: row.curve.clone(),
                    anchor: key.time,
                    start_x: x,
                    start_y: y,
                    graph: g.graph,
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
        if !row.editable && !matches!(drag, KeyDrag::Select { .. }) { return false; }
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
                start_y,
                ..
            } => {
                let offset = if x == *start_x {
                    0.0
                } else {
                    let target = *anchor / g.scale + l.time(x) - l.time(*start_x);
                    self.ruler.snap(t, l, target) * g.scale - *anchor
                };
                let offset =
                    clamp_key_offset(original, &row.picked, offset, self.duration * g.scale);
                let mut curve = if offset == 0.0 {
                    original.clone()
                } else {
                    retime(original, Selection::Ids(&row.picked), 1.0, offset)
                        .unwrap_or_else(|_| original.clone())
                };
                if let Some(graph) = g.graph {
                    let delta = graph.value_delta(g.plot(), *start_y, y);
                    for &id in &row.picked {
                        curve.set_value(id, original.key(id).expect("picked key").value + delta);
                    }
                }
                row.curve = curve;
            }
            KeyDrag::Handle {
                original,
                id,
                side,
                handle,
                start,
                graph,
            } => {
                let key = original.key(*id).expect("dragged handle has a key");
                let mut curve = original.clone();
                if (x, y) != *start {
                    let (start_x, start_y) = *start;
                    let handle = Handle::new(
                        handle.time + (l.time(x) - l.time(start_x)) * g.scale,
                        handle.value + graph.value_delta(g.plot(), start_y, y),
                    );
                    let (incoming, outgoing) = match side {
                        HandleSide::In => (handle, key.out_handle),
                        HandleSide::Out => (key.in_handle, handle),
                    };
                    curve.set_handles(*id, incoming, outgoing);
                }
                row.curve = curve;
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
            KeyDrag::Handle { original, .. } if cancel => row.curve = original,
            KeyDrag::Move { original, .. } | KeyDrag::Handle { original, .. } => {
                row.finish_edit(&original)
            }
            KeyDrag::Select { .. } => {}
        }
    }

    pub(super) fn add_key_at(&mut self, t: &Tokens, l: Layout, x: f32, y: f32) -> bool {
        let Some((lane, g)) = self.key_geometry(l) else {
            return false;
        };
        let row = &self.key_rows[&lane];
        if !g.visible.has(x, y)
            || g.hit(t, row, x, y).is_some()
            || g.hit_handle(t, row, x, y).is_some()
        {
            return false;
        }
        let value = g.graph.map(|graph| graph.value_at(g.plot(), y));
        self.insert_key(self.ruler.snap(t, l, l.time(x)), value)
    }

    pub(super) fn add_key(&mut self, seconds: f64) -> bool {
        self.insert_key(seconds, None)
    }

    fn insert_key(&mut self, seconds: f64, value: Option<f64>) -> bool {
        let Some(lane) = self.open_keys else {
            return false;
        };
        let time = seconds.clamp(0.0, self.duration) * self.key_scale(&self.key_rows[&lane]);
        let row = self.key_rows.get_mut(&lane).expect("open key row");
        if !row.editable { return false; }
        let value = value.unwrap_or_else(|| row.curve.value_at(time).unwrap_or(row.empty_value));
        let original = row
            .curve
            .keys()
            .iter()
            .find(|key| key.time == time)
            .copied();
        let Some(id) = row.curve.insert(time, value) else {
            return false;
        };
        self.selected = None;
        row.picked = vec![id];
        if original
            .as_ref()
            .is_some_and(|key| Some(key) != row.curve.key(id))
        {
            if let Some(style) = row.styles.get_mut(&id) {
                style.hollow = false;
            }
        }
        true
    }

    pub(super) fn delete_keys(&mut self) -> bool {
        let Some(row) = self.open_keys.and_then(|lane| self.key_rows.get_mut(&lane)) else {
            return false;
        };
        if !row.editable { return false; }
        let handled = !row.picked.is_empty();
        for id in row.picked.drain(..) {
            row.curve.remove(id);
            row.styles.remove(&id);
        }
        handled
    }
}

// All the picked keys move by the same amount, even across several selected runs.
fn clamp_key_offset(curve: &Curve, picked: &[u32], offset: f64, duration: f64) -> f64 {
    if offset == 0.0 {
        return 0.0;
    }
    let keys = curve.keys();
    let mut low = f64::NEG_INFINITY;
    let mut high = f64::INFINITY;
    for (i, key) in keys
        .iter()
        .enumerate()
        .filter(|(_, key)| picked.contains(&key.id))
    {
        low = low.max(-key.time);
        high = high.min(duration - key.time);
        // Keep the times strictly ordered, with room for rounding when retime adds the offset.
        let clearance = |other: &Key| 4.0 * f64::EPSILON * key.time.abs().max(other.time.abs());
        if let Some(left) = i
            .checked_sub(1)
            .map(|i| &keys[i])
            .filter(|k| !picked.contains(&k.id))
        {
            low = low.max((left.time - key.time + clearance(left)).min(0.0));
        }
        if let Some(right) = keys.get(i + 1).filter(|k| !picked.contains(&k.id)) {
            high = high.min((right.time - key.time - clearance(right)).max(0.0));
        }
    }
    if low <= high {
        offset.clamp(low, high)
    } else {
        0.0
    }
}

struct KeyGeometry {
    l: Layout,
    rect: Rect,
    visible: Rect,
    scale: f64,
    graph: Option<GraphScale>,
}

impl KeyGeometry {
    fn point(&self, key: &Key) -> (f32, f32) {
        (
            self.l.x(key.time / self.scale),
            self.graph.map_or(self.rect.y + self.rect.h * 0.5, |graph| {
                graph.y(self.plot(), key.value)
            }),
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
