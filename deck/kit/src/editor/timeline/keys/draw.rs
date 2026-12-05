use super::super::{fit_sans, head::head_button, DrawList};
use super::{clipped, marquee, KeyDrag, KeyStyle, Layout, Rect, Timeline, Tokens};
use crate::base::signal::Shape;

impl Timeline {
    pub(in crate::editor::timeline) fn draw_keys(
        &self,
        d: &mut DrawList,
        t: &Tokens,
        l: Layout,
        area: Rect,
        body: Rect,
    ) {
        let Some((lane, g)) = self.key_geometry(l) else {
            return;
        };
        let row = &self.key_rows[&lane];
        d.clip(Some(body));
        let gutter = Rect {
            w: l.track.x - body.x,
            ..body
        };
        if let Some(gutter) = clipped(gutter, Some(body)) {
            d.clip(Some(gutter));
            let title = if self.graph_open { "Keys" } else { "Curve" };
            let at = (area.x + t.size.pad * 0.5, g.rect.y, l.row);
            let toggle = head_button(d, t, at, title, true, self.head.pointer());
            self.head.graph_button.set(clipped(toggle, Some(gutter)));
            if let Some(value) = self.key_value(lane) {
                let value = row.value_unit().map_or_else(
                    || format!("{value:.2}"),
                    |unit| deck_core::units::show(value, unit),
                );
                let x = toggle.x + toggle.w + t.size.pad * 0.5;
                let room = gutter.x + gutter.w - x - t.size.pad;
                let label = format!("Value {value}");
                let label = if d.sans_width(t.size.label, &label) <= room {
                    label
                } else {
                    fit_sans(d, t.size.label, &value, room)
                };
                d.sans(
                    x,
                    g.rect.y + (l.row - t.size.label) * 0.5,
                    t.size.label,
                    &label,
                    t.color.muted,
                );
            }
            g.draw_scale(d, t);
        }
        d.clip(Some(body));
        d.rect(
            area.x,
            g.rect.y + g.rect.h - t.size.edge,
            area.w,
            t.size.edge,
            t.color.line,
        );
        if let Some(clip) = clipped(g.visible, Some(body)) {
            d.clip(Some(clip));
            if l.span > 0.0 {
                g.draw_graph(d, t, row);
            }
            if let Some(super::super::input::Drag::Keys(KeyDrag::Select { start, end, .. })) =
                &self.drag
            {
                let r = marquee(*start, *end);
                d.rect(r.x, r.y, r.w, r.h, t.color.selected);
                d.outline(r.x, r.y, r.w, r.h, (0.0, t.size.edge), t.color.muted);
            }
            if l.span > 0.0 {
                for key in row.curve.keys() {
                    let (x, y) = g.point(key);
                    if x + t.size.rem(0.6) >= clip.x && x - t.size.rem(0.6) <= clip.x + clip.w {
                        draw_key(
                            d,
                            t,
                            (x, y),
                            row.style(key.id),
                            row.picked.contains(&key.id),
                        );
                    }
                }
            }
            d.clip(Some(body));
        }
    }
}

pub(in crate::editor::timeline) fn draw_fold(
    d: &mut DrawList,
    t: &Tokens,
    x: f32,
    y: f32,
    open: bool,
) {
    let r = t.size.rem(0.2);
    let x = x + r;
    let [a, b, c] = if open {
        [(x - r, y - r * 0.5), (x, y + r * 0.5), (x + r, y - r * 0.5)]
    } else {
        [(x - r * 0.5, y - r), (x + r * 0.5, y), (x - r * 0.5, y + r)]
    };
    d.segment(a, b, t.size.edge, t.color.muted);
    d.segment(b, c, t.size.edge, t.color.muted);
}

fn draw_key(d: &mut DrawList, t: &Tokens, (x, y): (f32, f32), style: KeyStyle, picked: bool) {
    let r = t.size.rem(0.32);
    let ink = if picked { t.color.text } else { t.color.muted };
    let diamond = (Shape::Diamond, (1.0, 0.0));
    if picked {
        d.pin((x, y), r * 1.6, diamond, t.color.selected, t.color.stage);
    }
    if style.hollow && !picked {
        let points = [(x, y - r), (x + r, y), (x, y + r), (x - r, y), (x, y - r)];
        for edge in points.windows(2) {
            d.segment(edge[0], edge[1], t.size.edge, ink);
        }
    } else {
        d.pin((x, y), r, diamond, ink, t.color.stage);
    }
    if style.marked {
        d.disc(x, y - t.size.rem(0.67), t.size.rem(0.12), t.color.warn);
    }
}
