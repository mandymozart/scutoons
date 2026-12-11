//! The Inspector beside a canvas: it follows the canvas's selection once a press lands there, gives the
//! Inspector back on a press elsewhere, and writes a line through the host's core and the one chapter-draft save.
//! The core here is a stand-in over the chapter draft's `own_values`; the real one is deck-spores (deck-editor tests).
use super::*;
use deck_kit::base::draw::{DrawList, Rect};
use deck_kit::base::tokens::{Theme, Tokens, BASE};
use serde_json::{json, Value};

const FIXTURE: &str = include_str!("fixtures/shots.json");
const CHAPTER: &str = "chapter:catpope:3";
const SCENE: &str = "story-fixture";

fn level(slot: &CanvasSlot) -> String {
    format!("{}/{}", slot.scene, slot.representation)
}

fn stand_in(doc: &Value, _: &str, slot: &CanvasSlot, id: &str) -> Result<Option<Beside>, String> {
    match id {
        "prompt" => {
            let own = &doc["own_values"][level(slot)]["extra"];
            let lines = ["first", "second"]
                .iter()
                .map(|part| {
                    let value = own.get(*part).and_then(Value::as_str).map(str::to_string);
                    OwnLine { part: Some(part.to_string()), missing: value.is_none(), value }
                })
                .collect::<Vec<_>>();
            let problems = lines.iter().filter(|l| l.missing).map(|l| format!("{{extra}} has no value for {}", l.part.as_deref().unwrap())).collect();
            Ok(Some(Beside::Values(SporeValues { spore: id.into(), label: "Prompt".into(), names: vec![OwnName { name: "extra".into(), lines, given: false }], problems, verdict: None })))
        }
        "result.1" => Ok(Some(Beside::Version(VersionView {
            key: id.into(),
            label: "Version 1".into(),
            rows: vec![("Result".into(), "scene:fixture-main".into())],
            open: Some("scene:fixture-main".into()),
        }))),
        "broken" => Err("The slot's own values are broken".into()),
        _ => Ok(None),
    }
}

fn write(doc: &mut Value, slot: &CanvasSlot, name: &str, part: Option<&str>, text: Option<&str>) -> Result<bool, String> {
    let part = part.ok_or("a line for each shot")?;
    let own = &mut doc["own_values"][level(slot)][name];
    match text {
        Some(text) if own.get(part).and_then(Value::as_str) == Some(text) => Ok(false),
        Some(text) => {
            own[part] = json!(text);
            Ok(true)
        }
        None => Ok(own.as_object_mut().and_then(|o| o.remove(part)).is_some()),
    }
}

/// the stand-in keeps a condition's expression in the chapter draft as the core keeps it on the canvas
fn no_text(doc: &mut Value, chapter: &str, slot: &CanvasSlot, spore: &str, text: &str) -> Result<bool, String> {
    assert_eq!(chapter, CHAPTER);
    let at = &mut doc["expressions"][level(slot)][spore];
    if at.as_str() == Some(text) {
        return Ok(false);
    }
    *at = json!(text);
    Ok(true)
}

/// the shots fixture, shot `first` picked, its picture slot's canvas open
fn beside_a_canvas() -> Story {
    let mut story = Story::default().with_canvas_core(CanvasCore { beside: stand_in, own: write, text: no_text });
    story.load_native_fixture(FIXTURE).unwrap();
    let chapter = ChapterKey::parse(CHAPTER).unwrap();
    story.open_chapter(chapter.clone());
    story.open_linked_scene(&chapter, SCENE).unwrap();
    let key = ShotKey { scene: SCENE.into(), shot: "first".into() };
    story.pick(Pick::Shot(key.clone()));
    assert!(story.open_shot_canvas(&key));
    story
}

fn draw(story: &Story) -> Vec<(Rect, InspectorPress)> {
    let t = Tokens::new(Theme::Night, BASE);
    let mut d = DrawList::new(0.6);
    let mut hits = Vec::new();
    story.draw_inspector(&mut d, &t, Rect { x: 0.0, y: 0.0, w: t.size.rem(16.0), h: 2000.0 }, &mut hits);
    hits
}

fn press(story: &mut Story, press: &InspectorPress) -> InspectorAnswer {
    let hits = draw(story);
    let r = hits.iter().find(|(_, p)| p == press).map(|(r, _)| *r).unwrap_or_else(|| panic!("no drawn {press:?}"));
    story.inspector_press(inspector_hit(&hits, r.x + r.w * 0.5, r.y + r.h * 0.5).unwrap())
}

/// the slot's own values as the fixture's chapter draft saved them
fn saved_own(story: &mut Story) -> Value {
    story.finish_fixture_timeline_saves();
    let saved: Value = serde_json::from_str(&story.saved_fixture().expect("a saved chapter draft")).unwrap();
    saved["chapters"][CHAPTER]["own_values"]["story-fixture/shots/first/asset"]["extra"].clone()
}

fn values(story: &Story) -> SporeValues {
    match story.canvas_inspector().and_then(|view| view.shown) {
        Some(Beside::Values(values)) => values,
        other => panic!("no values beside the canvas: {other:?}"),
    }
}

#[test]
fn the_inspector_follows_the_canvas_after_a_press_there_and_comes_back_on_a_press_elsewhere() {
    let mut story = beside_a_canvas();
    // the canvas opened: the shot's Inspector stays until a press lands on the canvas
    assert!(story.canvas_inspector().is_none());
    assert!(draw(&story).iter().any(|(_, p)| *p == InspectorPress::PictureCanvas));
    // nothing selected there: nothing at all
    story.canvas_selected(&[]);
    assert_eq!(story.canvas_inspector(), Some(BesideView { shown: None, error: None, typing: None, review: None }));
    assert!(draw(&story).is_empty());
    // several selected: nothing either; one: its values, a line each, the missing ones said
    story.canvas_selected(&["prompt".into(), "render".into()]);
    assert!(story.canvas_inspector().unwrap().shown.is_none());
    story.canvas_selected(&["prompt".into()]);
    let shown = values(&story);
    assert_eq!(shown.names[0].lines.len(), 2);
    assert_eq!(shown.problems.len(), 2);
    assert!(story.inspector_rows() >= 1 + 1 + 2 + 2);
    // a spore without values shows nothing; a broken read says why
    story.canvas_selected(&["render".into()]);
    assert!(story.canvas_inspector().unwrap().shown.is_none());
    story.canvas_selected(&["broken".into()]);
    assert_eq!(story.canvas_inspector().unwrap().error.as_deref(), Some("The slot's own values are broken"));
    // a press in the tree or on the timeline gives the Inspector back
    story.leave_canvas_selection();
    assert!(story.canvas_inspector().is_none() && story.shot_inspector().is_some());
    // the canvas closed: nothing follows it
    story.canvas_selected(&["prompt".into()]);
    story.close_canvas();
    assert!(!story.follows_canvas() && story.canvas_inspector().is_none());
}

#[test]
fn a_typed_line_is_this_shots_own_value_and_is_taken_back_again() {
    let mut story = beside_a_canvas();
    story.canvas_selected(&["prompt".into()]);
    let line = |at| InspectorPress::OwnCursor { name: "extra".into(), part: Some("second".into()), at };
    press(&mut story, &line(0));
    assert_eq!(story.text_field().map(|f| f.text.as_str()), Some(""));
    for c in ["r", "a", "i", "n"] {
        story.edit_text_field(|field| field.insert(c));
    }
    assert_eq!(saved_own(&mut story), json!({ "second": "rain" }));
    let shown = values(&story);
    assert_eq!(shown.names[0].lines[1].value.as_deref(), Some("rain"));
    assert_eq!(shown.problems.len(), 1, "only the first shot misses its value now");
    assert_eq!(story.canvas_inspector().unwrap().typing.map(|t| t.text), Some("rain".into()));
    // Enter ends the typing, the value stays
    story.edit_text_field(|field| field.insert("\n"));
    assert!(story.text_field().is_none());
    assert_eq!(saved_own(&mut story), json!({ "second": "rain" }));
    // the line's clear takes it back: the master's again, missing
    assert_eq!(press(&mut story, &InspectorPress::OwnClear { name: "extra".into(), part: Some("second".into()) }), InspectorAnswer::Edited);
    assert_eq!(saved_own(&mut story), json!({}));
    assert!(values(&story).names[0].lines[1].missing);
    assert!(!draw(&story).iter().any(|(_, p)| matches!(p, InspectorPress::OwnClear { .. })), "nothing to take back");
    // another selection lets go of a line being typed
    press(&mut story, &line(0));
    story.canvas_selected(&["result.1".into()]);
    assert!(story.text_field().is_none());
}

#[test]
fn a_conditions_expression_is_typed_in_place_and_kept_as_typed() {
    let mut story = beside_a_canvas();
    assert!(story.expression_typing().is_none());
    story.canvas_selected(&["when".into()]);
    story.begin_expression("when", "view == \"belief\"");
    assert_eq!(story.expression_typing(), Some(("when", "view == \"belief\"".len())), "the caret at the end");
    assert!(story.text_field().is_some(), "the host's keys reach it");
    // a wrong text is kept too: the card says what is wrong where it was typed
    assert_eq!(story.edit_text_field(|field| field.backspace()), InspectorAnswer::Edited);
    assert_eq!(story.edit_text_field(|field| field.insert("\"")), InspectorAnswer::Edited);
    assert_eq!(story.edit_text_field(|field| field.insert("x")), InspectorAnswer::Edited);
    story.finish_fixture_timeline_saves();
    let kept: Value = serde_json::from_str(&story.saved_fixture().unwrap()).unwrap();
    assert_eq!(kept["chapters"][CHAPTER]["expressions"]["story-fixture/shots/first/asset"]["when"], "view == \"belief\"x", "{kept}");
    // Enter ends the typing; another selection would have too
    story.edit_text_field(|field| field.insert("\n"));
    assert!(story.expression_typing().is_none() && story.text_field().is_none());
}

#[test]
fn a_selected_version_shows_its_result_and_opens_its_scene() {
    let mut story = beside_a_canvas();
    story.canvas_selected(&["result.1".into()]);
    let Some(Beside::Version(version)) = story.canvas_inspector().unwrap().shown else { panic!("no version") };
    assert_eq!(version.rows, [("Result".to_string(), "scene:fixture-main".to_string())]);
    let open = InspectorPress::OpenResult("scene:fixture-main".into());
    assert_eq!(press(&mut story, &open), InspectorAnswer::Open("scene:fixture-main".into()));
    assert_eq!(story.open_request.as_deref(), Some("scene:fixture-main"));
}

/// The one review section (U8) beside a canvas: a master's changes while nothing is selected, the presses handed to the
/// host, "Done" once nothing waits.
#[test]
fn a_masters_review_stands_beside_the_canvas_while_nothing_is_selected() {
    use super::{ReviewAction, ReviewFate, ReviewOf, ReviewRow, ReviewSaid, ReviewSection};
    let mut story = beside_a_canvas();
    let at = vec!["variables".to_string()];
    let change = ReviewRow {
        at: at.clone(),
        kind: deck_story::story::FollowKind::Pieces,
        fate: ReviewFate::Waiting,
        was: Some("extra".into()),
        now: Some("none".into()),
        said: Some(ReviewSaid { what: "changed", place: "Names".into(), yours: None }),
    };
    let section = ReviewSection {
        of: ReviewOf::Master,
        base: "Shot picture v5".into(),
        seen: None,
        follow: None,
        waiting: vec![change.clone()],
        not_taken: Vec::new(),
        taken: Vec::new(),
        picked: None,
        notes: vec!["Kept, no longer read: extra".into()],
    };
    story.show_canvas_review(Some(section.clone()));
    story.canvas_selected(&["prompt".into()]);
    assert!(story.canvas_inspector().unwrap().review.is_none(), "a selected spore shows its values");
    story.canvas_selected(&[]);
    press(&mut story, &InspectorPress::ReviewPick(at.clone()));
    assert_eq!(story.canvas_inspector().unwrap().review.unwrap().picked, Some(at.clone()));
    assert!(!draw(&story).iter().any(|(_, p)| matches!(p, InspectorPress::ReviewFollow { .. })), "a master's changes are always asked");
    press(&mut story, &InspectorPress::ReviewAnswer { at: at.clone(), take: false });
    press(&mut story, &InspectorPress::ReviewTakeAll);
    assert_eq!(story.take_canvas_review(), [ReviewAction::Keep { at: at.clone() }, ReviewAction::TakeAll]);
    assert!(story.take_review_edits().is_empty(), "no scene row is asked");
    let left = ReviewRow { fate: ReviewFate::NotTaken, ..change };
    story.show_canvas_review(Some(ReviewSection { waiting: Vec::new(), not_taken: vec![left], ..section }));
    assert!(!draw(&story).iter().any(|(_, p)| *p == InspectorPress::ReviewTakeAll));
    press(&mut story, &InspectorPress::Reviewed);
    assert_eq!(story.take_canvas_review(), [ReviewAction::Reviewed]);
}
