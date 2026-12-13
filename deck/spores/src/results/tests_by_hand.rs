// #1182 unit 3: "By hand" runs the shot picked on the timeline or all shots in order. The core offers the choice only
// where the output is made of parts, marks the one the press runs on the card, and says why a run was refused.
use protocol::spore_network::{Control, End, Point, Severity};
use serde_json::Value;

use super::story::by_hand::{self, RunFor};
use super::story::{self, driver};
use super::{ItemId, Part, Results};
use crate::input::{Event, Gesture};
use crate::{view, weave, Hit, State};

const CHAPTER: &str = "chapter:catpope:3";
const SCENE: &str = "story-25";
const PICKED: Option<(&str, &str)> = Some((SCENE, "25-2"));

/// five shots; `blocking` an instance of a master that makes a scene, version 1 picked, `{extra}` set for 25-2 and 25-4;
/// `render` a video on the shipped canvas
fn chapter() -> Value {
    let fixture: Value = serde_json::from_str(include_str!("../../../ui/src/story_editor/fixtures/by-hand.json")).unwrap();
    fixture["chapters"][CHAPTER].clone()
}

fn fire() -> End {
    End { spore: driver::BY_HAND.0.into(), port: driver::BY_HAND.1.into() }
}

fn press(doc: &mut Value, rep: &str, shot: Option<&str>) -> Result<Vec<String>, String> {
    by_hand::press(doc, CHAPTER, SCENE, rep, &fire(), Point { x: 0.0, y: 0.0 }, shot)
}

fn results(doc: &Value, rep: &str) -> Results {
    story::results(doc, CHAPTER, SCENE, rep).unwrap().unwrap()
}

#[test]
fn the_picked_shot_or_all_is_offered_for_a_scene_and_never_for_a_file() {
    let doc = chapter();
    let offer = |picked, wanted| by_hand::offer(&doc, SCENE, "blocking", picked, wanted).unwrap().unwrap();
    assert_eq!(offer(PICKED, RunFor::Picked).shot.as_deref(), Some("25-2"));
    let all = offer(PICKED, RunFor::All);
    assert_eq!((all.picked.as_deref(), all.shot), (Some("25-2"), None), "the shot stays offered beside all");
    for elsewhere in [None, Some((SCENE, "25-9")), Some(("story-26", "25-2"))] {
        let offer = offer(elsewhere, RunFor::Picked);
        assert_eq!((offer.picked, offer.shot), (None, None), "no shot of this story scene is picked: all");
    }
    assert_eq!(by_hand::offer(&doc, SCENE, "render", PICKED, RunFor::Picked), Ok(None), "a video runs whole");
    assert_eq!(by_hand::offer(&doc, SCENE, "canon", PICKED, RunFor::Picked), Ok(None), "no canvas, nothing to run");
}

#[test]
fn the_card_shows_both_choices_and_a_press_on_one_names_it() {
    use deck_kit::base::draw::{DrawList, Rect};
    use deck_kit::base::tokens::{Theme, Tokens, BASE};
    let doc = chapter();
    let mut w = story::project(&doc, CHAPTER, SCENE, "blocking", "blocking").unwrap();
    let plain = weave::graph(&w);
    by_hand::offer(&doc, SCENE, "blocking", PICKED, RunFor::Picked).unwrap().unwrap().show(&mut w);
    let drawn = weave::graph(&w);
    assert_eq!(drawn.weave.problems, plain.weave.problems, "the rows are no ports: nothing new to complain about");
    assert!(drawn.weave.problems.iter().all(|p| p.severity != Severity::Error), "{:?}", drawn.weave.problems);
    assert_eq!(drawn.graph.links.len(), plain.graph.links.len());

    let t = Tokens::new(Theme::Night, BASE);
    let mut d = DrawList::new(0.6);
    let mut state = State::default();
    let area = Rect { x: 0.0, y: 0.0, w: 1600.0, h: 900.0 };
    let canvas = drawn.weave.canvas.clone().unwrap_or_default();
    let laid = view::lay(&t, &mut state, (&drawn.graph, &drawn.frames, &canvas, Some(&drawn.weave)), (-1.0, -1.0), area);
    let lent = view::Lent { weave: Some(&drawn.weave), runtime: drawn.runtime, german: false, flow: None, lifted: None, marked: &[], editing: &|_| None };
    let hits = view::paint(&mut d, &t, &mut state, (&drawn.graph, &laid, &canvas), lent, (-1.0, -1.0));
    let rows: Vec<Hit> = hits.iter().map(|(_, hit)| *hit).filter(|hit| matches!(hit, Hit::Control(_, _, Control::Button))).collect();
    assert_eq!(rows.len(), 2);
    let by_hand = drawn.weave.spores.iter().find(|s| s.id == driver::BY_HAND.0).unwrap();
    let items = &by_hand.interface.as_ref().unwrap().items;
    let shown: Vec<(&str, Option<f64>)> = items[1..].iter().map(|i| (i.label.as_str(), i.value)).collect();
    assert_eq!(shown, [("shot 25-2", Some(1.0)), ("all shots", Some(0.0))]);
    for (hit, wanted) in rows.into_iter().zip([RunFor::Picked, RunFor::All]) {
        let (_, gesture) = state.handle_weave(Event::Press { hit, at: (0.0, 0.0) }, Some(&drawn.weave));
        let Some(Gesture::Fire { item, .. }) = gesture else { panic!("{gesture:?}") };
        assert_eq!(RunFor::of(&item), Some(wanted));
    }
    assert_eq!(RunFor::of(driver::BY_HAND.1), None, "the play is no choice");
}

#[test]
fn one_shot_needs_only_its_own_values_and_a_refused_run_says_why() {
    let mut doc = chapter();
    assert_eq!(press(&mut doc, "blocking", Some("25-2")), Ok(Vec::new()), "25-2 has its value");
    let made = results(&doc, "blocking");
    assert_eq!(made.items().len(), 2);
    let first = ItemId { run: 1, take: None };
    assert_eq!(made.items()[1].part, Some(Part { shot: "25-2".into(), rest: first }));
    assert_eq!(made.picked().map(|item| item.id), Some(first), "the stub's failed take is not picked");

    let one = press(&mut doc, "blocking", Some("25-3")).unwrap();
    assert!(one.len() == 1 && one[0].contains("25-3"), "{one:?}");
    let all = press(&mut doc, "blocking", None).unwrap();
    assert_eq!(all.len(), 3, "a run for all needs every shot's value: {all:?}");
    assert_eq!(all, driver::inputs(&doc, CHAPTER, SCENE, "blocking", None, None).unwrap().refusals, "the driver's words");
    assert_eq!(results(&doc, "blocking").items().len(), 2, "a refused run writes no version");

    // nothing picked to take the other shots from: refused, nothing changed
    doc.as_object_mut().unwrap().remove("spore_results");
    let before = doc.clone();
    assert!(press(&mut doc, "blocking", Some("25-2")).unwrap_err().contains("run all shots first"));
    assert_eq!(doc, before);
}

#[test]
fn a_file_refuses_one_shot_and_runs_whole() {
    let mut doc = chapter();
    assert!(press(&mut doc, "render", Some("25-2")).unwrap_err().contains("always made whole"));
    assert_eq!(press(&mut doc, "render", None), Ok(Vec::new()));
    assert_eq!(results(&doc, "render").items()[0].part, None);
}

/// #1234: the fixture's driver is a Deck driver, not the built-in Render, so a by-hand run lands its own version at the
/// press even where a Render host exists (a native editor): nothing waits for a video the fixture never makes.
#[test]
fn a_by_hand_run_lands_its_version_where_a_render_host_exists() {
    story::render::TEST_HOSTED.with(|hosted| hosted.set(true));
    let mut doc = chapter();
    assert_eq!(press(&mut doc, "blocking", Some("25-2")), Ok(Vec::new()));
    let made = results(&doc, "blocking");
    assert_eq!(made.items().len(), 2, "the run's own version lands at the press: {made:?}");
    let first = ItemId { run: 1, take: None };
    assert_eq!(made.items()[1].part, Some(Part { shot: "25-2".into(), rest: first }), "the run is for 25-2 alone, over version 1");
}
