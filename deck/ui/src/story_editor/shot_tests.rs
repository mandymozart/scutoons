//! The shot Inspector and the Action lane (#1184, U16), through real presses and keys on the shots fixture.
use super::*;
use deck_kit::base::draw::{DrawList, Rect};
use deck_kit::base::tokens::{Theme, Tokens, BASE};
use serde_json::Value;

const FIXTURE: &str = include_str!("fixtures/shots.json");
const CHAPTER: &str = "chapter:catpope:3";
const SCENE: &str = "story-fixture";

fn key(shot: &str) -> ShotKey {
    ShotKey { scene: SCENE.into(), shot: shot.into() }
}

/// the shots fixture, its story scene open on the Shots level, `shot` picked as on the timeline
fn picked(shot: &str) -> Story {
    let mut story = Story::default();
    story.load_native_fixture(FIXTURE).unwrap();
    let chapter = ChapterKey::parse(CHAPTER).unwrap();
    story.open_chapter(chapter.clone());
    story.open_linked_scene(&chapter, SCENE).unwrap();
    story.pick(Pick::Shot(key(shot)));
    story
}

fn stored_shot(story: &Story, index: usize) -> Value {
    let saved: Value = serde_json::from_str(&story.saved_fixture().expect("a saved chapter draft")).unwrap();
    saved["chapters"][CHAPTER]["scenes"][0]["shots"][index].clone()
}

fn fixture_shot(index: usize) -> Value {
    let fixture: Value = serde_json::from_str(FIXTURE).unwrap();
    fixture["chapters"][CHAPTER]["scenes"][0]["shots"][index].clone()
}

/// every key of a stored shot but `except`
fn others(shot: &Value, except: &[&str]) -> serde_json::Map<String, Value> {
    let mut rest = shot.as_object().unwrap().clone();
    rest.retain(|key, _| !except.contains(&key.as_str()));
    rest
}

/// the Inspector drawn as the host draws it; its hits
fn draw(story: &Story) -> (DrawList, Vec<(Rect, InspectorPress)>) {
    let t = Tokens::new(Theme::Night, BASE);
    let mut d = DrawList::new(0.6);
    let mut hits = Vec::new();
    story.draw_inspector(&mut d, &t, Rect { x: 0.0, y: 0.0, w: t.size.rem(16.0), h: 2000.0 }, &mut hits);
    (d, hits)
}

/// a press where the Inspector drew `press`, as the host routes a click
fn press(story: &mut Story, press: &InspectorPress) -> InspectorAnswer {
    let (_, hits) = draw(story);
    let r = hits.iter().find(|(_, p)| p == press).map(|(r, _)| *r).unwrap_or_else(|| panic!("no drawn {press:?}"));
    let found = inspector_hit(&hits, r.x + r.w * 0.5, r.y + r.h * 0.5).unwrap();
    story.inspector_press(found)
}

#[test]
fn a_picked_shot_shows_its_camera_length_action_and_view_and_nothing_of_the_storyboard() {
    let story = picked("first");
    let view = story.shot_inspector().unwrap();
    assert_eq!(view.key, key("first"));
    assert_eq!(view.camera.as_deref(), Some("wide"));
    assert_eq!(view.length, Some(4.0));
    assert_eq!(view.locales, ["de", "en"], "the chapter's languages");
    assert_eq!((view.locale.as_str(), view.action.as_str()), ("de", "Kommt herein."));
    assert_eq!(view.view, Some("belief"));
    let (d, hits) = draw(&story);
    let texts = d.texts();
    for shown in ["SHOT FIRST", "Camera", "wide", "4 s", "ACTION", "de", "en", "Kommt herein.", "View", "real", "belief", "narration", "memory"] {
        assert!(texts.contains(&shown), "{shown} in {texts:?}");
    }
    // the owner's word: no prompt, light, review, note or other storyboard field
    for gone in ["a cat in a doorway", "prompt", "light", "review", "note", "keep", "change", "figures", "drawn", "viewport", "9:16", "hold"] {
        assert!(!texts.iter().any(|text| text.to_lowercase().contains(gone)), "{gone} in {texts:?}");
    }
    assert!(hits.iter().any(|(_, p)| *p == InspectorPress::View(Some("memory"))));
    // a shot without a view shows none picked; a plain action offers no languages
    let second = picked("second").shot_inspector().unwrap();
    assert_eq!(second.view, None);
    let third = picked("third").shot_inspector().unwrap();
    assert!(third.locales.is_empty());
    assert_eq!(third.action, "Turns.");
    // a representation picked: the Inspector is the representation's again
    let mut story = picked("first");
    story.pick(Pick::Representation("blocking".into()));
    assert!(story.shot_inspector().is_none());
    assert!(story.inspector().is_some());
}

#[test]
fn an_action_typed_lands_in_the_chapter_draft_in_its_language_and_every_other_key_stays() {
    let mut story = picked("first");
    let before = fixture_shot(0);
    assert_eq!(press(&mut story, &InspectorPress::ActionLocale("en".into())), InspectorAnswer::Edited);
    assert_eq!(story.shot_inspector().unwrap().action, "Walks in.");
    let end = "Walks in.".len();
    press(&mut story, &InspectorPress::ActionCursor(end));
    assert_eq!(story.text_field().unwrap().cursor, end);
    for key in [" ", "S", "l", "o", "w", "l", "y", "."] {
        assert_eq!(story.edit_text_field(|field| field.insert(key)), InspectorAnswer::Edited);
    }
    assert_eq!(story.shot_inspector().unwrap().action, "Walks in. Slowly.");
    story.finish_fixture_timeline_saves();
    let after = stored_shot(&story, 0);
    assert_eq!(after["action"], serde_json::json!({ "de": "Kommt herein.", "en": "Walks in. Slowly." }));
    assert_eq!(others(&after, &["action"]), others(&before, &["action"]), "no other key of the shot moves");
    assert_eq!(
        serde_json::to_string(&others(&after, &["action"])).unwrap(),
        serde_json::to_string(&others(&before, &["action"])).unwrap(),
        "byte for byte"
    );
    // the other shots are untouched
    for index in 1..5 {
        assert_eq!(stored_shot(&story, index), fixture_shot(index));
    }
    // the field blurs; the drawn text is the stored one
    story.blur_text_field();
    assert!(story.text_field().is_none());
    assert!(draw(&story).0.texts().contains(&"Walks in. Slowly."));
}

#[test]
fn a_plain_action_is_written_back_as_one_text() {
    let mut story = picked("third");
    press(&mut story, &InspectorPress::EditAction);
    story.edit_text_field(|field| {
        field.select_all();
        field.insert("Dreht sich um.");
    });
    story.finish_fixture_timeline_saves();
    assert_eq!(stored_shot(&story, 2)["action"], "Dreht sich um.");
    assert_eq!(others(&stored_shot(&story, 2), &["action"]), others(&fixture_shot(2), &["action"]));
}

#[test]
fn a_view_picked_and_picked_again_writes_only_the_view() {
    let mut story = picked("first");
    let before = fixture_shot(0);
    assert_eq!(press(&mut story, &InspectorPress::View(Some("narration"))), InspectorAnswer::Edited);
    assert_eq!(story.shot_inspector().unwrap().view, Some("narration"));
    story.finish_fixture_timeline_saves();
    let after = stored_shot(&story, 0);
    assert_eq!(after["view"], "narration");
    assert_eq!(others(&after, &["view"]), others(&before, &["view"]));
    // the picked one again: the shot has none
    assert_eq!(press(&mut story, &InspectorPress::View(Some("narration"))), InspectorAnswer::Edited);
    story.finish_fixture_timeline_saves();
    let after = stored_shot(&story, 0);
    assert!(after.get("view").is_none());
    assert_eq!(others(&after, &["view"]), others(&before, &["view"]));
    // a shot without a view takes one
    let mut story = picked("second");
    press(&mut story, &InspectorPress::View(Some("real")));
    story.finish_fixture_timeline_saves();
    assert_eq!(stored_shot(&story, 1)["view"], "real");
}

#[test]
fn the_action_lane_reads_each_shots_action_under_it_the_picked_brighter() {
    let story = picked("second");
    let mut controls = Controls::default();
    let t = Tokens::new(Theme::Night, BASE);
    let mut d = DrawList::new(0.6);
    let area = Rect { x: 0.0, y: 0.0, w: 1200.0, h: 800.0 };
    controls.draw_native_timeline(&story, &mut d, &t, area, (-1.0, -1.0), 0.0);
    let texts = d.texts();
    assert!(texts.contains(&"Action"), "{texts:?}");
    let probe = controls.timeline_probe().unwrap();
    let actions = probe["actions"].as_array().unwrap();
    let read: Vec<(&str, bool)> = actions.iter().map(|a| (a["text"].as_str().unwrap(), a["picked"].as_bool().unwrap())).collect();
    // read along the chapter's languages (de first); a plain text as it is; one only in English in English
    assert_eq!(read, [("Kommt herein.", false), ("Schaut auf.", true), ("Turns.", false), ("Sitzt.", false), ("Waits.", false)]);
    let clips = probe["clips"].as_array().unwrap();
    for (action, clip) in actions.iter().zip(clips) {
        assert_eq!((action["start"].as_f64(), action["end"].as_f64()), (clip["start"].as_f64(), clip["end"].as_f64()), "under its shot");
        let (a, c) = (&action["rect"], &clip["rect"]);
        if let (Some(a), Some(c)) = (a.as_array(), c.as_array()) {
            assert!(a[1].as_f64() > c[1].as_f64(), "the lane under the Shots lane");
        }
    }
    // read only: a press on the lane edits nothing
    let rect = actions[0]["rect"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap() as f32).collect::<Vec<_>>();
    let mut story = story;
    controls.press_at(&mut story, (rect[0] + rect[2] * 0.5, rect[1] + rect[3] * 0.5), false, 0);
    assert!(story.saved_fixture().is_none());
    assert!(story.finish_fixture_timeline_saves().is_empty() && story.saved_fixture().is_none());
}

#[test]
fn the_shots_picture_is_a_slot_its_library_and_canvas_the_one_machinery() {
    let mut story = picked("first");
    assert_eq!(story.shot_inspector().unwrap().picture.as_deref(), Some("image:cat/first.png"));
    let (d, hits) = draw(&story);
    let texts = d.texts();
    for shown in ["PICTURE", "Library", "Canvas"] {
        assert!(texts.contains(&shown), "{shown} in {texts:?}");
    }
    let fitted = |text: &&str| *text == "image:cat/first.png" || (text.starts_with("image:cat/") && text.ends_with('…'));
    assert!(texts.iter().any(fitted), "the slot's file, fitted to the row: {texts:?}");
    assert!(hits.iter().any(|(_, p)| *p == InspectorPress::PictureRow), "the row a file is dropped on");
    // Library: the host's pick is asked for this shot's slot; nothing is written here
    press(&mut story, &InspectorPress::PictureLibrary);
    assert_eq!(story.picture_request, Some(key("first")));
    assert!(story.finish_fixture_timeline_saves().is_empty() && story.saved_fixture().is_none());
    // Canvas: the slot's canvas opens on `shots/<id>/asset`, as a slice's opens on its path
    assert_eq!(press(&mut story, &InspectorPress::PictureCanvas), InspectorAnswer::Canvas);
    assert_eq!(story.canvas_slot(), Some(&CanvasSlot { scene: SCENE.into(), representation: "shots/first/asset".into() }));
    // a shot without a picture says none
    assert_eq!(picked("second").shot_inspector().unwrap().picture, None);
}

#[test]
fn the_way_in_is_the_shown_scenes_read_and_its_presses_are_asked_of_the_host() {
    let mut story = picked("second");
    assert_eq!(story.way_in_wanted(), Some(("fixture-main".into(), "close".into())), "the shown scene and the shot's camera");
    assert_eq!(story.shot_inspector().unwrap().way_in, None, "nothing shown before the host read it");
    let read = WayIn { scene: "fixture-main".into(), camera: "close".into(), kinds: vec!["cut", "glide"], on: 1, length: Some("2 bars".into()), editable: true };
    story.receive_way_in(Some(read.clone()));
    assert_eq!(story.shot_inspector().unwrap().way_in, Some(read.clone()));
    let texts = draw(&story).0.texts().iter().map(|t| t.to_string()).collect::<Vec<_>>();
    for shown in ["WAY IN", "cut", "glide", "2 bars", "Longer"] {
        assert!(texts.iter().any(|t| t == shown), "{shown} in {texts:?}");
    }
    assert_eq!(press(&mut story, &InspectorPress::WayIn(0)), InspectorAnswer::Edited);
    press(&mut story, &InspectorPress::WayInLength(true));
    let asked: Vec<WayInChange> = story.take_way_in_edits().into_iter().map(|e| e.change).collect();
    assert_eq!(asked, [WayInChange::Kind(0), WayInChange::Length(true)]);
    assert!(story.saved_fixture().is_none(), "the host writes the scene's row, nothing here");
    // a scene that follows a base: its way in reads, no chip is pressable
    story.receive_way_in(Some(WayIn { editable: false, ..read }));
    assert!(!draw(&story).1.iter().any(|(_, p)| matches!(p, InspectorPress::WayIn(_))));
    // another shot's reading is not this one's
    story.pick(Pick::Shot(key("first")));
    assert_eq!(story.shot_inspector().unwrap().way_in, None);
}
