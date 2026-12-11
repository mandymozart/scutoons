//! A typeahead (#455; owner 2026-11-09: "The type head should be a UI component we can reuse"): a text field over a list,
//! narrowed as you type, chosen by arrows and enter or the mouse. It knows nothing of what it lists: a caller gives items
//! with an id and gets the id back, and can ask which ids the filter still shows (the stage highlights only those). A caller
//! whose list has its own rule of what a query finds (the address book's, deck-space `rig/book.rs`, #477) hands that rule in
//! (`found_by`), and the typeahead only shows what it answers. A note (`with_note`) is one muted line under the field:
//! why the list is empty or not fresh, said where the list would be.
use crate::base::text::Field;
use crate::base::signal::{Signal, SignalTable};
use crate::base::tokens::Tokens;
use crate::base::draw::DrawList;
use super::controls::Rect;

/// The ellipsis that opens a contextual typeahead in a row or header.
pub fn trigger(d: &mut DrawList, t: &Tokens, at: Rect, pointer: (f32, f32)) {
    let hot = at.has(pointer.0, pointer.1);
    if hot {
        d.round_rect(at.x, at.y, at.w, at.h, t.size.radius, t.color.hover);
    }
    let radius = at.w.min(at.h) * 0.085;
    for offset in [-3.0, 0.0, 3.0] {
        d.disc(at.x + at.w * 0.5 + offset * radius, at.y + at.h * 0.5, radius, if hot { t.color.text } else { t.color.muted });
    }
}

const WIDTH: f32 = 380.0;
const ROWS: usize = 10;

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub id: usize,
    pub label: String,
    pub detail: String,
}

/// a caller's rule: the ids a query finds, in its order
type Find = Box<dyn Fn(&str) -> Vec<usize>>;

pub struct Typeahead {
    disabled: Vec<usize>,
    /// drawn muted like a disabled row, but still chosen: the caller answers it (a refusal says why)
    dim: Vec<usize>,
    items: Vec<Item>,
    field: Field,
    /// indices into `items`, what the filter leaves
    shown: Vec<usize>,
    /// the highlighted row, an index into `shown`
    at: usize,
    /// where it opened
    pub x: f32,
    pub y: f32,
    /// this frame's rows: (top, item index)
    rows: Vec<(f32, usize)>,
    frame: (f32, f32, f32),
    /// the caller's rule: the ids a query finds, in its order; none = every word in the label or the detail
    find: Option<Find>,
    /// one muted line under the field (why the list is empty or not fresh)
    note: Option<String>,
    /// a row id whose detail starts with this type's pin
    pins: Vec<(usize, Signal)>,
}

/// every word of `query` somewhere in the item, whatever the case
fn matches(item: &Item, query: &str) -> bool {
    let hay = format!("{} {}", item.label, item.detail).to_lowercase();
    query.to_lowercase().split_whitespace().all(|w| hay.contains(w))
}

impl Typeahead {
    pub fn new(items: Vec<Item>, x: f32, y: f32) -> Typeahead {
        let mut t = Typeahead { disabled: Vec::new(), dim: Vec::new(), items, field: Field::with(""), shown: Vec::new(), at: 0, x, y, rows: Vec::new(), frame: (0.0, 0.0, 0.0), find: None, note: None, pins: Vec::new() };
        t.field.focused = true;
        t.narrow();
        t
    }

    /// a list whose rule of what a query finds is the caller's: `find` gives the ids, in the order they are shown
    pub fn found_by(items: Vec<Item>, x: f32, y: f32, find: impl Fn(&str) -> Vec<usize> + 'static) -> Typeahead {
        let mut t = Typeahead::new(items, x, y);
        t.find = Some(Box::new(find));
        t.narrow();
        t
    }

    /// a muted line under the field; an empty text is none
    pub fn with_note(mut self, note: String) -> Typeahead {
        self.note = Some(note).filter(|n| !n.trim().is_empty());
        self
    }

    pub fn with_disabled(mut self, ids: Vec<usize>) -> Self {
        self.disabled = ids;
        self.narrow();
        self
    }

    pub fn with_dim(mut self, ids: Vec<usize>) -> Self {
        self.dim = ids;
        self
    }

    /// rows whose detail is a wire type: the type's pin is drawn before its word
    pub fn with_pins(mut self, pins: Vec<(usize, Signal)>) -> Self {
        self.pins = pins;
        self
    }

    /// what is typed already, the list narrowed to it
    pub fn with_query(mut self, query: &str) -> Self {
        self.field.insert(query);
        self.narrow();
        self
    }

    pub fn enabled(&self, id: usize) -> bool {
        !self.disabled.contains(&id)
    }

    /// what is typed
    pub fn query(&self) -> &str {
        &self.field.text
    }

    pub fn note(&self) -> Option<&str> {
        self.note.as_deref()
    }

    fn narrow(&mut self) {
        let query = self.field.text.clone();
        self.shown = match &self.find {
            Some(find) => find(&query).into_iter().filter_map(|id| self.items.iter().position(|it| it.id == id)).collect(),
            None => (0..self.items.len()).filter(|&i| matches(&self.items[i], &query)).collect(),
        };
        self.at = self.at.min(self.shown.len().saturating_sub(1));
        if self.chosen().is_none() {
            if let Some(at) = self.shown.iter().position(|&i| self.enabled(self.items[i].id)) { self.at = at; }
        }
    }

    pub fn insert(&mut self, text: &str) {
        self.field.insert(text);
        self.narrow();
    }

    pub fn backspace(&mut self) {
        self.field.backspace();
        self.narrow();
    }

    pub fn delete(&mut self) {
        self.field.delete();
        self.narrow();
    }

    pub fn left(&mut self) {
        self.field.left(false, false);
    }

    pub fn right(&mut self) {
        self.field.right(false, false);
    }

    /// the highlight one row up or down, round the ends, over the disabled rows (a header is no place to stand)
    pub fn step(&mut self, by: i32) {
        let n = self.shown.len() as i32;
        for _ in 0..n {
            self.at = (self.at as i32 + by.signum()).rem_euclid(n) as usize;
            if self.shown.get(self.at).is_some_and(|&i| self.enabled(self.items[i].id)) {
                break;
            }
        }
    }

    /// the highlighted item's id
    pub fn chosen(&self) -> Option<usize> {
        self.shown.get(self.at).map(|&i| self.items[i].id).filter(|id| self.enabled(*id))
    }

    /// does the filter still show this id
    pub fn shows(&self, id: usize) -> bool {
        self.shown.iter().any(|&i| self.items[i].id == id)
    }

    /// the pointer over a row highlights it
    pub fn hover(&mut self, x: f32, y: f32) {
        if let Some(i) = self.row_at(x, y) {
            if let Some(at) = self.shown.iter().position(|&s| s == i) {
                self.at = at;
            }
        }
    }

    fn row_at(&self, x: f32, y: f32) -> Option<usize> {
        let (fx, _, h) = self.frame;
        if x < fx || x > fx + WIDTH {
            return None;
        }
        self.rows.iter().find(|(top, _)| y >= *top && y < *top + h).map(|&(_, i)| i)
    }

    /// The row under the pointer, including a disabled row that keeps the menu open.
    pub fn row_id_at(&self, x: f32, y: f32) -> Option<usize> {
        self.row_at(x, y).map(|i| self.items[i].id)
    }

    pub fn id_at(&self, x: f32, y: f32) -> Option<usize> {
        self.row_id_at(x, y).filter(|id| self.enabled(*id))
    }

    /// draw it, kept inside `limit` (the window, in logical pixels)
    pub fn draw(&mut self, ui: &mut DrawList, t: &Tokens, limit: (f32, f32)) {
        let (font, row, pad) = (t.size.font, t.size.row, t.size.pad);
        let visible = self.shown.len().min(ROWS);
        let lead = usize::from(self.note.is_some());
        let height = row * ((visible.max(1 - lead) + lead) as f32 + 1.0) + 4.0;
        let x = self.x.min(limit.0 - WIDTH - 8.0).max(8.0);
        let y = self.y.min(limit.1 - height - 8.0).max(t.size.top + 4.0);
        self.frame = (x, y, row);
        let halo = super::controls::popover(ui, t, super::controls::Rect { x, y, w: WIDTH, h: height }, t.size.radius);
        ui.round_rect(x, y, WIDTH, row, t.size.radius, t.color.control);
        let text_y = (row - font * 1.25) * 0.5;
        let adv = ui.advance(font);
        if self.field.text.is_empty() {
            ui.text(x + pad, y + text_y, font, "type to find", t.color.muted);
        } else {
            let (shown, _) = self.field.shown();
            ui.text(x + pad, y + text_y, font, &shown, t.color.text);
        }
        let (_, column) = self.field.shown();
        ui.rect(x + pad + column as f32 * adv, y + 4.0, 1.5, row - 8.0, t.color.text);
        self.rows.clear();
        let first = self.at.saturating_sub(ROWS - 1);
        if let Some(note) = &self.note {
            let room = ((WIDTH - 2.0 * pad) / adv).max(0.0) as usize;
            ui.text(x + pad, y + row + text_y, font, &super::controls::fit(note, room), t.color.muted);
        } else if self.shown.is_empty() {
            ui.text(x + pad, y + row + text_y, font, "nothing fits", t.color.muted);
        }
        for (slot, &i) in self.shown.iter().skip(first).take(ROWS).enumerate() {
            let top = y + row * ((slot + lead) as f32 + 1.0) + 2.0;
            if first + slot == self.at {
                ui.round_rect(x + 2.0, top, WIDTH - 4.0, row, t.size.radius, t.color.selected);
            }
            let item = &self.items[i];
            let color = if self.disabled.contains(&item.id) || self.dim.contains(&item.id) { t.color.muted } else { t.color.text };
            let label = ui.text(x + pad, top + text_y, font, &item.label, color);
            // the detail right-aligned in the room the label leaves, its pin before the type's word where it carries one
            let pin = self.pins.iter().find(|(id, _)| *id == item.id).map(|(_, signal)| *signal);
            let pin_room = pin.map_or(0.0, |_| font * 0.95);
            let room = ((WIDTH - 3.0 * pad - label - pin_room) / adv).max(0.0) as usize;
            let detail = super::controls::fit(&item.detail, room);
            let w = adv * detail.chars().count() as f32;
            let detail_x = x + WIDTH - pad - w;
            if let Some(signal) = pin {
                let r = font * 0.32;
                ui.pin((detail_x - pin_room * 0.55, top + row * 0.5), r, (signal.shape(), (1.0, 0.0)), t.color.signals.of(signal), t.color.surface);
            }
            ui.text(detail_x, top + text_y, font, &detail, t.color.muted);
            self.rows.push((top, i));
        }
        ui.restore_halo(halo);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list() -> Typeahead {
        let item = |id: usize, label: &str, detail: &str| Item { id, label: label.into(), detail: detail.into() };
        Typeahead::new(vec![item(4, "voice:voice.cv", "in audio"), item(7, "drone:mix.in3", "in audio"), item(9, "drone:drone.gain", "in control")], 0.0, 0.0)
    }

    #[test]
    fn it_narrows_as_you_type_and_gives_the_id_back() {
        let mut t = list();
        assert_eq!(t.chosen(), Some(4));
        t.insert("mix");
        assert_eq!(t.chosen(), Some(7));
        assert!(t.shows(7) && !t.shows(4));
    }

    #[test]
    fn all_words_count_in_any_order_and_any_case() {
        let mut t = list();
        t.insert("CONTROL drone");
        assert_eq!(t.chosen(), Some(9));
    }

    #[test]
    fn taking_a_letter_back_widens_it_again() {
        let mut t = list();
        t.insert("mixx");
        assert_eq!(t.chosen(), None);
        t.backspace();
        assert_eq!(t.chosen(), Some(7));
    }

    #[test]
    fn a_callers_rule_decides_what_shows_and_in_which_order() {
        let item = |id: usize, label: &str| Item { id, label: label.into(), detail: String::new() };
        let mut t = Typeahead::found_by(vec![item(1, "Cat Pope"), item(2, "Der Dom")], 0.0, 0.0, |q| if q.is_empty() { vec![2, 1] } else { vec![1] });
        assert_eq!(t.chosen(), Some(2), "the caller's order");
        t.insert("dom");
        assert_eq!(t.chosen(), Some(1), "the caller's answer, not the label's words");
        assert!(!t.shows(2));
    }

    /// #551: a line's long detail (a story question's reason) is cut to the room its label leaves
    #[test]
    fn a_long_detail_is_cut_to_the_room_the_label_leaves() {
        let mut t = Typeahead::new(vec![Item { id: 1, label: "no id".into(), detail: "x".repeat(200) }], 0.0, 0.0);
        let mut d = DrawList::new(0.6);
        t.draw(&mut d, &Tokens::default(), (1600.0, 900.0));
        let detail = d.texts().into_iter().find(|s| s.starts_with('x')).unwrap().to_string();
        assert!(detail.ends_with('…') && detail.chars().count() < 60, "{detail}");
    }

    #[test]
    fn a_note_says_why_inside_it_and_the_rows_move_under_it() {
        let mut t = Typeahead::new(Vec::new(), 0.0, 0.0).with_note("signed out – approve code K7Q-42M".into());
        let mut d = DrawList::new(0.6);
        t.draw(&mut d, &Tokens::default(), (1600.0, 900.0));
        assert!(d.texts().iter().any(|s| s.starts_with("signed out")) && !d.texts().contains(&"nothing fits"));
        assert_eq!(Typeahead::new(Vec::new(), 0.0, 0.0).with_note(" ".into()).note(), None);
        let mut listed = list().with_note("offline – the kept copy from 3 h ago".into());
        listed.draw(&mut DrawList::new(0.6), &Tokens::default(), (1600.0, 900.0));
        let row = Tokens::default().size.row;
        assert!(listed.rows[0].0 >= 2.0 * row, "the first row under the note");
    }

    #[test]
    fn the_arrows_go_round_the_ends() {
        let mut t = list();
        t.step(-1);
        assert_eq!(t.chosen(), Some(9));
        t.step(1);
        assert_eq!(t.chosen(), Some(4));
    }

    #[test]
    fn the_arrows_pass_a_header_and_a_dim_row_is_still_chosen() {
        let item = |id: usize, label: &str| Item { id, label: label.into(), detail: String::new() };
        let mut t = Typeahead::new(vec![item(0, "Fits"), item(1, "a"), item(2, "Rest"), item(3, "b")], 0.0, 0.0)
            .with_disabled(vec![0, 2]).with_dim(vec![3]);
        assert_eq!(t.chosen(), Some(1));
        t.step(1);
        assert_eq!(t.chosen(), Some(3), "the header between is no place to stand; the dim row is");
        t.step(1);
        assert_eq!(t.chosen(), Some(1));
        assert_eq!(Typeahead::new(vec![item(1, "ab"), item(2, "cd")], 0.0, 0.0).with_query("c").chosen(), Some(2));
    }
    #[test]
    fn a_rows_type_starts_with_the_signals_pin() {
        let items = vec![Item { id: 1, label: "Driver, start".into(), detail: "event".into() }, Item { id: 2, label: "Render".into(), detail: "video".into() }];
        let mut t = Typeahead::new(items, 0.0, 0.0).with_pins(vec![(1, Signal::Event)]);
        let mut d = DrawList::new(0.6);
        t.draw(&mut d, &Tokens::default(), (1600.0, 900.0));
        let triangles = d.prims().iter().filter(|prim| matches!(prim, crate::base::draw::Prim::Poly { n: 3, .. })).count();
        assert_eq!(triangles, 1, "the event row alone has the triangle pin: {:?}", d.prims());
    }

}
