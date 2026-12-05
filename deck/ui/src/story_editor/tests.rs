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
fn the_inspector_shows_origin_base_downstream_picks_and_fields() {
    let mut story = vector_story();
    descend(&mut story);
    story.pick(Pick::Representation("story-25-blocking".into()));
    let view = story.inspector().unwrap();
    assert!(view.origin, "the blocking carries the origin mark");
    assert_eq!(view.downstream, ["scene-25", "scene-28-duel"], "every representation of the chapter based on it, across story scenes");
    assert_eq!(view.picks, ["show:feilchen-live (blocking)", "experience:poster (detail)"]);
    assert_eq!(view.open.as_deref(), Some("scene:catpope-3-25-blocking"));
    assert!(view.fields.contains(&("piece".into(), "scene:catpope-3-25-blocking".into())));
    story.pick(Pick::Representation("scene-25".into()));
    let view = story.inspector().unwrap();
    assert!(!view.origin);
    assert_eq!(view.based.as_ref().map(|b| b.on.as_str()), Some("story-25-blocking"));
    assert_eq!(view.based.as_ref().and_then(|b| b.seen), Some(1));
    assert_eq!(view.picks, ["webtoon"]);
    assert_eq!((view.open.as_deref(), view.open_note), (None, Some("a webtoon scene holds its own slices")));
    story.pick(Pick::Representation("story-25-script".into()));
    let view = story.inspector().unwrap();
    assert_eq!(view.fields[..2], [("piece".into(), "season-script:catpope:1".into()), ("scene".into(), "25".into())]);
    assert_eq!(view.open_note, Some("a season script opens in the Creator"));
    assert!(story.inspector_rows() > 4);
}

#[test]
fn moving_the_origin_changes_the_mark_and_nothing_else() {
    let mut story = vector_story();
    descend(&mut story);
    story.pick(Pick::Representation("scene-25".into()));
    let before = serde_json::to_value(story.current_scene().unwrap()).unwrap();
    assert_eq!(story.inspector_press(InspectorPress::MakeOrigin), InspectorAnswer::Edited);
    let after = serde_json::to_value(story.current_scene().unwrap()).unwrap();
    assert_eq!(after["canon"], "scene-25");
    for key in ["representations", "picks", "shots", "title", "notes"] {
        assert_eq!(after[key], before[key], "{key} stays when the mark moves");
    }
    story.finish_fixture_timeline_saves();
    let saved = story.saved_fixture().unwrap();
    let doc: Value = serde_json::from_str(&saved).unwrap();
    assert_eq!(doc["chapters"]["chapter:catpope:3"]["scenes"][0]["canon"], "scene-25");
    assert_eq!(story.inspector().map(|v| v.id), Some("scene-25".into()));
    assert_eq!(story.inspector_press(InspectorPress::MakeOrigin), InspectorAnswer::Ignored, "the mark already sits here: no change");
}

#[test]
fn moving_the_origin_back_lands_on_the_blocking() {
    let mut story = vector_story();
    descend(&mut story);
    story.pick(Pick::Representation("scene-25".into()));
    story.inspector_press(InspectorPress::MakeOrigin);
    story.finish_fixture_timeline_saves();
    story.pick(Pick::Representation("story-25-blocking".into()));
    assert_eq!(story.inspector_press(InspectorPress::MakeOrigin), InspectorAnswer::Edited);
    story.finish_fixture_timeline_saves();
    assert_eq!(story.current_scene().unwrap().canon, "story-25-blocking");
}

#[test]
fn each_piece_kind_attaches_and_opens() {
    let mut story = vector_story();
    descend(&mut story);
    story.pick(Pick::Representation("story-25-blocking".into()));
    for (piece, prefix) in [
        (Piece::Script, "season-script:catpope:"),
        (Piece::Song, "audio:"),
        (Piece::Sketch, "image:"),
        (Piece::Still, "image:"),
        (Piece::Video, "video:"),
    ] {
        assert_eq!(story.inspector_press(InspectorPress::Attach(piece)), InspectorAnswer::Edited, "{}", piece.kind());
        story.finish_fixture_timeline_saves();
        let scene = story.current_scene().unwrap();
        let (id, reference) = {
            let new = scene.representations.last().unwrap();
            assert_eq!(new.kind(), piece.kind());
            assert!(new.id().starts_with(&format!("story-25-{}", piece.kind())), "{}: {}", piece.kind(), new.id());
            assert!(new.reference().is_some_and(|r| r.starts_with(prefix)), "{:?}", new.reference());
            (new.id().to_string(), new.reference().map(str::to_string))
        };
        if piece != Piece::Script {
            story.focus_representation(&id);
            assert_eq!(story.inspector_press(InspectorPress::Open), InspectorAnswer::Open(reference.clone().unwrap()));
            assert_eq!(story.open_request.as_deref(), reference.as_deref());
            story.open_request = None;
        }
    }
    let doc: Value = serde_json::from_str(&story.saved_fixture().unwrap()).unwrap();
    assert_eq!(StoryChapter::problems_of(&doc["chapters"]["chapter:catpope:3"]), Vec::<String>::new(), "the chapter stays valid");
    story.pick(Pick::Representation("story-25-script".into()));
    assert_eq!(story.inspector_press(InspectorPress::Attach(Piece::Song)), InspectorAnswer::Edited);
    assert_eq!(story.current_scene().unwrap().representations.last().unwrap().id(), "story-25-song-3", "an id already taken is suffixed");
    story.finish_fixture_timeline_saves();
    story.pick(Pick::Representation("story-25-song".into()));
    story.open_request = None;
    assert_eq!(story.inspector_press(InspectorPress::Open), InspectorAnswer::Open("audio:winter".into()));
    story.open_request = None;
    story.pick(Pick::Representation("story-25-script".into()));
    assert_eq!(story.inspector_press(InspectorPress::Open), InspectorAnswer::Ignored, "a season script opens in the Creator, not the deck");
    assert!(story.open_request.is_none() && story.status.is_some());
    story.pick(Pick::Representation("story-25-blocking".into()));
    assert_eq!(story.inspector_press(InspectorPress::Focus("scene-25".into())), InspectorAnswer::Edited);
    assert_eq!(story.selection().map(|(_, rep)| rep.id()), Some("scene-25"));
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
