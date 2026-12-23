use super::*;
use serde_json::json;

#[path = "slice_tests.rs"]
mod slice_tests;

fn chapter() -> ChapterKey {
    ChapterKey { toon: "catpope".into(), number: 3 }
}

fn descend(story: &mut Story) {
    assert_eq!(story.pick(Pick::Toon("catpope".into())), Some(Read::Toon("catpope".into())));
    story.pick(Pick::Season(1));
    assert_eq!(story.pick(Pick::Chapter(chapter())), Some(Read::Chapter(chapter())));
    story.pick(Pick::Scene("story-25".into()));
}

const FIXTURE_SCRIPT: &str = "# 1. Kapitel\n# Cat Pope\n\n25  INT. VATICAN - NACHT\nThe pope arrives.\n\n26  EXT. PLATZ - TAG\nThe square.\n";

pub(super) fn vector_story() -> Story {
    let vectors: Value = serde_json::from_str(include_str!("../../../../server/tests/fixtures/story/story.json")).unwrap();
    let fixture = json!({
        "toons": [{"id": "catpope", "title": {"en": "Cat Pope"}}],
        "details": {"catpope": {
            "entry": {"sourceLanguage": "en", "languages": ["en", "jp", "es"]},
            "toon": {"language": "es"},
            "seasons": [{"number": 1, "chapters": [{"number": 3}]}],
        }},
        "chapters": {"chapter:catpope:3": vectors["cases"][0]["chapter"]},
        "scripts": {"season-script:catpope:1": {"locale": "de", "doc": {"text": FIXTURE_SCRIPT}}},
    });
    let mut story = Story::default();
    story.load_fixture(&fixture.to_string()).unwrap();
    story
}

#[test]
fn webtoon_picture_canvas_uses_the_chapter_draft_and_reopens_after_reload() {
    let mut story = vector_story();
    descend(&mut story);
    story.pick(Pick::Representation("scene-25".into()));
    assert_eq!(story.inspector().unwrap().slice_pictures, ["catpope/3/25-1.webp"]);
    assert_eq!(story.inspector_press(InspectorPress::SliceCanvas(0)), InspectorAnswer::Canvas);
    let slot = story.canvas_slot().unwrap().clone();
    assert_eq!(slot.scene, "story-25");
    assert_eq!(slot.representation, "scene-25/slices/0/image");
    let serial = story.canvas_serial();
    assert!(story.open_slice_canvas(0));
    assert!(story.canvas_serial() > serial);
    assert!(!story.open_slice_canvas(1));
    assert_eq!(story.canvas_slot(), Some(&slot));
    let key = format!("{}/{}", slot.scene, slot.representation);
    assert!(story.edit_chapter("Save canvas results", |doc| {
        doc["spore_results"] = json!({key.clone(): "picture-results"});
        Some(())
    }));
    assert_eq!(story.canvas_doc().unwrap()["spore_results"][&key], "picture-results");
    story.finish_fixture_timeline_saves();
    let fixture = story.saved_fixture().unwrap();
    let mut loaded = Story::default();
    loaded.load_fixture(&fixture).unwrap();
    descend(&mut loaded);
    loaded.pick(Pick::Representation("scene-25".into()));
    assert!(loaded.open_slice_canvas(0));
    assert_eq!(loaded.canvas_doc().unwrap()["spore_results"][&key], "picture-results");
    loaded.pick(Pick::Representation("story-25-still".into()));
    assert!(!loaded.open_slice_canvas(0));
}

#[test]
fn looks_follow_the_named_storyfront_and_stage_overrides_do_not_write_picks() {
    use deck_story::story::SceneLook::*;
    let mut story = vector_story();
    descend(&mut story);
    story.pick(Pick::Representation("story-25-blocking".into()));
    story.stage_action(StageAction::Storyfront("show:feilchen-live".into()), &[]);
    assert_eq!(story.stage_look(), Blocking.into());
    story.stage_action(StageAction::Look(Previs.into()), &[]);
    assert_eq!(story.stage_look(), Previs.into());
    assert_eq!(story.inspector().unwrap().rendering[0].1, Blocking.into());
    assert!(story.take_timeline_saves().is_empty());
    story.stage_action(StageAction::Storyfront("experience:poster".into()), &[]);
    assert_eq!(story.stage_look(), Detail.into());
    assert_eq!(story.inspector_press(InspectorPress::Rendering { by: "show:feilchen-live".into(), look: Previs.into() }), InspectorAnswer::Edited);
    story.stage_action(StageAction::Storyfront("show:feilchen-live".into()), &[]);
    assert_eq!(story.stage_look(), Previs.into());
    assert_eq!(story.inspector().unwrap().rendering[1].1, Detail.into());
    story.finish_fixture_timeline_saves();
    let saved: Value = serde_json::from_str(&story.saved_fixture().unwrap()).unwrap();
    let picks = saved["chapters"]["chapter:catpope:3"]["scenes"][0]["picks"].as_array().unwrap();
    assert_eq!(picks.iter().find(|pick| pick["by"] == "show:feilchen-live").unwrap()["look"], "previs");
    assert_eq!(picks.iter().find(|pick| pick["by"] == "experience:poster").unwrap()["look"], "detail");
    story.pick(Pick::Representation("scene-25".into()));
    assert_eq!(story.inspector_press(InspectorPress::Rendering { by: "webtoon".into(), look: Blocking.into() }), InspectorAnswer::Ignored);
}

#[test]
fn all_representation_kinds_share_one_list_with_one_canon_and_folded_shots() {
    let mut story = vector_story();
    descend(&mut story);
    let rows = story.rows();
    let reps: Vec<_> = rows.iter().filter_map(|(row, pick, _)| match pick {
        Some(Pick::Representation(id)) => Some((id.as_str(), row.depth, row.detail.as_str())),
        _ => None,
    }).collect();
    assert_eq!(reps, [
        ("story-25-script", 4, ""), ("story-25-blocking", 4, "Canon"), ("scene-25", 4, ""),
        ("story-25-song", 4, ""), ("story-25-sketch", 4, ""), ("story-25-still", 4, ""), ("story-25-video", 4, ""),
    ]);
    let origins: Vec<_> = rows.iter().filter(|(row, _, _)| row.icon == "star").map(|(_, pick, _)| pick.clone()).collect();
    assert_eq!(origins, [Some(Pick::Representation("story-25-blocking".into()))]);
    assert_eq!(rows.iter().find(|(_, pick, _)| *pick == Some(Pick::Shots)).unwrap().0.open, Some(false));
    assert!(story.selection().is_none());
    story.pick(Pick::Representation("scene-25".into()));
    assert_eq!(story.selection().map(|(scene, rep)| (scene.id.as_str(), rep.id())), Some(("story-25", "scene-25")));
    story.pick(Pick::Shots);
    assert!(story.rows().iter().any(|(row, _, _)| row.depth == 5 && row.label == "sb-25-1"));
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
    assert!(view.based_rows.contains(&("reviewed up to".into(), "v1".into())));
    assert!(!view.based_rows.iter().any(|(label, _)| label == "made by" || label == "made from"));
    assert_eq!(view.picks, ["webtoon"]);
    assert_eq!((view.open.as_deref(), view.open_note), (None, Some("a webtoon scene holds its own slices")));
    story.pick(Pick::Representation("story-25-script".into()));
    let view = story.inspector().unwrap();
    assert_eq!(view.fields[..2], [("piece".into(), "season-script:catpope:1".into()), ("scene".into(), "25".into())]);
    assert_eq!((view.open.as_deref(), view.open_note), (Some("season-script:catpope:1"), None), "the script piece opens in the read-only Script view, not the Creator");
    assert!(story.inspector_rows() > 4);
}

#[test]
fn inspector_provenance_is_read_only_and_keeps_run_base_separate_from_review() {
    let mut story = vector_story();
    descend(&mut story);
    story.pick(Pick::Representation("scene-25".into()));
    assert!(story.edit_chapter("Set provenance", |doc| {
        doc["scenes"][0]["representations"].as_array_mut()?.iter_mut()
            .find(|rep| rep["id"] == "scene-25")?["based"] = json!({
                "on": "story-25-blocking", "seen": 9,
                "made_by": {"canvas": "generator:picture", "version": 4, "run": 2, "take": 3, "from": 5}
            });
        Some(())
    }));
    let before = story.canvas_doc().unwrap().clone();
    let view = story.inspector().unwrap();
    for (label, value) in [
        ("made by", "generator:picture v4"), ("run", "2"), ("take", "3"),
        ("made from", "story-25-blocking v5"), ("reviewed up to", "v9"),
    ] {
        assert!(view.based_rows.contains(&(label.into(), value.into())));
    }
    let rows = story.inspector_rows();
    story.inspector_review = Some(|_, chapter, scene, rep| {
        assert_eq!((chapter, scene, rep), ("chapter:catpope:3", "story-25", "scene-25"));
        Ok(Some(true))
    });
    assert!(story.inspector().unwrap().based_rows.contains(&("state".into(), "orphaned — the made version is gone".into())));
    assert_eq!(story.inspector_rows(), rows + 1);
    assert_eq!(story.canvas_doc(), Some(&before));
}

#[test]
fn inspector_review_adapter_survives_fixture_loads() {
    let fixture = vector_story().binding.fixture.unwrap().to_string();
    let mut story = Story::with_inspector_review(|_, _, _, _| Ok(Some(true)));
    story.load_fixture(&fixture).unwrap();
    assert_eq!(story.inspector_review.unwrap()(&json!({}), "", "", ""), Ok(Some(true)));
    story.load_native_fixture(&fixture).unwrap();
    assert_eq!(story.inspector_review.unwrap()(&json!({}), "", "", ""), Ok(Some(true)));
}

#[test]
fn inspector_slice_review_uses_the_parent_representations_provenance() {
    let mut story = vector_story();
    descend(&mut story);
    story.pick(Pick::Representation("scene-25".into()));
    assert!(story.edit_chapter("Set slice provenance", |doc| {
        let rep = doc["scenes"][0]["representations"].as_array_mut()?.iter_mut()
            .find(|rep| rep["id"] == "scene-25")?;
        rep["slices"][0]["image"] = json!("generator:picture");
        rep["based"] = json!({"on": "story-25-blocking", "seen": 5,
            "made_by": {"canvas": "generator:picture", "version": 4, "run": 2, "from": 5}});
        Some(())
    }));
    story.inspector_review = Some(|_, _, _, rep| {
        assert_eq!(rep, "scene-25/slices/0/image");
        Ok(Some(false))
    });
    for open in [false, true] {
        if open { assert!(story.open_slice_canvas(0)); }
        let view = story.inspector().unwrap();
        assert!(view.based_rows.contains(&("made by".into(), "generator:picture v4".into())));
        assert!(!view.based_rows.iter().any(|(label, _)| label == "take" || label == "state"));
    }
    story.inspector_review = Some(|_, _, _, _| Err("Invalid results".into()));
    assert!(story.inspector().unwrap().based_rows.contains(&("review error".into(), "Invalid results".into())));
    story.pick(Pick::Representation("story-25-script".into()));
    assert!(story.inspector().unwrap().based_rows.is_empty());
}

/// U8's review surface: the per-kind selects, the three fate groups, a row's answer queued for the host, and the
/// picked change's before/after.
#[test]
fn the_review_section_lists_a_scene_rows_base_changes_by_fate() {
    use deck_story::story::{Follow, FollowKind, FollowMode};
    let fixture: Value = serde_json::from_str(include_str!("fixtures/keys.json")).unwrap();
    let mut story = Story::default();
    story.load_native_fixture(&fixture.to_string()).unwrap();
    story.open_chapter(chapter());
    story.pick(Pick::Scene("story-25".into()));
    story.pick(Pick::Representation("webtoon".into()));
    assert!(story.inspector().unwrap().review.is_none());
    assert_eq!(story.review_wanted(0), Some("webtoon".into()));
    let at = |path: &[&str]| path.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    story.receive_review(
        "webtoon".into(),
        0,
        SceneReview {
            base: "blocking".into(),
            seen: Some(4),
            follow: Follow::default(),
            changes: vec![
                ReviewRow {
                    at: at(&["curve", "holder.pope.turn", "key", "0"]),
                    kind: FollowKind::Keys,
                    fate: ReviewFate::Waiting,
                    was: Some(json!(5.0)),
                    now: Some(json!(3.0)),
                    said: None,
                },
                ReviewRow {
                    at: at(&["camera", "height"]),
                    kind: FollowKind::Cameras,
                    fate: ReviewFate::NotTaken,
                    was: Some(json!(1.6)),
                    now: Some(json!(1.2)),
                    said: None,
                },
                ReviewRow {
                    at: at(&["holder", "crow"]),
                    kind: FollowKind::Pieces,
                    fate: ReviewFate::Taken,
                    was: None,
                    now: Some(json!({ "id": "crow" })),
                    said: None,
                },
            ],
        },
    );
    assert_eq!(story.review_wanted(0), None, "the read stands until a draft or a row moves");
    let view = story.inspector().unwrap();
    let review = view.review.as_ref().unwrap();
    assert_eq!((review.base.as_str(), review.seen), ("blocking", Some(4)));
    assert_eq!((review.waiting.len(), review.not_taken.len(), review.taken.len()), (1, 1, 1));
    // the presses queue the answers the host writes into the row through the core
    let key = at(&["curve", "holder.pope.turn", "key", "0"]);
    assert_eq!(story.inspector_press(InspectorPress::ReviewFollow { kind: FollowKind::Keys, mode: FollowMode::Never }), InspectorAnswer::Edited);
    assert_eq!(story.inspector_press(InspectorPress::ReviewAnswer { at: key.clone(), take: true }), InspectorAnswer::Edited);
    assert_eq!(story.inspector_press(InspectorPress::ReviewAnswer { at: at(&["camera", "height"]), take: true }), InspectorAnswer::Edited);
    assert_eq!(story.inspector_press(InspectorPress::ReviewAnswer { at: at(&["holder", "crow"]), take: false }), InspectorAnswer::Edited);
    assert_eq!(story.inspector_press(InspectorPress::Reviewed), InspectorAnswer::Edited);
    let edits = story.take_review_edits();
    assert_eq!(edits.len(), 5);
    assert!(edits.iter().all(|e| e.scene == "webtoon"));
    assert_eq!(edits[0].action, ReviewAction::Follow { kind: FollowKind::Keys, mode: FollowMode::Never });
    assert_eq!(edits[1].action, ReviewAction::Take { at: key.clone() });
    assert_eq!(edits[2].action, ReviewAction::Take { at: at(&["camera", "height"]) });
    assert_eq!(edits[3].action, ReviewAction::Keep { at: at(&["holder", "crow"]) });
    assert_eq!(edits[4].action, ReviewAction::Reviewed);
    // a pick shows before/after; picking it again lets it go
    let camera = at(&["camera", "height"]);
    assert_eq!(story.inspector_press(InspectorPress::ReviewPick(camera.clone())), InspectorAnswer::Edited);
    assert_eq!(story.inspector().unwrap().review.unwrap().picked, Some(camera.clone()));
    story.inspector_press(InspectorPress::ReviewPick(camera.clone()));
    assert_eq!(story.inspector().unwrap().review.unwrap().picked, None);
    story.inspector_press(InspectorPress::ReviewPick(at(&["made", "up"])));
    assert_eq!(story.inspector().unwrap().review.unwrap().picked, None, "no listed change there");
    // the row the host wrote lands in the draft like every scene edit, and a refusal lands in the status
    let mut row = story.scene_draft("webtoon").unwrap().clone();
    row["overwrite"] = json!([{ "at": key, "value": 3.0, "seen": 3.0 }]);
    story.finish_review_edit(&edits[1], Ok(row.clone()));
    assert_eq!(story.scene_draft("webtoon"), Some(&row));
    story.finish_review_edit(&edits[4], Err("the review stays open".into()));
    assert_eq!(story.status.as_deref(), Some("the review stays open"));
    let saves = story.take_timeline_saves();
    assert_eq!(saves.len(), 1);
    assert_eq!(saves[0].target, DraftTarget::Scene("webtoon".into()));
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
fn attachment_without_an_asset_does_not_create_phantom_references() {
    let mut story = vector_story();
    descend(&mut story);
    story.pick(Pick::Representation("story-25-blocking".into()));
    let before = serde_json::to_value(story.current_chapter().unwrap()).unwrap();
    // a script is not a Library file: the scene pick of the proven season scripts opens, nothing is written yet
    assert_eq!(story.inspector_press(InspectorPress::Attach(Piece::Script)), InspectorAnswer::Choose(Piece::Script));
    assert!(story.attach_request.is_none());
    assert!(story.open_request.is_none());
    let Some(ScriptPanel::Pick(pick)) = story.script_panel() else { panic!("the script scene pick") };
    assert_eq!(pick.candidates.len(), 1);
    assert_eq!(pick.candidates[0].reference, "season-script:catpope:1");
    assert_eq!(pick.candidates[0].scenes, [(25, "INT. VATICAN - NACHT".to_string()), (26, "EXT. PLATZ - TAG".to_string())]);
    assert_eq!(serde_json::to_value(story.current_chapter().unwrap()).unwrap(), before);
    assert_eq!(story.attach_script("season-script:catpope:1", 27), InspectorAnswer::Ignored);
    assert_eq!(story.attach_piece(Piece::Script, "season-script:catpope:1"), InspectorAnswer::Ignored);
    assert_eq!(serde_json::to_value(story.current_chapter().unwrap()).unwrap(), before);
    assert!(story.take_timeline_saves().is_empty());
    for piece in [Piece::Song, Piece::Sketch, Piece::Still, Piece::Video] {
        // the press hands the piece kind to the host's picker; nothing is written before its answer
        assert_eq!(story.inspector_press(InspectorPress::Attach(piece)), InspectorAnswer::Choose(piece));
        assert_eq!(story.attach_request, Some(piece));
        assert!(story.open_request.is_none());
        assert_eq!(serde_json::to_value(story.current_chapter().unwrap()).unwrap(), before);
        assert!(story.take_timeline_saves().is_empty());
        story.attach_request = None;
        // a key of another kind is refused without phantom references
        assert_eq!(story.attach_piece(piece, "scene:catpope-3-25-blocking"), InspectorAnswer::Ignored);
        assert_eq!(serde_json::to_value(story.current_chapter().unwrap()).unwrap(), before);
        assert!(story.take_timeline_saves().is_empty());
    }
}

#[test]
fn attaching_an_existing_asset_writes_a_piece_and_saves_the_chapter() {
    let mut story = vector_story();
    descend(&mut story);
    story.pick(Pick::Representation("story-25-blocking".into()));
    assert_eq!(story.attach_piece(Piece::Song, "audio:winter"), InspectorAnswer::Edited);
    story.finish_fixture_timeline_saves();
    let saved = story.saved_fixture().unwrap();
    let doc: Value = serde_json::from_str(&saved).unwrap();
    let reps = doc["chapters"]["chapter:catpope:3"]["scenes"][0]["representations"].as_array().unwrap();
    let added = reps.iter().find(|r| r["id"] == "story-25-song-2").expect("a fresh id beside the stored story-25-song");
    assert_eq!((added["kind"].as_str(), added["ref"].as_str()), (Some("song"), Some("audio:winter")));
    // the re-read chapter holds the piece: the Inspector opens its native medium
    story.focus_representation("story-25-song-2");
    let view = story.inspector().unwrap();
    assert_eq!(view.open.as_deref(), Some("audio:winter"));
    assert_eq!(story.inspector_press(InspectorPress::Open), InspectorAnswer::Open("audio:winter".into()));
    assert_eq!(story.open_request.as_deref(), Some("audio:winter"));
}

// This proves address routing and the script view request, not host asset loading.
#[test]
fn existing_piece_open_requests_and_script_open_are_explicit() {
    let mut story = vector_story();
    descend(&mut story);
    story.pick(Pick::Representation("story-25-song".into()));
    story.open_request = None;
    assert_eq!(story.inspector_press(InspectorPress::Open), InspectorAnswer::Open("audio:winter".into()));
    story.open_request = None;
    story.pick(Pick::Representation("story-25-script".into()));
    assert_eq!(story.inspector_press(InspectorPress::Open), InspectorAnswer::Open("season-script:catpope:1".into()));
    assert!(story.open_request.is_none());
    assert!(story.script_request.is_none());
    let Some(ScriptPanel::View(view)) = story.script_panel() else { panic!("the script scene view") };
    assert_eq!((view.scene, view.heading.as_str(), view.locale.as_deref()), (25, "INT. VATICAN - NACHT", Some("de")));
    assert_eq!(view.text, "25  INT. VATICAN - NACHT\nThe pope arrives.\n\n");
    story.pick(Pick::Representation("story-25-blocking".into()));
    assert_eq!(story.inspector_press(InspectorPress::Focus("scene-25".into())), InspectorAnswer::Edited);
    assert_eq!(story.selection().map(|(_, rep)| rep.id()), Some("scene-25"));
}

#[test]
fn a_script_open_the_fixture_does_not_serve_fails_without_a_note_or_a_write() {
    let mut story = vector_story();
    descend(&mut story);
    story.pick(Pick::Representation("story-25-script".into()));
    let before = serde_json::to_value(story.current_chapter().unwrap()).unwrap();
    story.receive_script("season-script:catpope:1".into(), Some("en".into()), json!({"text":"# 1. Chapter\n99  INT. OTHER"})).unwrap();
    assert_eq!(story.inspector_press(InspectorPress::Open), InspectorAnswer::Ignored);
    assert!(story.script_panel().is_none());
    story.scripts.clear();
    assert_eq!(story.inspector_press(InspectorPress::Open), InspectorAnswer::Ignored);
    assert!(story.status.is_some());
    assert_eq!(serde_json::to_value(story.current_chapter().unwrap()).unwrap(), before);
}

#[test]
fn a_live_host_gets_the_script_request_not_a_status() {
    let mut story = vector_story();
    descend(&mut story);
    story.pick(Pick::Representation("story-25-script".into()));
    story.binding.fixture = None;
    story.scripts.clear();
    assert_eq!(story.inspector_press(InspectorPress::Open), InspectorAnswer::Open("season-script:catpope:1".into()));
    assert_eq!(
        story.script_request,
        Some(ScriptRequest { epoch: story.script_epoch, reference: "season-script:catpope:1".into(), scene: Some(25), attach: false })
    );
    assert!(story.open_request.is_none());
    assert!(story.status.as_deref().unwrap().starts_with("Loading"));
    story.script_request = None;
    assert_eq!(story.inspector_press(InspectorPress::Attach(Piece::Script)), InspectorAnswer::Choose(Piece::Script));
    assert_eq!(
        story.script_request,
        Some(ScriptRequest { epoch: story.script_epoch, reference: String::new(), scene: None, attach: true })
    );
    assert_eq!(story.script_locales(), ["es".to_string(), "en".to_string(), "jp".to_string()]);
    assert_eq!(story.script_candidates(), ["season-script:catpope:1".to_string()]);
}

#[test]
fn attaching_a_script_scene_writes_ref_and_scene_and_reloads() {
    let mut story = vector_story();
    descend(&mut story);
    story.pick(Pick::Representation("story-25-blocking".into()));
    assert_eq!(story.inspector_press(InspectorPress::Attach(Piece::Script)), InspectorAnswer::Choose(Piece::Script));
    let answer = story.script_press(ScriptPress::Scene { reference: "season-script:catpope:1".into(), number: 26 });
    assert_eq!(answer, InspectorAnswer::Edited);
    assert!(story.script_panel().is_none(), "the pick is done");
    story.finish_fixture_timeline_saves();
    let saved = story.saved_fixture().unwrap();
    let doc: Value = serde_json::from_str(&saved).unwrap();
    let reps = doc["chapters"]["chapter:catpope:3"]["scenes"][0]["representations"].as_array().unwrap();
    let added = reps.iter().find(|r| r["id"] == "story-25-script-2").expect("a fresh id beside the stored story-25-script");
    assert_eq!(
        (added["kind"].as_str(), added["ref"].as_str(), added["scene"].as_u64()),
        (Some("script"), Some("season-script:catpope:1"), Some(26))
    );
    let mut cold = Story::default();
    cold.load_fixture(&saved).unwrap();
    descend(&mut cold);
    cold.focus_representation("story-25-script-2");
    let view = cold.inspector().unwrap();
    assert_eq!(view.open.as_deref(), Some("season-script:catpope:1"));
    assert_eq!(cold.inspector_press(InspectorPress::Open), InspectorAnswer::Open("season-script:catpope:1".into()));
    let Some(ScriptPanel::View(view)) = cold.script_panel() else { panic!("the reopened script view") };
    assert_eq!((view.scene, view.heading.as_str()), (26, "EXT. PLATZ - TAG"));
    assert_eq!(cold.attach_script("season-script:catpope:9", 1), InspectorAnswer::Ignored);
    assert!(cold.take_timeline_saves().is_empty());
}

#[test]
fn script_inspector_text_edits_save_the_chapter_not_the_season_and_round_trip() {
    let mut story = vector_story();
    descend(&mut story);
    story.pick(Pick::Representation("story-25-script".into()));
    let source = story.scripts["season-script:catpope:1"].text.clone();
    assert!(story.inspector().unwrap().script_text.unwrap().contains("The pope arrives."));
    story.inspector_press(InspectorPress::EditScript);
    assert_eq!(story.edit_script_field(|field| {
        field.select_all();
        field.insert("Ä new scene\nTwo lines 日本語");
    }), InspectorAnswer::Edited);
    assert_eq!(story.inspector().unwrap().script_text.as_deref(), Some("Ä new scene\nTwo lines 日本語"));
    assert_eq!(story.scripts["season-script:catpope:1"].text, source);
    assert_eq!(story.edit_script_field(|field| field.left(false, false)), InspectorAnswer::Ignored);
    story.finish_fixture_timeline_saves();
    let saved = story.saved_fixture().unwrap();
    let doc: Value = serde_json::from_str(&saved).unwrap();
    let rep = &doc["chapters"]["chapter:catpope:3"]["scenes"][0]["representations"][0];
    assert_eq!(rep["text"]["de"], "Ä new scene\nTwo lines 日本語");
    assert_eq!(rep["ref"], "season-script:catpope:1");
    assert_eq!(rep["scene"], 25);
    let mut cold = Story::default();
    cold.load_fixture(&saved).unwrap();
    descend(&mut cold);
    cold.pick(Pick::Representation("story-25-script".into()));
    assert_eq!(cold.inspector().unwrap().script_text, story.inspector().unwrap().script_text);
    cold.inspector_press(InspectorPress::Open);
    let Some(ScriptPanel::View(view)) = cold.script_panel() else { panic!("script opens") };
    assert_eq!(view.text, "Ä new scene\nTwo lines 日本語");
    cold.inspector_press(InspectorPress::EditScript);
    cold.edit_script_field(|field| { field.select_all(); field.backspace(); });
    assert_eq!(cold.script_text().unwrap().1, "", "empty text is an intentional edit, not source fallback");
}

#[test]
fn script_edit_focus_cannot_write_to_another_representation() {
    let mut story = vector_story();
    descend(&mut story);
    story.pick(Pick::Representation("story-25-script".into()));
    story.inspector_press(InspectorPress::EditScript);
    assert!(story.script_field().is_some());
    story.pick(Pick::Representation("story-25-song".into()));
    assert!(story.script_field().is_none());
    assert_eq!(story.edit_script_field(|field| field.insert("wrong")), InspectorAnswer::Ignored);
    assert!(story.take_timeline_saves().is_empty());
    assert!(story.inspector().unwrap().script_text.is_none());
}

#[test]
fn script_text_uses_the_chapter_conflict_gate_and_keeps_the_unsaved_proposal() {
    let mut story = vector_story();
    descend(&mut story);
    story.pick(Pick::Representation("story-25-script".into()));
    story.inspector_press(InspectorPress::EditScript);
    story.edit_script_field(|field| { field.select_all(); field.insert("My draft"); });
    let save = story.take_timeline_saves().pop().unwrap();
    assert_eq!(save.target, DraftTarget::Chapter(chapter()));
    story.finish_timeline_save(save, Err(TimelineSaveError::Conflict { latest: Some(999) }));
    assert!(story.timeline_needs_reload(&Read::Chapter(chapter())));
    assert_eq!(story.edit_script_field(|field| field.insert(" refused")), InspectorAnswer::Ignored);
    assert_eq!(story.script_text().unwrap().1, "My draft");
    assert!(story.take_timeline_saves().is_empty());
}

#[test]
fn reloaded_script_text_invalidates_the_edit_buffer_without_a_write() {
    let mut story = vector_story();
    descend(&mut story);
    story.pick(Pick::Representation("story-25-script".into()));
    story.inspector_press(InspectorPress::EditScript);
    story.receive_script("season-script:catpope:1".into(), Some("de".into()), json!({"text":"# 1. Chapter\n25  INT. ROOM\nA newer source."})).unwrap();
    assert_eq!(story.edit_script_field(|field| field.insert("stale")), InspectorAnswer::Ignored);
    assert!(story.script_field().is_none());
    assert!(story.take_timeline_saves().is_empty());
    assert!(story.script_text().unwrap().1.contains("A newer source."));
}

#[test]
fn script_locales_accept_absent_null_and_object_library_entry() {
    for (entry, expected) in [
        (None, vec!["jp", "de"]),
        (Some(Value::Null), vec!["jp", "de"]),
        (Some(json!({"sourceLanguage":"en","languages":["en","jp","es"]})), vec!["jp", "en", "es"]),
    ] {
        let mut story = vector_story();
        let read = Read::Toon("catpope".into());
        let mut reply = json!({"toon":{"language":"jp"},"seasons":[{"number":1,"chapters":[{"number":3}]}]});
        if let Some(entry) = entry { reply["entry"] = entry; }
        story.receive(&read, reply.clone()).unwrap();
        story.open_chapter(chapter());
        assert!(story.has(&read));
        assert_eq!(story.script_locales(), expected);
        assert_eq!(story.script_candidates(), ["season-script:catpope:1"]);
        reply["toon"] = json!({});
        if !reply["entry"].is_object() {
            story.receive(&read, reply).unwrap();
            assert_eq!(story.script_locales(), ["de"]);
        }
    }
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

#[test]
fn a_webtoon_rep_opens_onto_its_page_and_the_renderer_choice_edits_the_draft() {
    use deck_story::story::PageFlow;
    let mut story = vector_story();
    descend(&mut story);
    story.pick(Pick::Representation("scene-25".into()));
    // the page: the fixture's one slice, vertical, showing its own picture, no shot under it
    let page = story.page().unwrap();
    assert_eq!(page.flow, PageFlow::Vertical);
    assert_eq!(page.slices.len(), 1);
    assert!(matches!(page.slices[0].shows, deck_story::story::SliceShows::Picture));
    assert_eq!(page.slices[0].shot, None);
    // Enter on the picked webtoon rep goes inside onto the page: every slice on the strip
    story.focused = Some(Pick::Representation("scene-25".into()));
    let mut controls = Controls::default();
    assert_eq!(controls.key(&mut story, Key::Enter, false), Some(None));
    assert_eq!(story.level(), &Level::Page { scene: "story-25".into(), rep: "scene-25".into() });
    use deck_kit::base::draw::{DrawList, Rect};
    use deck_kit::base::tokens::{Theme, Tokens, BASE};
    let mut d = DrawList::new(0.6);
    let t = Tokens::new(Theme::Night, BASE);
    controls.draw_timeline(&story, &mut d, &t, Rect { x: 0.0, y: 0.0, w: 1000.0, h: 700.0 }, (-1.0, -1.0));
    assert!(controls.timeline_hits().iter().any(|(_, pick)| matches!(pick, Pick::Slice(_))));
    assert!(d.texts().iter().any(|text| text.contains("Slice")), "{:?}", d.texts());
    // Escape goes back out to the shots level, the rep still the focused pick
    assert_eq!(controls.key(&mut story, Key::Escape, false), Some(None));
    assert_eq!(story.level(), &Level::Shots("story-25".into()));
    assert!(matches!(story.focused, Some(Pick::Representation(ref id)) if id == "scene-25"));
}

#[test]
fn the_page_cells_focus_a_slice_and_the_flow_choice_writes_the_renderer() {
    use deck_story::story::PageFlow;
    let mut story = vector_story();
    descend(&mut story);
    story.pick(Pick::Representation("scene-25".into()));
    story.page_press(PagePress::Slice(0));
    assert!(matches!(story.focused, Some(Pick::Slice(_))), "{:?}", story.focused);
    let fields = story.inspector().unwrap().fields;
    assert!(fields.contains(&("slice".into(), "s1".into())), "{fields:?}");
    assert!(fields.contains(&("shows".into(), "its picture".into())), "{fields:?}");
    assert!(fields.iter().any(|(label, value)| label == "shot" && value.contains("stands alone")), "{fields:?}");
    // the head's choice writes renderer.type through the chapter draft
    assert!(story.page_press(PagePress::Flow(PageFlow::Horizontal)).is_none());
    let saves = story.take_timeline_saves();
    assert_eq!(saves.len(), 1);
    assert_eq!(saves[0].content["scenes"][0]["representations"][2]["renderer"]["type"], "horizontal");
    story.finish_fixture_timeline_saves();
    assert_eq!(story.page().unwrap().flow, PageFlow::Horizontal);
    // a webtoon rep of another story scene reads its own stored flow
    story.pick(Pick::Scene("story-28".into()));
    story.pick(Pick::Representation("scene-28-duel".into()));
    assert_eq!(story.page().unwrap().flow, PageFlow::Horizontal);
    story.pick(Pick::Representation("scene-28".into()));
    assert_eq!(story.page().unwrap().flow, PageFlow::Vertical, "no renderer reads vertical");
    story.pick(Pick::Representation("story-28-blocking".into()));
    assert!(story.page().is_none(), "a scene rep has no page");
}

/// #1111 u6: a page cell draws what its slice shows live – the file its `from` resolves to (the
/// same rule the server serves), or its own picture; a `from` with nothing to serve and no picture
/// of its own draws none, and so does a cell whose picture the host has not fed yet
#[test]
fn the_page_cells_draw_what_the_slice_shows() {
    let vectors: Value = serde_json::from_str(include_str!("../../../../server/tests/fixtures/story/story.json")).unwrap();
    let fixture = json!({
        "toons": [{"id": "catpope", "title": {"en": "Cat Pope"}}],
        "details": {"catpope": {
            "entry": {"sourceLanguage": "en", "languages": ["en", "jp", "es"]},
            "toon": {"language": "es"},
            "seasons": [{"number": 1, "chapters": [{"number": 4}]}],
        }},
        "chapters": {"chapter:catpope:4": vectors["cases"][17]["chapter"]},
        "scripts": {"season-script:catpope:4": {"locale": "de", "doc": {"text": "# 4. Kapitel\n"}}},
    });
    let mut story = Story::default();
    story.load_fixture(&fixture.to_string()).unwrap();
    story.pick(Pick::Toon("catpope".into()));
    story.pick(Pick::Season(1));
    story.pick(Pick::Chapter(ChapterKey { toon: "catpope".into(), number: 4 }));
    story.pick(Pick::Scene("story-31".into()));
    story.pick(Pick::Representation("scene-31".into()));
    // what the cells ask the host for: the from-scene through its camera resolves to the shot's
    // still, the from-still to the still's file, the own picture is its own image; a from with
    // nothing to serve (the script) asks for no file
    assert_eq!(story.page_picture_refs(), [
        "catpope/4/31-1-still.webp".to_string(),
        "winter-still".to_string(),
        "catpope/4/31-1.webp".to_string(),
    ]);
    use deck_kit::base::draw::{DrawList, Prim, Rect};
    use deck_kit::base::tokens::{Theme, Tokens, BASE};
    let t = Tokens::new(Theme::Night, BASE);
    let area = Rect { x: 0.0, y: 0.0, w: 400.0, h: 3000.0 };
    let mut hits = Vec::new();
    let drawn = |d: &DrawList| {
        d.prims().iter().filter_map(|p| if let Prim::Picture { w, h, key, .. } = p { Some((*w, *h, *key)) } else { None }).collect::<Vec<_>>()
    };
    let mut d = DrawList::new(0.6);
    story.draw_page(&mut d, &t, area, (-1.0, -1.0), &mut hits);
    assert!(drawn(&d).is_empty(), "no host has fed a picture yet: {:?}", drawn(&d));
    // the still's file arrives: only its cell draws, the picture keeps its own aspect
    story.receive_page_picture("winter-still", 2, 4, vec![255; 32]).unwrap();
    assert!(story.take_page_pictures_changed());
    let mut d = DrawList::new(0.6);
    story.draw_page(&mut d, &t, area, (-1.0, -1.0), &mut hits);
    let drawn = drawn(&d);
    assert_eq!(drawn.len(), 1, "one cell of four draws: {drawn:?}");
    assert_eq!(drawn[0].2, super::page::page_picture_key("winter-still"));
    assert!((drawn[0].0 / drawn[0].1 - 0.5).abs() < 0.01, "the picture keeps its aspect: {:?}", drawn[0]);
    // the label stays: the cell still says what it shows
    assert!(d.texts().iter().any(|text| text.contains("story-31-still")), "{:?}", d.texts());
    // an invalid picture is refused and leaves the cell without one
    assert!(story.receive_page_picture("catpope/4/31-1.webp", 2, 4, vec![255; 8]).is_err());
}

#[test]
fn the_page_adds_moves_and_removes_slices_through_the_chapter_draft() {
    let mut story = vector_story();
    descend(&mut story);
    story.pick(Pick::Representation("scene-25".into()));
    // the footer's plus appends an empty standard slice; the cell's + inserts one after it
    assert!(story.page_press(PagePress::Add).is_none());
    assert!(story.page_press(PagePress::Insert(0)).is_none());
    let saves = story.take_timeline_saves();
    assert_eq!(saves.len(), 1, "the two edits fold into one chapter save");
    let slices = saves[0].content["scenes"][0]["representations"][2]["slices"].as_array().unwrap();
    assert_eq!(slices.len(), 3);
    assert_eq!(slices[1], json!({ "width": 390, "height": 624 }), "a new slice stands empty at the standard's size");
    story.finish_timeline_save(saves.into_iter().next().unwrap(), Ok(1));
    let page = story.page().unwrap();
    assert_eq!(page.slices.len(), 3);
    assert!(matches!(page.slices[1].shows, deck_story::story::SliceShows::Empty));
    assert!(matches!(page.slices[2].shows, deck_story::story::SliceShows::Empty));
    // a move swaps the cells and the focused slice follows its slice
    story.page_press(PagePress::Slice(0));
    story.page_press(PagePress::Move { index: 0, to: 1 });
    assert!(matches!(story.focused, Some(Pick::Slice(ref key)) if key.index == 1));
    story.finish_fixture_timeline_saves();
    assert!(story.page().unwrap().slices[0].value.get("image").is_none());
    assert_eq!(story.page().unwrap().slices[1].image, Some("catpope/3/25-1.webp"));
    // Keep the picture, but allow removing the empty slice before it.
    story.page_press(PagePress::Remove(1));
    assert!(matches!(story.focused, Some(Pick::Slice(ref key)) if key.index == 1));
    assert!(story.take_timeline_saves().is_empty());
    story.page_press(PagePress::Remove(0));
    assert!(matches!(story.focused, Some(Pick::Slice(ref key)) if key.index == 0));
    story.finish_fixture_timeline_saves();
    let page = story.page().unwrap();
    assert_eq!(page.slices.len(), 2);
    assert_eq!(page.slices[0].image, Some("catpope/3/25-1.webp"));
    // removing the last slice of a page drops the focus
    story.pick(Pick::Scene("story-28".into()));
    story.pick(Pick::Representation("scene-28".into()));
    assert!(story.page().unwrap().slices.is_empty());
    story.page_press(PagePress::Add);
    story.finish_fixture_timeline_saves();
    story.page_press(PagePress::Slice(0));
    story.page_press(PagePress::Remove(0));
    story.finish_fixture_timeline_saves();
    assert!(story.page().unwrap().slices.is_empty());
    assert!(story.focused.is_none());
}

#[test]
fn the_inspector_assigns_what_a_slice_shows_its_shot_and_its_size() {
    let mut story = vector_story();
    descend(&mut story);
    story.pick(Pick::Representation("scene-25".into()));
    story.page_press(PagePress::Slice(0));
    // the picked slice's section: every non-webtoon rep of the story scene, the shots' cameras and ids
    let section = story.inspector().unwrap().slice.unwrap();
    assert_eq!(section.index, 0);
    assert!(section.reps.iter().all(|(_, kind)| *kind != "webtoon"));
    assert!(section.reps.iter().any(|(id, kind)| id == "story-25-blocking" && *kind == "scene"));
    assert_eq!(section.shows, None, "the fixture's slice shows its picture");
    assert!(section.has_picture);
    assert_eq!(section.shots, ["sb-25-1"]);
    assert_eq!(section.size, (390.0, 624.0));
    // a scene shows through a camera: the first story shot's camera is the default
    assert_eq!(
        story.inspector_press(InspectorPress::Slice(0, SliceChange::Rep("story-25-blocking".into()))),
        InspectorAnswer::Edited
    );
    let section = story.inspector().unwrap().slice.unwrap();
    assert_eq!(section.shows.as_deref(), Some("story-25-blocking"));
    assert_eq!(section.camera.as_deref(), Some("sb-25-1"));
    assert_eq!(section.cameras, ["sb-25-1"]);
    // back to its picture, then empty: `from` and the picture go
    assert_eq!(story.inspector_press(InspectorPress::Slice(0, SliceChange::Picture)), InspectorAnswer::Edited);
    assert!(story.inspector().unwrap().slice.unwrap().has_picture);
    assert_eq!(story.inspector_press(InspectorPress::Slice(0, SliceChange::Empty)), InspectorAnswer::Edited);
    let section = story.inspector().unwrap().slice.unwrap();
    assert!(!section.has_picture && section.shows.is_none());
    assert!(matches!(story.page().unwrap().slices[0].shows, deck_story::story::SliceShows::Empty));
    // the shot it lies under and its size
    assert_eq!(story.inspector_press(InspectorPress::Slice(0, SliceChange::Shot(Some("sb-25-1".into())))), InspectorAnswer::Edited);
    assert_eq!(story.inspector_press(InspectorPress::Slice(0, SliceChange::Size(390.0, 390.0))), InspectorAnswer::Edited);
    story.finish_fixture_timeline_saves();
    let saved: Value = serde_json::from_str(&story.saved_fixture().unwrap()).unwrap();
    let slice = &saved["chapters"]["chapter:catpope:3"]["scenes"][0]["representations"][2]["slices"][0];
    assert_eq!(slice["shot"], "sb-25-1");
    assert_eq!((slice["width"].as_f64(), slice["height"].as_f64()), (Some(390.0), Some(390.0)), "{slice}");
    assert!(slice.get("image").is_none() && slice.get("from").is_none(), "{slice}");
    // a camera change without a `from` does not write
    assert_eq!(story.inspector_press(InspectorPress::Slice(0, SliceChange::Camera("other".into()))), InspectorAnswer::Ignored);
}

#[test]
fn the_footer_filter_keeps_the_origin_a_storyfront_pick_or_a_kind_with_their_ancestors() {
    use deck_kit::base::draw::{DrawList, Rect};
    use deck_kit::base::tokens::{Theme, Tokens, BASE};
    let mut story = vector_story();
    descend(&mut story);
    let t = Tokens::new(Theme::Night, BASE);
    let mut d = DrawList::new(0.6);
    let area = Rect { x: 0.0, y: 0.0, w: t.size.rem(24.0), h: 2000.0 };
    let mut hits = Vec::new();
    let draw = |story: &Story, d: &mut DrawList, hits: &mut Hits| {
        hits.clear();
        story.draw_tree(d, &t, (area, area), (-1.0, -1.0), hits);
    };
    let reps = |hits: &Hits| {
        hits.iter()
            .filter_map(|(_, p)| match p {
                Pick::Representation(id) => Some(id.clone()),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    // the icon is in the footer; its menu opens upward over the rows with what the context holds
    story.pick(Pick::Filter);
    draw(&story, &mut d, &mut hits);
    assert!(hits.iter().any(|(_, p)| *p == Pick::Filter));
    let menu: Vec<_> = hits
        .iter()
        .filter_map(|(_, p)| match p {
            Pick::FilterPick(choice) => Some(*choice),
            _ => None,
        })
        .collect();
    assert!(menu.contains(&None), "All {menu:?}");
    for entry in [StoryFilter::Origin, StoryFilter::Storyfront, StoryFilter::Kind("script"), StoryFilter::Kind("webtoon")] {
        assert!(menu.contains(&Some(entry)), "{entry:?} in {menu:?}");
    }
    // a kind: only its rows and the ancestors needed to read them
    story.pick(Pick::FilterPick(Some(StoryFilter::Kind("script"))));
    draw(&story, &mut d, &mut hits);
    assert_eq!(reps(&hits), ["story-25-script"]);
    for pick in [Pick::Toon("catpope".into()), Pick::Season(1), Pick::Chapter(chapter()), Pick::Scene("story-25".into())] {
        assert!(hits.iter().any(|(_, p)| *p == pick), "{pick:?} kept");
    }
    assert!(!hits.iter().any(|(_, p)| matches!(p, Pick::Shots | Pick::Shot(_) | Pick::Slice(_))));
    // the origin: the canon alone
    story.pick(Pick::FilterPick(Some(StoryFilter::Origin)));
    draw(&story, &mut d, &mut hits);
    assert_eq!(reps(&hits), ["story-25-blocking"]);
    // picked by a storyfront: the webtoon's scene rep and the canon's picks
    story.pick(Pick::FilterPick(Some(StoryFilter::Storyfront)));
    draw(&story, &mut d, &mut hits);
    assert_eq!(reps(&hits), ["story-25-blocking", "scene-25"]);
    // All brings every row back
    story.pick(Pick::FilterPick(None));
    draw(&story, &mut d, &mut hits);
    assert_eq!(reps(&hits).len(), 7);
}

/// #1176 unit 2: a master opened from the Library shows in the Canvas float with no slot; its try-on binds the
/// float to the slot, and opening a slot's canvas lets the master go.
#[test]
fn a_master_opens_with_no_slot_and_its_try_on_binds_the_canvas_to_the_slot() {
    let mut story = vector_story();
    assert!(!story.open_master("generator:render"), "no chapter open: nothing to open it in");
    descend(&mut story);
    assert!(!story.open_master("scene:nave"), "a master is a generator: canvas");
    let serial = story.canvas_serial();
    assert!(story.open_master("generator:render"));
    assert!(story.canvas_serial() > serial);
    assert_eq!((story.canvas_master(), story.canvas_slot()), (Some("generator:render"), None));
    assert!(story.canvas_open());
    assert!(story.try_on("story-25", "story-25-blocking"));
    assert_eq!(story.canvas_master(), None);
    assert_eq!(story.canvas_slot().map(|s| s.representation.as_str()), Some("story-25-blocking"));
    assert!(!story.try_on("story-25", "story-25-blocking"), "no master open: no try-on");
    assert!(story.open_master("generator:render"));
    story.pick(Pick::Representation("story-25-blocking".into()));
    assert!(story.open_canvas());
    assert_eq!(story.canvas_master(), None, "a slot's canvas lets the master go");
    story.close_canvas();
    assert!(!story.canvas_open());
}

/// #1121 (H3): a video slot filled by a canvas (`generator:render`) plays on its lane the version its pick names, as
/// the host hands it from the core; with nothing picked the lane keeps the "Not rendered" gap and no file is asked for.
#[test]
fn a_canvas_video_plays_on_its_lane_the_version_its_pick_names() {
    let mut vectors: Value = serde_json::from_str(include_str!("../../../../server/tests/fixtures/story/story.json")).unwrap();
    let reps = vectors["cases"][0]["chapter"]["scenes"][0]["representations"].as_array_mut().unwrap();
    reps.iter_mut().find(|rep| rep["id"] == "story-25-video").unwrap()["ref"] = json!("generator:render");
    let fixture = json!({
        "toons": [{"id": "catpope", "title": {"en": "Cat Pope"}}],
        "details": {"catpope": {
            "entry": {"sourceLanguage": "en", "languages": ["en", "jp", "es"]},
            "toon": {"language": "es"},
            "seasons": [{"number": 1, "chapters": [{"number": 3}]}],
        }},
        "chapters": {"chapter:catpope:3": vectors["cases"][0]["chapter"]},
        "scripts": {"season-script:catpope:1": {"locale": "de", "doc": {"text": FIXTURE_SCRIPT}}},
    });
    let mut story = Story::default();
    story.load_fixture(&fixture.to_string()).unwrap();
    descend(&mut story);
    story.open_linked_scene(&chapter(), "story-25").unwrap();
    assert_eq!(story.level(), &Level::Shots("story-25".into()), "inside the scene its media lanes show");

    let slot = ("story-25".to_string(), "story-25-video".to_string());
    assert_eq!(story.canvas_media_slots(), std::slice::from_ref(&slot), "the song names a file: only the video is a canvas's");
    assert!(story.timeline_media_refs().contains(&"generator:render".to_string()), "nothing picked: the slot keeps its canvas address");
    let gap = story.media.lane("generator:render", 0.0).unwrap();
    assert!(gap.frame_at(0.5).is_none(), "no file answers a canvas address: the lane shows the gap");

    let picked = "video:catpope/3/story-25-video-render-1.mp4".to_string();
    assert!(story.set_canvas_shows(BTreeMap::from([(slot.clone(), picked.clone())])));
    assert!(!story.set_canvas_shows(BTreeMap::from([(slot, picked.clone())])), "the same answer changes nothing");
    let refs = story.timeline_media_refs();
    assert!(refs.contains(&picked) && refs.contains(&"audio:winter".to_string()), "{refs:?}");
    assert!(!refs.iter().any(|r| r.starts_with("generator:")), "{refs:?}");

    let frame = |time: f64| StoryFrame { time, rgba: vec![0; STORY_FRAME[0] * STORY_FRAME[1] * 4] };
    story
        .receive_media(picked.clone(), StoryMedia::Video { duration: 4.0, aspect: 16.0 / 9.0, frames: vec![frame(0.0), frame(2.0)] })
        .unwrap();
    let start = 0.0;
    let playing = story.media.lane(&picked, start).unwrap();
    let (early, late) = (playing.frame_at(start + 0.5).unwrap(), playing.frame_at(start + 2.5).unwrap());
    assert!(early.time == 0.0 && late.time == 2.0, "the lane follows the playhead through the picked video");
    assert!(playing.frame_at(start + 4.5).is_none(), "past its end the video shows nothing");
}
