use super::{clipped, CurveEdit, DrawList, Rect, Timeline, Tokens, Tool};
use crate::base::text::Field;
use crate::editor::controls::field;
use deck_core::units::{self, Unit};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Number {
    Bpm,
    Low,
    High,
    Tolerance,
    Width,
    Scale,
    Offset,
}

#[derive(Clone, Copy)]
pub(super) struct Parameters {
    low: f64,
    high: f64,
    tolerance: f64,
    width: f64,
    scale: f64,
    offset: f64,
}

impl Default for Parameters {
    fn default() -> Self {
        Self {
            low: 0.0,
            high: 1.0,
            tolerance: 0.05,
            width: 1.5,
            scale: 0.8,
            offset: 0.0,
        }
    }
}

impl Parameters {
    pub(super) fn edit(self, tool: Tool) -> CurveEdit {
        let Self {
            low,
            high,
            tolerance,
            width,
            scale,
            offset,
        } = self;
        match tool {
            Tool::Normalise => CurveEdit::Normalise { low, high },
            Tool::Reduce => CurveEdit::Reduce { tolerance },
            Tool::Smooth => CurveEdit::Smooth { width },
            Tool::Retime => CurveEdit::Retime { scale, offset },
        }
    }

    fn at(&mut self, number: Number) -> Option<&mut f64> {
        Some(match number {
            Number::Bpm => return None,
            Number::Low => &mut self.low,
            Number::High => &mut self.high,
            Number::Tolerance => &mut self.tolerance,
            Number::Width => &mut self.width,
            Number::Scale => &mut self.scale,
            Number::Offset => &mut self.offset,
        })
    }
}

impl Number {
    pub(super) fn for_tool(tool: Tool) -> &'static [Self] {
        match tool {
            Tool::Normalise => &[Self::Low, Self::High],
            Tool::Reduce => &[Self::Tolerance],
            Tool::Smooth => &[Self::Width],
            Tool::Retime => &[Self::Scale, Self::Offset],
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Bpm => Unit::Bpm.word(),
            Self::Low => "Low",
            Self::High => "High",
            Self::Tolerance => "Tolerance",
            Self::Width => "Width",
            Self::Scale => "Scale",
            Self::Offset => "Offset",
        }
    }

    fn unit(self, line: &Timeline) -> Option<Unit> {
        match self {
            Self::Bpm => Some(Unit::Bpm),
            Self::Scale => Some(Unit::Times),
            Self::Width | Self::Offset => line
                .curve_selection()
                .map(|row| row.curve().time_base().unit()),
            Self::Low | Self::High | Self::Tolerance => {
                line.curve_selection().and_then(|row| row.value_unit())
            }
        }
    }

    fn enabled(self, line: &Timeline) -> bool {
        if self == Self::Bpm {
            line.ruler.editable()
        } else {
            line.graph_open
                && line
                    .head
                    .tool
                    .is_some_and(|tool| Self::for_tool(tool).contains(&self))
        }
    }
}

pub(super) struct NumberEdit {
    number: Number,
    field: Field,
}

impl Timeline {
    fn number_value(&self, number: Number) -> f64 {
        let mut params = self.head.params;
        params.at(number).map_or_else(|| self.bpm(), |value| *value)
    }

    pub(super) fn begin_number(&mut self, number: Number) {
        if number.enabled(self) {
            let mut field = Field::with(&self.number_value(number).to_string());
            field.select_all();
            self.head.edit = Some(NumberEdit { number, field });
            self.head.error = None;
        }
    }

    /// Returns whether a number field is taking keyboard input.
    pub fn typing(&self) -> bool {
        self.head.edit.is_some()
    }

    pub(in crate::editor::timeline) fn finish_number(&mut self) -> bool {
        let Some(NumberEdit { number, field }) = self.head.edit.take() else {
            return true;
        };
        if !number.enabled(self) {
            return false;
        }
        let value = field
            .text
            .trim()
            .replace('−', "-")
            .replace(',', ".")
            .parse::<f64>()
            .ok();
        let value = value.filter(|v| v.is_finite() && (number != Number::Bpm || *v > 0.0));
        let Some(value) = value else {
            self.head.error = Some(format!("Enter a number for {}", number.label()));
            return false;
        };
        if let Some(param) = self.head.params.at(number) {
            *param = value;
        } else {
            self.set_bpm(value);
        }
        self.head.error = None;
        true
    }

    pub(in crate::editor::timeline) fn number_key(
        &mut self,
        key: &str,
        shift: bool,
        command: bool,
    ) -> bool {
        let Some(edit) = self.head.edit.as_mut() else {
            return false;
        };
        if command {
            if key.eq_ignore_ascii_case("a") {
                edit.field.select_all();
                return true;
            }
            return false;
        }
        match key {
            "Enter" => {
                self.finish_number();
            }
            "Escape" => {
                self.head.edit = None;
                self.head.error = None;
            }
            "Backspace" => edit.field.backspace(),
            "Delete" => edit.field.delete(),
            "ArrowLeft" => edit.field.left(false, shift),
            "ArrowRight" => edit.field.right(false, shift),
            "Home" => edit.field.home(shift),
            "End" => edit.field.end(shift),
            s if s.len() <= 1 || s == "−" => {
                if s.contains(|c: char| {
                    c.is_ascii_digit() || matches!(c, '-' | '−' | '+' | '.' | ',' | 'e' | 'E')
                }) {
                    edit.field.insert(s);
                }
            }
            _ => return false,
        }
        true
    }

    pub(super) fn draw_number(
        &self,
        d: &mut DrawList,
        t: &Tokens,
        r: Rect,
        number: Number,
        enabled: bool,
    ) {
        if let Some(edit) = self
            .head
            .edit
            .as_ref()
            .filter(|edit| edit.number == number && enabled)
        {
            field(d, t, r, "", ("field", "on"), false);
            let f = &edit.field;
            let prev = d.current_clip();
            let inner = Rect {
                x: r.x + t.size.pad,
                w: r.w - 2.0 * t.size.pad,
                ..r
            };
            let Some(inner_clip) = clipped(inner, prev) else {
                return;
            };
            let px = t.size.font;
            let cursor = d.sans_width(px, &f.text[..f.cursor]);
            let x = inner.x - (cursor + t.size.edge - inner.w).max(0.0);
            let y = r.y + (r.h - px * 1.25) * 0.5;
            d.clip(Some(inner_clip));
            if let Some((a, b)) = f.selection() {
                let left = d.sans_width(px, &f.text[..a]);
                let right = d.sans_width(px, &f.text[..b]);
                d.rect(x + left, y, right - left, px * 1.25, t.color.selected);
            }
            d.sans(x, y, px, &f.text, t.color.text);
            d.rect(x + cursor, y, t.size.edge, px * 1.25, t.color.text);
            d.clip(prev);
            return;
        }
        let state = if !enabled {
            "disabled"
        } else if r.has(self.head.pointer().0, self.head.pointer().1) {
            "hover"
        } else {
            "rest"
        };
        let unit = number.unit(self);
        let value = self.number_value(number);
        let text = if number == Number::Bpm {
            if self.ruler.tempo_known() {
                units::show(value, Unit::Bpm)
            } else {
                format!("– {}", number.label())
            }
        } else if let Some(unit) = unit {
            format!("{} {value} {}", number.label(), unit.word())
        } else {
            format!("{} {value}", number.label())
        };
        field(d, t, r, &text, ("field", state), false);
    }
}
