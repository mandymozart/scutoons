//! The one accept-changes review (unification U8) as the Inspector draws it: a scene row's for its base, a canvas
//! instance's for a newer version of its master (MASTERS.md rule 3). What a change is and what an answer does is the
//! core's. A scene's answers are written one by one (edits/review.rs); a master's are kept by the host until the review
//! closes (`take_canvas_review`), which moves the pin.
use super::edits::{ReviewAction, ReviewFate, ReviewRow};
use super::inspector::{line, row, InspectorPress};
use super::Story;
use deck_kit::base::draw::{DrawList, Rect};
use deck_kit::base::tokens::Tokens;
use deck_kit::editor::controls;
use deck_story::story::{Follow, FollowKind, FollowMode};
use serde_json::Value;

/// What the changes are of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReviewOf {
    Base,
    Master,
}

/// The review section of an Inspector: what follows the base per kind, and its changes since `seen` in their
/// three groups – the waiting, the not taken and the taken.
#[derive(Clone, Debug, PartialEq)]
pub struct ReviewSection {
    pub of: ReviewOf,
    /// the base scene's id, or the master's name and version
    pub base: String,
    /// the base's version the row last took or reviewed
    pub seen: Option<u32>,
    /// the setting per kind; a master's changes are always asked
    pub follow: Option<Follow>,
    /// ask: held back until the review answers it
    pub waiting: Vec<ReviewRow>,
    /// never: held back, listed
    pub not_taken: Vec<ReviewRow>,
    /// taken automatically or by an answer, each undoable
    pub taken: Vec<ReviewRow>,
    /// the change the before/after rows show
    pub picked: Option<Vec<String>>,
    /// what the core says besides: why it cannot close yet, own values no longer read
    pub notes: Vec<String>,
}

/// the select's choices, in the order they sit on screen
const MODES: [FollowMode; 3] = [FollowMode::Take, FollowMode::Ask, FollowMode::Never];

impl ReviewSection {
    /// the follow kinds in their stored order, with their words on screen
    pub const KINDS: [(FollowKind, &'static str); 5] = [
        (FollowKind::Pieces, "pieces"),
        (FollowKind::Keys, "keys"),
        (FollowKind::Cameras, "cameras"),
        (FollowKind::Script, "script"),
        (FollowKind::Timing, "timing"),
    ];

    fn groups(&self) -> [&[ReviewRow]; 3] {
        [&self.waiting, &self.not_taken, &self.taken]
    }

    /// how many tree rows it wants, a note one each (their wrapping is counted by the panel)
    pub(super) fn rows(&self) -> usize {
        let groups: usize = self
            .groups()
            .iter()
            .map(|changes| {
                let picked = changes.iter().filter(|c| self.picked.as_ref() == Some(&c.at)).count();
                usize::from(!changes.is_empty()) + changes.len() * 2 + picked * if self.of == ReviewOf::Master { 6 } else { 3 }
            })
            .sum();
        // the groups' heads and the buttons' rows are a fifth higher than the tree's
        let high = self.groups().iter().filter(|changes| !changes.is_empty()).count() + self.groups().concat().len() + 1;
        // the section's head, the base row, "reviewed up to", the five kind rows (a little higher than
        // the tree's), the groups, the close row
        let follow = self.follow.map_or(0, |_| Self::KINDS.len() + 1);
        2 + usize::from(self.seen.is_some()) + follow + groups + usize::from(groups > 0) * (1 + high.div_ceil(5)) + self.notes.len()
    }

    /// the texts drawn wrapped, one per line: the notes, and a picked master's change
    pub(super) fn words(&self) -> Option<String> {
        let picked = self.groups().concat().into_iter().find(|change| self.of == ReviewOf::Master && self.picked.as_ref() == Some(&change.at));
        let values = picked.iter().flat_map(|change| [&change.was, &change.now, yours(change)].map(value_text));
        let words: Vec<String> = self.notes.iter().cloned().chain(values).collect();
        (!words.is_empty()).then(|| words.join("
"))
    }

    pub(super) fn draw(&self, d: &mut DrawList, t: &Tokens, area: Rect, y: &mut f32, hits: &mut Vec<(Rect, InspectorPress)>) {
        let master = self.of == ReviewOf::Master;
        *y += controls::section(d, t, area.x, *y, area.w, "REVIEW", false);
        if master {
            line(d, t, Rect { y: *y, ..area }, &self.base, t.color.text);
            *y += t.size.tree_row;
        } else {
            row(d, t, area, y, "base", &self.base);
        }
        if let Some(seen) = self.seen {
            row(d, t, area, y, "reviewed up to", &format!("v{seen}"));
        }
        for (follow, (kind, name)) in self.follow.iter().flat_map(|follow| Self::KINDS.map(|kind| (follow, kind))) {
            line(d, t, Rect { y: *y, ..area }, name, t.color.muted);
            let active = MODES.iter().position(|m| *m == follow.mode(kind)).unwrap_or(usize::MAX);
            for (r, mode) in controls::pills(d, t, area.x + t.size.rem(6.0), *y + 2.0, t.size.row - 4.0, &["take", "ask", "never"], active)
                .into_iter()
                .zip(MODES)
            {
                hits.push((r, InspectorPress::ReviewFollow { kind, mode }));
            }
            *y += t.size.row;
        }
        let taken = if master { "Taken" } else { "Taken automatically" };
        for (title, changes, buttons) in [
            ("Waiting for you", &self.waiting[..], &["Take", "Keep"][..]),
            ("Not taken", &self.not_taken[..], &[if master { "Take" } else { "Take once" }][..]),
            (taken, &self.taken[..], &["Undo"][..]),
        ] {
            if changes.is_empty() {
                continue;
            }
            line(d, t, Rect { y: *y, ..area }, &format!("{title} · {}", changes.len()), t.color.muted);
            *y += t.size.row;
            for change in changes {
                let top = *y;
                match &change.said {
                    Some(said) => {
                        line(d, t, Rect { y: *y, ..area }, &format!("{}: {}", said.place, said.what), t.color.text);
                        *y += t.size.tree_row;
                    }
                    None => row(d, t, area, y, kind_word(change.kind), &change.at.join(" > ")),
                }
                hits.push((Rect { x: area.x, y: top, w: area.w, h: *y - top }, InspectorPress::ReviewPick(change.at.clone())));
                for (r, label) in controls::pills(d, t, area.x, *y, t.size.row - 4.0, buttons, usize::MAX).into_iter().zip(buttons) {
                    hits.push((r, InspectorPress::ReviewAnswer { at: change.at.clone(), take: label.starts_with("Take") }));
                }
                *y += t.size.row;
                if self.picked.as_deref() == Some(&change.at[..]) {
                    for (label, value) in [("before", &change.was), ("now", &change.now), ("yours", yours(change))] {
                        let value = value_text(value);
                        if master {
                            line(d, t, Rect { y: *y, ..area }, label, t.color.muted);
                            *y += t.size.tree_row;
                            wrapped(d, t, area, y, &value);
                        } else {
                            let label = if label == "yours" { label.to_string() } else { format!("the base {label}") };
                            row(d, t, area, y, &label, &value);
                        }
                    }
                }
            }
        }
        for note in &self.notes {
            wrapped(d, t, area, y, note);
        }
        if self.groups().iter().any(|changes| !changes.is_empty()) {
            let close = if master && self.waiting.is_empty() {
                vec![("Done", InspectorPress::Reviewed)]
            } else {
                vec![("Take all waiting", InspectorPress::ReviewTakeAll), ("Leave all waiting", InspectorPress::Reviewed)]
            };
            let labels: Vec<&str> = close.iter().map(|(label, _)| *label).collect();
            for (r, (_, press)) in controls::pills(d, t, area.x, *y, t.size.row - 4.0, &labels, usize::MAX).into_iter().zip(close) {
                hits.push((r, press));
            }
            *y += t.size.row;
        }
    }
}

fn wrapped(d: &mut DrawList, t: &Tokens, area: Rect, y: &mut f32, text: &str) {
    for text in super::beside::words(d, t.size.font, text, area.w - 2.0 * t.size.pad) {
        line(d, t, Rect { y: *y, ..area }, &text, t.color.text);
        *y += t.size.tree_row;
    }
}

/// what is read here: the newer value once taken, else the overwrite there or the value before
fn yours(change: &ReviewRow) -> &Option<Value> {
    match &change.said {
        _ if change.fate == ReviewFate::Taken => &change.now,
        Some(said) if said.yours.is_some() => &said.yours,
        _ => &change.was,
    }
}

fn kind_word(kind: FollowKind) -> &'static str {
    ReviewSection::KINDS.iter().find(|(known, _)| *known == kind).map_or("", |(_, word)| word)
}

/// a listed change's value as one line says it
fn value_text(value: &Option<Value>) -> String {
    match value {
        None => "nothing".into(),
        Some(Value::Null) => "nothing".into(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(list)) => format!("{} entries", list.len()),
        Some(Value::Object(fields)) => format!("{} fields", fields.len()),
        Some(other) => other.to_string(),
    }
}

impl Story {
    /// The review of the open slot's master as the host read it, shown beside the canvas while nothing is selected there;
    /// `None` closes it. The change picked for its before/after stays picked while it is listed.
    pub fn show_canvas_review(&mut self, review: Option<ReviewSection>) {
        let picked = self.canvas_review.take().and_then(|held| held.picked);
        self.canvas_review = review.map(|mut review| {
            review.picked = picked.filter(|at| review.groups().iter().any(|changes| changes.iter().any(|c| c.at == *at)));
            review
        });
    }

    /// what the Inspector's presses asked of the master's review since the last call
    pub fn take_canvas_review(&mut self) -> Vec<ReviewAction> {
        std::mem::take(&mut self.canvas_review_asked)
    }

    pub(super) fn canvas_review_shown(&self) -> bool {
        self.canvas_review.is_some() && self.canvas_slot.is_some() && self.canvas_pick == Some(None)
    }

    pub(super) fn ask_canvas_review(&mut self, action: ReviewAction) {
        self.canvas_review_asked.push(action);
    }

    /// a listed change of the master's picked for the before/after rows, again lets it go; false: no such review shown
    pub(super) fn pick_canvas_change(&mut self, at: &[String]) -> bool {
        if !self.canvas_review_shown() {
            return false;
        }
        if let Some(review) = self.canvas_review.as_mut() {
            review.picked = if review.picked.as_deref() == Some(at) { None } else { Some(at.to_vec()) };
        }
        true
    }
}
