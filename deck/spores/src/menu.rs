//! A spore's menu (M1: one menu, opened by the right click and by the … alike): its lines, the same in every host – the
//! deck editor draws them with the kit's `actions`, the creator with its kit Menu – and what a chosen line does.
use crate::input::Gesture;
use crate::weave::UNFOLDED;
use crate::State;
use protocol::canvas_events;
use protocol::spore_checks::{self, Candidate, Relevance, Socket, SporeAddition, SporeJoin, WireRefusal};
use protocol::spore_network::{Direction, End, InterfaceItem, Weave};

pub struct WireChoice<'a> {
    pub candidate: &'a Candidate,
    pub inlets: Vec<&'a InterfaceItem>,
}

/// What can be made at the end of a wire let go: the candidates relevant here, with every matching inlet retained.
pub fn wire_choices<'a>(weave: &Weave, from: &End, candidates: &'a [Candidate]) -> Result<Vec<WireChoice<'a>>, WireRefusal> {
    let output = spore_checks::endpoint(weave, from, Direction::Out)?;
    Ok(candidates.iter().filter(|candidate| candidate.relevance == Relevance::Here).filter_map(|candidate| {
        let inlets: Vec<_> = candidate.items.iter().filter(|item| {
            spore_checks::check_pair(output, Socket::from(*item)).is_ok()
        }).collect();
        (!inlets.is_empty()).then_some(WireChoice { candidate, inlets })
    }).collect())
}

pub struct AddRow {
    pub label: String,
    pub detail: String,
    pub family: &'static str,
    pub addition: SporeAddition,
    /// why the row cannot be added now (the row is disabled)
    pub reason: Option<String>,
    /// a fact the row says while staying addable ("not running here")
    pub note: Option<String>,
}

impl AddRow {
    /// whether picking the row adds its spore
    pub fn addable(&self) -> bool {
        self.reason.is_none()
    }

    /// the detail a host shows: the refusal where there is one, else the socket words with a
    /// non-disabling note beside them. The note never takes the row away.
    pub fn shown_detail(&self) -> String {
        if let Some(reason) = &self.reason {
            return reason.clone();
        }
        match (&self.note, self.detail.is_empty()) {
            (Some(note), true) => note.clone(),
            (Some(note), false) => format!("{} — {note}", self.detail),
            (None, _) => self.detail.clone(),
        }
    }
}

pub fn add_rows(weave: &Weave, from: Option<&End>, candidates: &[Candidate], language: protocol::spore_text::Language, page: AddPage) -> Result<Vec<AddRow>, WireRefusal> {
    let row = |candidate: &Candidate, inlet: Option<&InterfaceItem>| {
        let detail = inlet.map_or_else(|| {
            candidate.items.iter().find(|item| item.dir == Direction::Out)
                .or_else(|| candidate.items.first())
                .map_or_else(String::new, kinds)
        }, |item| format!("{} ({})", item.label, kinds(item)));
        AddRow {
            label: candidate.label.clone(), detail, reason: None, family: crate::weave::family(candidate.family),
            note: (!candidate.runs_here).then(|| language.text().not_running_here.into()),
            addition: SporeAddition {
                spore_kind: candidate.id.clone(),
                wire: from.zip(inlet).map(|(from, inlet)| SporeJoin { from: from.clone(), inlet: inlet.id.clone() }),
            },
        }
    };
    if let Some(from) = from {
        return Ok(wire_choices(weave, from, candidates)?.into_iter().flat_map(|choice| {
            let candidate = choice.candidate;
            choice.inlets.into_iter().map(move |inlet| row(candidate, Some(inlet)))
        }).collect());
    }
    let german = matches!(language, protocol::spore_text::Language::German);
    let word = |en, de| if german { de } else { en };
    let entry = |id: &str, label: &str, reason: Option<&str>| AddRow {
        label: label.into(), family: "event", reason: reason.map(str::to_owned), note: None,
        detail: if id.starts_with('@') { "›" } else { "event" }.into(),
        addition: SporeAddition { spore_kind: id.into(), wire: None },
    };
    let candidates = || candidates.iter().filter(|candidate| candidate.relevance == Relevance::Here);
    let addressed = |candidate: &&Candidate| candidate.id.starts_with(crate::builtin::ADDRESSED);
    // an event with an address behind it sits under its scope, not loose in the palette
    let scoped = |candidate: &&Candidate| candidate.id.starts_with("event:") && candidate.id != crate::builtin::HAND;
    if page == AddPage::Scopes {
        // the Chapter scope opens when the host offers the chapter's other canvases' events (#1151)
        // or its scenes' targets' found, lost and tap (#1140)
        let chapter = if candidates().any(|candidate| addressed(&candidate)) {
            entry("@chapter", word("Chapter", "Kapitel"), None)
        } else {
            entry("", word("Chapter", "Kapitel"), Some(word("No other canvas or target of this chapter publishes events here.", "Kein anderer Canvas und kein Target dieses Kapitels sendet hierher Ereignisse.")))
        };
        return Ok(vec![
            entry("@here", word("Here", "Hier"), None),
            chapter,
            entry("", "Toon", Some(word("No toon event publisher is bound to this canvas.", "Kein Toon-Ereignissender ist mit diesem Canvas verbunden."))),
            entry("", word("Universe", "Universum"), Some(word("A two-toon listener grant is required.", "Freigabe beider Toons erforderlich."))),
            entry("@network", word("Network", "Netzwerk"), None),
        ]);
    }
    if page == AddPage::Network {
        // Inspect only subscriptions already present in this authored weave.
        let mut rows: Vec<_> = weave.spores.iter().filter(|s| is_far_event(s)).map(|spore|
            entry("", &spore.label, Some(word("Source unreachable — no relay transport bound.", "Quelle unerreichbar — kein Relay-Transport verbunden.")))
        ).collect();
        if rows.is_empty() {
            rows.push(entry("", word("Network", "Netzwerk"), Some(word("No configured relay source.", "Keine Relay-Quelle eingerichtet."))));
        }
        return Ok(rows);
    }
    if page == AddPage::Chapter {
        return Ok(candidates().filter(addressed).map(|candidate| row(candidate, None)).collect());
    }
    if page == AddPage::Here {
        let mut rows: Vec<_> = candidates().filter(|c| scoped(c) && !addressed(c)).map(|candidate| row(candidate, None)).collect();
        for name in canvas_events::ALL.into_iter().filter(|name| !deck_space::world::SOUND_LIFECYCLE.contains(name)) {
            if !rows.iter().any(|row| row.label == name) {
                rows.push(entry("", name, Some(word("No result or pick publisher in this sound canvas.", "Kein Ergebnis- oder Auswahl-Publisher in diesem Sound-Canvas."))));
            }
        }
        return Ok(rows);
    }
    let mut rows = Vec::new();
    let mut scopes = false;
    for candidate in candidates() {
        if !scoped(&candidate) {
            rows.push(row(candidate, None));
        } else if !std::mem::replace(&mut scopes, true) {
            rows.push(entry("@scopes", word("Listen to an event…", "Ereignisadresse wählen…"), None));
        }
    }
    Ok(rows)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AddPage { Palette, Scopes, Here, Chapter, Network }

impl AddPage {
    pub fn from_action(id: &str) -> Option<Self> {
        match id {
            "@scopes" => Some(Self::Scopes),
            "@here" => Some(Self::Here),
            "@chapter" => Some(Self::Chapter),
            "@network" => Some(Self::Network),
            _ => None,
        }
    }
}

pub fn is_outside_event(spore: &protocol::spore_network::Spore) -> bool {
    spore.kind == "event:address" || is_far_event(spore)
}

pub fn listener_key(spore: &protocol::spore_network::Spore) -> String {
    serde_json::to_string(&(&spore.id, &spore.kind, &spore.address)).expect("strings serialize")
}

pub fn listener_label(on: bool) -> &'static str {
    if on { "Switch listener off" } else { "Switch listener on" }
}

pub fn is_far_event(spore: &protocol::spore_network::Spore) -> bool {
    spore.kind == "world" && crate::weave::event_outlet(spore).is_some()
        && deck_space::rig::address::Address::parse(&spore.label).is_ok_and(|address| !address.is_relative())
}

fn kinds(item: &InterfaceItem) -> String {
    Socket::from(item).wire_kinds().map(|kind| kind.as_str()).collect::<Vec<_>>().join(" / ")
}

pub fn no_fit(german: bool) -> &'static str {
    if german { "Kein passender Anschluss." } else { "Nothing fits this outlet." }
}

/// what a line of a spore's menu does
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// into the spore's own level (the double click's `Gesture::Enter`)
    StepIn,
    /// its inside drawn inline on this canvas (weave.rs `with_unfolded`)
    Unfold,
    /// an unfolded spore's frame: the spore again
    Fold,
}

impl Action {
    pub const ALL: [Action; 3] = [Action::StepIn, Action::Unfold, Action::Fold];

    /// the line's id between the core and a host
    pub const fn id(self) -> &'static str {
        match self {
            Action::StepIn => "step-in",
            Action::Unfold => "unfold",
            Action::Fold => "fold",
        }
    }

    pub fn parse(id: &str) -> Option<Action> {
        Action::ALL.into_iter().find(|action| action.id() == id)
    }

    fn label(self, german: bool) -> &'static str {
        match (self, german) {
            (Action::StepIn, false) => "Step in",
            (Action::StepIn, true) => "Hineingehen",
            (Action::Unfold, false) => "Unfold in place",
            (Action::Unfold, true) => "Hier aufklappen",
            (Action::Fold, false) => "Fold back",
            (Action::Fold, true) => "Wieder zuklappen",
        }
    }
}

/// a line of the menu: what it does, its words, whether it can be done now
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub action: Action,
    pub label: &'static str,
    pub enabled: bool,
}

/// The menu of spore `id` in `w`: Step in where the spore has an inside, Unfold in place too where the host can fetch
/// it (`State::can_unfold`); Fold back on an unfolded spore's frame (`unfold:<id>`) and on every spore inside it.
pub fn lines(s: &State, w: &Weave, id: &str, german: bool) -> Vec<Line> {
    let line = |action: Action, enabled| Line { action, label: action.label(german), enabled };
    if id.starts_with(UNFOLDED) {
        return vec![line(Action::Fold, true)];
    }
    let enterable = w.spores.iter().any(|spore| spore.id == id && spore.enter.is_some());
    let mut out = vec![line(Action::StepIn, enterable), line(Action::Unfold, enterable && s.allows_unfold(id))];
    if s.unfolded_around(id).is_some() {
        out.push(line(Action::Fold, true));
    }
    out
}

/// what the widget says when a change is asked of an unfolded inside: drawn here, edited where it lives
pub fn refused_text(german: bool) -> &'static str {
    if german { "Aufgeklappt nur gezeigt – zum Ändern hineingehen." } else { "Unfolded here to look at – step in to change it." }
}

impl State {
    fn allows_unfold(&self, id: &str) -> bool {
        self.unfoldable.as_ref().map_or(self.can_unfold, |ids| ids.contains(id))
    }

    /// What a chosen line does: Fold back here; the gesture the host carries out (Step in: enter; Unfold: fetch the
    /// inside and hand it to [`State::unfold`]); none for a line that cannot be done.
    pub fn run(&mut self, w: &Weave, id: &str, action: Action) -> Option<Gesture> {
        if action == Action::Fold {
            let outer = id.strip_prefix(UNFOLDED).map(str::to_string).or_else(|| self.unfolded_around(id).map(str::to_string))?;
            self.fold(&outer);
            return None;
        }
        let spore = w.spores.iter().find(|spore| spore.id == id)?;
        let enter = spore.enter.clone()?;
        match action {
            Action::StepIn => Some(Gesture::Enter(enter)),
            _ if self.allows_unfold(id) => Some(Gesture::Unfold { spore: id.to_string(), address: enter }),
            _ => None,
        }
    }

    /// spore `id` folded again, and every spore unfolded inside it
    pub fn fold(&mut self, id: &str) {
        let inside = format!("{id}/");
        self.unfolded.retain(|key, _| key != id && !key.starts_with(&inside));
    }

    /// the innermost unfolded spore whose inside `id` is drawn in (`<spore>/<id>`)
    pub fn unfolded_around(&self, id: &str) -> Option<&str> {
        self.unfolded.keys().filter(|key| id.strip_prefix(key.as_str()).is_some_and(|rest| rest.starts_with('/')))
            .max_by_key(|key| key.len()).map(String::as_str)
    }

    /// `g` as the host may carry it out: a change asked of an unfolded inside (its ids `<spore>/<id>`) is refused – the
    /// spore flashes and `Gesture::Refused` says so; a press that would carry an inside spore is only a pick (none)
    pub fn screen(&mut self, g: Gesture) -> Option<Gesture> {
        let ids: Vec<&str> = match &g {
            Gesture::TakeSpore { id, .. } if self.unfolded_around(id).is_some() => return None,
            Gesture::Group(ids) => ids.iter().map(String::as_str).collect(),
            Gesture::Set { spore, .. } | Gesture::Fire { spore, .. } | Gesture::Fold(spore) => vec![spore.as_str()],
            _ => Vec::new(),
        };
        match ids.into_iter().find(|id| self.unfolded_around(id).is_some()).map(str::to_string) {
            Some(id) => Some(self.refuse(id)),
            None => Some(g),
        }
    }

    /// a cable drawn, cut or moved: refused where an end lies in an unfolded inside
    pub fn refuses(&mut self, intent: &crate::hand::WireIntent) -> Option<Gesture> {
        use crate::hand::WireIntent;
        let ids = match intent {
            WireIntent::Connect { from, to } => vec![from.spore.as_str(), to.spore.as_str()],
            WireIntent::Cut { thread } => vec![thread.as_str()],
            WireIntent::Reconnect { thread, to } => vec![thread.as_str(), to.spore.as_str()],
        };
        let id = ids.into_iter().find(|id| self.unfolded_around(id).is_some())?.to_string();
        Some(self.refuse(id))
    }

    fn refuse(&mut self, id: String) -> Gesture {
        self.flash = Some((id.clone(), self.secs));
        Gesture::Refused(id)
    }

    /// spore `id`'s inside, as the host fetched it, drawn in place from now on
    pub fn unfold(&mut self, id: &str, inside: Weave) {
        self.unfolded.insert(id.to_string(), inside);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::Event;
    use crate::{Hit, State};
    use deck_kit::editor::controls::Rect;

    fn story() -> Weave {
        let file: serde_json::Value = serde_json::from_str(include_str!("../../../server/schema/api/spore-network.vectors.json")).unwrap();
        serde_json::from_value(file["weaves"].as_array().unwrap().iter().find(|w| w["scope"] == "story").unwrap().clone()).unwrap()
    }

    #[test]
    fn step_in_and_unfold_are_there_for_a_spore_with_an_inside_and_the_frame_folds_back() {
        let w = story();
        let inside = w.spores.iter().find(|spore| spore.enter.is_some()).unwrap();
        let leaf = w.spores.iter().find(|spore| spore.enter.is_none()).unwrap();
        let mut s = State { can_unfold: true, ..State::default() };
        let lines = lines(&s, &w, &inside.id, false);
        assert_eq!(lines.iter().map(|line| (line.action.id(), line.label, line.enabled)).collect::<Vec<_>>(),
                   [("step-in", "Step in", true), ("unfold", "Unfold in place", true)]);
        assert_eq!(super::lines(&s, &w, &inside.id, true)[0].label, "Hineingehen");
        assert!(super::lines(&s, &w, &leaf.id, false).iter().all(|line| !line.enabled));
        let enter = inside.enter.clone().unwrap();
        assert_eq!(s.run(&w, &inside.id, Action::StepIn), Some(Gesture::Enter(enter.clone())));
        assert_eq!(s.run(&w, &inside.id, Action::Unfold), Some(Gesture::Unfold { spore: inside.id.clone(), address: enter }));
        assert_eq!(s.run(&w, &leaf.id, Action::StepIn), None);
        s.unfold(&inside.id, w.clone());
        let frame = format!("{UNFOLDED}{}", inside.id);
        assert_eq!(super::lines(&s, &w, &frame, false).iter().map(|line| (line.action, line.enabled)).collect::<Vec<_>>(), [(Action::Fold, true)]);
        assert_eq!(s.run(&w, &frame, Action::Fold), None);
        assert!(s.unfolded.is_empty(), "folded back");
        assert_eq!(Action::parse("step-in"), Some(Action::StepIn));
        assert_eq!(Action::parse("nothing"), None);
    }

    #[test]
    fn unfold_is_offered_only_where_the_host_can_fetch_an_inside() {
        let w = story();
        let inside = w.spores.iter().find(|spore| spore.enter.is_some()).unwrap();
        let mut s = State::default();
        let unfold = |s: &State| lines(s, &w, &inside.id, false).into_iter().find(|line| line.action == Action::Unfold).unwrap().enabled;
        assert!(!unfold(&s), "native and the rig offer: no inside to fetch");
        assert_eq!(s.run(&w, &inside.id, Action::Unfold), None);
        s.can_unfold = true;
        assert!(unfold(&s));
    }

    #[test]
    fn a_spore_inside_an_unfolded_one_folds_it_back_from_the_keyboard_and_nested_ones_go_too() {
        let w = story();
        let r = Rect { x: 10.0, y: 20.0, w: 40.0, h: 30.0 };
        let mut s = State { drawn: vec![("toon/s1/c2".into(), r)], ..State::default() };
        s.unfold("toon", w.clone());
        s.unfold("toon/s1", w.clone());
        s.unfold("toonish", w.clone());
        assert_eq!(s.unfolded_around("toon/s1/c2"), Some("toon/s1"), "the innermost");
        assert_eq!(s.unfolded_around("toonish"), None);
        s.focus = Some("toon/s1/c2".into());
        let mut w = w.clone();
        w.spores[0].id = "toon/s1/c2".into();
        let (_, menu) = s.handle_weave(Event::Key { key: crate::input::Key::Menu, at: (0.0, 0.0) }, Some(&w));
        let Some(Gesture::Menu { spore, .. }) = menu else { panic!("the menu key opens the focused inside spore's menu") };
        let fold = lines(&s, &w, &spore, false).into_iter().find(|line| line.action == Action::Fold).expect("Fold back on a spore inside");
        assert!(fold.enabled);
        assert_eq!(s.run(&w, &spore, Action::Fold), None);
        assert_eq!(s.unfolded.keys().collect::<Vec<_>>(), ["toon", "toonish"], "the frame it sits in folds, and what is unfolded inside it");
        s.unfold("toon/s1", w.clone());
        s.fold("toon");
        assert_eq!(s.unfolded.keys().collect::<Vec<_>>(), ["toonish"], "folding a spore drops what is unfolded inside it");
    }

    #[test]
    fn a_change_asked_of_an_unfolded_inside_is_refused_and_flashes() {
        use crate::hand::WireIntent;
        use protocol::spore_network::End;
        let w = story();
        let mut s = State::default();
        s.unfold("toon", w.clone());
        let end = |spore: &str| End { spore: spore.into(), port: "in".into() };
        for g in [
            Gesture::Group(vec!["a".into(), "toon/b".into()]),
            Gesture::Set { spore: "toon/b".into(), item: "x".into(), value: 1.0 },
            Gesture::Fire { spore: "toon/b".into(), item: "x".into() },
            Gesture::Fold("toon/b".into()),
        ] {
            assert_eq!(s.screen(g), Some(Gesture::Refused("toon/b".into())));
            assert_eq!(s.flash.as_ref().map(|(id, _)| id.as_str()), Some("toon/b"), "the spore flashes");
        }
        assert_eq!(s.screen(Gesture::TakeSpore { id: "toon/b".into(), from: (0.0, 0.0) }), None, "a press on an inside spore only picks it");
        assert_eq!(s.screen(Gesture::Fold("a".into())), Some(Gesture::Fold("a".into())), "outside the inside: as asked");
        assert_eq!(s.refuses(&WireIntent::Connect { from: end("a"), to: end("toon/b") }), Some(Gesture::Refused("toon/b".into())));
        assert_eq!(s.refuses(&WireIntent::Cut { thread: "toon/t1".into() }), Some(Gesture::Refused("toon/t1".into())));
        assert_eq!(s.refuses(&WireIntent::Reconnect { thread: "t".into(), to: end("b") }), None);
        let mut rig = State::default();
        assert_eq!(rig.handle_weave(Event::Press { hit: Hit::Group, at: (0.0, 0.0) }, Some(&w)).1, Some(Gesture::Group(Vec::new())), "no inside unfolded: nothing refused");
    }

    #[test]
    fn a_stored_canvas_add_menu_offers_the_event_spores_by_scope() {
        let w = story();
        let candidates = crate::registry::shipped();
        let palette = add_rows(&w, None, &candidates, protocol::spore_text::Language::English, AddPage::Palette).unwrap();
        let labels: Vec<&str> = palette.iter().map(|row| row.label.as_str()).collect();
        assert!(labels.contains(&"By hand") && labels.contains(&"Render") && labels.contains(&"Pick"));
        assert!(labels.contains(&"Listen to an event…"), "the scope browser row: {labels:?}");
        assert!(!labels.iter().any(|label| label.starts_with("canvas.")), "addressed events stay under the scopes");
        let scopes = add_rows(&w, None, &candidates, protocol::spore_text::Language::English, AddPage::Scopes).unwrap();
        let here = scopes.iter().find(|row| row.addition.spore_kind == "@here").expect("the here scope");
        assert!(here.reason.is_none());
        let network = scopes.iter().find(|row| row.addition.spore_kind == "@network").expect("the network scope");
        assert!(network.reason.is_none());
        assert!(scopes.iter().filter(|row| row.addition.spore_kind.is_empty()).all(|row| row.reason.is_some()),
            "chapter, toon and universe are told why they cannot be browsed yet");
        let here = add_rows(&w, None, &candidates, protocol::spore_text::Language::English, AddPage::Here).unwrap();
        let labels: Vec<&str> = here.iter().map(|row| row.label.as_str()).collect();
        assert!(labels.contains(&"On change"), "an event from another address: {labels:?}");
        for name in ["canvas.started", "canvas.succeeded", "canvas.failed", "canvas.refused", "canvas.picked"] {
            assert_eq!(labels.iter().filter(|label| **label == name).count(), 1, "{name} offered once, addable");
        }
        assert!(here.iter().all(|row| row.reason.is_none()), "the canvas's own events are addable on its own canvas");
    }

    #[test]
    fn the_right_click_the_dots_and_the_menu_key_open_the_one_menu_of_that_spore() {
        let w = story();
        let i = w.spores.iter().position(|spore| spore.enter.is_some()).unwrap();
        let id = w.spores[i].id.clone();
        let r = Rect { x: 10.0, y: 20.0, w: 40.0, h: 30.0 };
        let mut s = State { drawn: w.spores.iter().map(|spore| (spore.id.clone(), r)).collect(), menus: true, ..State::default() };
        let at = (12.0, 22.0);
        let menu = Some(Gesture::Menu { spore: id.clone(), at });
        assert_eq!(s.handle_weave(Event::Context { hit: Hit::Node(i), at }, Some(&w)), (true, menu.clone()));
        assert_eq!(s.focus.as_deref(), Some(id.as_str()), "the right-clicked spore is the focused one");
        assert_eq!(s.handle_weave(Event::Press { hit: Hit::More(i), at }, Some(&w)), (true, menu));
        assert_eq!(s.handle_weave(Event::Key { key: crate::input::Key::Menu, at }, Some(&w)).1,
                   Some(Gesture::Menu { spore: id, at: (r.x, r.y + r.h) }), "the menu key opens it under the focused spore");
        assert_eq!(s.handle_weave(Event::Context { hit: Hit::Canvas, at }, Some(&w)), (false, None), "the canvas has no menu: the host's own");
    }
}
