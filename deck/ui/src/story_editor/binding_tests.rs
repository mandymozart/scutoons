use super::*;
use serde_json::json;

const FIXTURE: &str = include_str!("fixtures/cameras.json");

fn fixture() -> Story {
    let mut story = Story::default();
    story.load_fixture(FIXTURE).unwrap();
    story.open_chapter(ChapterKey::parse("chapter:catpope:3").unwrap());
    story.pick(Pick::Scene("story-fixture".into()));
    story
}

fn shot_pick(id: &str) -> Pick { Pick::Shot(ShotKey { scene: "story-fixture".into(), shot: id.into() }) }

fn cameras() -> Vec<String> {
    vec!["wide".into(), "close".into()]
}

fn assign(story: &mut Story, shot: &str, camera: &str) -> SaveCamera {
    story.pick(shot_pick(shot));
    story.stage_action(StageAction::Camera(camera.into()), &cameras());
    let Some(StageRequest::Save(save)) = story.stage_action(StageAction::Save, &cameras()) else {
        panic!("expected a camera save")
    };
    save
}

#[test]
fn story_shots_keep_their_ids_and_use_the_canon_scenes_camera_ids() {
    let mut story = fixture();
    story.pick(Pick::Representation("alternate".into()));
    assert_eq!(story.stage_scene(), Some("scene:fixture-alt"));
    story.stage_action(StageAction::Camera("side".into()), &["side".into()]);
    assert_eq!(story.camera(), Some("side"));
    assert!(story
        .stage_action(StageAction::Save, &["side".into()])
        .is_none());
    story.pick(shot_pick("first"));
    assert_eq!(story.stage_scene(), Some("scene:fixture-main"));
    assert_eq!(story.stage_selection().unwrap().1.id(), "blocking");
    assert_eq!(story.selection().unwrap().1.id(), "alternate");
    assert_eq!(story.selected_shot().unwrap().id, "first");
    assert_eq!(story.camera(), Some("wide"));
    story.pick(shot_pick("third"));
    assert_eq!(story.selected_shot().unwrap().id, "third");
    assert_eq!(story.camera(), Some("wide"));
    story.pick(shot_pick("unbound"));
    assert_eq!(story.camera(), None);
    assert_eq!(story.through(), Through::Unassigned);
    story.pick(shot_pick("removed-camera"));
    assert_eq!(story.camera(), Some("old"));
    assert!(story.stage_action(StageAction::Save, &cameras()).is_none());
    story.pick(Pick::Representation("alternate".into()));
    assert!(story.selected_shot().is_none());
    assert_eq!(story.camera(), None);
}

#[test]
fn assignment_writes_only_the_chapter_camera_field_and_waits_for_the_version() {
    let mut story = fixture();
    let original: Value =
        serde_json::from_str::<Value>(FIXTURE).unwrap()["chapters"]["chapter:catpope:3"].clone();
    let key = ChapterKey::parse("chapter:catpope:3").unwrap();
    story
        .receive_versioned(&Read::Chapter(key.clone()), original.clone(), Some(41))
        .unwrap();
    let save = assign(&mut story, "second", "wide");
    let mut expected = original;
    expected["scenes"][0]["shots"][1]["camera"] = json!("wide");
    assert_eq!(save.chapter, key);
    assert_eq!(save.base, 41);
    assert_eq!(save.content, expected);
    assert_eq!(
        story.selected_shot().unwrap().camera.as_deref(),
        Some("close")
    );
    assert!(story.stage_action(StageAction::Save, &cameras()).is_none());
    story.pick(shot_pick("third"));
    story.finish_camera_save(Ok(42));
    assert_eq!(story.selected_shot().unwrap().id, "third");
    story.pick(shot_pick("second"));
    assert_eq!(story.camera(), Some("wide"));
    assert_eq!(assign(&mut story, "unbound", "close").base, 42);
}

#[test]
fn conflict_preserves_the_saved_binding_and_requires_a_fresh_chapter() {
    let mut story = fixture();
    let save = assign(&mut story, "second", "wide");
    story.finish_camera_save(Err(("A newer chapter exists".into(), true)));
    assert_eq!(
        story.selected_shot().unwrap().camera.as_deref(),
        Some("close")
    );
    assert!(story.stage_action(StageAction::Save, &cameras()).is_none());
    let Some(StageRequest::Read(read)) = story.stage_action(StageAction::Reload, &cameras()) else {
        panic!("expected chapter read")
    };
    let mut fresh = save.content;
    fresh["scenes"][0]["shots"][1]["camera"] = json!("close");
    fresh["title"]["en"] = json!("Someone else's change");
    story.receive_versioned(&read, fresh, Some(69)).unwrap();
    assert_eq!(story.camera(), Some("close"));
    let rebased = assign(&mut story, "second", "wide");
    assert_eq!(rebased.base, 69);
    assert_eq!(rebased.content["title"]["en"], "Someone else's change");
}

#[test]
fn saved_fixture_reopens_both_shots_on_one_camera() {
    let mut story = fixture();
    assign(&mut story, "second", "wide");
    story.finish_fixture_save();
    let saved = story.saved_fixture().unwrap();
    let mut expected = serde_json::from_str::<Value>(FIXTURE).unwrap();
    expected["chapters"]["chapter:catpope:3"]["scenes"][0]["shots"][1]["camera"] = json!("wide");
    assert_eq!(serde_json::from_str::<Value>(&saved).unwrap(), expected);
    let mut reopened = Story::default();
    reopened.load_fixture(&saved).unwrap();
    reopened.open_chapter(ChapterKey::parse("chapter:catpope:3").unwrap());
    for id in ["first", "second"] {
        reopened.pick(shot_pick(id));
        assert_eq!(reopened.shot_key().unwrap().shot, id);
        assert_eq!(reopened.camera(), Some("wide"));
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_pick_keeps_its_look_across_a_view_change_and_new_picks_inherit_the_view() {
    use deck_story::story::SceneLook::{Blocking, Detail, Previs};
    let mut story = Story::default();
    story.load_fixture(include_str!("fixtures/looks.json")).unwrap();
    story.open_chapter(ChapterKey::parse("chapter:catpope:3").unwrap());
    story.pick(Pick::Scene("story-fixture".into()));
    story.pick(Pick::Representation("blocking".into()));
    story.stage_action(StageAction::OpenPick("experience:poster".into()), &[]);
    assert_eq!(story.stage_look(), Detail.into());
    story.stage_action(StageAction::ViewLook(Previs.into()), &[]);
    assert!(story.saved_fixture().is_none());
    let original = story.current_scene().unwrap().picks.clone();
    let edit = StageAction::PickLook("experience:poster".into(), Blocking.into());
    let Some(StageRequest::Save(save)) = story.stage_action(edit, &[]) else { panic!("no pick edit") };
    assert_eq!(save.content["scenes"][0]["picks"][2]["look"], "blocking");
    story.finish_fixture_save();
    assert_eq!(story.stage_look(), Previs.into());
    assert_eq!(&story.current_scene().unwrap().picks[..2], &original[..2]);
    story.pick(Pick::Representation("alternate".into()));
    let Some(StageRequest::Save(save)) = story.stage_action(StageAction::AddPick("show:matinee".into()), &[]) else {
        panic!("no new pick");
    };
    assert_eq!(save.content["scenes"][0]["picks"][4], json!({"by":"show:matinee","rep":"alternate","look":"previs"}));
    story.finish_fixture_save();
    assert!(story.stage_action(StageAction::AddPick("show:matinee".into()), &[]).is_none());
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_library_look_pick_stays_an_address_and_can_be_edited_in_the_inspector() {
    use deck_story::story::{Look, SceneLook, INK};
    let mut fixture: serde_json::Value = serde_json::from_str(include_str!("fixtures/looks.json")).unwrap();
    fixture["chapters"]["chapter:catpope:3"]["scenes"][0]["picks"].as_array_mut().unwrap()
        .push(json!({"by":"show:painterly","rep":"blocking","look":"generator:painterly"}));
    let mut story = Story::default();
    story.load_native_fixture(&fixture.to_string()).unwrap();
    story.open_chapter(ChapterKey::parse("chapter:catpope:3").unwrap());
    story.pick(Pick::Scene("story-fixture".into()));
    story.pick(Pick::Representation("blocking".into()));
    let ink = Look::parse(INK).unwrap();
    let painterly = Look::parse("generator:painterly").unwrap();
    let rendering = story.inspector().unwrap().rendering;
    assert!(rendering.contains(&("show:inked".into(), ink.clone())));
    assert!(rendering.contains(&("show:painterly".into(), painterly)), "an open Library address is kept, not dropped");
    story.stage_action(StageAction::Storyfront("show:inked".into()), &[]);
    assert_eq!(story.stage_look(), ink);
    assert_eq!(story.inspector_press(InspectorPress::Rendering { by: "show:inked".into(), look: SceneLook::Detail.into() }), InspectorAnswer::Edited);
    story.finish_fixture_timeline_saves();
    let saved: serde_json::Value = serde_json::from_str(&story.saved_fixture().unwrap()).unwrap();
    let picks = saved["chapters"]["chapter:catpope:3"]["scenes"][0]["picks"].as_array().unwrap();
    assert_eq!(picks.iter().find(|pick| pick["by"] == "show:inked").unwrap()["look"], "detail");
    assert_eq!(picks.iter().find(|pick| pick["by"] == "show:painterly").unwrap()["look"], "generator:painterly");
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn timeline_and_pick_acknowledge_the_same_chapter_version() {
    use deck_story::story::SceneLook::Detail;
    let mut story = Story::default();
    story.load_native_fixture(include_str!("fixtures/looks.json")).unwrap();
    let chapter = ChapterKey::parse("chapter:catpope:3").unwrap();
    story.open_chapter(chapter.clone());
    story.pick(Pick::Scene("story-fixture".into()));
    story.pick(Pick::Representation("blocking".into()));
    let edit = || StageAction::PickLook("show:matinee".into(), Detail.into());
    let target = super::DraftTarget::Chapter(chapter);
    assert!(story.edit_timeline(target.clone(), "Set tempo", |doc| {
        doc["timing"]["tempo"] = json!(96);
        Some(())
    }));
    let tempo = story.take_timeline_saves().pop().unwrap();
    assert!(story.stage_action(edit(), &[]).is_none());
    story.finish_timeline_save(tempo, Ok(42));
    let Some(StageRequest::Save(pick)) = story.stage_action(edit(), &[]) else {
        panic!("expected pick to use the acknowledged chapter");
    };
    assert_eq!(pick.base, 42);
    assert_eq!(pick.content["timing"]["tempo"], 96);
    assert!(!story.timeline_editable(&target));
    story.finish_camera_save(Ok(43));
    assert!(story.timeline_editable(&target));
    let document = story.timeline_document(&target).unwrap();
    assert_eq!(document["scenes"][0]["picks"][1]["look"], "detail");
    assert_eq!(document["timing"]["tempo"], 96);
}
