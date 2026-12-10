//! The Inspector beside a canvas (MASTERS.md rule 12, U18): once a press lands on the Canvas float it follows the
//! canvas's selection and repeats nothing the canvas says. A prompt spore: this use's values of the master's names it
//! reads, a line for each shot, and in words what keeps it from running. A version: its result, what made it, and
//! Open in Scene for a scene. Nothing selected: nothing, or the review of a newer version of its master while one is open. A press in the tree, on the timeline or the stage gives the
//! Inspector back. The host's [`CanvasCore`] (deck-spores) reads and writes; a value goes through the chapter-draft save.
use super::inspector::{line, InspectorAnswer, InspectorPress};
use super::review::ReviewSection;
use super::{CanvasSlot, Story};
use deck_kit::base::draw::{DrawList, Rect};
use deck_kit::base::text::Field;
use deck_kit::base::tokens::Tokens;
use deck_kit::editor::controls;
use serde_json::Value;

/// One line of an own value: the part it is for (a shot's id, `None` for the whole output), the value this use
/// holds, and whether a run misses it.
#[derive(Clone, Debug, PartialEq)]
pub struct OwnLine {
    pub part: Option<String>,
    pub value: Option<String>,
    pub missing: bool,
}

/// One of the master's names the spore's text reads, with a line for each part.
#[derive(Clone, Debug, PartialEq)]
pub struct OwnName {
    pub name: String,
    pub lines: Vec<OwnLine>,
    /// the slot gives the value: its lines are read, not typed
    pub given: bool,
}

/// A prompt spore beside the canvas: its label, its names' lines, and the core's words for each problem.
#[derive(Clone, Debug, PartialEq)]
pub struct SporeValues {
    pub spore: String,
    pub label: String,
    pub names: Vec<OwnName>,
    pub problems: Vec<String>,
    /// a condition's verdict over the parts a run reads: "holds", "does not hold"; none for a prompt
    pub verdict: Option<String>,
}

/// A version beside the canvas: what its card is called, its result and how it came about as (label, value)
/// rows, and the scene it opens in the Scene workspace when its result is one.
#[derive(Clone, Debug, PartialEq)]
pub struct VersionView {
    pub key: String,
    pub label: String,
    pub rows: Vec<(String, String)>,
    pub open: Option<String>,
}

/// What the core reads for one selected thing on the canvas.
#[derive(Clone, Debug, PartialEq)]
pub enum Beside {
    Values(SporeValues),
    Version(VersionView),
}

/// The host's read of the selected id on the slot's canvas: (chapter draft, chapter address, slot, id).
pub type BesideLookup = fn(&Value, &str, &CanvasSlot, &str) -> Result<Option<Beside>, String>;
/// The host's write of one own value on the slot's use: (chapter draft, slot, name, part, text); `None` takes it back.
pub type OwnWrite = fn(&mut Value, &CanvasSlot, &str, Option<&str>, Option<&str>) -> Result<bool, String>;

/// The host's write of a condition's expression on the slot's canvas: (chapter draft, chapter address, slot, spore, text).
pub type TextWrite = fn(&mut Value, &str, &CanvasSlot, &str, &str) -> Result<bool, String>;

/// The core's reads and writes the Inspector beside a canvas needs, supplied by the host (no UI → spores cycle).
#[derive(Clone, Copy)]
pub struct CanvasCore {
    pub beside: BesideLookup,
    pub own: OwnWrite,
    pub text: TextWrite,
}

/// The line being typed: which use, name and part, and the field.
pub(super) struct OwnEdit {
    slot: CanvasSlot,
    name: String,
    part: Option<String>,
    field: Field,
}

/// A condition's expression being typed on its card: which spore, and the field.
pub(super) struct ExprEdit {
    slot: CanvasSlot,
    spore: String,
    field: Field,
}

/// The Inspector's read model beside a canvas, also what the tests see.
#[derive(Clone, Debug, PartialEq)]
pub struct BesideView {
    /// what the selection shows; `None` = nothing (nothing selected, several things, or a spore without values)
    pub shown: Option<Beside>,
    /// why the core could not read the canvas
    pub error: Option<String>,
    /// the line being typed
    pub typing: Option<Typing>,
    /// the open review of the slot's master, while nothing is selected
    pub review: Option<ReviewSection>,
}

/// The line being typed beside the canvas: its name and part, its text, cursor and selection.
#[derive(Clone, Debug, PartialEq)]
pub struct Typing {
    pub name: String,
    pub part: Option<String>,
    pub text: String,
    pub cursor: usize,
    pub selection: Option<(usize, usize)>,
}

impl BesideView {
    /// how many tree rows it wants, problems one each (their wrapping is counted by the panel)
    pub(super) fn rows(&self) -> usize {
        let shown = match &self.shown {
            None => 0,
            // the section's head is higher than a row: one spare
            Some(Beside::Values(values)) => {
                2 + values.names.iter().map(|name| 1 + name.lines.len()).sum::<usize>() + values.problems.len()
            }
            Some(Beside::Version(version)) => 2 + version.rows.len() + usize::from(version.open.is_some()),
        };
        shown + usize::from(self.error.is_some()) + self.review.as_ref().map_or(0, ReviewSection::rows)
    }

    /// the problems' or the review's words, one per line, for the panel's wrapping
    pub(super) fn words(&self) -> Option<String> {
        match &self.shown {
            Some(Beside::Values(values)) if !values.problems.is_empty() => Some(values.problems.join("\n")),
            _ => self.review.as_ref().and_then(ReviewSection::words),
        }
    }
}

impl Story {
    /// The host's core for the Inspector beside a canvas (the native editor's deck-spores).
    pub fn with_canvas_core(mut self, core: CanvasCore) -> Self {
        self.canvas_core = Some(core);
        self
    }

    /// A press landed on the Canvas float, or its selection moved: the Inspector follows the canvas's selection.
    /// One selected thing is shown; none or several show nothing. A changed selection lets go of the line typed.
    pub fn canvas_selected(&mut self, selected: &[String]) {
        if self.canvas_slot.is_none() {
            return;
        }
        let one = match selected {
            [id] => Some(id.clone()),
            _ => None,
        };
        if self.canvas_pick.as_ref() != Some(&one) {
            self.own_edit = None;
            self.expr_edit = None;
        }
        self.canvas_pick = Some(one);
    }

    /// whether the Inspector follows the canvas's selection
    pub fn follows_canvas(&self) -> bool {
        self.canvas_pick.is_some() && self.canvas_slot.is_some()
    }

    /// A press went to the tree, the timeline or the stage: the Inspector shows their selection again.
    pub fn leave_canvas_selection(&mut self) {
        self.canvas_pick = None;
        self.own_edit = None;
        self.expr_edit = None;
    }

    /// A double press on a condition's expression: it is typed in place, the caret at its end. `text` is what the
    /// canvas holds now.
    pub fn begin_expression(&mut self, spore: &str, text: &str) {
        let Some(slot) = self.canvas_slot.clone() else { return };
        self.blur_script_text();
        self.action_edit = None;
        self.own_edit = None;
        let mut field = Field::with(text);
        field.end(false);
        self.expr_edit = Some(ExprEdit { slot, spore: spore.into(), field });
    }

    /// The condition whose expression is being typed and the caret, a byte of its text.
    pub fn expression_typing(&self) -> Option<(&str, usize)> {
        let edit = self.expr_edit.as_ref().filter(|edit| self.canvas_slot.as_ref() == Some(&edit.slot))?;
        Some((edit.spore.as_str(), edit.field.cursor))
    }

    pub(super) fn expr_field(&self) -> Option<&Field> {
        self.expr_edit.as_ref().map(|edit| &edit.field)
    }

    /// The host's key on the expression being typed: a changed text is the canvas's at once, a wrong one too (its card
    /// says what is wrong); Enter ends the typing.
    pub(super) fn edit_expr_field(&mut self, edit: impl FnOnce(&mut Field)) -> InspectorAnswer {
        let Some(mut typing) = self.expr_edit.take() else { return InspectorAnswer::Ignored };
        if self.canvas_slot.as_ref() != Some(&typing.slot) {
            return InspectorAnswer::Ignored;
        }
        let before = typing.field.text.clone();
        edit(&mut typing.field);
        let done = typing.field.text.contains('\n');
        if done {
            let text = typing.field.text.replace('\n', "");
            typing.field = Field::with(&text);
        }
        if typing.field.text == before {
            if !done {
                self.expr_edit = Some(typing);
            }
            return InspectorAnswer::Ignored;
        }
        let (Some(core), Some(chapter)) = (self.canvas_core, self.chapter_key().map(|key| key.address())) else { return InspectorAnswer::Ignored };
        let (slot, spore, text) = (typing.slot.clone(), typing.spore.clone(), typing.field.text.clone());
        let mut why = None;
        let saved = self.edit_chapter("Edit the expression", |doc| match (core.text)(doc, &chapter, &slot, &spore, &text) {
            Ok(changed) => changed.then_some(()),
            Err(refused) => {
                why = Some(refused);
                None
            }
        });
        if let Some(why) = why {
            self.status = Some(why);
        }
        if saved && !done {
            self.expr_edit = Some(typing);
        }
        if saved {
            InspectorAnswer::Edited
        } else {
            InspectorAnswer::Ignored
        }
    }

    /// The Inspector beside the canvas; `None` while it shows the tree's or the timeline's selection.
    pub fn canvas_inspector(&self) -> Option<BesideView> {
        let slot = self.canvas_slot.as_ref()?;
        let pick = self.canvas_pick.as_ref()?;
        let typing = self.own_edit.as_ref().filter(|edit| &edit.slot == slot).map(|edit| Typing {
            name: edit.name.clone(),
            part: edit.part.clone(),
            text: edit.field.text.clone(),
            cursor: edit.field.cursor,
            selection: edit.field.selection(),
        });
        let (Some(id), Some(core), Some(doc), Some(chapter)) = (pick, self.canvas_core, self.canvas_doc(), self.chapter_key()) else {
            let review = self.canvas_review.clone().filter(|_| self.canvas_review_shown());
            return Some(BesideView { shown: None, error: None, typing: None, review });
        };
        match (core.beside)(doc, &chapter.address(), slot, id) {
            Ok(shown) => Some(BesideView { shown, error: None, typing, review: None }),
            Err(why) => Some(BesideView { shown: None, error: Some(why), typing: None, review: None }),
        }
    }

    /// the stored value of one line, as the Inspector reads it now
    fn own_value(&self, name: &str, part: Option<&str>) -> Option<Option<String>> {
        let Some(Beside::Values(values)) = self.canvas_inspector()?.shown else { return None };
        let lines = &values.names.iter().find(|n| n.name == name)?.lines;
        Some(lines.iter().find(|l| l.part.as_deref() == part)?.value.clone())
    }

    /// An Inspector press beside the canvas: a line focused or its cursor placed, a value taken back, a scene opened.
    pub(super) fn beside_press(&mut self, press: InspectorPress) -> InspectorAnswer {
        match press {
            InspectorPress::OwnCursor { name, part, at } => {
                if let Some(edit) = self.own_edit.as_mut().filter(|edit| edit.name == name && edit.part == part) {
                    if edit.field.text.is_char_boundary(at) {
                        edit.field.go(at, false);
                    }
                    return InspectorAnswer::Ignored;
                }
                let (Some(slot), Some(value)) = (self.canvas_slot.clone(), self.own_value(&name, part.as_deref())) else {
                    return InspectorAnswer::Ignored;
                };
                self.blur_script_text();
                self.action_edit = None;
                let mut field = Field::with(&value.unwrap_or_default());
                if field.text.is_char_boundary(at) {
                    field.go(at, false);
                }
                self.own_edit = Some(OwnEdit { slot, name, part, field });
                InspectorAnswer::Ignored
            }
            InspectorPress::OwnClear { name, part } => {
                self.own_edit = None;
                self.own_write("Take a value back", &name, part.as_deref(), None)
            }
            InspectorPress::OpenResult(address) => {
                self.open_request = Some(address.clone());
                InspectorAnswer::Open(address)
            }
            _ => InspectorAnswer::Ignored,
        }
    }

    /// One own value written through the host's core and the one chapter-draft save; a refusal lands in the status.
    fn own_write(&mut self, message: &'static str, name: &str, part: Option<&str>, text: Option<&str>) -> InspectorAnswer {
        let (Some(core), Some(slot)) = (self.canvas_core, self.canvas_slot.clone()) else { return InspectorAnswer::Ignored };
        let mut why = None;
        let saved = self.edit_chapter(message, |doc| match (core.own)(doc, &slot, name, part, text) {
            Ok(changed) => changed.then_some(()),
            Err(refused) => {
                why = Some(refused);
                None
            }
        });
        if saved {
            return InspectorAnswer::Edited;
        }
        if let Some(why) = why {
            self.status = Some(why);
        }
        InspectorAnswer::Ignored
    }

    pub(super) fn own_field(&self) -> Option<&Field> {
        self.own_edit.as_ref().map(|edit| &edit.field)
    }

    /// The host's key on the line being typed: a changed text is this use's value at once; Enter ends the typing.
    pub(super) fn edit_own_field(&mut self, edit: impl FnOnce(&mut Field)) -> InspectorAnswer {
        let Some(mut typing) = self.own_edit.take() else { return InspectorAnswer::Ignored };
        if self.canvas_slot.as_ref() != Some(&typing.slot) {
            return InspectorAnswer::Ignored;
        }
        let before = typing.field.text.clone();
        if self.own_value(&typing.name, typing.part.as_deref()).map(Option::unwrap_or_default).as_ref() != Some(&before) {
            self.status = Some("The value changed; select its line again".into());
            return InspectorAnswer::Ignored;
        }
        edit(&mut typing.field);
        let done = typing.field.text.contains('\n');
        if done {
            let text = typing.field.text.replace('\n', "");
            typing.field = Field::with(&text);
        }
        if typing.field.text == before {
            if !done {
                self.own_edit = Some(typing);
            }
            return InspectorAnswer::Ignored;
        }
        let text = typing.field.text.clone();
        let answer = self.own_write("Set a value of this use", &typing.name, typing.part.as_deref(), Some(&text));
        if answer == InspectorAnswer::Edited && !done {
            self.own_edit = Some(typing);
        }
        answer
    }
}

impl BesideView {
    /// The Inspector beside the canvas as U18 draws it; `hits` takes the pressable controls.
    pub(super) fn draw(&self, d: &mut DrawList, t: &Tokens, area: Rect, hits: &mut Vec<(Rect, InspectorPress)>) {
        let mut y = area.y;
        if let Some(why) = &self.error {
            line(d, t, Rect { y, ..area }, why, t.color.stop);
            y += t.size.tree_row;
        }
        if let Some(review) = &self.review {
            review.draw(d, t, area, &mut y, hits);
        }
        match &self.shown {
            None => {}
            Some(Beside::Values(values)) => self.draw_values(values, d, t, area, &mut y, hits),
            Some(Beside::Version(version)) => {
                y += controls::section(d, t, area.x, y, area.w, &version.label.to_uppercase(), true);
                for (label, value) in &version.rows {
                    let at = y + t.size.pad;
                    d.sans(area.x + t.size.pad, at, t.size.font, label, t.color.muted);
                    let x = area.x + t.size.rem(5.0);
                    let value = controls::fit_sans(d, t.size.font, value, area.x + area.w - x - t.size.pad);
                    d.sans(x, at, t.size.font, &value, t.color.text);
                    y += t.size.tree_row;
                }
                if let Some(scene) = &version.open {
                    let r = controls::pills(d, t, area.x, y + 2.0, t.size.row - 4.0, &["Open in Scene"], usize::MAX)[0];
                    hits.push((r, InspectorPress::OpenResult(scene.clone())));
                }
            }
        }
    }

    fn draw_values(&self, values: &SporeValues, d: &mut DrawList, t: &Tokens, area: Rect, y: &mut f32, hits: &mut Vec<(Rect, InspectorPress)>) {
        let head = *y;
        *y += controls::section(d, t, area.x, *y, area.w, &values.label.to_uppercase(), true);
        if let Some(verdict) = &values.verdict {
            let w = d.sans_width(t.size.small, verdict);
            d.sans(area.x + area.w - w - t.size.pad, head + t.size.pad, t.size.small, verdict, if verdict == "holds" { t.color.go } else { t.color.stop });
        }
        let gap = t.size.pad * 0.5;
        let part_w = t.size.rem(3.6);
        let clear_w = t.size.tree_row;
        for name in &values.names {
            let each = name.lines.iter().any(|l| l.part.is_some());
            let head = match (name.given, each) {
                (true, true) => format!("{}, from the slot, for each shot", name.name),
                (true, false) => format!("{}, from the slot", name.name),
                (false, true) => format!("{}, for each shot", name.name),
                (false, false) => name.name.clone(),
            };
            line(d, t, Rect { y: *y, ..area }, &head, t.color.muted);
            *y += t.size.tree_row;
            for own in &name.lines {
                let r = Rect { y: *y, h: t.size.tree_row, ..area };
                let mut x = area.x;
                if let Some(part) = &own.part {
                    let shown = controls::fit_sans(d, t.size.font, part, part_w - gap);
                    d.sans(x + t.size.pad, *y + (r.h - t.size.font * 1.25) * 0.5, t.size.font, &shown, t.color.muted);
                    x += part_w;
                }
                if name.given {
                    let shown = controls::fit_sans(d, t.size.font, own.value.as_deref().map_or("none".into(), |value| format!("\"{value}\"")).as_str(), area.x + area.w - x - 2.0 * t.size.pad);
                    d.sans(x + t.size.pad, *y + (r.h - t.size.font * 1.25) * 0.5, t.size.font, &shown, t.color.text);
                    *y += t.size.tree_row;
                    continue;
                }
                let typing = self.typing.as_ref().filter(|typing| typing.name == name.name && typing.part == own.part);
                let field = Rect { x, y: *y + 1.0, w: (area.x + area.w - x - clear_w - gap).max(0.0), h: r.h - 2.0 };
                let state = if typing.is_some() { "on" } else if own.missing { "error" } else { "rest" };
                controls::field_frame(d, t, field, state);
                let text = typing.map_or(own.value.as_deref().unwrap_or(""), |typing| typing.text.as_str());
                let room = field.w - 2.0 * t.size.pad;
                let shown = controls::fit_sans(d, t.size.font, text, room);
                let tx = field.x + t.size.pad;
                let ty = field.y + (field.h - t.size.font * 1.25) * 0.5;
                if let Some((start, end)) = typing.and_then(|typing| typing.selection) {
                    let (start, end) = (start.min(shown.len()), end.min(shown.len()));
                    if start < end && shown.is_char_boundary(start) && shown.is_char_boundary(end) {
                        let sx = tx + d.sans_width(t.size.font, &shown[..start]);
                        d.round_rect(sx, field.y, d.sans_width(t.size.font, &shown[start..end]), field.h, 0.0, t.color.within);
                    }
                }
                d.sans(tx, ty, t.size.font, &shown, t.color.text);
                if let Some(cursor) = typing.map(|typing| typing.cursor).filter(|c| shown.is_char_boundary(*c)) {
                    let cx = tx + d.sans_width(t.size.font, &shown[..cursor]);
                    d.sans(cx.min(field.x + field.w - t.size.pad), ty, t.size.font, "|", t.color.text);
                }
                let press = |at| InspectorPress::OwnCursor { name: name.name.clone(), part: own.part.clone(), at };
                let mut cx = field.x;
                for (byte, character) in shown.char_indices() {
                    let end = (tx + d.sans_width(t.size.font, &shown[..byte + character.len_utf8()])).min(field.x + field.w);
                    hits.push((Rect { x: cx, w: (end - cx).max(0.0), ..field }, press(byte)));
                    cx = end;
                }
                hits.push((Rect { x: cx, w: (field.x + field.w - cx).max(0.0), ..field }, press(shown.len())));
                if own.value.is_some() {
                    let at = Rect { x: area.x + area.w - clear_w, y: *y, w: clear_w, h: r.h };
                    controls::icon_button_in(d, t, at, "close", "rest");
                    hits.push((at, InspectorPress::OwnClear { name: name.name.clone(), part: own.part.clone() }));
                }
                *y += t.size.tree_row;
            }
        }
        let room = area.w - 2.0 * t.size.pad;
        for problem in &values.problems {
            for text in words(d, t.size.font, problem, room) {
                d.sans(area.x + t.size.pad, *y + t.size.pad, t.size.font, &text, t.color.stop);
                *y += t.size.tree_row;
            }
        }
    }
}

/// `text` wrapped at its spaces into lines no wider than `room` (a word wider than it stands alone)
pub fn words(d: &DrawList, px: f32, text: &str, room: f32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split(' ').filter(|w| !w.is_empty()) {
        match lines.last_mut() {
            Some(line) if d.sans_width(px, &format!("{line} {word}")) <= room => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.to_string()),
        }
    }
    lines
}
