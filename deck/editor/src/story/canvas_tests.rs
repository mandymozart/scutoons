//! The Canvas float's wildcard details and a master's try-on (#1176 unit 2): the host shows what the core returns.
use super::*;
use crate::story::replay::wildcards::{store_master, MASTER};
use deck_ui::story_editor::{ChapterKey, Pick};

/// The wildcards fixture's chapter open, the master stored and used as the instance of `story-fixture/render`,
/// the slot selected.
fn story() -> Story {
    let mut story = Story::default();
    story.load_fixture(include_str!("../../../ui/src/story_editor/fixtures/wildcards.json")).unwrap();
    story.pick(Pick::Toon("catpope".into()));
    story.pick(Pick::Season(1));
    story.pick(Pick::Chapter(ChapterKey { toon: "catpope".into(), number: 3 }));
    story.pick(Pick::Scene("story-fixture".into()));
    assert!(story.edit_chapter("Use the master", store_master), "the master lands in the draft");
    story.pick(Pick::Representation("render".into()));
    story
}

#[test]
fn in_its_slot_a_wildcards_card_reads_what_it_stands_for_here_and_no_try_on_is_offered() {
    let mut story = story();
    assert!(story.open_canvas());
    let mut canvas = StoryCanvas::default();
    canvas.sync(&story);
    assert_eq!(canvas.node_detail("canon"), Some("here: blocking"));
    assert_eq!(canvas.node_detail("here"), Some("here: render"));
    assert!(canvas.master.is_none());
    assert_eq!(canvas.usage.label.as_deref(), Some("Instance of Script to video"));
}

#[test]
fn a_master_opened_with_no_slot_reads_unresolved_refuses_run_and_offers_the_slots_to_try_it_on() {
    let mut story = story();
    assert!(story.open_master(MASTER));
    assert!(story.canvas_open() && story.canvas_slot().is_none());
    let mut canvas = StoryCanvas::default();
    canvas.sync(&story);
    assert_eq!(canvas.node_detail("canon"), Some("unresolved"));
    assert_eq!(canvas.node_detail("here"), Some("unresolved"));
    let master = canvas.master.as_ref().expect("the core's master");
    assert_eq!(master.try_on(), Some(result_master::TRY_ON));
    assert_eq!(master.label(), "Master Script to video · no slot");
    assert!(!canvas.usage.editable);
    // the by-hand play is refused with the core's sentence: the wildcards stand for nothing here
    let fire = canvas.run_end().expect("the master keeps its by-hand event");
    canvas.fire(&mut story, fire);
    assert_eq!(
        story.status.as_deref(),
        Some("This scene's canon, This slot stand for nothing without a slot: pick a slot to try it on.")
    );
    // the try-on lists the slot that uses it; choosing it opens the canvas there
    assert!(canvas.offer_try_on(&mut story, (0.0, 0.0)));
    let rows: Vec<_> = canvas.menu.as_ref().unwrap().rows.iter().map(|(_, a)| a.clone()).collect();
    let [Action::TryOn(slot)] = rows.as_slice() else { panic!("one try-on row") };
    assert_eq!(slot.label, "story-fixture · render");
    assert!(story.try_on(&slot.scene, &slot.representation));
    assert_eq!(story.canvas_slot().map(|s| s.representation.as_str()), Some("render"));
    assert_eq!(story.canvas_master(), None);
    canvas.sync(&story);
    assert!(canvas.master.is_none());
    assert_eq!(canvas.node_detail("canon"), Some("here: blocking"));
}

#[test]
fn a_master_without_wildcards_offers_no_try_on_and_its_right_click_says_it_is_shown_as_stored() {
    let mut story = story();
    assert!(story.open_master(builtin::RENDER));
    let mut canvas = StoryCanvas::default();
    canvas.sync(&story);
    let master = canvas.master.as_ref().expect("the shipped Render opens as a master");
    assert_eq!(master.try_on(), None);
    assert!(canvas.context(&mut story, (0.0, 0.0)));
    assert!(canvas.menu.is_none());
    assert_eq!(story.status.as_deref(), Some(result_master::READ_ONLY));
}
