use super::*;
use deck_kit::base::{draw::{DrawList, Rect}, tokens::{Theme, Tokens, BASE}};
use deck_story::story::SceneLook;
use serde_json::json;

const CHAPTER: &str = "chapter:catpope:3";

fn story_with(change: impl Fn(&mut Value)) -> Story {
    let mut fixture: Value = serde_json::from_str(include_str!("fixtures/looks.json")).unwrap();
    change(&mut fixture["chapters"][CHAPTER]["scenes"][0]);
    let mut story = Story::default();
    story.load_native_fixture(&fixture.to_string()).unwrap();
    story.open_chapter(ChapterKey::parse(CHAPTER).unwrap());
    story.pick(Pick::Scene("story-fixture".into()));
    story.pick(Pick::Representation("blocking".into()));
    story
}

fn shot(id: &str) -> Pick { Pick::Shot(ShotKey { scene: "story-fixture".into(), shot: id.into() }) }

fn act(story: &mut Story, action: CompareAction) -> Option<StageRequest> { story.stage_action(StageAction::Compare(action), &[]) }

fn shown(story: &Story) -> Option<[&str; 2]> { Some(story.comparing(None)?.1.map(|rep| rep.id())) }

fn stage(t: &Tokens) -> StageLayout {
    let area = Rect { x: 0.0, y: 0.0, w: 1200.0, h: 700.0 };
    StageLayout::new(t, area, area, &deck_kit::editor::floats::Floats::new(&[])).unwrap()
}

/// the stage's controls as they are drawn, compare's when it is open
fn drawn(story: &Story) -> (StageHits, CompareLayout) {
    let t = Tokens::new(Theme::Night, BASE);
    let (mut d, mut hits, room) = (DrawList::new(0.6), Vec::new(), stage(&t));
    let layout = story.compare_layout(&t, room);
    if story.comparing(None).is_some() {
        story.draw_compare(&mut d, &t, &layout, (None, [None, None]), (-1.0, -1.0), &mut hits);
    } else {
        story.draw_compare_button(&mut d, &t, room, None, (-1.0, -1.0), &mut hits);
    }
    (hits, layout)
}

fn press(story: &mut Story, of: impl Fn(&CompareAction) -> bool) -> Option<StageRequest> {
    let (hits, _) = drawn(story);
    let (r, _) = hits.iter().find(|(_, action)| matches!(action, StageAction::Compare(action) if of(action))).expect("no such control");
    let action = stage_hit(&hits, r.x + r.w * 0.5, r.y + r.h * 0.5).unwrap();
    story.stage_action(action, &[])
}

#[test]
fn compare_opens_two_variants_of_the_scene_side_by_side_and_changes_either() {
    let mut story = story_with(|scene| {
        scene["representations"] = json!([
            {"kind": "scene", "id": "blocking", "ref": "scene:fixture-main"},
            {"kind": "script", "id": "words", "ref": "season-script:catpope:1", "scene": 1},
            {"kind": "scene", "id": "alternate", "ref": "scene:fixture-alt"},
            {"kind": "still", "id": "drawn", "ref": "image:drawn.webp"}
        ]);
    });
    press(&mut story, |a| matches!(a, CompareAction::Show(_)));
    assert_eq!(shown(&story), Some(["blocking", "alternate"]));
    let (_, layout) = drawn(&story);
    let [left, right] = layout.pictures;
    assert!(left.x + left.w < right.x && (left.y, left.w, left.h) == (right.y, right.w, right.h));
    let third = |reps: [&'static str; 2]| move |a: &CompareAction| matches!(a, CompareAction::Show(c) if c.reps == reps);
    press(&mut story, third(["blocking", "drawn"]));
    press(&mut story, third(["alternate", "drawn"]));
    assert_eq!(shown(&story), Some(["alternate", "drawn"]));
    assert!(story.saved_fixture().is_none(), "looking stores nothing");
}

#[test]
fn both_sides_follow_the_selected_shot_and_the_animatic() {
    let mut story = story_with(|_| {});
    press(&mut story, |a| matches!(a, CompareAction::Show(_)));
    assert_eq!(story.compare_through(None), Through::Scene);
    story.pick(shot("second"));
    assert_eq!(shown(&story), Some(["blocking", "alternate"]), "a shot of the same story scene keeps compare open");
    assert_eq!(story.compare_through(None), Through::Shot("close"));
    story.pick(shot("unbound"));
    assert_eq!(story.compare_through(None), Through::Scene);
    let mut frame = AnimaticFrame {
        scene: "story-fixture".into(), shot: Some("first".into()), reference: None, camera: Some("wide".into()), way_from: None, next_scene: None,
        next_reference: None, seconds: 1.5, bpm: 120.0, per_bar: 4, playing: true, seeked: false,
    };
    assert!(story.comparing(Some(&frame)).is_some());
    assert_eq!(story.compare_through(Some(&frame)), Through::Shot("wide"));
    frame.scene = "story-next".into();
    assert!(story.comparing(Some(&frame)).is_none(), "the next story scene plays on the stage");
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_library_look_is_a_pill_of_its_own_after_the_builtins_and_ink() {
    let mut story = story_with(|scene| {
        scene["picks"].as_array_mut().unwrap().push(json!({"by":"show:painterly","rep":"blocking","look":"generator:painterly"}));
    });
    story.stage_action(StageAction::Storyfront("show:painterly".into()), &[]);
    press(&mut story, |a| matches!(a, CompareAction::Show(_)));
    let looks: Vec<deck_story::story::Look> = drawn(&story).0.into_iter().filter_map(|(_, action)| match action {
        StageAction::ViewLook(look) => Some(look),
        _ => None,
    }).collect();
    let want: Vec<deck_story::story::Look> = vec![SceneLook::Blocking.into(), SceneLook::Previs.into(), SceneLook::Detail.into(),
        deck_story::story::Look::parse(deck_story::story::INK).unwrap(), deck_story::story::Look::parse("generator:painterly").unwrap()];
    assert_eq!(looks, want);
}

#[test]
fn a_pick_from_compare_moves_the_fronts_pick_and_is_stored() {
    let mut story = story_with(|_| {});
    press(&mut story, |a| matches!(a, CompareAction::Show(_)));
    story.pick(shot("second"));
    let pick = |by: &'static str, at: usize| move |a: &CompareAction| matches!(a, CompareAction::Pick { by: b, side } if b == by && *side == at);
    let Some(StageRequest::Save(save)) = press(&mut story, pick("show:matinee", 1)) else { panic!("no pick to save") };
    assert_eq!(save.content["scenes"][0]["picks"], json!([
        {"by": "show:rehearsal", "rep": "blocking", "look": "blocking"},
        {"by": "show:matinee", "rep": "alternate", "look": "previs"},
        {"by": "experience:poster", "rep": "blocking", "look": "detail"},
        {"by": "show:inked", "rep": "blocking", "look": "generator:ink"}
    ]));
    let open = |story: &Story| drawn(story).0.iter().filter(|(_, a)| matches!(a, StageAction::Compare(CompareAction::Pick { .. }))).count();
    assert_eq!(open(&story), 0, "one save at a time");
    story.finish_fixture_save();
    assert_eq!(shown(&story), Some(["blocking", "alternate"]), "the save leaves compare open");
    assert_eq!(open(&story), 4, "each front can pick the side it has not");
    let mut reopened = Story::default();
    reopened.load_native_fixture(&story.saved_fixture().unwrap()).unwrap();
    reopened.open_chapter(ChapterKey::parse(CHAPTER).unwrap());
    reopened.pick(Pick::Scene("story-fixture".into()));
    assert_eq!(reopened.current_scene().unwrap().picks[1].rep, "alternate");
    assert!(press(&mut story, pick("show:matinee", 0)).is_some(), "and back");
}

#[test]
fn a_front_without_a_pick_here_takes_the_look_on_the_stage_and_a_still_has_none() {
    let mut story = story_with(|scene| {
        scene["representations"].as_array_mut().unwrap().push(json!({"kind": "still", "id": "drawn", "ref": "image:drawn.webp"}));
        scene["representations"].as_array_mut().unwrap().push(json!({"kind": "script", "id": "words", "ref": "season-script:catpope:1", "scene": 1}));
        scene["picks"] = json!([{"by": "show:matinee", "rep": "words"}]);
    });
    story.stage_action(StageAction::ViewLook(SceneLook::Detail.into()), &[]);
    let compare = |a: &str, b: &str| CompareAction::Show(Compare { scene: "story-fixture".into(), reps: [a.into(), b.into()] });
    act(&mut story, compare("alternate", "drawn"));
    let picks = |request| match request { Some(StageRequest::Save(save)) => { let save: SaveCamera = save; save.content["scenes"][0]["picks"].clone() } _ => panic!("no pick to save") };
    let first = picks(act(&mut story, CompareAction::Pick { by: "show:matinee".into(), side: 0 }));
    assert_eq!(first, json!([{"by": "show:matinee", "rep": "words"}, {"by": "show:matinee", "rep": "alternate", "look": "detail"}]));
    story.finish_fixture_save();
    let second = picks(act(&mut story, CompareAction::Pick { by: "show:matinee".into(), side: 1 }));
    assert_eq!(second, json!([{"by": "show:matinee", "rep": "words"}, {"by": "show:matinee", "rep": "drawn"}]));
    assert!(story.current_chapter().unwrap().problems().is_empty());
}

#[test]
fn compare_is_left_by_its_button_escape_another_variant_or_another_scene() {
    let open = |story: &mut Story| { press(story, |a| matches!(a, CompareAction::Show(_))); assert!(shown(story).is_some()); };
    let mut story = story_with(|_| {});
    open(&mut story);
    press(&mut story, |a| *a == CompareAction::Leave);
    assert_eq!(shown(&story), None);
    assert_eq!(story.selection().unwrap().1.id(), "blocking", "the stage is back where it was");
    open(&mut story);
    assert!(Controls::default().key(&mut story, Key::Escape, false).is_some());
    assert_eq!(shown(&story), None);
    open(&mut story);
    story.pick(Pick::Representation("alternate".into()));
    assert_eq!(shown(&story), None);
    open(&mut story);
    assert_eq!(shown(&story), Some(["alternate", "blocking"]));
    story.pick(Pick::Scene("story-fixture".into()));
    assert_eq!(shown(&story), None);
}

#[test]
fn a_scene_with_one_variant_has_nothing_to_compare() {
    let mut story = story_with(|scene| {
        scene["representations"] = json!([
            {"kind": "scene", "id": "blocking", "ref": "scene:fixture-main"},
            {"kind": "script", "id": "words", "ref": "season-script:catpope:1", "scene": 1}
        ]);
    });
    assert_eq!(story.to_compare(None), None);
    assert!(drawn(&story).0.is_empty());
    act(&mut story, CompareAction::Show(Compare { scene: "story-fixture".into(), reps: ["blocking".into(), "alternate".into()] }));
    assert_eq!(shown(&story), None, "a variant that is gone is not compared");
}
