use super::*;
use serde_json::json;

fn chapter() -> ChapterKey {
    ChapterKey { toon: "catpope".into(), number: 3 }
}

fn descend(story: &mut Story) {
    assert_eq!(story.pick(Pick::Toon("catpope".into())), Some(Read::Toon("catpope".into())));
    story.pick(Pick::Season(1));
    assert_eq!(story.pick(Pick::Chapter(chapter())), Some(Read::Chapter(chapter())));
    story.pick(Pick::Scene("story-25".into()));
}

pub(super) fn vector_story() -> Story {
    let vectors: Value = serde_json::from_str(include_str!("../../../../server/tests/fixtures/story/story.json")).unwrap();
    let fixture = json!({
        "toons": [{"id": "catpope", "title": {"en": "Cat Pope"}}],
        "details": {"catpope": {"seasons": [{"number": 1, "chapters": [{"number": 3}]}]}},
        "chapters": {"chapter:catpope:3": vectors["cases"][0]["chapter"]},
    });
    let mut story = Story::default();
    story.load_fixture(&fixture.to_string()).unwrap();
    story
}

#[test]
fn all_representation_kinds_share_one_list_with_one_canon_and_folded_shots() {
    let mut story = vector_story();
    descend(&mut story);
    let rows = story.rows();
    let reps: Vec<_> = rows.iter().filter_map(|(row, pick)| match pick {
        Some(Pick::Representation(id)) => Some((id.as_str(), row.depth, row.detail.as_str())),
        _ => None,
    }).collect();
    assert_eq!(reps, [
        ("story-25-script", 4, ""), ("story-25-blocking", 4, "Canon"), ("scene-25", 4, ""),
        ("story-25-song", 4, ""), ("story-25-sketch", 4, ""), ("story-25-still", 4, ""), ("story-25-video", 4, ""),
    ]);
    let origins: Vec<_> = rows.iter().filter(|(row, _)| row.icon == "star").map(|(_, pick)| pick.clone()).collect();
    assert_eq!(origins, [Some(Pick::Representation("story-25-blocking".into()))]);
    assert_eq!(rows.iter().find(|(_, pick)| *pick == Some(Pick::Shots)).unwrap().0.open, Some(false));
    assert!(story.selection().is_none());
    story.pick(Pick::Representation("scene-25".into()));
    assert_eq!(story.selection().map(|(scene, rep)| (scene.id.as_str(), rep.id())), Some(("story-25", "scene-25")));
    story.pick(Pick::Shots);
    assert!(story.rows().iter().any(|(row, _)| row.depth == 5 && row.label == "sb-25-1"));
    story.pick(Pick::Scene("story-28".into()));
    assert!(story.selection().is_none());
}

#[test]
#[ignore = "requires the local Cat Pope chapter 3 fixture"]
fn cat_pope_scene_25_from_the_local_seed() {
    let path = std::env::var_os("SCUTOONS_STORY_FIXTURE").expect("set SCUTOONS_STORY_FIXTURE");
    let mut story = Story::default();
    story.load_fixture(&std::fs::read_to_string(path).unwrap()).unwrap();
    descend(&mut story);
    let scene = story.current_scene().unwrap();
    assert_eq!(scene.canon, "story-25-blocking");
    assert_eq!(scene.representations.iter().map(Representation::id).collect::<Vec<_>>(), ["story-25-script", "story-25-blocking", "scene-25"]);
    assert_eq!(scene.shots.len(), 7);
    story.pick(Pick::Representation("scene-25".into()));
    let Some((_, Representation::Webtoon { group, .. })) = story.selection() else { panic!("expected scene 25's webtoon") };
    assert_eq!(group["slices"].as_array().unwrap().len(), 12);
}
