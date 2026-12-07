//! The review of a base's changes (unification U2, U8): how a follow setting and an answer are written into a based
//! scene's row. follow.rs reads them back; a base is never written to.
use crate::follow::{Answered, Fate};
use crate::scene_based::{inherited_base, BasedOn, Resolved};
use crate::scene_document::SceneDocument;
use crate::story::{FollowKind, FollowMode};

/// Taking goes before every earlier answer at its place and inside it. Leaving one out keeps what was taken there before:
/// the row holds that.
pub(crate) fn record(answered: &mut Vec<Answered>, answer: Answered) {
    answered.retain(|a| !a.at.starts_with(&answer.at) || (a.take && !answer.take));
    answered.push(answer);
}

fn based(row: &mut SceneDocument) -> Option<&mut BasedOn> {
    inherited_base(row)?;
    row.based.as_mut()
}

/// Sets what a kind of the base's changes does in `row`. What "take" has brought so far stays when it is set to another.
pub fn set_follow(row: &mut SceneDocument, shown: &Resolved, kind: FollowKind, mode: FollowMode) -> bool {
    let Some(based) = based(row) else { return false };
    if mode != FollowMode::Take {
        for c in shown.review.iter().filter(|c| c.kind == kind && c.fate == Fate::Taken) {
            record(&mut based.answered, Answered { at: c.at.clone(), take: true, now: c.now.clone() });
        }
    }
    based.follow.set(kind, mode);
    true
}

/// Answers one change of the review: takes it, or leaves it out (undoes it, where its setting took it). False: no such
/// change.
pub fn answer(row: &mut SceneDocument, shown: &Resolved, at: &[String], take: bool) -> bool {
    let (Some(based), Some(change)) = (based(row), shown.review.iter().find(|c| c.at == at)) else { return false };
    record(&mut based.answered, Answered { at: change.at.clone(), take, now: change.now.clone() });
    true
}

/// Answers every waiting change. Taken with nothing held back besides, the base's version now is the one seen. A marked
/// overwrite keeps its own two answers.
pub fn answer_waiting(row: &mut SceneDocument, shown: &Resolved, take: bool) -> bool {
    let Some(based) = based(row) else { return false };
    let mut any = false;
    for c in shown.review.iter().filter(|c| c.fate == Fate::Waiting) {
        record(&mut based.answered, Answered { at: c.at.clone(), take, now: c.now.clone() });
        any = true;
    }
    let held = shown.review.iter().any(|c| matches!(c.fate, Fate::NotTaken | Fate::Left));
    if let Some(version) = shown.base.as_ref().and_then(|b| b.version).filter(|_| any && take && !held) {
        based.seen = Some(version);
        based.answered.clear();
    }
    any
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene_based::resolve_with;
    use serde_json::{json, Value};

    fn doc(v: Value) -> SceneDocument {
        SceneDocument::from_value(v).unwrap()
    }

    fn blocking(version: Option<u32>, spot: &str, yaw: f64, keys: Value) -> SceneDocument {
        let mut base = doc(json!({
            "format": 2, "id": "blocking",
            "holder": [{ "id": "pope", "ref": "character:catpope", "spot": spot }],
            "camera": { "shot": [{ "id": "wide", "target": [0.0, 1.0, 0.0], "yaw": yaw, "pitch": 5.0, "distance": 6.1 }] },
            "curve": { "camera.shot.wide.distance": { "next": 4, "key": keys } }
        }));
        base.version = version;
        base
    }

    fn key(id: u32, value: f64) -> Value {
        json!({ "id": id, "time": f64::from(id), "value": value, "mode": "linear" })
    }

    fn row(follow: Value) -> SceneDocument {
        doc(json!({ "format": 2, "id": "webtoon", "based": { "on": "blocking", "seen": 4, "follow": follow } }))
    }

    fn read(row: &SceneDocument, base: &SceneDocument) -> Resolved {
        let row = SceneDocument::parse_json(&row.to_json().unwrap()).unwrap();
        assert_eq!(row.check(), Vec::<String>::new());
        let seen = blocking(Some(4), "spot_left", 0.0, json!([key(0, 6.0), key(1, 4.0)]));
        resolve_with(&row, &|id| (id == "blocking").then(|| base.clone()), &|_, v| (v == 4).then(|| seen.clone())).unwrap()
    }

    fn spot(r: &Resolved) -> &str {
        r.doc.holders[0].spot.as_deref().unwrap()
    }

    fn ids(r: &Resolved) -> Vec<u32> {
        r.doc.curves["camera.shot.wide.distance"].keys().iter().map(|k| k.id).collect()
    }

    fn at(r: &Resolved, fate: Fate) -> Vec<String> {
        let mut at: Vec<_> = r.review.iter().filter(|c| c.fate == fate).map(|c| c.at.join(" ")).collect();
        at.sort();
        at
    }

    /// key 1 dropped, key 2 added, the pope moved, the camera turned
    fn moved(version: Option<u32>) -> SceneDocument {
        let mut base = blocking(version, "spot_back", 30.0, json!([key(0, 6.0), key(2, 5.0)]));
        base.curves.get_mut("camera.shot.wide.distance").unwrap().insert(9.0, 1.0);
        base
    }

    #[test]
    fn a_waiting_change_is_taken_or_left_one_by_one() {
        let base = moved(None);
        let mut w = row(json!({ "cameras": "never" }));
        let r = read(&w, &base);
        assert_eq!(at(&r, Fate::Waiting).len(), 4, "a key dropped, two added, the pope – not the curve's counter: {:?}", r.review);
        for c in r.review.iter().filter(|c| c.kind == FollowKind::Keys) {
            assert!(answer(&mut w, &r, &c.at, c.at[3] != "4"));
        }
        let r = read(&w, &base);
        assert_eq!((ids(&r), spot(&r)), (vec![0, 2], "spot_left"), "dropped and added as answered; the pope waits");
        assert!(r.keys.iter().all(|k| k.held == crate::scene_keys::Held::Taken) && w.overwrites.is_empty());
        assert_eq!(at(&r, Fate::Left), ["curve camera.shot.wide.distance key 4"]);
        // "take once" of a kind on never
        let yaw: Vec<String> = ["camera", "shot", "wide", "yaw"].map(String::from).to_vec();
        assert!(answer(&mut w, &r, &yaw, true));
        let r = read(&w, &base);
        assert_eq!((r.doc.camera.as_ref().unwrap().shots[0].yaw, at(&r, Fate::NotTaken).len()), (30.0, 0));
        assert!(!answer(&mut w, &r, &yaw, true), "it is no longer listed");
    }

    #[test]
    fn all_waiting_taken_is_the_base_now_and_its_version_seen() {
        let mut w = row(json!({}));
        let base = moved(Some(5));
        let r = read(&w, &base);
        assert!(answer_waiting(&mut w, &r, true));
        let based = w.based.clone().unwrap();
        assert_eq!((based.seen, based.answered.len()), (Some(5), 0));
        let r = read(&w, &base);
        assert_eq!((ids(&r), spot(&r), r.review.len()), (vec![0, 2, 4], "spot_back", 0));
        // a base not saved yet has no version to name: the answers hold
        let mut w = row(json!({}));
        let base = moved(None);
        let r = read(&w, &base);
        assert!(answer_waiting(&mut w, &r, true));
        assert_eq!((w.based.as_ref().unwrap().seen, w.based.as_ref().unwrap().answered.len()), (Some(4), 5));
        let r = read(&w, &base);
        assert_eq!((ids(&r), spot(&r), r.review.len()), (vec![0, 2, 4], "spot_back", 0));
        // what "never" holds back stays held back
        let mut w = row(json!({ "cameras": "never" }));
        let base = moved(Some(5));
        let r = read(&w, &base);
        assert!(answer_waiting(&mut w, &r, true));
        let r = read(&w, &base);
        assert_eq!((spot(&r), r.doc.camera.as_ref().unwrap().shots[0].yaw), ("spot_back", 0.0));
        // all left
        let mut w = row(json!({}));
        let r = read(&w, &base);
        assert!(answer_waiting(&mut w, &r, false));
        let r = read(&w, &base);
        assert_eq!((ids(&r), spot(&r), at(&r, Fate::Waiting).len()), (vec![0, 1], "spot_left", 0));
        assert!(!answer_waiting(&mut w, &r, true), "none waits");
    }

    #[test]
    fn a_setting_changed_keeps_what_take_has_brought_and_a_taken_change_is_undone() {
        let base = moved(Some(5));
        let mut w = row(json!({ "pieces": "take" }));
        let r = read(&w, &base);
        assert_eq!((spot(&r), at(&r, Fate::Taken)), ("spot_back", vec!["holder pope spot".to_string()]));
        let mut undone = w.clone();
        assert!(answer(&mut undone, &r, &r.review.iter().find(|c| c.fate == Fate::Taken).unwrap().at, false));
        assert_eq!(spot(&read(&undone, &base)), "spot_left");
        assert!(set_follow(&mut w, &r, FollowKind::Pieces, FollowMode::Ask));
        assert!(set_follow(&mut w, &r, FollowKind::Cameras, FollowMode::Take));
        let r = read(&w, &base);
        assert_eq!((spot(&r), r.doc.camera.as_ref().unwrap().shots[0].yaw), ("spot_back", 30.0));
        let later = blocking(Some(6), "spot_centre", 30.0, json!([]));
        assert_eq!(spot(&read(&w, &later)), "spot_back", "the next one asks");
        assert!(!set_follow(&mut blocking(None, "spot_left", 0.0, json!([])), &r, FollowKind::Keys, FollowMode::Take), "based on none");
    }
}
