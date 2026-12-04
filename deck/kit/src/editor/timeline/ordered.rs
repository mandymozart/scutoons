//! An ordered timeline band for items with no assigned time span.
use crate::base::draw::{DrawList, Rect};
use crate::base::tokens::Tokens;
use crate::editor::controls::{button, fit_sans};

pub fn area(t: &Tokens, stage: Rect) -> Rect {
    let h = (3.0 * t.size.tree_row + 2.0 * t.size.pad).min(stage.h);
    Rect {
        x: stage.x,
        y: stage.y + stage.h - h,
        w: stage.w,
        h,
    }
}

pub fn visible(t: &Tokens, area: Rect) -> usize {
    let span = area.w - 2.0 * t.size.pad;
    ((span + t.size.pad) / (t.size.rem(7.5) + t.size.pad)).max(1.0) as usize
}

pub fn draw<'a>(
    d: &mut DrawList,
    t: &Tokens,
    area: Rect,
    label: &str,
    items: impl Iterator<Item = (&'a str, bool)>,
    pointer: (f32, f32),
) -> Vec<(usize, Rect)> {
    let previous = d.current_clip();
    let Some(clip) = super::clipped(area, previous) else {
        return Vec::new();
    };
    d.clip(Some(clip));
    d.rect(area.x, area.y, area.w, area.h, t.color.panel());
    d.rect(area.x, area.y, area.w, t.size.edge, t.color.line);
    let pad = t.size.pad;
    let x = area.x + pad;
    let y = area.y + pad;
    let row = t.size.tree_row;
    d.sans(x, y, t.size.font, label, t.color.muted);

    let slots = visible(t, area) as f32;
    let step = ((area.w - pad) / slots).min(t.size.rem(12.0));
    let hits = items
        .enumerate()
        .filter_map(|(i, (text, selected))| {
            let x = x + i as f32 * step;
            let y = y + row;
            let text = fit_sans(d, t.size.font, text, step - 4.0 * pad);
            let rect = Rect {
                x,
                y,
                w: d.sans_width(t.size.font, &text) + 3.0 * pad,
                h: row,
            };
            let state = if selected {
                "on"
            } else if rect.has(pointer.0, pointer.1) {
                "hover"
            } else {
                "rest"
            };
            super::clipped(
                button(d, t, (x, y, row), &text, "button_plain", state),
                Some(clip),
            )
            .map(|r| (i, r))
        })
        .collect();
    d.clip(previous);
    hits
}
