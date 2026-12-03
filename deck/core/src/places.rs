//! What the webtoon reads of a chapter, and the places a jump can lead to in it. A chapter holds story scenes
//! (`scenes`, deck-space story.rs); the webtoon reads, story scene by story scene, the webtoon scenes it picks, in the
//! order of its picks. That reading order is decided here once: the deck, the creator's jump targets and the conductor's
//! label picker read it; the server applies the same rule to what it serves the reader (shared vectors:
//! server/tests/fixtures/story/story.json, each case's `webtoon`). A jump `{ chapter, label }` lands at a webtoon scene's id (#706).

use serde_json::Value;

/// the webtoon's own storyfront in a pick's `by`
pub const WEBTOON: &str = "webtoon";

/// The webtoon scenes a chapter document's webtoon reads, in reading order: per story scene, each pick by the webtoon
/// of a webtoon scene it holds, in the order of the picks. Anything else (no `scenes`, a pick of a missing or other
/// representation) reads as nothing.
pub fn webtoon_scenes(chapter: &Value) -> Vec<&Value> {
    fn list<'a>(v: &'a Value, k: &str) -> &'a [Value] {
        v.get(k).and_then(Value::as_array).map_or(&[], Vec::as_slice)
    }
    let text = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
    let mut out = Vec::new();
    for scene in list(chapter, "scenes") {
        let reps = list(scene, "representations");
        for pick in list(scene, "picks").iter().filter(|p| text(p, "by").as_deref() == Some(WEBTOON)) {
            let Some(rep) = text(pick, "rep") else { continue };
            let found = reps.iter().find(|r| text(r, "id").as_deref() == Some(rep.as_str()));
            out.extend(found.filter(|r| text(r, "kind").as_deref() == Some(WEBTOON)));
        }
    }
    out
}

/// a list of webtoon scenes' jump places: every non-empty text id once, in order; anything else is none
pub fn jump_labels(scenes: &[Value]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for label in scenes.iter().filter_map(|g| g.get("id")?.as_str()).filter(|l| !l.is_empty()) {
        if !out.iter().any(|o| o == label) {
            out.push(label.to_string());
        }
    }
    out
}

/// a chapter document's jump places: the ids of the webtoon scenes its webtoon reads
pub fn chapter_labels(chapter: &Value) -> Vec<String> {
    jump_labels(&webtoon_scenes(chapter).into_iter().cloned().collect::<Vec<_>>())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn labels_in_order_each_once_unlabelled_and_empty_ones_are_none() {
        let scenes = [json!({ "id": "start" }), json!({}), json!({ "id": "" }), json!({ "id": "harbour" }), json!({ "id": "start" }), Value::Null, json!({ "id": 3 })];
        assert_eq!(jump_labels(&scenes), ["start", "harbour"]);
        assert!(jump_labels(&[]).is_empty());
    }

    #[test]
    fn a_chapter_without_story_scenes_has_no_places() {
        let picked = |id: &str| json!({ "id": format!("story-{id}"), "canon": id, "representations": [{ "kind": "webtoon", "id": id }], "picks": [{ "by": "webtoon", "rep": id }] });
        assert_eq!(chapter_labels(&json!({ "scenes": [picked("a"), picked("b")] })), ["a", "b"]);
        assert!(chapter_labels(&json!({ "groups": [{ "id": "a" }] })).is_empty());
        assert!(chapter_labels(&json!({ "scenes": "x" })).is_empty());
        assert!(chapter_labels(&Value::Null).is_empty());
    }

    #[test]
    fn the_shared_vectors_read_as_recorded() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../server/tests/fixtures/story/story.json");
        let v: Value = serde_json::from_str(&std::fs::read_to_string(path).expect("the shared story vectors")).unwrap();
        let mut read = 0;
        for c in v["cases"].as_array().unwrap() {
            let Some(want) = c.get("webtoon") else { continue };
            let got: Vec<&str> = webtoon_scenes(&c["chapter"]).iter().filter_map(|r| r["id"].as_str()).collect();
            assert_eq!(json!(got), *want, "{}", c["name"]);
            read += 1;
        }
        assert!(read >= 3, "the vectors record the webtoon's reading order");
    }
}
