//! What of its base's changes reaches a representation (unification MODEL.md §2.4, U8): the base as it was at `seen`, the
//! version last taken or reviewed, against the base now, change by change. Each change is of a kind (pieces, keys,
//! cameras, script, timing) whose follow setting decides it: take applies it, ask holds it back and lists it for the
//! review, never holds it back and lists it as not taken. Nothing is written: the follower reads its base through this.
//! The review's answer to one change (`Answered`) goes before the setting, until the base changes there again.
//!
//! A change is named by the same path an overwrite takes (scene_based.rs): field names from the top, an entity of a list
//! by its id. An entity added or removed is one change; inside an entity found on both sides each field is one.
use crate::story::{Follow, FollowKind, FollowMode};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// One change of the base answered in the review: taken, or left out.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Answered {
    /// where, as an overwrite names it
    pub at: Vec<String>,
    pub take: bool,
    /// what the base held there when it was answered; none = it had dropped it
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub now: Option<Value>,
}

/// One change of the base since `seen`.
#[derive(Debug, Clone, PartialEq)]
pub struct BaseChange {
    pub at: Vec<String>,
    pub kind: FollowKind,
    /// none: not there at `seen`
    pub was: Option<Value>,
    /// none: gone since
    pub now: Option<Value>,
    pub fate: Fate,
}

/// What became of a base's change here, by the setting for its kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fate {
    /// take: applied
    Taken,
    /// ask: held back until the review answers it
    Waiting,
    /// never: held back, listed
    NotTaken,
    /// left out in the review
    Left,
}

impl Fate {
    pub fn of(mode: FollowMode) -> Fate {
        match mode {
            FollowMode::Take => Fate::Taken,
            FollowMode::Ask => Fate::Waiting,
            FollowMode::Never => Fate::NotTaken,
        }
    }
}

/// How a document's paths are read for following.
pub struct Reading<'a> {
    /// the kind of the change at a path
    pub kind_of: &'a dyn Fn(&[String]) -> FollowKind,
    /// the entities of the list at this path are each one change, never read field by field
    pub whole: &'a dyn Fn(&[String]) -> bool,
    /// a change the follower answers itself (an overwrite there): applied by its setting, not listed
    pub covered: &'a dyn Fn(&[String]) -> bool,
    pub answered: &'a [Answered],
}

/// The base this follower reads – `seen` with the changes its settings and answers take – and every change but those taken
/// by an answer, each with its fate.
pub fn follow(seen: &Value, now: &Value, follow: &Follow, reading: &Reading) -> (Value, Vec<BaseChange>) {
    let mut base = seen.clone();
    for a in reading.answered.iter().filter(|a| a.take) {
        put(&mut base, &a.at, a.now.clone());
    }
    let mut found = Vec::new();
    diff(&mut Vec::new(), Some(&base), Some(now), reading.whole, &mut found);
    let mut review = Vec::new();
    for (at, was, now) in found {
        let kind = (reading.kind_of)(&at);
        let left = reading.answered.iter().any(|a| !a.take && a.at == at && alike(a.now.as_ref(), now.as_ref()));
        let fate = if left { Fate::Left } else { Fate::of(follow.mode(kind)) };
        if fate == Fate::Taken {
            put(&mut base, &at, now.clone());
        }
        if !(reading.covered)(&at) {
            review.push(BaseChange { at, kind, was, now, fate });
        }
    }
    (base, review)
}

/// the same value, a number by its worth: a stored `4` is the document's `4.0`
pub fn alike(a: Option<&Value>, b: Option<&Value>) -> bool {
    match (a, b) {
        (Some(Value::Number(a)), Some(Value::Number(b))) => a == b || a.as_f64() == b.as_f64(),
        (Some(Value::Array(a)), Some(Value::Array(b))) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| alike(Some(a), Some(b))),
        (Some(Value::Object(a)), Some(Value::Object(b))) => a.len() == b.len() && a.iter().all(|(k, v)| b.contains_key(k) && alike(Some(v), b.get(k))),
        _ => a == b,
    }
}

/// an entity's id in a list: its `id`, a text or a whole number
pub fn id_of(e: &Value) -> Option<String> {
    match e.get("id")? {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => n.as_u64().map(|n| n.to_string()),
        _ => None,
    }
}

fn entities(list: &[Value]) -> bool {
    list.iter().all(|e| id_of(e).is_some())
}

type Found = (Vec<String>, Option<Value>, Option<Value>);

fn diff(path: &mut Vec<String>, old: Option<&Value>, new: Option<&Value>, whole: &dyn Fn(&[String]) -> bool, out: &mut Vec<Found>) {
    if alike(old, new) {
        return;
    }
    match (old, new) {
        (Some(Value::Object(a)), Some(Value::Object(b))) => {
            for k in a.keys().chain(b.keys().filter(|k| !a.contains_key(*k))) {
                path.push(k.clone());
                diff(path, a.get(k), b.get(k), whole, out);
                path.pop();
            }
        }
        (Some(Value::Array(a)), Some(Value::Array(b))) if entities(a) && entities(b) && !(a.is_empty() && b.is_empty()) => {
            let one = whole(path);
            let find = |list: &[Value], id: &str| list.iter().find(|e| id_of(e).as_deref() == Some(id)).cloned();
            for e in a {
                let id = id_of(e).unwrap_or_default();
                let there = find(b, &id);
                path.push(id);
                match there {
                    Some(t) if !one => diff(path, Some(e), Some(&t), whole, out),
                    Some(t) if alike(Some(&t), Some(e)) => {}
                    t => out.push((path.clone(), Some(e.clone()), t)),
                }
                path.pop();
            }
            for e in b.iter().filter(|e| find(a, &id_of(e).unwrap_or_default()).is_none()) {
                path.push(id_of(e).unwrap_or_default());
                out.push((path.clone(), None, Some(e.clone())));
                path.pop();
            }
        }
        _ => out.push((path.clone(), old.cloned(), new.cloned())),
    }
}

/// `now` put at `at` (none: removed); false when the way there is gone
fn put(doc: &mut Value, at: &[String], now: Option<Value>) -> bool {
    let Some((last, path)) = at.split_last() else { return false };
    let mut here = doc;
    for seg in path {
        here = match here {
            Value::Object(fields) => match fields.get_mut(seg) {
                Some(v) => v,
                None => return false,
            },
            Value::Array(list) => match list.iter_mut().find(|e| id_of(e).as_deref() == Some(seg)) {
                Some(v) => v,
                None => return false,
            },
            _ => return false,
        };
    }
    match here {
        Value::Object(fields) => {
            match now {
                Some(v) => fields.insert(last.clone(), v),
                None => fields.remove(last),
            };
            true
        }
        Value::Array(list) => {
            let i = list.iter().position(|e| id_of(e).as_deref() == Some(last));
            match (i, now) {
                (Some(i), Some(v)) => list[i] = v,
                (Some(i), None) => {
                    list.remove(i);
                }
                (None, Some(v)) => list.push(v),
                (None, None) => {}
            }
            true
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn at(path: &[&str]) -> Vec<String> {
        path.iter().map(|s| s.to_string()).collect()
    }

    fn reading<'a>(covered: &'a dyn Fn(&[String]) -> bool) -> Reading<'a> {
        Reading {
            kind_of: &|p: &[String]| if p[0] == "curve" { FollowKind::Keys } else if p[0] == "camera" { FollowKind::Cameras } else { FollowKind::Pieces },
            whole: &|p: &[String]| p[0] == "curve",
            covered,
            answered: &[],
        }
    }

    #[test]
    fn each_kind_follows_its_own_setting() {
        let seen = json!({
            "holder": [{ "id": "pope", "spot": "spot_left" }, { "id": "nun", "spot": "spot_right" }],
            "camera": { "height": 1.6 },
            "curve": { "holder.pope.turn": { "next": 2, "key": [{ "id": 0, "time": 0, "value": 1 }, { "id": 1, "time": 2, "value": 3 }] } }
        });
        let now = json!({
            "holder": [{ "id": "pope", "spot": "spot_back" }, { "id": "crow", "spot": "spot_centre" }],
            "camera": { "height": 1.2 },
            "curve": { "holder.pope.turn": { "next": 2, "key": [{ "id": 0, "time": 0, "value": 5 }] } }
        });
        let none = |_: &[String]| false;
        let setting = Follow { pieces: FollowMode::Take, keys: FollowMode::Ask, cameras: FollowMode::Never, ..Follow::default() };
        let (base, review) = follow(&seen, &now, &setting, &reading(&none));
        let mut listed: Vec<(String, FollowKind, Fate)> = review.iter().map(|c| (c.at.join(" > "), c.kind, c.fate)).collect();
        listed.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(
            listed,
            [
                ("camera > height".into(), FollowKind::Cameras, Fate::NotTaken),
                ("curve > holder.pope.turn > key > 0".into(), FollowKind::Keys, Fate::Waiting),
                ("curve > holder.pope.turn > key > 1".into(), FollowKind::Keys, Fate::Waiting),
                ("holder > crow".into(), FollowKind::Pieces, Fate::Taken),
                ("holder > nun".into(), FollowKind::Pieces, Fate::Taken),
                ("holder > pope > spot".into(), FollowKind::Pieces, Fate::Taken),
            ]
        );
        assert_eq!(base["holder"], now["holder"], "pieces taken");
        assert_eq!((base["camera"].clone(), base["curve"].clone()), (seen["camera"].clone(), seen["curve"].clone()), "the others held back");
        let all = Follow { pieces: FollowMode::Take, keys: FollowMode::Take, cameras: FollowMode::Take, script: FollowMode::Take, timing: FollowMode::Take };
        assert_eq!(follow(&seen, &now, &all, &reading(&none)).0, now, "take everything: the base now");
        let covered = |p: &[String]| p.starts_with(&at(&["camera", "height"]));
        assert_eq!(follow(&seen, &now, &setting, &reading(&covered)).1.len(), 5, "a change under an overwrite is the overwrite's");
    }

    #[test]
    fn an_answer_goes_before_the_setting_until_the_base_changes_there_again() {
        let seen = json!({ "holder": [{ "id": "pope", "x": 1.0 }, { "id": "nun", "x": 1.0 }], "camera": { "height": 1.6 } });
        let now = json!({ "holder": [{ "id": "pope", "x": 4.0 }, { "id": "crow", "x": 2.0 }], "camera": { "height": 1.2 } });
        let none = |_: &[String]| false;
        let read = |now: &Value, setting: Follow, answered: &[Answered]| {
            let (base, review) = follow(&seen, now, &setting, &Reading { answered, ..reading(&none) });
            let mut listed: Vec<(String, Fate)> = review.iter().map(|c| (c.at.join(" > "), c.fate)).collect();
            listed.sort_by(|a, b| a.0.cmp(&b.0));
            (base, listed)
        };
        let answer = |path: &[&str], take, now| Answered { at: at(path), take, now };
        // stored by a server that writes 4 for 4.0
        let answers = [
            answer(&["holder", "pope", "x"], true, Some(json!(4))),
            answer(&["holder", "nun"], true, None),
            answer(&["holder", "crow"], false, Some(json!({ "id": "crow", "x": 2 }))),
        ];
        let (base, listed) = read(&now, Follow::default(), &answers);
        assert_eq!(listed, [("camera > height".into(), Fate::Waiting), ("holder > crow".into(), Fate::Left)]);
        assert_eq!(base["holder"], json!([{ "id": "pope", "x": 4 }]), "one changed, one dropped, the added one left out");
        // the base goes on: what was taken holds, and what is new there asks again
        let later = json!({ "holder": [{ "id": "pope", "x": 5.0 }, { "id": "crow", "x": 3.0 }], "camera": { "height": 1.6 } });
        let (base, listed) = read(&later, Follow::default(), &answers);
        assert_eq!(listed, [("holder > crow".into(), Fate::Waiting), ("holder > pope > x".into(), Fate::Waiting)]);
        assert_eq!(base["holder"], json!([{ "id": "pope", "x": 4 }]));
        // left out under take: undone
        let takes = Follow { pieces: FollowMode::Take, cameras: FollowMode::Take, ..Follow::default() };
        let (base, listed) = read(&now, takes, &[answer(&["camera", "height"], false, Some(json!(1.2)))]);
        assert_eq!((base["camera"]["height"].clone(), listed[0].1), (json!(1.6), Fate::Left));
        assert_eq!(base["holder"], now["holder"]);
    }
}
