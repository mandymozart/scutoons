//! A spore's menu (M1: one menu, opened by the right click and by the … alike): its lines, the same in every host – the
//! deck editor draws them with the kit's `actions`, the creator with its kit Menu – and what a chosen line does.
use crate::input::Gesture;
use crate::weave::UNFOLDED;
use crate::State;
use protocol::spore_network::Weave;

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

/// The menu of spore `id` in `w`: Step in and Unfold in place where the spore has an inside; the frame of an unfolded
/// spore (`unfold:<id>`) has Fold back.
pub fn lines(w: &Weave, id: &str, german: bool) -> Vec<Line> {
    if id.starts_with(UNFOLDED) {
        return vec![Line { action: Action::Fold, label: Action::Fold.label(german), enabled: true }];
    }
    let enterable = w.spores.iter().any(|spore| spore.id == id && spore.enter.is_some());
    [Action::StepIn, Action::Unfold].into_iter().map(|action| Line { action, label: action.label(german), enabled: enterable }).collect()
}

impl State {
    /// What a chosen line does: Fold back here; the gesture the host carries out (Step in: enter; Unfold: fetch the
    /// inside and hand it to [`State::unfold`]); none for a line that cannot be done.
    pub fn run(&mut self, w: &Weave, id: &str, action: Action) -> Option<Gesture> {
        if action == Action::Fold {
            self.unfolded.remove(id.strip_prefix(UNFOLDED)?);
            return None;
        }
        let spore = w.spores.iter().find(|spore| spore.id == id)?;
        let enter = spore.enter.clone()?;
        match action {
            Action::StepIn => Some(Gesture::Enter(enter)),
            _ => Some(Gesture::Unfold { spore: id.to_string(), address: enter }),
        }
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
        let lines = lines(&w, &inside.id, false);
        assert_eq!(lines.iter().map(|line| (line.action.id(), line.label, line.enabled)).collect::<Vec<_>>(),
                   [("step-in", "Step in", true), ("unfold", "Unfold in place", true)]);
        assert_eq!(super::lines(&w, &inside.id, true)[0].label, "Hineingehen");
        assert!(super::lines(&w, &leaf.id, false).iter().all(|line| !line.enabled));
        let mut s = State::default();
        let enter = inside.enter.clone().unwrap();
        assert_eq!(s.run(&w, &inside.id, Action::StepIn), Some(Gesture::Enter(enter.clone())));
        assert_eq!(s.run(&w, &inside.id, Action::Unfold), Some(Gesture::Unfold { spore: inside.id.clone(), address: enter }));
        assert_eq!(s.run(&w, &leaf.id, Action::StepIn), None);
        s.unfold(&inside.id, w.clone());
        let frame = format!("{UNFOLDED}{}", inside.id);
        assert_eq!(super::lines(&w, &frame, false).iter().map(|line| (line.action, line.enabled)).collect::<Vec<_>>(), [(Action::Fold, true)]);
        assert_eq!(s.run(&w, &frame, Action::Fold), None);
        assert!(s.unfolded.is_empty(), "folded back");
        assert_eq!(Action::parse("step-in"), Some(Action::StepIn));
        assert_eq!(Action::parse("nothing"), None);
    }

    #[test]
    fn the_right_click_the_dots_and_the_menu_key_open_the_one_menu_of_that_spore() {
        let w = story();
        let i = w.spores.iter().position(|spore| spore.enter.is_some()).unwrap();
        let id = w.spores[i].id.clone();
        let r = Rect { x: 10.0, y: 20.0, w: 40.0, h: 30.0 };
        let mut s = State { drawn: w.spores.iter().map(|spore| (spore.id.clone(), r)).collect(), ..State::default() };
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
