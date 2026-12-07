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

/// U2 as a person runs it in Story's timeline: a variant of the blocking, one of its keys overwritten, the blocking's key
/// changed under it, the mark, cleared both ways; the added bubble keeps keys of its own.
mod keys_over_a_base {
    use super::*;
    use deck_kit::base::draw::{DrawList, Rect};
    use deck_kit::base::tokens::{Theme, Tokens, BASE};
    use deck_kit::editor::timeline::Event;
    use deck_ui::story_editor::{ChapterKey, Controls, Key, Pick, Story};

    const DIST: &str = "camera.shot.wide.distance";
    const BUBBLE: &str = "holder.bubble.size";

    const KEYS: &str = include_str!("../../../ui/src/story_editor/fixtures/keys.json");

    struct Run {
        story: Story,
        stage: Stage,
        controls: Controls,
    }

    impl Run {
        fn new() -> Self {
            let mut run = Self { story: Story::default(), stage: Stage::default(), controls: Controls::default() };
            run.story.load_native_fixture(KEYS).unwrap();
            run.stage.load_fixture(KEYS).unwrap();
            run.story.open_chapter(ChapterKey::parse("chapter:catpope:3").unwrap());
            run.draw();
            let scene = run.controls.timeline_hits().iter().find(|(_, pick)| *pick == Pick::Scene("story-25".into())).unwrap().0;
            run.click(center(scene));
            assert_eq!(run.controls.key(&mut run.story, Key::Enter, false), Some(None));
            run
        }

        /// the editor host's frame: the stage's scene, the keys, the saves, the timeline
        fn draw(&mut self) -> Value {
            let reference = self.story.stage_scene().map(str::to_string);
            assert_eq!(self.stage.prepare(reference.as_deref()), None);
            self.stage.sync_keys(&mut self.story);
            for (id, content) in self.story.finish_fixture_timeline_saves() {
                self.stage.keep_draft(&id, json!({ "content": content }));
            }
            let mut d = DrawList::new(0.5);
            let area = Rect { x: 0.0, y: 0.0, w: 1600.0, h: 960.0 };
            let t = Tokens::new(Theme::Night, BASE);
            // twice: the controls' places are the last picture's
            for _ in 0..2 {
                self.controls.draw_native_timeline(&self.story, &mut d, &t, area, (-1.0, -1.0), 0.0);
            }
            self.controls.timeline_probe().unwrap()
        }

        fn click(&mut self, at: (f32, f32)) {
            self.drag(at, (0.0, 0.0));
        }

        fn drag(&mut self, at: (f32, f32), by: (f32, f32)) {
            assert!(self.controls.press_at(&mut self.story, at, false, 0).is_some());
            if by != (0.0, 0.0) {
                self.controls.timeline_input(&mut self.story, Event::Move(at.0 + by.0, at.1 + by.1));
            }
            self.controls.timeline_input(&mut self.story, Event::Release);
        }

        /// picks a variant and opens a field's graph
        fn open(&mut self, variant: &str, field: &str) -> Value {
            self.story.pick(Pick::Representation(variant.into()));
            let p = self.draw();
            self.click(center(rect(&lane(&p, field)["header"])));
            let p = self.draw();
            self.click(center(rect(&p["controls"]["Curve"])));
            self.draw()
        }

        fn press(&mut self, control: &str) -> Value {
            let p = self.draw();
            self.click(center(rect(&p["controls"][control])));
            self.draw()
        }

        fn raise(&mut self, key: &str, by: f32) -> Value {
            let p = self.draw();
            self.drag(point(&p, key), (0.0, -by));
            self.draw()
        }

        fn row(&self, id: &str) -> &Value {
            self.story.scene_draft(id).unwrap()
        }
    }

    fn rect(v: &Value) -> Rect {
        let [x, y, w, h]: [f32; 4] = serde_json::from_value(v.clone()).unwrap_or_else(|_| panic!("no place: {v}"));
        Rect { x, y, w, h }
    }

    fn center(r: Rect) -> (f32, f32) {
        (r.x + r.w * 0.5, r.y + r.h * 0.5)
    }

    fn point(p: &Value, key: &str) -> (f32, f32) {
        serde_json::from_value(p["keyPoints"][key].clone()).unwrap()
    }

    fn lane<'a>(p: &'a Value, field: &str) -> &'a Value {
        p["keys"].as_array().unwrap().iter().find(|row| row["field"] == field).unwrap_or_else(|| panic!("no lane {field}: {p}"))
    }

    fn value(p: &Value, key: usize) -> f64 {
        lane(p, DIST)["curve"]["key"][key]["value"].as_f64().unwrap()
    }

    #[test]
    fn u2_runs_and_the_mark_clears_both_ways() {
        for take in [true, false] {
            let mut run = Run::new();
            let blocking = run.row("blocking").clone();
            let p = run.open("webtoon", DIST);
            assert_eq!((&lane(&p, DIST)["taken"], &lane(&p, DIST)["marked"]), (&json!([0, 1, 2]), &json!([])), "it starts from the base's keys");

            let p = run.raise("1", 20.0);
            let mine = value(&p, 1);
            assert!(mine > 4.0);
            assert_eq!((&lane(&p, DIST)["taken"], lane(&p, DIST)["base"]["key"][1]["value"].as_f64()), (&json!([0, 2]), Some(4.0)));
            let over = &run.row("webtoon")["overwrite"];
            assert_eq!((over.as_array().unwrap().len(), &over[0]["at"]), (1, &json!(["curve", DIST, "key", "1"])), "one key is stored");
            assert_eq!(run.row("blocking"), &blocking, "the base is not written to");
            assert_eq!(run.stage.curves().unwrap().1[DIST].value_at(2.0), Some(mine), "the stage plays it");

            run.open("blocking", DIST);
            let theirs = value(&run.raise("1", 35.0), 1);
            assert!(theirs > 4.0 && theirs != mine);

            let p = run.open("webtoon", DIST);
            assert_eq!((value(&p, 1), &lane(&p, DIST)["marked"]), (mine, &json!([1])), "mine holds, with a mark");
            assert_eq!(lane(&p, DIST)["base"]["key"][1]["value"].as_f64(), Some(theirs));

            let p = run.press(if take { "Take the base's" } else { "Keep mine" });
            assert_eq!((value(&p, 1), &lane(&p, DIST)["marked"]), (if take { theirs } else { mine }, &json!([])));
            assert_eq!(lane(&p, DIST)["taken"], if take { json!([0, 1, 2]) } else { json!([0, 2]) });
            assert!(p["controls"].get("Keep mine").is_none());
            assert_eq!(run.story.status, None);
        }
    }

    #[test]
    fn an_added_entity_has_its_own_keys_and_a_refused_edit_leaves_the_curve() {
        let mut run = Run::new();
        let p = run.open("webtoon", BUBBLE);
        assert!(lane(&p, BUBBLE)["base"].is_null() && lane(&p, BUBBLE)["taken"] == json!([]));
        run.click(point(&p, "0"));
        assert!(run.controls.timeline_key(&mut run.story, "Delete", false, false));
        let p = run.draw();
        assert_eq!(lane(&p, BUBBLE)["curve"]["key"].as_array().unwrap().len(), 1);
        assert_eq!(run.row("webtoon")["curve"][BUBBLE]["key"].as_array().unwrap().len(), 1);
        assert!(run.row("webtoon").get("overwrite").is_none());

        // a key of the base's is not deleted from here
        run.click(center(rect(&lane(&p, DIST)["header"])));
        let p = run.draw();
        run.click(point(&p, "0"));
        assert!(run.controls.timeline_key(&mut run.story, "Delete", false, false));
        let p = run.draw();
        assert_eq!(lane(&p, DIST)["curve"]["key"].as_array().unwrap().len(), 3);
        assert!(run.story.status.as_deref().unwrap().contains("not deleted here"));
    }

    #[test]
    fn a_camera_of_the_base_moves_in_the_variant_alone() {
        let mut run = Run::new();
        let blocking = run.row("blocking").clone();
        run.story.pick(Pick::Representation("webtoon".into()));
        run.draw();
        let cameras = run.stage.cameras().to_vec();
        run.story.stage_action(deck_ui::story_editor::StageAction::Camera("close".into()), &cameras);
        let field = "camera.shot.close.distance";
        let p = run.draw();
        run.click(center(rect(&lane(&p, field)["header"])));
        run.draw();
        assert!(run.controls.timeline_key(&mut run.story, "Insert", false, false));
        let p = run.draw();
        assert_eq!(lane(&p, field)["curve"]["key"][0]["value"], 2.3);
        assert_eq!(run.row("webtoon")["overwrite"][0]["at"], json!(["curve", field]));
        assert_eq!(run.row("blocking"), &blocking);
    }
}

/// U8 as Story's Inspector runs it: the webtoon reviewed the blocking at v4; what the blocking did since lists by
/// fate, each answer writes the row, and the review closes with `seen` moved up.
mod review_of_a_base {
    use super::*;
    use deck_story::story::{FollowKind, FollowMode};
    use deck_ui::story_editor::{ChapterKey, InspectorPress, Pick, Story};

    const KEYS: &str = include_str!("../../../ui/src/story_editor/fixtures/keys.json");
    const KEY: &str = "camera.shot.wide.distance";

    fn run() -> (Story, Stage) {
        let mut story = Story::default();
        story.load_native_fixture(KEYS).unwrap();
        let mut stage = Stage::default();
        stage.load_fixture(KEYS).unwrap();
        story.open_chapter(ChapterKey::parse("chapter:catpope:3").unwrap());
        story.pick(Pick::Scene("story-25".into()));
        story.pick(Pick::Representation("webtoon".into()));
        (story, stage)
    }

    /// the editor host's frame for the review: the answers applied, the lists read again, the saves kept
    fn frame(story: &mut Story, stage: &mut Stage) {
        stage.sync_review(story);
        for (id, content) in story.finish_fixture_timeline_saves() {
            stage.keep_draft(&id, json!({ "content": content }));
        }
        stage.sync_review(story);
    }

    fn at(path: &[&str]) -> Vec<String> {
        path.iter().map(|s| s.to_string()).collect()
    }

    fn row(story: &Story, id: &str) -> Value {
        story.scene_draft(id).unwrap().clone()
    }

    #[test]
    fn u8_review_lists_answers_and_closes() {
        let (mut story, mut stage) = run();
        frame(&mut story, &mut stage);
        assert!(story.inspector().unwrap().review.is_none(), "the base has not moved since v4");

        // the blocking advances to v5: a key moved, a camera moved, a holder arrived
        let mut blocking = row(&story, "blocking");
        blocking["version"] = json!(5);
        blocking["curve"][KEY]["key"][1]["value"] = json!(4.5);
        blocking["camera"]["shot"][0]["distance"] = json!(6.5);
        blocking["holder"] = json!([{ "id": "pope", "ref": "character:catpope" }]);
        story.receive_scene_draft("blocking", blocking.clone(), 5).unwrap();
        frame(&mut story, &mut stage);
        let review = story.inspector().unwrap().review.unwrap();
        assert_eq!((review.base.as_str(), review.seen), ("blocking", Some(4)));
        assert_eq!(review.waiting.len(), 3, "every kind asks by default");
        let key = at(&["curve", KEY, "key", "1"]);
        assert!(review.waiting.iter().any(|c| c.at == key));
        assert!(review.waiting.iter().any(|c| c.at == at(&["camera", "shot", "wide", "distance"])));

        // the selects: cameras never, pieces take – the camera waits no longer, the holder arrives alone
        assert_eq!(
            story.inspector_press(InspectorPress::ReviewFollow { kind: FollowKind::Cameras, mode: FollowMode::Never }),
            deck_ui::story_editor::InspectorAnswer::Edited
        );
        assert_eq!(
            story.inspector_press(InspectorPress::ReviewFollow { kind: FollowKind::Pieces, mode: FollowMode::Take }),
            deck_ui::story_editor::InspectorAnswer::Edited
        );
        frame(&mut story, &mut stage);
        let review = story.inspector().unwrap().review.unwrap();
        assert_eq!(
            (
                review.waiting.iter().map(|c| c.at.clone()).collect::<Vec<_>>(),
                review.not_taken.iter().map(|c| c.at.clone()).collect::<Vec<_>>(),
                review.taken.iter().map(|c| c.at.clone()).collect::<Vec<_>>()
            ),
            (vec![key.clone()], vec![at(&["camera", "shot", "wide", "distance"])], vec![at(&["holder"])]),
        );
        assert_eq!(row(&story, "webtoon")["based"]["follow"]["cameras"], "never");
        assert_eq!(row(&story, "webtoon")["based"]["follow"]["pieces"], "take");

        // take the waiting key: it leaves the review as an overwrite that saw the base now
        assert_eq!(
            story.inspector_press(InspectorPress::ReviewAnswer { at: key.clone(), take: true }),
            deck_ui::story_editor::InspectorAnswer::Edited
        );
        frame(&mut story, &mut stage);
        let webtoon = row(&story, "webtoon");
        assert_eq!(webtoon["overwrite"][0]["at"], json!(["curve", KEY, "key", "1"]));
        assert_eq!(webtoon["overwrite"][0]["value"]["value"], 4.5);
        assert_eq!(webtoon["overwrite"][0]["seen"], webtoon["overwrite"][0]["value"], "taken as it is now");
        let review = story.inspector().unwrap().review.unwrap();
        assert_eq!(review.waiting.len(), 0);

        // the review closes: the held-back camera pins as the row reads it, seen moves up to v5
        assert_eq!(story.inspector_press(InspectorPress::Reviewed), deck_ui::story_editor::InspectorAnswer::Edited);
        frame(&mut story, &mut stage);
        let webtoon = row(&story, "webtoon");
        assert_eq!(webtoon["based"]["seen"], 5);
        assert_eq!(webtoon["overwrite"][1]["at"], json!(["camera", "shot", "wide", "distance"]));
        assert_eq!((webtoon["overwrite"][1]["value"].clone(), webtoon["overwrite"][1]["seen"].clone()), (json!(6.1), json!(6.5)));
        assert!(story.inspector().unwrap().review.is_none(), "nothing lists once seen stands at the base's version");
        assert!(story.status.is_none());
    }
}
