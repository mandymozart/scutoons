//! What a variant follows of its base, per kind, and the review of the base's changes (U2's panel, in the Inspector). A
//! scene's relation lies in its row, which the core reads and writes (deck-space scene_review.rs, through the host); any
//! other variant's lies in the chapter.
#[cfg(not(target_arch = "wasm32"))]
use super::SceneChange;
use super::{DraftTarget, InspectorAnswer, InspectorPress, Story};
use deck_kit::base::draw::{DrawList, Rect};
use deck_kit::base::tokens::Tokens;
use deck_kit::editor::controls::{self, fit_sans};
use deck_story::follow::{BaseChange, Fate};
use deck_story::story::{Follow, FollowKind, FollowMode, Representation};
use serde_json::{json, Value};

/// How a scene stands to its base.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneBase {
    /// the base's scene
    pub on: String,
    pub follow: Follow,
    /// its changes since the version last reviewed
    pub review: Vec<BaseChange>,
    /// overwrites it moved under
    pub marks: Vec<MarkedChange>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MarkedChange {
    pub at: Vec<String>,
    pub mine: Value,
    /// what the base holds there
    pub now: Option<Value>,
    /// its entity left the base: only the overwrite can go
    pub gone: bool,
}

/// The Inspector's "Based on" with its settings.
#[derive(Clone, Debug, PartialEq)]
pub struct FollowView {
    pub base: String,
    pub follow: Follow,
    /// a scene's: none for a variant whose base's changes are not read one by one
    pub changes: Option<SceneBase>,
    pub open: bool,
}

pub const MODES: [FollowMode; 3] = [FollowMode::Take, FollowMode::Ask, FollowMode::Never];

pub(super) fn mode_name(mode: FollowMode) -> &'static str {
    match mode {
        FollowMode::Take => "follow",
        FollowMode::Ask => "ask me",
        FollowMode::Never => "never",
    }
}

impl Story {
    pub(super) fn follow_view(&self) -> Option<FollowView> {
        let (_, rep) = self.selection()?;
        let open = self.review_open.as_deref() == Some(rep.id());
        #[cfg(not(target_arch = "wasm32"))]
        if let Representation::Scene { reference, .. } = rep {
            let base = self.scene_keys(reference.strip_prefix("scene:")?)?.base.clone()?;
            return Some(FollowView { base: self.variant_name(&base.on), follow: base.follow, changes: Some(base), open });
        }
        let based = rep.based().filter(|based| based.made_by.is_none() && !matches!(rep, Representation::Scene { .. }))?;
        Some(FollowView { base: based.on.clone(), follow: based.follow, changes: None, open })
    }

    /// a scene by the variant that stands for it in the open chapter; the origin has its star
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn variant_name(&self, scene: &str) -> String {
        let is = |rep: &&Representation| matches!(rep, Representation::Scene { reference, .. } if reference.strip_prefix("scene:") == Some(scene));
        let found = self.current_chapter().into_iter().flat_map(|c| &c.scenes).find_map(|s| Some((s, s.representations.iter().find(is)?)));
        match found {
            Some((s, rep)) if s.canon == rep.id() => format!("★ {}", rep.id()),
            Some((_, rep)) => rep.id().into(),
            None => scene.into(),
        }
    }

    pub(super) fn set_follow(&mut self, kind: FollowKind, mode: FollowMode) -> InspectorAnswer {
        if matches!(self.selection(), Some((_, Representation::Scene { .. }))) {
            #[cfg(not(target_arch = "wasm32"))]
            return self.ask_review(SceneChange::Follow { kind, mode });
            #[cfg(target_arch = "wasm32")]
            return InspectorAnswer::Ignored;
        }
        let (Some((scene, rep)), Some(key)) = (self.selection(), self.chapter_key()) else { return InspectorAnswer::Ignored };
        let (scene, rep) = (scene.id.clone(), rep.id().to_string());
        let edited = self.edit_timeline(DraftTarget::Chapter(key), "Set what a variant follows", |doc| {
            let find = |list: &mut Value, id: &str| list.as_array_mut()?.iter().position(|row| row["id"] == id);
            let i = find(&mut doc["scenes"], &scene)?;
            let reps = &mut doc["scenes"][i]["representations"];
            let i = find(reps, &rep)?;
            let based = reps[i].get_mut("based")?;
            based["follow"][kind.word()] = json!(mode);
            Some(())
        });
        if edited { InspectorAnswer::Edited } else { InspectorAnswer::Ignored }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn ask_review(&mut self, change: SceneChange) -> InspectorAnswer {
        let Some((_, Representation::Scene { reference, .. })) = self.selection() else { return InspectorAnswer::Ignored };
        let Some(scene) = reference.strip_prefix("scene:").map(str::to_string) else { return InspectorAnswer::Ignored };
        self.ask_scene_edit(&scene, change);
        InspectorAnswer::Edited
    }

    pub(super) fn review_press(&mut self, press: InspectorPress) -> InspectorAnswer {
        match press {
            InspectorPress::Review => {
                let rep = self.selection().map(|(_, rep)| rep.id().to_string());
                self.review_open = if self.review_open == rep { None } else { rep };
                InspectorAnswer::Edited
            }
            #[cfg(not(target_arch = "wasm32"))]
            InspectorPress::Answer { at, take } => self.ask_review(SceneChange::Answer { at, take }),
            #[cfg(not(target_arch = "wasm32"))]
            InspectorPress::AnswerWaiting(take) => self.ask_review(SceneChange::AnswerWaiting(take)),
            #[cfg(not(target_arch = "wasm32"))]
            InspectorPress::Mark { at, take } => self.ask_review(SceneChange::Mark { at, take }),
            _ => InspectorAnswer::Ignored,
        }
    }
}

type Hits = Vec<(Rect, InspectorPress)>;
/// one line of the review: what changed, and its answers
type Line = (String, Vec<(&'static str, InspectorPress)>);

impl FollowView {
    /// its height in tree rows
    pub(super) fn rows(&self) -> usize {
        let groups = if self.open { self.groups() } else { Vec::new() };
        let lines: usize = groups.iter().map(|(_, lines)| 2 + 2 * lines.len()).sum();
        3 + FollowKind::ALL.len() + usize::from(self.changes.is_some()) + lines + usize::from(self.open)
    }

    fn waiting(&self) -> usize {
        self.changes.as_ref().map_or(0, |c| c.marks.len() + c.review.iter().filter(|c| c.fate == Fate::Waiting).count())
    }

    fn groups(&self) -> Vec<(&'static str, Vec<Line>)> {
        let Some(changes) = &self.changes else { return Vec::new() };
        let of = |fates: &[Fate], answers: &[(&'static str, bool)]| -> Vec<Line> {
            let listed = changes.review.iter().filter(|c| fates.contains(&c.fate));
            let answer = |c: &BaseChange| answers.iter().map(|&(name, take)| (name, InspectorPress::Answer { at: c.at.clone(), take })).collect();
            listed.map(|c| (change_text(&c.at, c.was.as_ref(), c.now.as_ref()), answer(c))).collect()
        };
        let marks = changes.marks.iter().map(|m| {
            let mark = |name, take| (name, InspectorPress::Mark { at: m.at.clone(), take });
            if m.gone {
                return (format!("{}: gone from the base", place(&m.at)), vec![mark("drop mine", true)]);
            }
            (mark_text(m), vec![mark("take the base's", true), mark("keep mine", false)])
        });
        let waiting = marks.chain(of(&[Fate::Waiting], &[("take", true), ("leave", false)])).collect();
        let groups = [
            ("WAITING FOR YOU", waiting),
            ("NOT TAKEN", of(&[Fate::NotTaken, Fate::Left], &[("take once", true)])),
            ("TAKEN AUTOMATICALLY", of(&[Fate::Taken], &[("undo", false)])),
        ];
        groups.into_iter().filter(|(_, lines)| !lines.is_empty()).collect()
    }

    pub(super) fn draw(&self, d: &mut DrawList, t: &Tokens, area: Rect, y: &mut f32, hits: &mut Hits) {
        let h = t.size.tree_row;
        let words = |d: &mut DrawList, y: f32, w: f32, text: &str, ink| {
            let text = fit_sans(d, t.size.font, text, w);
            d.sans(area.x, y + (h - t.size.font * 1.25) * 0.5, t.size.font, &text, ink);
        };
        for kind in FollowKind::ALL {
            words(d, *y, area.w * 0.5, kind.word(), t.color.muted);
            let w = t.size.rem(7.0).min(area.w * 0.5);
            let r = Rect { x: area.x + area.w - w, y: *y + t.size.edge, w, h: h - 2.0 * t.size.edge };
            let place = controls::field(d, t, r, mode_name(self.follow.mode(kind)), ("field", "rest"), true);
            hits.push((place, InspectorPress::Follow(kind)));
            *y += h;
        }
        let Some(changes) = &self.changes else { return };
        let mut chips = |d: &mut DrawList, y: f32, answers: &[(&'static str, InspectorPress)]| {
            let mut x = area.x;
            for (name, press) in answers {
                let r = controls::chip_in(d, t, (x, y + 4.0 * t.size.edge), name, "rest");
                hits.push((r, press.clone()));
                x += r.w + t.size.pad * 0.5;
            }
        };
        let text = match self.waiting() {
            0 if changes.review.is_empty() => return *y += h,
            0 => format!("{}: no change waits", self.base),
            1 => format!("{} is 1 change ahead", self.base),
            n => format!("{} is {n} changes ahead", self.base),
        };
        words(d, *y, area.w, &text, t.color.muted);
        *y += h;
        chips(d, *y, &[("Review", InspectorPress::Review)]);
        *y += h;
        if !self.open {
            return;
        }
        for (name, lines) in self.groups() {
            *y += controls::section(d, t, area.x, *y, area.w, name, false);
            for (text, answers) in lines {
                words(d, *y, area.w, &text, t.color.text);
                *y += h;
                chips(d, *y, &answers);
                *y += h;
            }
        }
        if changes.review.iter().any(|c| c.fate == Fate::Waiting) {
            chips(d, *y, &[("take all waiting", InspectorPress::AnswerWaiting(true)), ("leave all waiting", InspectorPress::AnswerWaiting(false))]);
            *y += h;
        }
    }
}

/// a field's address as people read it: its entity by its id, the list left out
pub(super) fn field_name(address: &str) -> String {
    let address = ["holder.", "node.", "camera.shot."].iter().find_map(|list| address.strip_prefix(list)).unwrap_or(address);
    address.replace('.', " ")
}

fn place(at: &[String]) -> String {
    match at {
        [curve, field, ..] if curve == "curve" => field_name(field),
        _ => field_name(&at.join(".")),
    }
}

/// a value in a few words: a key by its value
fn brief(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(_) | Value::Bool(_) => Some(v.to_string()),
        Value::Object(key) => key.get("value")?.as_f64().map(|v| format!("{v:.2}")),
        _ => None,
    }
}

fn mark_text(m: &MarkedChange) -> String {
    let base = match &m.now {
        Some(now) => format!("the base's {}", brief(now).unwrap_or_else(|| "changed".into())),
        None => "the base dropped it".into(),
    };
    let mine = brief(&m.mine).map_or_else(String::new, |v| format!(", yours {v}"));
    format!("{}: {base}{mine}", place(&m.at))
}

/// One change in words.
fn change_text(at: &[String], was: Option<&Value>, now: Option<&Value>) -> String {
    let name = place(at);
    let number = |v: &Value, of: &str| v[of].as_f64().map_or_else(String::new, |v| format!("{:.2}", v));
    if let [curve, _, key, _] = at {
        if curve == "curve" && key == "key" {
            return match (was, now) {
                (Some(a), Some(b)) if number(a, "value") != number(b, "value") => format!("{name} at {}: {} to {}", number(b, "time"), number(a, "value"), number(b, "value")),
                (Some(a), Some(b)) if number(a, "time") != number(b, "time") => format!("{name}: key {} to {}", number(a, "time"), number(b, "time")),
                (Some(_), Some(b)) => format!("{name}: key at {} shaped anew", number(b, "time")),
                (None, Some(b)) => format!("{name}: new key at {}", number(b, "time")),
                (Some(a), None) => format!("{name}: key at {} gone", number(a, "time")),
                (None, None) => name,
            };
        }
    }
    match (was, now) {
        (None, Some(v)) => brief(v).map_or_else(|| format!("{name}: new"), |v| format!("{name}: {v}")),
        (Some(_), None) => format!("{name}: gone"),
        (Some(a), Some(b)) => match (brief(a), brief(b)) {
            (Some(a), Some(b)) => format!("{name}: {a} to {b}"),
            _ => format!("{name}: changed"),
        },
        (None, None) => name,
    }
}
