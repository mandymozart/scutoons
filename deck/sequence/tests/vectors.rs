use deck_sequence::{Budget, Cursor, Driver, Next, Sequence, To, Why};
use deck_space::story::StoryChapter;
use serde_json::{json, Value};

fn cases() -> Vec<Value> {
    let text = include_str!("vectors.json");
    let doc: Value = serde_json::from_str(text).expect("vectors.json");
    doc["cases"].as_array().expect("cases").clone()
}

fn at(seq: &Sequence, id: &Value) -> usize {
    let id = id.as_str().expect("a step id");
    seq.index(id).unwrap_or_else(|| panic!("{}: no step {id}", seq.address))
}

fn ids(seq: &Sequence, list: &[usize]) -> Vec<String> {
    list.iter().map(|&i| seq.steps[i].id.clone()).collect()
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().map(|s| s.as_str().unwrap().to_string()).collect()).unwrap_or_default()
}

fn why(word: &str) -> Why {
    match word {
        "authored" => Why::Authored,
        "order" => Why::Order,
        "sequence-end" | "end" => Why::SequenceEnd,
        other => panic!("no rule {other}"),
    }
}

fn expected_next(seq: &Sequence, case: &Value) -> Next {
    let to = match (case.get("to"), case.get("away")) {
        (Some(step), _) => To::Step(at(seq, step)),
        (None, Some(away)) => To::Away(away.as_str().unwrap().to_string()),
        (None, None) => To::End,
    };
    Next { to, why: why(case["why"].as_str().unwrap()), auto: case["auto"].as_bool().unwrap_or(false) }
}

#[test]
fn the_vectors() {
    let all = cases();
    assert_eq!(all.len(), 5, "a chain, an authored end, the next chapter, a jump by a story event, random access");
    for case in all {
        let name = case["name"].as_str().unwrap();
        let seq: Sequence = serde_json::from_value(case["sequence"].clone()).unwrap_or_else(|e| panic!("{name}: {e}"));

        for n in case["next"].as_array().into_iter().flatten() {
            let from = at(&seq, &n["from"]);
            assert_eq!(seq.next(from), expected_next(&seq, n), "{name}: next from {}", n["from"]);
            let mut cursor = Cursor::new(Driver::Conductor, from);
            let went = seq.go(&mut cursor);
            assert_eq!(cursor.step, if let To::Step(i) = went.to { i } else { from }, "{name}: GO from {}", n["from"]);
        }

        for (key, driver) in [("fire", Driver::Reader), ("seek", Driver::Tracker)] {
            for j in case[key].as_array().into_iter().flatten() {
                let mut cursor = Cursor::new(driver, at(&seq, &j["from"]));
                cursor.at = 3.5;
                let moved = match key {
                    "fire" => seq.fire(&mut cursor, j["event"].as_str().unwrap()),
                    _ => seq.seek(&mut cursor, j["id"].as_str().unwrap()),
                };
                assert_eq!(moved, j["moved"].as_bool().unwrap_or(true), "{name}: {key} {j}");
                assert_eq!(cursor.step, at(&seq, &j["to"]), "{name}: {key} {j}");
                assert_eq!(cursor.at, if moved { 0.0 } else { 3.5 }, "{name}: {key} {j}");
            }
        }

        for w in case["window"].as_array().into_iter().flatten() {
            let cursor = Cursor::new(Driver::Reader, at(&seq, &w["at"]));
            let budget = Budget { ahead: w["ahead"].as_u64().unwrap() as usize, behind: w["behind"].as_u64().unwrap() as usize };
            let held: Vec<usize> = strings(&w["held"]).iter().map(|id| seq.index(id).unwrap()).collect();
            let got = seq.window(&cursor, budget, &held);
            assert_eq!(ids(&seq, &got.prepare), strings(&w["prepare"]), "{name}: prepare at {}", w["at"]);
            assert_eq!(ids(&seq, &got.keep), strings(&w["keep"]), "{name}: keep at {}", w["at"]);
            assert_eq!(ids(&seq, &got.release), strings(&w["release"]), "{name}: release at {}", w["at"]);
            assert_eq!(got.away.as_deref(), w["away"].as_str(), "{name}: away at {}", w["at"]);
        }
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
