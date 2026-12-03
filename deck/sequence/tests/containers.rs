use deck_sequence::containers::{found, of_chapter, of_experience, of_served_chapter};
use deck_sequence::{vectors, Cursor, Driver};
use deck_story::story::StoryChapter;
use serde_json::Value;

const VECTORS: &str = include_str!("containers.json");

fn chapters() -> Vec<StoryChapter> {
    let doc: Value = serde_json::from_str(VECTORS).unwrap();
    let chapters: Vec<StoryChapter> = serde_json::from_value(doc["chapters"].clone()).unwrap();
    for c in &chapters {
        assert_eq!(c.problems(), Vec::<String>::new(), "the vectors' chapter {:?} is valid", c.number);
    }
    chapters
}

fn case(container: &str) -> Value {
    vectors::cases(VECTORS).into_iter().find(|c| c["container"] == container).unwrap()
}

#[test]
fn the_chapter_reads_its_webtoon_scenes_with_their_chains_and_ends() {
    let chapters = chapters();
    let case = case("chapter");
    let chapter = chapters.iter().find(|c| Some(c.number.unwrap() as u64) == case["chapter"].as_u64()).unwrap();
    let seq = of_chapter(chapter);
    assert_eq!(seq.address, "chapter:3");
    assert!(seq.ordered);
    vectors::check(&seq, &case);
}

#[test]
fn an_experience_has_its_picks_in_no_order_and_a_found_target_brings_its_step() {
    let chapters = chapters();
    let case = case("experience");
    let seq = of_experience(case["experience"].as_str().unwrap(), &chapters);
    assert_eq!(seq.address, "experience:poster");
    assert!(!seq.ordered);
    vectors::check(&seq, &case);
    for f in case["found"].as_array().unwrap() {
        let mut tracker = Cursor::new(Driver::Tracker, seq.index(f["from"].as_str().unwrap()).unwrap());
        let step = found(&seq, &chapters, f["holder"].as_str().unwrap());
        assert_eq!(step.is_some(), f["moved"].as_bool().unwrap_or(true), "found {f}");
        if let Some(i) = step {
            assert!(seq.seek(&mut tracker, &seq.steps[i].id));
        }
        assert_eq!(seq.steps[tracker.step].id, f["to"].as_str().unwrap(), "found {f}");
    }
}

#[test]
fn the_chapter_as_the_reader_is_served_it_reads_as_the_stored_one() {
    let doc: Value = serde_json::from_str(VECTORS).unwrap();
    let case = case("chapter");
    let stored = doc["chapters"].as_array().unwrap().iter().find(|c| c["number"] == case["chapter"]).unwrap();
    let mut served = serde_json::json!({ "number": stored["number"], "title": "unread", "audio": {}, "scenes": [] });
    for scene in stored["scenes"].as_array().unwrap() {
        let picks: Vec<Value> = scene["picks"].as_array().into_iter().flatten().filter(|p| p["by"] == "webtoon").cloned().collect();
        let reps: Vec<Value> = picks
            .iter()
            .filter_map(|p| scene["representations"].as_array().unwrap().iter().find(|r| r["id"] == p["rep"]).cloned())
            .collect();
        if reps.is_empty() {
            continue;
        }
        served["scenes"].as_array_mut().unwrap().push(serde_json::json!({ "id": scene["id"], "representations": reps, "picks": picks }));
    }
    let chapter: StoryChapter = serde_json::from_value(stored.clone()).unwrap();
    assert_eq!(of_served_chapter(&served).unwrap(), of_chapter(&chapter));
}
