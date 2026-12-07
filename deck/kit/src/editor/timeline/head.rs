use super::{clipped, CurveEdit, DrawList, MarkChoice, Rect, RulerMode, Timeline, Tokens};
use crate::editor::controls::{button, button_width, fit_sans, pill_tabs};
use deck_core::curve::Mode;
use std::cell::{Cell, RefCell};

mod number;
use number::{Number, NumberEdit, Parameters};

#[cfg(test)]
mod tests;

const RULERS: [RulerMode; 3] = [RulerMode::Time, RulerMode::Beats, RulerMode::Both];
const AWAY: (f32, f32) = (f32::NEG_INFINITY, f32::NEG_INFINITY);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tool {
    Normalise,
    Reduce,
    Smooth,
    Retime,
}

impl Tool {
    const ALL: [Self; 4] = [Self::Normalise, Self::Reduce, Self::Smooth, Self::Retime];

    fn name(self) -> &'static str {
        match self {
            Self::Normalise => "Normalise",
            Self::Reduce => "Reduce",
            Self::Smooth => "Smooth",
            Self::Retime => "Retime",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Action {
    Ruler(RulerMode),
    Tap,
    Mode(Mode),
    Tool(Tool),
    Number(Number),
    Apply,
    Mark(MarkChoice),
    Layer(usize),
}

#[derive(Default)]
pub(super) struct Head {
    pub(super) layers: (Vec<String>, usize),
    tool: Option<Tool>,
    params: Parameters,
    edit: Option<NumberEdit>,
    error: Option<String>,
    pointer: Option<(f32, f32)>,
    hits: RefCell<Vec<(Rect, Action)>>,
    pub(super) graph_button: Cell<Option<Rect>>,
}

impl Head {
    pub(super) fn height(&self, t: &Tokens, graph: bool) -> f32 {
        let rows =
            1 + if graph {
                2 + usize::from(self.tool.is_some())
            } else {
                0
            } + usize::from(self.error.is_some());
        rows as f32 * (t.size.row + t.size.pad)
    }

    pub(super) fn clear_hits(&self) {
        self.hits.borrow_mut().clear();
        self.graph_button.set(None);
    }

    pub(super) fn clear_curve(&mut self) {
        self.tool = None;
        self.params = Parameters::default();
        self.error = None;
    }

    pub(super) fn hover(&mut self, area: Rect, at: Option<(f32, f32)>) -> bool {
        let hits = self.hits.borrow();
        let control_at = |(x, y): (f32, f32)| {
            hits.iter()
                .map(|&(rect, _)| rect)
                .chain(self.graph_button.get())
                .find(|r| r.has(x, y))
        };
        let next = at.filter(|&(x, y)| area.has(x, y));
        let changed = next.and_then(control_at) != self.pointer.and_then(control_at);
        self.pointer = next;
        changed
    }

    pub(super) fn pointer(&self) -> (f32, f32) {
        self.pointer.unwrap_or(AWAY)
    }

    pub(super) fn mark_hit(&self, bounds: Rect, rect: Rect, choice: MarkChoice) {
        self.hit(bounds, rect, Action::Mark(choice));
    }

    fn hit(&self, bounds: Rect, rect: Rect, action: Action) {
        if let Some(rect) = clipped(rect, Some(bounds)) {
            self.hits.borrow_mut().push((rect, action));
        }
    }
}

impl Timeline {
    /// Bounds of visible controls for a host replay of ordinary input.
    pub fn control_rects(&self) -> Vec<(String, Rect)> {
        let mut controls: Vec<_> = self.head.hits.borrow().iter().map(|(r, action)| {
            let name = match action {
                Action::Ruler(mode) => format!("{mode:?}"),
                Action::Tap => "Tap".into(),
                Action::Mode(mode) => format!("{mode:?}"),
                Action::Tool(tool) => tool.name().into(),
                Action::Number(number) => format!("{number:?}"),
                Action::Apply => "Apply".into(),
                Action::Layer(i) => format!("Layer {i}"),
                Action::Mark(choice) => if choice.take { "Take the base's" } else { "Keep mine" }.into(),
            };
            (name, *r)
        }).collect();
        if let Some(r) = self.head.graph_button.get() {
            controls.push((if self.graph_open { "Keys" } else { "Curve" }.into(), r));
        }
        controls
    }

    pub(super) fn draw_head(&self, d: &mut DrawList, t: &Tokens, area: Rect, outer: Rect) {
        let height = self.head.height(t, self.graph_open);
        let Some(bounds) = clipped(Rect { h: height, ..area }, Some(outer)) else {
            return;
        };
        let h = t.size.row;
        let row = h + t.size.pad;
        let x = area.x + t.size.pad;
        let mut y = area.y + t.size.pad * 0.5;
        let pointer = self.head.pointer();

        d.clip(Some(bounds));
        d.rect(area.x, area.y, area.w, height, t.color.surface_head);
        let (names, modes): (&[_], &[_]) = if self.ruler.tempo_known() {
            (&["Time", "Beats", "Both"], &RULERS)
        } else {
            (&["Time"], &RULERS[..1])
        };
        let selected = modes
            .iter()
            .position(|&mode| mode == self.ruler_mode())
            .unwrap_or(0);
        let tabs = pill_tabs(d, t, (x, y, h), names, selected, pointer);
        for (&mode, &rect) in modes.iter().zip(&tabs) {
            self.head.hit(bounds, rect, Action::Ruler(mode));
        }
        let last = tabs[tabs.len() - 1];
        let field = Rect {
            x: last.x + last.w + t.size.pad,
            y,
            w: t.size.rem(7.5),
            h,
        };
        let editable = self.ruler.editable();
        self.draw_number(d, t, field, Number::Bpm, editable);
        let tap = head_button(
            d,
            t,
            (field.x + field.w + t.size.pad, y, h),
            "Tap tempo",
            editable,
            pointer,
        );
        if editable {
            self.head.hit(bounds, field, Action::Number(Number::Bpm));
            self.head.hit(bounds, tap, Action::Tap);
        }
        let (names, on) = &self.head.layers;
        if names.len() > 1 {
            let names: Vec<_> = names.iter().map(String::as_str).collect();
            let tabs = pill_tabs(d, t, (tap.x + tap.w + 2.0 * t.size.pad, y, h), &names, *on, pointer);
            for (i, rect) in tabs.into_iter().enumerate() {
                self.head.hit(bounds, rect, Action::Layer(i));
            }
        }
        y += row;

        if let Some(curve) = self.curve_selection() {
            let count = curve.picked().len();
            let picked = count > 0;
            let selected =
                common_mode(curve).and_then(|mode| Mode::ALL.iter().position(|&item| item == mode));
            let (on, over) = (
                selected.unwrap_or(usize::MAX),
                if picked { pointer } else { AWAY },
            );
            let tabs = pill_tabs(d, t, (x, y, h), &Mode::ALL.map(mode_name), on, over);
            if picked {
                for (mode, rect) in Mode::ALL.into_iter().zip(tabs.iter().copied()) {
                    self.head.hit(bounds, rect, Action::Mode(mode));
                }
            }
            let last = tabs[tabs.len() - 1];
            d.sans(
                last.x + last.w + t.size.pad * 2.0,
                y + (h - t.size.small) * 0.5,
                t.size.small,
                &match curve.standing() {
                    Some(standing) => format!("{count} picked, {standing}"),
                    None => format!("{count} picked"),
                },
                t.color.muted,
            );
            y += row;

            let selected = Tool::ALL
                .iter()
                .position(|&tool| Some(tool) == self.head.tool);
            let tabs = pill_tabs(
                d,
                t,
                (x, y, h),
                &Tool::ALL.map(Tool::name),
                selected.unwrap_or(usize::MAX),
                pointer,
            );
            for (tool, rect) in Tool::ALL.into_iter().zip(tabs) {
                self.head.hit(bounds, rect, Action::Tool(tool));
            }
            y += row;

            if let Some(tool) = self.head.tool {
                let mut next = x;
                for &number in Number::for_tool(tool) {
                    let field = Rect {
                        x: next,
                        y,
                        w: t.size.rem(10.0),
                        h,
                    };
                    self.draw_number(d, t, field, number, true);
                    self.head.hit(bounds, field, Action::Number(number));
                    next += field.w + t.size.pad;
                }
                let rect = head_button(d, t, (next, y, h), "Apply", picked, pointer);
                if picked {
                    self.head.hit(bounds, rect, Action::Apply);
                }
                y += row;
            }
        }
        if let Some(error) = &self.head.error {
            let error = fit_sans(d, t.size.small, error, area.w - 2.0 * t.size.pad);
            d.sans(
                x,
                y + (h - t.size.small) * 0.5,
                t.size.small,
                &error,
                t.color.danger,
            );
        }
        d.rect(
            area.x,
            area.y + height - t.size.edge,
            area.w,
            t.size.edge,
            t.color.line,
        );
        d.clip(Some(outer));
    }

    pub(super) fn head_press(&mut self, at: (f32, f32), now: u64) -> bool {
        let valid = self.finish_number();
        let action = self
            .head
            .hits
            .borrow()
            .iter()
            .find_map(|&(rect, action)| rect.has(at.0, at.1).then_some(action));
        match action {
            Some(Action::Ruler(mode)) => self.set_ruler_mode(mode),
            Some(Action::Tap) => self.tap_tempo(now),
            Some(Action::Mode(mode)) => {
                self.head.error = self.edit_curve(CurveEdit::Mode(mode)).err()
            }
            Some(Action::Tool(tool)) if self.graph_open => {
                self.head.tool = (self.head.tool != Some(tool)).then_some(tool);
                self.head.error = None;
            }
            Some(Action::Number(number)) => self.begin_number(number),
            Some(Action::Apply) => {
                if let Some(tool) = self.head.tool.filter(|_| valid) {
                    self.head.error = self.edit_curve(self.head.params.edit(tool)).err();
                }
            }
            Some(Action::Layer(i)) => self.layer_choice = Some(i),
            Some(Action::Mark(choice)) => self.mark_choice = Some(choice),
            _ => return false,
        }
        true
    }
}

pub(super) fn head_button(
    d: &mut DrawList,
    t: &Tokens,
    (x, y, h): (f32, f32, f32),
    label: &str,
    enabled: bool,
    at: (f32, f32),
) -> Rect {
    let rect = Rect {
        x,
        y,
        h,
        w: button_width(d, t, label),
    };
    let state = if !enabled {
        "disabled"
    } else if rect.has(at.0, at.1) {
        "hover"
    } else {
        "rest"
    };
    button(d, t, (x, y, h), label, "button_plain", state)
}

fn mode_name(mode: Mode) -> &'static str {
    match mode {
        Mode::Step => "Step",
        Mode::Linear => "Linear",
        Mode::Bezier => "Bezier",
        Mode::Ease => "Ease",
    }
}

fn common_mode(row: &super::KeyRow) -> Option<Mode> {
    let mut keys = row.picked().iter().filter_map(|&id| row.curve().key(id));
    let mode = keys.next()?.mode;
    keys.all(|key| key.mode == mode).then_some(mode)
}
