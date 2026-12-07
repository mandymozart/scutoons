use super::{contains_key, KeyGeometry, KeyRow, Layout, Rect, Timeline, Tokens};
use crate::base::draw::DrawList;
use deck_core::curve::{tools, way_at, Curve, Handle, Key, Mode};

const GRID: [f32; 3] = [0.25, 0.5, 0.75];

#[derive(Clone, Copy)]
pub enum CurveEdit {
    Mode(Mode),
    Normalise { low: f64, high: f64 },
    Reduce { tolerance: f64 },
    Smooth { width: f64 },
    Retime { scale: f64, offset: f64 },
}

impl Timeline {
    pub fn curve_open(&self) -> bool {
        self.graph_open
    }

    pub fn curve_selection(&self) -> Option<&KeyRow> {
        self.open_keys
            .filter(|_| self.graph_open)
            .and_then(|lane| self.key_row(lane))
    }

    /// Apply to the open graph's selection in the curve's own time and value units.
    pub fn edit_curve(&mut self, edit: CurveEdit) -> Result<(), String> {
        let Some(lane) = self
            .open_keys
            .filter(|_| self.graph_open && !self.dragging())
        else {
            return Err("Open a curve and finish dragging before editing its keys".into());
        };
        let end = self.duration * self.key_scale(&self.key_rows[&lane]);
        let row = self.key_rows.get_mut(&lane).expect("open key row");
        if !row.editable {
            return Err("This scene's keys are read only".into());
        }
        if row.picked.is_empty() {
            return Err("Pick keys in the graph".into());
        }
        let c = &row.curve;
        let sel = tools::Selection::Ids(&row.picked);
        let result = match edit {
            CurveEdit::Mode(mode) => {
                let mut curve = c.clone();
                for &id in &row.picked {
                    curve.set_mode(id, mode);
                }
                Ok(curve)
            }
            CurveEdit::Normalise { low, high } => tools::normalise(c, sel, low, high),
            CurveEdit::Reduce { tolerance } => tools::reduce(c, sel, tolerance),
            CurveEdit::Smooth { width } => tools::smooth(c, sel, width),
            CurveEdit::Retime { scale, offset } => tools::retime(c, sel, scale, offset),
        }?;
        if matches!(edit, CurveEdit::Retime { .. })
            && row.picked.iter().any(|&id| {
                result
                    .key(id)
                    .is_some_and(|key| !(0.0..=end).contains(&key.time))
            })
        {
            return Err("Keep the retimed keys inside the timeline".into());
        }
        if let Some(problem) = result.problems().into_iter().next() {
            return Err(problem);
        }
        let original = std::mem::replace(&mut row.curve, result);
        row.finish_edit(&original);
        Ok(())
    }

    pub(in crate::editor::timeline) fn toggle_graph(&mut self, l: Layout, x: f32, y: f32) -> bool {
        if y < l.track.y + l.ruler_h
            || !self
                .head
                .graph_button
                .get()
                .is_some_and(|rect| rect.has(x, y))
        {
            return false;
        }
        self.graph_open = !self.graph_open;
        true
    }
}

#[derive(Clone, Copy)]
pub(in crate::editor::timeline) struct GraphScale {
    unit: f64,
    low: f64,
    high: f64,
}

impl GraphScale {
    /// Fits the curve and the base's under it.
    pub(super) fn for_curves(curve: &Curve, base: Option<&Curve>) -> Self {
        let mut low: f64 = 0.0;
        let mut high: f64 = 1.0;
        let curves = || std::iter::once(curve).chain(base);
        if let Some(first) = curves().flat_map(Curve::keys).next() {
            (low, high) = (first.value, first.value);
            let mut include = |v: f64| {
                if v.is_finite() {
                    (low, high) = (low.min(v), high.max(v));
                }
            };
            for key in curves().flat_map(Curve::keys) {
                include(key.value);
            }
            for (key, _, handle) in curves().flat_map(handles) {
                include(key.value + handle.value);
            }
        }
        let unit = low.abs().max(high.abs()).max(1.0);
        let (low, high) = (low / unit, high / unit);
        let pad = if low == high {
            0.5
        } else {
            (high - low) * 0.12
        };
        Self {
            unit,
            low: low - pad,
            high: high + pad,
        }
    }

    pub(super) fn y(self, plot: Rect, value: f64) -> f32 {
        let fraction =
            ((self.high - value / self.unit) / (self.high - self.low)).clamp(-100.0, 100.0);
        plot.y + fraction as f32 * plot.h
    }

    pub(super) fn value_at(self, plot: Rect, y: f32) -> f64 {
        (self.high - f64::from((y - plot.y) / plot.h) * (self.high - self.low)) * self.unit
    }

    pub(super) fn value_delta(self, plot: Rect, from: f32, to: f32) -> f64 {
        f64::from((from - to) / plot.h) * (self.high - self.low) * self.unit
    }
}

#[derive(Clone, Copy)]
pub(in crate::editor::timeline) enum HandleSide {
    In,
    Out,
}

fn handles(curve: &Curve) -> impl Iterator<Item = (&Key, HandleSide, Handle)> {
    curve
        .keys()
        .windows(2)
        .filter(|pair| pair[0].mode == Mode::Bezier)
        .flat_map(|pair| {
            let (a, b) = (&pair[0], &pair[1]);
            [
                (a, HandleSide::Out, a.out_handle),
                (b, HandleSide::In, b.in_handle),
            ]
        })
}

/// A dashed line running on over the pieces of a curve.
struct Dash {
    length: f32,
    run: f32,
}

impl Dash {
    fn new(t: &Tokens) -> Self {
        Self { length: t.size.rem(0.3), run: 0.0 }
    }

    fn segment(&mut self, d: &mut DrawList, a: (f32, f32), b: (f32, f32), width: f32, ink: [f32; 4]) {
        let whole = (b.0 - a.0).hypot(b.1 - a.1);
        if !whole.is_finite() || whole <= 0.0 {
            return;
        }
        let at = |s: f32| (a.0 + (b.0 - a.0) * s / whole, a.1 + (b.1 - a.1) * s / whole);
        let period = 2.0 * self.length;
        let mut s = -self.run;
        while s < whole {
            let (from, to) = (s.max(0.0), (s + self.length).min(whole));
            if to > from {
                d.segment(at(from), at(to), width, ink);
            }
            s += period;
        }
        self.run = (self.run + whole) % period;
    }
}

impl KeyGeometry {
    pub(super) fn plot(&self) -> Rect {
        let pad = self.l.row * 0.5;
        Rect {
            y: self.rect.y + pad,
            h: self.rect.h - 2.0 * pad,
            ..self.rect
        }
    }

    fn handle_point(&self, graph: GraphScale, key: &Key, handle: Handle) -> (f32, f32) {
        (
            self.l.x((key.time + handle.time) / self.scale),
            graph.y(self.plot(), key.value + handle.value),
        )
    }

    pub(super) fn handle_grip(
        &self,
        t: &Tokens,
        graph: GraphScale,
        key: &Key,
        side: HandleSide,
        handle: Handle,
    ) -> (f32, f32) {
        let (x, y) = self.handle_point(graph, key, handle);
        let (key_x, _) = self.point(key);
        // Short handles get separate targets beside the key's own hit area.
        let spacing = t.size.rem(0.72);
        let direction = match side {
            HandleSide::In => -1.0,
            HandleSide::Out => 1.0,
        };
        let inset = (spacing - (x - key_x).abs() * 0.5).max(0.0);
        (x + direction * inset, y)
    }

    pub(super) fn hit_handle(
        &self,
        t: &Tokens,
        row: &KeyRow,
        x: f32,
        y: f32,
    ) -> Option<(GraphScale, u32, HandleSide, Handle)> {
        let graph = self.graph?;
        let radius = t.size.rem(0.48);
        handles(&row.curve)
            .filter(|(key, _, _)| row.picked.contains(&key.id))
            .filter_map(|(key, side, handle)| {
                let (hx, hy) = self.handle_grip(t, graph, key, side, handle);
                let distance = (x - hx).hypot(y - hy);
                (contains_key(self.visible, hx, hy) && distance <= radius)
                    .then_some((distance, key.id, side, handle))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, id, side, handle)| (graph, id, side, handle))
    }

    pub(super) fn draw_graph(&self, d: &mut DrawList, t: &Tokens, row: &KeyRow) {
        let Some(graph) = self.graph else { return };
        let plot = self.plot();
        for fraction in GRID {
            d.rect(
                plot.x,
                plot.y + plot.h * fraction,
                plot.w,
                t.size.edge,
                t.color.line,
            );
        }
        if let Some(base) = row.base.as_ref().filter(|base| **base != row.curve) {
            let mut dash = Dash::new(t);
            self.walk(t, graph, base, |a, b| dash.segment(d, a, b, t.size.edge, t.color.muted));
        }
        self.walk(t, graph, &row.curve, |a, b| d.segment(a, b, t.size.edge, t.color.text));
        for (key, side, handle) in
            handles(&row.curve).filter(|(key, _, _)| row.picked.contains(&key.id))
        {
            let at = self.handle_grip(t, graph, key, side, handle);
            if at.0.is_finite() && at.1.is_finite() {
                d.segment(self.point(key), at, t.size.edge, t.color.muted);
                d.disc(at.0, at.1, t.size.rem(0.22), t.color.text);
            }
        }
    }

    /// Every straight piece of `curve` in view, in time order.
    fn walk(&self, t: &Tokens, graph: GraphScale, curve: &Curve, mut stroke: impl FnMut((f32, f32), (f32, f32))) {
        let plot = self.plot();
        let keys = curve.keys();
        let (Some(first), Some(last)) = (keys.first(), keys.last()) else {
            return;
        };
        let start = self.l.first * self.scale;
        let end = (self.l.first + self.l.span) * self.scale;
        let point = |time, value| (self.l.x(time / self.scale), graph.y(plot, value));
        if start < first.time {
            stroke(
                point(start, first.value),
                point(first.time.min(end), first.value),
            );
        }
        for pair in keys.windows(2) {
            let (a, b) = (&pair[0], &pair[1]);
            let from = a.time.max(start);
            let to = b.time.min(end);
            if from > to {
                continue;
            }
            let mut previous = point(from, way_at(a, b, from));
            let steps = match a.mode {
                Mode::Step | Mode::Linear => 1,
                _ => ((self.l.x(to / self.scale) - previous.0) / t.size.rem(0.35))
                    .ceil()
                    .max(1.0) as usize,
            };
            for i in 1..=steps {
                let time = from + (to - from) * i as f64 / steps as f64;
                let next = point(time, way_at(a, b, time));
                stroke(previous, next);
                previous = next;
            }
            if a.mode == Mode::Step && to == b.time {
                stroke(previous, point(b.time, b.value));
            }
        }
        if end > last.time {
            stroke(
                point(last.time.max(start), last.value),
                point(end, last.value),
            );
        }
    }

    pub(super) fn draw_scale(&self, d: &mut DrawList, t: &Tokens) {
        let Some(graph) = self.graph else { return };
        let plot = self.plot();
        for fraction in GRID {
            let y = plot.y + plot.h * fraction;
            let label = format!("{:.2}", graph.value_at(plot, y));
            let x = plot.x - t.size.pad - d.sans_width(t.size.label, &label);
            d.sans(
                x,
                y - t.size.label * 0.5,
                t.size.label,
                &label,
                t.color.muted,
            );
        }
    }
}
