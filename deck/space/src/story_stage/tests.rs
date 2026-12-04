use super::*;
use serde_json::json;

const FIXTURE: &str = include_str!("../../../ui/src/story_editor/fixtures/cameras.json");

#[test]
fn stage_resolves_the_picked_representation_and_its_inherited_camera_shots() {
    let mut stage = Stage::default();
    stage.load_fixture(FIXTURE).unwrap();
    assert_eq!(stage.prepare(Some("scene:fixture-main")), None);
    assert_eq!(stage.status(), None);
    assert_eq!(stage.cameras(), ["wide", "close"]);
    assert_eq!(stage.prepare(Some("scene:fixture-alt")), None);
    assert_eq!(stage.status(), None);
    assert_eq!(stage.cameras(), ["wide", "close", "side"]);
    assert_eq!(stage.prepare(None), None);
    assert!(stage.cameras().is_empty());
}

#[test]
fn newest_draft_responses_are_scoped_to_the_requested_scene() {
    let fixture: Value = serde_json::from_str(FIXTURE).unwrap();
    let mut stage = Stage::default();
    let alt = stage.prepare(Some("scene:fixture-alt")).unwrap();
    let main = stage.prepare(Some("scene:fixture-main")).unwrap();
    assert_eq!(alt, "/scenes/fixture-alt?draft=1");
    assert_eq!(main, "/scenes/fixture-main?draft=1");
    stage.answer(
        alt,
        Ok(json!({ "content": fixture["scenes"]["scene:fixture-alt"], "version": { "id": 2 } })),
    );
    assert_eq!(stage.prepare(Some("scene:fixture-main")), None);
    assert!(!stage.cameras().contains(&"side".into()));
    stage.answer(
        main,
        Ok(json!({ "content": fixture["scenes"]["scene:fixture-main"], "version": { "id": 1 } })),
    );
    assert_eq!(stage.prepare(Some("scene:fixture-main")), None);
    assert_eq!(stage.cameras(), ["wide", "close"]);
    assert_eq!(stage.prepare(Some("scene:fixture-alt")), None);
    assert_eq!(stage.cameras(), ["wide", "close", "side"]);
}

#[test]
#[ignore = "requires Cat Pope chapter 3 and the migrated blocking from a local fixture"]
fn cat_pope_scene_25_replays_its_stored_camera_ids() {
    use deck_ui::story_editor::{ChapterKey, Pick, ShotKey, Story};
    let path = std::env::var_os("SCUTOONS_STORY_FIXTURE").expect("set SCUTOONS_STORY_FIXTURE");
    let text = std::fs::read_to_string(path).unwrap();
    let mut story = Story::default();
    let mut stage = Stage::default();
    story.load_fixture(&text).unwrap();
    stage.load_fixture(&text).unwrap();
    story.open_chapter(ChapterKey::parse("chapter:catpope:3").unwrap());
    story.pick(Pick::Scene("story-25".into()));
    story.pick(Pick::Representation("story-25-blocking".into()));
    assert_eq!(story.stage_scene(), Some("scene:catpope-3-25-blocking"));
    assert_eq!(stage.prepare(story.stage_scene()), None);
    assert_eq!(stage.status(), None);
    let (scene, _) = story.selection().unwrap();
    let shots: Vec<_> = scene
        .shots
        .iter()
        .map(|shot| (shot.id.clone(), shot.camera.clone()))
        .collect();
    assert_eq!(shots.len(), 7);
    for (id, camera) in shots {
        story.pick(Pick::Shot(ShotKey { scene: "story-25".into(), shot: id.clone() }));
        assert_eq!(story.selected_shot().unwrap().id, id);
        assert_eq!(story.camera(), camera.as_deref());
        assert!(stage
            .cameras()
            .contains(&camera.expect("the migration binds each story shot")));
    }
}
