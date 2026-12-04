use deck_sequence::{vectors, Cursor, Driver, Sequence, To};
use deck_story::story::StoryChapter;
use serde_json::{json, Value};

fn cases() -> Vec<Value> {
    vectors::cases(include_str!("vectors.json"))
}

#[test]
fn the_vectors() {
    let all = cases();
    assert_eq!(all.len(), 5, "a chain, an authored end, the next chapter, a jump by a story event, random access");
    for case in all {
        let seq: Sequence = serde_json::from_value(case["sequence"].clone()).unwrap_or_else(|e| panic!("{}: {e}", case["name"]));
        vectors::check(&seq, &case);
    }
}

#[test]
fn a_cursor_per_driver() {
    let seq: Sequence = serde_json::from_value(cases()[3]["sequence"].clone()).unwrap();
    let mut reader = Cursor::new(Driver::Reader, 0);
    let mut conductor = Cursor::new(Driver::Conductor, 0);
    seq.go(&mut conductor);
    seq.go(&mut conductor);
    assert!(seq.fire(&mut reader, "vote:right"));
    assert_eq!((reader.step, conductor.step), (3, 2));
}

#[test]
fn an_empty_sequence_ends_before_its_first_step() {
    let empty = Sequence::new("show:empty", vec![]);
    assert_eq!(empty.next_from(None).to, To::End);
    assert!(empty.fired("door-open").is_empty());
}

#[test]
fn the_steps_of_a_storyfront_come_from_the_picks() {
    let chapter: StoryChapter = serde_json::from_value(json!({
        "number": 3,
        "scenes": [
            {
                "id": "story-24", "canon": "scene-24",
                "representations": [{ "id": "scene-24", "kind": "webtoon", "slices": [] }],
                "picks": [{ "by": "webtoon", "rep": "scene-24" }]
            },
            {
                "id": "story-25", "canon": "story-25-blocking",
                "representations": [
                    { "id": "story-25-blocking", "kind": "scene", "ref": "scene:catpope-3-25-blocking" },
                    { "id": "scene-25", "kind": "webtoon", "slices": [] },
                    { "id": "scene-25b", "kind": "webtoon", "slices": [] }
                ],
                "picks": [
                    { "by": "webtoon", "rep": "scene-25" },
                    { "by": "show:feilchen-live", "rep": "story-25-blocking", "look": "blocking" },
                    { "by": "webtoon", "rep": "scene-25b" }
                ]
            },
            {
                "id": "story-26", "canon": "story-26-script",
                "representations": [{ "id": "story-26-script", "kind": "script", "ref": "season-script:catpope:1", "scene": 26 }]
            }
        ]
    }))
    .unwrap();
    let webtoon = Sequence::of_picks("chapter:3", &chapter, "webtoon");
    let steps: Vec<(&str, Option<&str>)> = webtoon.steps.iter().map(|s| (s.id.as_str(), s.scene.as_deref())).collect();
    assert_eq!(steps, [("scene-24", Some("story-24")), ("scene-25", Some("story-25")), ("scene-25b", Some("story-25"))]);
    assert_eq!(webtoon.next(0).to, To::Step(1));
    assert_eq!(webtoon.next(2).to, To::End);

    let show = Sequence::of_picks("show:feilchen-live", &chapter, "show:feilchen-live");
    assert_eq!(show.steps.len(), 1);
    assert_eq!(show.steps[0].id, "story-25-blocking");
}
