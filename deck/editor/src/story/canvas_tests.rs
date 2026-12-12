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
    assert_eq!(canvas.label(), Some("Instance of Script to video"));
    assert!(!canvas.read_only(&mut story), "an instance in its slot takes changes: the core says what each is");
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
    let (master_label, offer) = (canvas.said(&story).label, canvas.said(&story).buttons);
    assert_eq!(master_label.as_deref(), Some("Master Script to video · no slot"));
    assert!(matches!(offer.as_slice(), [(HeadButton::TryOn, result_master::TRY_ON)]), "the try-on where Run would be");
    assert!(canvas.read_only(&mut story));
    assert_eq!(story.status.as_deref(), Some(result_master::READ_ONLY));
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
    assert!(story.open_master(deck_spores::builtin::RENDER));
    let mut canvas = StoryCanvas::default();
    canvas.sync(&story);
    let master = canvas.master.as_ref().expect("the shipped Render opens as a master");
    assert_eq!(master.try_on(), None);
    assert!(canvas.context_with_library(&mut story, (0.0, 0.0), &[]));
    assert!(canvas.menu.is_none());
    assert_eq!(story.status.as_deref(), Some(result_master::READ_ONLY));
}

/// MASTERS.md rule 7: the editor sends its gesture to the core, which lays an added spore over the master and makes a
/// copy of the slot's canvas for a change of the master's own weave – one undo step each.
#[test]
fn taking_out_a_masters_spore_on_an_instance_makes_the_slots_canvas_a_copy() {
    let mut story = story();
    assert!(story.open_canvas());
    let mut canvas = StoryCanvas::default();
    canvas.sync(&story);
    let nothing = canvas_edit::Command::Remove { ids: vec!["no-such-spore".into()] };
    assert!(!canvas.canvas_command(&mut story, nothing));
    canvas.sync(&story);
    assert_eq!(canvas.label(), Some("Instance of Script to video"), "a change of nothing makes no copy");
    assert!(canvas.canvas_command(&mut story, canvas_edit::Command::Remove { ids: vec!["canon".into()] }));
    canvas.sync(&story);
    assert_eq!(canvas.label(), Some("copy of Script to video v1"));
    assert_eq!(canvas.node_detail("canon"), None);
    assert_eq!(canvas.node_detail("here"), Some("here: render"));
    let master = result_story::canvas_doc(story.canvas_doc().unwrap(), MASTER).unwrap().unwrap();
    assert!(master.spores.iter().any(|spore| spore.id == "canon"), "the master keeps its spore");
}

/// The head never draws the use's words over its controls: in a narrow float they take a row of their own.
#[test]
fn the_heads_words_stand_clear_of_its_controls_at_every_width() {
    let mut story = story();
    assert!(story.open_canvas());
    let t = Tokens::new(deck_kit::base::tokens::Theme::Day, 14.0);
    let mut canvas = StoryCanvas::default();
    for w in [300.0, 476.0, 1200.0] {
        let area = Rect { x: 0.0, y: 0.0, w, h: 400.0 };
        let mut d = DrawList::new(0.6);
        canvas.draw(&story, &mut d, &t, area, (-1.0, -1.0));
        assert!(d.texts().contains(&"Instance of Script to video"), "{w}: {:?}", d.texts());
        let controls = canvas.host.hits.iter().filter(|(_, hit)| matches!(hit, Hit::Flow(_) | Hit::Fit | Hit::Note));
        let end = controls.map(|(r, _)| r.x + r.w).fold(0.0, f32::max);
        let row = canvas.host.hits.iter().find(|(_, hit)| matches!(hit, Hit::Canvas)).map(|(r, _)| r.y).unwrap();
        let said = canvas.said(&story).width(&d, &t);
        assert!(w - said >= end || row >= 2.0 * t.size.row, "{w}: the words ({said}) lie over the controls (to {end})");
    }
}

/// #1208 U2: the slot host feeds the Library items it holds into the one add list; the fixture item is a row.
#[test]
fn a_library_item_is_in_the_slots_add_rows() {
    let mut story = story();
    assert!(story.open_canvas());
    let mut canvas = StoryCanvas::default();
    canvas.sync(&story);
    let library = [registry::LibraryItem { toon: "catpope".into(), item: "scene:nave".into(), label: "Nave".into() }];
    assert!(canvas.offer_add(&story, None, (12.0, 10.0), &library));
    let ask = canvas.take_add().expect("the add menu opens");
    let (candidate, addition) = {
        let row = ask.list.rows.iter().find(|row| row.addition.spore_kind == "library:catpope/scene:nave")
            .expect("the Library item is one of menu::add_rows' rows");
        assert_eq!(row.label, "catpope · Nave");
        assert!(row.addable(), "{}", row.shown_detail());
        (row.candidate.clone(), row.addition.clone())
    };
    assert!(canvas.add_row(&mut story, ask.near.clone(), &candidate, addition.wire), "the slot host lands the picked candidate");
    canvas.sync(&story);
    let drawn = canvas.host.drawn.as_ref().expect("the canvas projects after the add");
    assert!(drawn.weave.spores.iter().any(|spore| spore.kind == protocol::spore_checks::LIBRARY_SOURCE), "the Library source is projected");
}

/// #1225 unit 11: Render's preset item offers every deck-video preset, and the chosen one lands on the canvas where
/// the next run reads it.
#[test]
fn the_renders_preset_offers_the_presets_and_the_chosen_one_is_stored() {
    let mut story = story();
    assert!(story.open_canvas());
    let mut canvas = StoryCanvas::default();
    canvas.sync(&story);
    canvas.offer_text(&mut story, "render".into(), "preset".into(), (0.0, 0.0));
    let mut shown: Vec<(String, bool)> = canvas
        .menu
        .as_ref()
        .expect("the preset menu opens")
        .rows
        .iter()
        .map(|(row, action)| match action {
            Action::Text { spore, item, text, .. } => {
                assert_eq!(spore, "render");
                assert_eq!(item, "preset");
                (text.clone(), row.enabled)
            }
            _ => panic!("a preset row"),
        })
        .collect();
    shown.sort();
    assert_eq!(
        shown,
        [
            ("edit-prores".to_string(), true),
            ("master-png".to_string(), true),
            ("share".to_string(), false),
        ],
        "every preset is offered, the stored one is the row already set"
    );
    // pick master-png on the row the menu drew
    let menu = canvas.menu.as_mut().unwrap();
    menu.rects = (0..menu.rows.len()).map(|i| Rect { x: 0.0, y: i as f32 * 20.0, w: 100.0, h: 20.0 }).collect();
    assert!(canvas.press(&mut story, (50.0, 21.0), false));
    assert!(story.status.is_none(), "{:?}", story.status);
    // the overwrite is stored on the slot; the run reads the chosen name
    let chapter = story.chapter_key().expect("the chapter").address();
    let doc = story.canvas_doc().expect("the chapter draft");
    let weave = result_story::project(doc, &chapter, "story-fixture", "render", "render").unwrap();
    let render = weave.spores.iter().find(|spore| spore.id == "render").unwrap();
    assert_eq!(deck_spores::builtin::render_preset(render), "master-png");
}

/// #1198 unit 3: a running loop's card reads its round and offers the Stop; a press on it stops the loop in the
/// core, and the next projection reads how far it got with no Stop left.
#[test]
fn a_running_loops_card_reads_its_round_and_its_stop_stops_it() {
    let mut story = loop_story();
    let mut canvas = StoryCanvas::default();
    let t = Tokens::new(deck_kit::base::tokens::Theme::Night, 16.0);
    let mut d = DrawList::new(0.6);
    let area = Rect { x: 0.0, y: 0.0, w: 1440.0, h: 900.0 };
    canvas.draw(&story, &mut d, &t, area, (-1.0, -1.0));
    assert_eq!(canvas.node_detail("around"), Some("round 2 of 3"), "the projection's round line is the card's word");
    let row = stop_row(&canvas).expect("the Stop row on the loop's card");
    assert!(canvas.press(&mut story, (row.x + row.w * 0.5, row.y + row.h * 0.5), false));
    canvas.release_with_library(&mut story, &[]);
    canvas.sync(&story);
    assert_eq!(canvas.node_detail("around"), Some("stopped by hand after 2 rounds"), "the card says how far it got");
    // the hits are the drawn card's: draw the stopped card again and it offers no Stop
    canvas.draw(&story, &mut d, &t, area, (-1.0, -1.0));
    assert!(stop_row(&canvas).is_none(), "a stopped loop offers no Stop: {:?}", story.status);
    // the core's state, read back from the draft
    let chapter = story.chapter_key().expect("the chapter").address();
    let results = result_story::results(story.canvas_doc().unwrap(), &chapter, "story-25", "blocking").unwrap().unwrap();
    assert_eq!(results.loop_run("around").map(|run| (run.round, run.phase)), Some((2, deck_spores::results::LoopPhase::Stopped)));
}

/// The Stop row as the canvas drew the loop spore's card ("around"), not the By hand card's own choice rows.
fn stop_row(canvas: &StoryCanvas) -> Option<Rect> {
    let node = canvas.host.drawn.as_ref()?.graph.nodes.iter().position(|node| node.id == "around")?;
    canvas
        .host
        .hits
        .iter()
        .find(|(_, hit)| matches!(hit, Hit::Control(index, _, protocol::spore_network::Control::Button) if *index == node))
        .map(|(row, _)| *row)
}

/// The loop fixture: story-25's blocking is an instance of "Script to scene" with a loop spore of three rounds
/// between By hand and Render, seeded running at round 2 (as a run of a loop without an end would leave it).
fn loop_story() -> Story {
    let mut story = Story::default();
    story
        .load_native_fixture(include_str!("../../../ui/src/story_editor/fixtures/loops.json"))
        .unwrap();
    story.open_chapter(ChapterKey::parse("chapter:catpope:3").unwrap());
    story.pick(Pick::Scene("story-25".into()));
    story.pick(Pick::Representation("blocking".into()));
    assert!(story.open_canvas());
    story
}

