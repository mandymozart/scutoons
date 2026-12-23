use super::*;
use deck_core::history;
use deck_story::flow::slice_flow;
use deck_story::json::Json;
use deck_story::neutral::{resolve_group, NeutralLanguages};

const PAGE: &str = "/scenes/0/representations/2";
const LEVEL: &str = "story-25/scene-25/slices";

fn open(fixture: &str) -> Story {
    let mut story = Story::default();
    story.load_fixture(fixture).unwrap();
    descend(&mut story);
    story.pick(Pick::Representation("scene-25".into()));
    story
}

fn two_slices(setup: impl FnOnce(&mut Value)) -> Story {
    let mut fixture = vector_story().binding.fixture.unwrap();
    let doc = &mut fixture["chapters"][chapter().address()];
    let page = doc.pointer_mut(PAGE).unwrap();
    page["slices"] = json!([
        {"width":390,"height":624,"image":"a.webp","shot":"25-1",
         "dialog":[{"id":"a","text":{"en":"One","es":"Uno"}}]},
        {"width":390,"height":624,"image":"b.webp","shot":"25-2",
         "dialog":[{"id":"b","text":{"en":"Two","es":"Dos"}}]}
    ]);
    page["events"] = json!([
        {"type":"showTextBox","params":{"dialog":"a"}},
        {"type":"showTextBox","params":{"dialog":"b"}}
    ]);
    setup(doc);
    open(&fixture.to_string())
}

fn assert_doc(story: &Story, expected: &Value) {
    let changes = history::changes(expected, story.canvas_doc().unwrap());
    assert!(changes.is_empty(), "{changes:#?}");
}

fn assert_reader(doc: &Value, index: usize, id: &str, en: &str, es: &str) {
    let group = Json::parse(&doc.pointer(PAGE).unwrap().to_string()).unwrap();
    let flow = slice_flow(std::slice::from_ref(&group), 0, index, &Default::default());
    let boxes: Vec<_> = flow.get("nodes").unwrap().as_array().unwrap().iter()
        .filter_map(|node| node.get("boxes")?.as_array()?.first()?.as_str()).collect();
    assert_eq!(boxes, [id]);
    let languages = NeutralLanguages { source: "en", languages: &["en".into(), "es".into()] };
    for (locale, expected) in [("en", en), ("es", es)] {
        let served = resolve_group(&group, locale, &languages);
        let dialog = &served.get("slices").unwrap().as_array().unwrap()[index]
            .get("dialog").unwrap().as_array().unwrap()[0];
        assert_eq!(dialog.get("id").unwrap().as_str(), Some(id));
        assert_eq!(dialog.get("text").unwrap().as_str(), Some(expected));
    }
}

#[test]
fn two_canvas_owners_survive_refused_edits_pending_translation_and_cold_reopen() {
    let mut story = two_slices(|doc| {
        let fixture: Value = serde_json::from_str(include_str!("fixtures/canvas.json")).unwrap();
        let template = &fixture["chapters"][chapter().address()];
        for (i, name) in ["alpha", "beta"].iter().enumerate() {
            let level = format!("{LEVEL}/{i}/image");
            let owner = format!("story:{}/{level}", chapter().address());
            let canvas = format!("generator:{name}");
            doc.pointer_mut(PAGE).unwrap()["slices"][i]["image"] = json!(canvas);
            let mut stored: Value = serde_json::from_str(template["canvases"]["generator:scene-to-video"].as_str().unwrap()).unwrap();
            stored["home"] = json!(owner);
            stored["id"] = json!(canvas);
            doc["canvases"][&canvas] = json!(stored.to_string());
            let mut results: Value = serde_json::from_str(template["spore_results"]["story-25/render"].as_str().unwrap()).unwrap();
            results["owner"] = json!(owner);
            results["items"][0]["made_by"]["canvas"] = json!(canvas);
            results["items"][0]["take"]["passed"]["work"] = json!(format!("picture:{name}"));
            doc["spore_results"][&level] = json!(results.to_string());
            doc["own_values"][level] = json!({"extra":name});
        }
    });
    story.page_press(PagePress::Slice(1));
    assert!(story.open_slice_canvas(1));
    let focus = story.focused.clone();
    let mut expected = story.canvas_doc().unwrap().clone();
    expected.pointer_mut(PAGE).unwrap()["slices"][0]["dialog"][0]["text"]["es"] = json!("Una");
    assert!(story.edit_chapter("Translate", |doc| {
        doc.pointer_mut(PAGE)?["slices"][0]["dialog"][0]["text"]["es"] = json!("Una");
        Some(())
    }));
    for press in [PagePress::Move { index: 0, to: 1 }, PagePress::Insert(0), PagePress::Remove(0)] {
        let slot = story.canvas_slot().cloned();
        let serial = story.canvas_serial();
        story.status = None;
        story.page_press(press);
        assert!(story.status.is_some());
        assert_doc(&story, &expected);
        assert_eq!(story.focused, focus);
        assert_eq!(story.canvas_slot(), slot.as_ref());
        assert_eq!(story.canvas_serial(), serial);
        story.close_canvas();
    }
    story.finish_fixture_timeline_saves();
    let cold = open(&story.saved_fixture().unwrap());
    assert_doc(&cold, &expected);
    assert_reader(cold.canvas_doc().unwrap(), 0, "a", "One", "Una");
    assert_reader(cold.canvas_doc().unwrap(), 1, "b", "Two", "Dos");
}

#[test]
fn empty_slice_edits_cannot_shift_or_inherit_another_slots_values() {
    let mut story = two_slices(|doc| {
        doc.pointer_mut(PAGE).unwrap()["slices"][0] = json!({"width":390,"height":624});
        doc["own_values"] = json!({
            format!("{LEVEL}/1/image"): {"extra":"second"},
            format!("{LEVEL}/2/image"): {"extra":"orphan"}
        });
    });
    let before = story.canvas_doc().unwrap().clone();
    for press in [PagePress::Remove(0), PagePress::Add, PagePress::Insert(1)] {
        story.status = None;
        story.page_press(press);
        assert!(story.status.is_some());
        assert_doc(&story, &before);
    }
    assert!(story.take_timeline_saves().is_empty());
}

#[test]
fn either_map_home_listener_or_open_slot_alone_blocks_reindexing() {
    let level = format!("{LEVEL}/1/image");
    let owner = format!("story:{}/{level}", chapter().address());
    for case in ["own_values", "spore_results", "home", "listener", "open", "generator"] {
        let mut story = two_slices(|doc| match case {
            "own_values" => doc[case] = json!({level.clone():{"extra":"second"}}),
            "spore_results" => doc[case] = json!({level.clone():"broken"}),
            "home" => doc["canvases"]["generator:b"] = json!(json!({"home":owner}).to_string()),
            "listener" => doc["spore_results"]["elsewhere"] = json!(json!({"address":format!("{owner}#canvas.failed")}).to_string()),
            "generator" => doc.pointer_mut(PAGE).unwrap()["slices"][1]["image"] = json!("generator:b"),
            _ => (),
        });
        if case == "open" {
            assert!(story.open_slice_canvas(1));
        }
        let before = story.canvas_doc().unwrap().clone();
        story.page_press(PagePress::Insert(0));
        assert!(story.status.is_some(), "{case}");
        assert_doc(&story, &before);
        assert!(story.take_timeline_saves().is_empty());
        story.page_press(PagePress::Add);
        assert_eq!(story.page().unwrap().slices.len(), 3, "{case}");
    }
}

#[test]
fn swap_insert_remove_reopen_and_revert_preserve_reader_targets() {
    let mut story = two_slices(|_| {});
    let before = story.canvas_doc().unwrap().clone();
    story.page_press(PagePress::Slice(0));
    story.page_press(PagePress::Move { index: 0, to: 1 });
    story.page_press(PagePress::Insert(0));
    assert!(matches!(&story.focused, Some(Pick::Slice(k)) if k.index == 2 && k.shot.as_deref() == Some("25-1")));
    story.page_press(PagePress::Slice(1));
    story.page_press(PagePress::Remove(1));
    assert!(matches!(&story.focused, Some(Pick::Slice(k)) if k.index == 1 && k.shot.as_deref() == Some("25-1")));
    story.page_press(PagePress::Remove(1));
    assert!(story.status.as_deref().unwrap().contains("empty"));
    story.finish_fixture_timeline_saves();
    let mut cold = open(&story.saved_fixture().unwrap());
    let mut expected = before.clone();
    expected.pointer_mut(PAGE).unwrap()["slices"].as_array_mut().unwrap().swap(0, 1);
    assert_doc(&cold, &expected);
    assert_reader(cold.canvas_doc().unwrap(), 0, "b", "Two", "Dos");
    assert_reader(cold.canvas_doc().unwrap(), 1, "a", "One", "Uno");
    assert!(cold.edit_chapter("Undo swap", |doc| {
        *doc = history::revert(&before, &expected, doc).doc;
        Some(())
    }));
    cold.finish_fixture_timeline_saves();
    assert_doc(&open(&cold.saved_fixture().unwrap()), &before);
}

#[test]
fn stale_slice_save_cannot_overwrite_the_newer_revision() {
    let mut story = two_slices(|_| {});
    let mut newer = story.canvas_doc().unwrap().clone();
    newer.pointer_mut(PAGE).unwrap()["slices"][1]["image"] = json!("other.webp");
    story.page_press(PagePress::Insert(0));
    let save = story.take_timeline_saves().pop().unwrap();
    assert_eq!(save.base, 0);
    story.page_press(PagePress::Add);
    let pending = story.canvas_doc().unwrap().clone();
    story.finish_timeline_save(save, Err(TimelineSaveError::Conflict { latest: Some(2) }));
    story.page_press(PagePress::Remove(1));
    story.receive_versioned(&Read::Chapter(chapter()), newer.clone(), Some(1)).unwrap();
    assert_doc(&story, &pending);
    assert!(story.take_timeline_saves().is_empty());
    story.receive_versioned(&Read::Chapter(chapter()), newer.clone(), Some(2)).unwrap();
    assert_doc(&story, &newer);
    assert!(story.take_timeline_saves().is_empty());
}

#[test]
fn saved_reveal_trace_survives_view_and_moving_slice() {
    let mut story = two_slices(|doc| {
        let page = doc.pointer_mut(PAGE).unwrap();
        page["slices"][1]["items"] = json!([
            {"id":"first","item":"asset"},
            {"id":"second","item":"asset","action":"events","events":[{"id":"second-reveal","type":"showTextBox","params":{"dialog":"a"}}]}
        ]);
        page["slices"].as_array_mut().unwrap().push(json!({"width":390,"height":624}));
    });
    let before = story.canvas_doc().unwrap().clone();
    let revision = story.chapter_draft_version(&chapter());
    let trace = |story: &Story| {
        let slot = story.canvas_slot().unwrap();
        deck_story::flow::saved_reveals(story.canvas_doc().unwrap(), &slot.scene, &slot.representation).unwrap()
    };
    assert!(story.open_canvas());
    let projected = trace(&story);
    assert!(projected[0].events.is_empty());
    let linked = &projected[1].events[0];
    assert_eq!(linked.event, "second-reveal");
    assert_eq!(linked.box_id, "a");
    assert_eq!(before.pointer(linked.source.as_ref().unwrap()), Some(&json!("a")));
    assert_doc(&story, &before);
    assert_eq!(story.chapter_draft_version(&chapter()), revision);
    assert!(story.take_timeline_saves().is_empty());
    story.close_canvas();
    story.page_press(PagePress::Move { index: 0, to: 2 });
    assert!(story.status.is_none());
    story.page_press(PagePress::Insert(0));
    assert!(story.status.is_none());
    story.finish_fixture_timeline_saves();
    let mut reopened = open(&story.saved_fixture().unwrap());
    assert!(reopened.open_canvas());
    let moved = trace(&reopened);
    let moved_link = &moved[1].events[0];
    assert_eq!(moved_link.key, linked.key);
    assert_ne!(moved_link.source, linked.source);
    assert_eq!(reopened.canvas_doc().unwrap().pointer(moved_link.source.as_ref().unwrap()), Some(&json!("a")));
}
