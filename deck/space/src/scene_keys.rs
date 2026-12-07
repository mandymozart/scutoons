//! Keys on any Inspector field of any entity of a scene (unification MODEL.md §2.5, U2). A keyed field is named by its
//! address, the path an overwrite takes joined by dots (`holder.pope.spot`, `node.space.hue`, `camera.shot.wide.distance`,
//! `stage.transition_secs`), and holds one curve of deck-core (curve.rs), stored with the scene under `curve`.
//!
//! In a scene based on another a key is in one of four states, worked out on reading (scene_based.rs `resolve`):
//! - **taken**: the base's key, not stored here, read through;
//! - **overwritten**: an overwrite of that one key by its id (`curve > <field> > key > <id>`): the whole key, and the base's
//!   key as it was then (`seen`);
//! - **own**: a key of the row's own entities (its `curve`), of a field the base keys not (an overwrite of the whole curve
//!   where the base has none), or an overwrite whose base key is gone;
//! - **marked**: the base's key changed or went under an overwrite. The key holds; "take the base's" deletes the overwrite,
//!   "keep mine" sets `seen` to the base's key now – none when it is gone, so the key stays as an own key.
//!
//! An editor shows the resolved curve over the base's (`Resolved::base_curve`) and hands the edited one to `edit_curve`,
//! which writes it into the row as these states have it.
use crate::scene_based::{clear_mark, lookup, Base, Clear, Mark, Marked, Overwrite, Resolved};
use crate::scene_document::SceneDocument;
use deck_core::curve::Curve;
use serde_json::Value;

/// what a keyed field's address starts from
pub const KEYED: [&str; 5] = ["holder", "node", "camera", "stage", "outputs"];

/// a field's address as a path
pub fn path(address: &str) -> Vec<String> {
    address.split('.').map(str::to_string).collect()
}

/// The entity a field belongs to: its list's name and its id; none for a field of the stage, the outputs or the camera's
/// own settings.
pub fn entity(at: &[String]) -> Option<(&'static str, &str)> {
    match at {
        [c, s, id, _, ..] if c == "camera" && s == "shot" => Some(("camera shot", id.as_str())),
        [c, m, id, _, ..] if c == "camera" && m == "move" => Some(("camera move", id.as_str())),
        [h, id, _, ..] if h == "holder" => Some(("holder", id.as_str())),
        [n, id, _, ..] if n == "node" => Some(("node", id.as_str())),
        _ => None,
    }
}

/// Why `address` names no field a curve keys (none: it names one).
pub fn address_problem(address: &str) -> Option<String> {
    let at = path(address);
    let who = format!("curve on '{address}'");
    if at.iter().any(String::is_empty) {
        return Some(format!("{who}: a field's address is its path, dot by dot, none empty"));
    }
    if !KEYED.contains(&at[0].as_str()) {
        return Some(format!("{who}: a key sits on a field of a {}", KEYED.join(", ")));
    }
    let listed = matches!(at[0].as_str(), "holder" | "node") || (at[0] == "camera" && matches!(at.get(1).map(String::as_str), Some("shot" | "move")));
    let least = match (at[0].as_str(), listed) {
        ("camera", true) => 4,
        (_, true) => 3,
        _ => 2,
    };
    if at.len() < least {
        return Some(format!("{who}: it names no field"));
    }
    (at.last().is_some_and(|s| s == "id")).then(|| format!("{who}: an id names its entity and is not keyed"))
}

/// whether `doc` holds the entity (`list` as `entity` names it)
pub fn has(doc: &SceneDocument, list: &str, id: &str) -> bool {
    let cam = doc.camera.as_ref();
    match list {
        "holder" => doc.holders.iter().any(|h| h.id == id),
        "node" => doc.nodes.iter().any(|n| n.id == id),
        "camera shot" => cam.is_some_and(|c| c.shots.iter().any(|s| s.id == id)),
        "camera move" => cam.is_some_and(|c| c.moves.iter().any(|m| m.id == id)),
        _ => false,
    }
}

/// why the field at `at` has no place in `doc` (none: it has)
pub fn missing(doc: &SceneDocument, at: &[String]) -> Option<String> {
    match entity(at) {
        Some((list, id)) if !has(doc, list, id) => Some(format!("the scene has no {list} '{id}'")),
        Some(_) => None,
        None if at[0] == "camera" && doc.camera.is_none() => Some("the scene has no camera".into()),
        None if at[0] == "outputs" && doc.outputs.is_none() => Some("the scene has no outputs".into()),
        None => None,
    }
}

/// What the core refuses in a scene's own curves (part of `SceneDocument::check`). A row based on another names its
/// base's entities only through overwrites; which entities are its own is seen when it resolves.
pub fn problems(doc: &SceneDocument, out: &mut Vec<String>) {
    for address in doc.curves.keys() {
        if let Some(p) = address_problem(address) {
            out.push(p);
        } else if crate::scene_based::inherited_base(doc).is_none() {
            if let Some(why) = missing(doc, &path(address)) {
                out.push(format!("curve on '{address}': {why}"));
            }
        }
    }
}

/// the overwrite of one key: its field and the key's id
pub(crate) fn key_at(at: &[String]) -> Option<(&str, &str)> {
    match at {
        [c, field, k, id] if c == "curve" && k == "key" => Some((field.as_str(), id.as_str())),
        _ => None,
    }
}

/// whether what an overwrite at `at` saw is what the base holds there: keys as keys (`4` is `4.0`, a left-out mode is
/// the default one), everything else as it is written
pub(crate) fn same(at: &[String], seen: &Option<Value>, now: &Option<Value>) -> bool {
    if key_at(at).is_none() {
        return seen == now;
    }
    let key = |v: &Option<Value>| v.as_ref().map(|v| serde_json::from_value::<deck_core::curve::Key>(v.clone()).ok());
    key(seen) == key(now)
}

/// What the core refuses in an overwrite under `curve`, without the base.
pub(crate) fn overwrite_problems(o: &Overwrite, who: &str, out: &mut Vec<String>) {
    let parse_key = |v: &Value| serde_json::from_value::<deck_core::curve::Key>(v.clone());
    match o.at.as_slice() {
        [_] => out.push(format!("{who}: the curves are not overwritten all at once – one key by its id, or a field the base keys not")),
        [_, field] => {
            if let Some(p) = address_problem(field) {
                out.push(format!("{who}: {p}"));
            }
            // seen: a curve only where the base keyed the field later and this one was kept over it
            let curve = |v: &Value| serde_json::from_value::<Curve>(v.clone()).is_ok();
            if !curve(&o.value) || o.seen.as_ref().is_some_and(|s| !s.is_null() && !curve(s)) {
                out.push(format!("{who}: a field the base keys not takes a whole curve of its own"));
            }
        }
        _ => match key_at(&o.at) {
            None => out.push(format!("{who}: a curve's keys are overwritten one by one and whole: curve > <field> > key > <id>")),
            Some((field, id)) => {
                if let Some(p) = address_problem(field) {
                    out.push(format!("{who}: {p}"));
                }
                let same = |v: &Value| parse_key(v).is_ok_and(|k| k.id.to_string() == id);
                if !same(&o.value) || o.seen.as_ref().is_some_and(|s| !same(s)) {
                    out.push(format!("{who}: the value and what it saw are keys with the id {id}"));
                }
            }
        },
    }
}

/// Each curve's keys put in time order after the overwrites (a moved key may pass another): at one time a key of this
/// row's goes before the base's, which gives way; `next` stays above every id.
pub(crate) fn settle(doc: &mut Value, mine: &[Overwrite]) {
    let Some(Value::Object(curves)) = doc.get_mut("curve") else { return };
    for (field, curve) in curves.iter_mut() {
        let ours = |k: &Value| mine.iter().any(|o| key_at(&o.at).is_some_and(|(f, id)| f == field && crate::follow::id_of(k).as_deref() == Some(id)));
        let Some(Value::Array(keys)) = curve.get_mut("key") else { continue };
        let time = |k: &Value| k.get("time").and_then(Value::as_f64).unwrap_or(f64::NAN);
        keys.sort_by(|a, b| time(a).total_cmp(&time(b)).then_with(|| ours(b).cmp(&ours(a))));
        keys.dedup_by(|later, first| time(later) == time(first));
        let top = keys.iter().filter_map(|k| k.get("id")?.as_u64()).max().map_or(0, |m| m + 1);
        if let Value::Object(c) = curve {
            let next = c.get("next").and_then(Value::as_u64).unwrap_or(0).max(top);
            c.insert("next".into(), next.into());
        }
    }
}

/// One key of a resolved scene and its state.
#[derive(Debug, Clone, PartialEq)]
pub struct KeyState {
    /// the field's address
    pub field: String,
    pub id: u32,
    pub held: Held,
    /// worked out on reading: the base moved under it
    pub mark: Option<Marked>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Held {
    /// the base's, read through
    Taken,
    /// the base's, overwritten here
    Overwritten,
    /// this scene's own
    Own,
}

/// The state of every key of `doc`, the row `row` resolved over its base (`base_now`: the base as it is now, as JSON);
/// a scene based on none holds only its own keys.
pub(crate) fn states(row: &SceneDocument, doc: &SceneDocument, base_now: Option<&Value>, marks: &[Mark]) -> Vec<KeyState> {
    let mut out = Vec::new();
    for (field, curve) in &doc.curves {
        let whole = ["curve".to_string(), field.clone()];
        let own_curve = row.curves.contains_key(field) || row.overwrites.iter().any(|o| o.at == whole);
        for k in curve.keys() {
            let at = [whole[0].clone(), field.clone(), "key".into(), k.id.to_string()];
            let held = match (base_now, row.overwrites.iter().find(|o| o.at == at)) {
                (None, _) => Held::Own,
                _ if own_curve => Held::Own,
                (Some(base), Some(_)) if crate::scene_based::lookup(base, &at) == Some(None) => Held::Own,
                // the base's key, taken ahead of the review (`clear_mark`)
                (_, Some(o)) if same(&at, &o.seen, &Some(o.value.clone())) => Held::Taken,
                (_, Some(_)) => Held::Overwritten,
                (_, None) => Held::Taken,
            };
            let mark = marks.iter().find(|m| m.scene == row.id && (m.at == at || m.at == whole)).map(|m| m.why.clone());
            out.push(KeyState { field: field.clone(), id: k.id, held, mark });
        }
    }
    out
}

/// where a field's curve lies, and one key of it
fn curve_at(field: &str) -> Vec<String> {
    vec!["curve".into(), field.into()]
}

fn key_path(field: &str, id: u32) -> Vec<String> {
    vec!["curve".into(), field.into(), "key".into(), id.to_string()]
}

fn curve_in(doc: &Value, field: &str) -> Option<Curve> {
    serde_json::from_value(doc.get("curve")?.get(field)?.clone()).ok()
}

impl Resolved {
    /// the base's curve of `field` as it is now, which an editor draws under this row's
    pub fn base_curve(&self, field: &str) -> Option<Curve> {
        curve_in(&self.base.as_ref()?.now, field)
    }

    /// every curve of the base as it is now
    pub fn base_curves(&self) -> std::collections::BTreeMap<String, Curve> {
        let curves = self.base.as_ref().and_then(|base| base.now.get("curve"));
        curves.and_then(|curves| serde_json::from_value(curves.clone()).ok()).unwrap_or_default()
    }
}

/// whether `field` is one of `row`'s own entities, keyed in the row itself
pub fn is_own(row: &SceneDocument, field: &str) -> bool {
    entity(&path(field)).is_some_and(|(list, id)| has(row, list, id))
}

/// Writes `next`, the curve of `field` as an editor left it, into `row`; `shown` is the row resolved, the curve the editor
/// started from. An own entity's curve, and any of a scene based on none, is the row's `curve`. A field of the base's that
/// the base keys not takes `next` as a whole. Of a curve the base keys each changed key becomes an overwrite that saw the
/// base's key the row reads; put back to it, the overwrite goes; deleted, the key is the base's again. Refused, the row
/// left as it was: a new key among the base's, and deleting a key that is the base's.
pub fn edit_curve(row: &mut SceneDocument, shown: &Resolved, field: &str, next: &Curve) -> Result<(), String> {
    if let Some(why) = address_problem(field).or_else(|| missing(&shown.doc, &path(field))) {
        return Err(why);
    }
    let mut edited = row.clone();
    match &shown.base {
        Some(base) if !is_own(row, field) => over_base(&mut edited, shown, base, field, next)?,
        _ => {
            edited.curves.insert(field.into(), next.clone());
        }
    }
    let problems = edited.check();
    if !problems.is_empty() {
        return Err(problems.join("; "));
    }
    *row = edited;
    Ok(())
}

/// Clears the mark a key shows: the key's own overwrite, or the whole curve's it belongs to. False: it has none.
pub fn clear_key_mark(row: &mut SceneDocument, shown: &Resolved, field: &str, id: u32, how: Clear) -> bool {
    clear_mark(row, shown, &key_path(field, id), how) || clear_mark(row, shown, &curve_at(field), how)
}

fn over_base(row: &mut SceneDocument, shown: &Resolved, base: &Base, field: &str, next: &Curve) -> Result<(), String> {
    let whole = curve_at(field);
    let held = row.overwrites.iter().position(|o| o.at == whole);
    let single = row.overwrites.iter().any(|o| key_at(&o.at).is_some_and(|(f, _)| f == field));
    let read = curve_in(&base.read, field).filter(|c| single || !c.is_empty());
    let Some(read) = read.filter(|_| held.is_none()) else {
        match held {
            Some(i) if next.is_empty() => {
                row.overwrites.remove(i);
            }
            Some(i) => row.overwrites[i].value = json(next)?,
            None if next.is_empty() => {}
            None => row.overwrites.push(Overwrite { value: json(next)?, seen: lookup(&base.read, &whole).flatten(), at: whole }),
        }
        return Ok(());
    };
    let empty = Curve::default();
    let before = shown.doc.curves.get(field).unwrap_or(&empty);
    if next.time_base() != before.time_base() {
        return Err("The base's curve keeps its time base".into());
    }
    for key in next.keys().iter().filter(|k| before.key(k.id) != Some(*k)) {
        if before.key(key.id).is_none() {
            return Err("A new key does not go among the base's: overwrite one of them".into());
        }
        let at = key_path(field, key.id);
        let from = read.key(key.id);
        match row.overwrites.iter().position(|o| o.at == at) {
            Some(i) if from == Some(key) && same(&at, &row.overwrites[i].seen, &Some(json(key)?)) => {
                row.overwrites.remove(i);
            }
            Some(i) => row.overwrites[i].value = json(key)?,
            None => row.overwrites.push(Overwrite { at, value: json(key)?, seen: from.map(json).transpose()? }),
        }
    }
    for key in before.keys().iter().filter(|k| next.key(k.id).is_none()) {
        if !clear_mark(row, shown, &key_path(field, key.id), Clear::TakeBase) {
            return Err("The base's key is not deleted here: overwrite it".into());
        }
    }
    Ok(())
}

fn json<T: serde::Serialize>(v: &T) -> Result<Value, String> {
    serde_json::to_value(v).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::follow::{BaseChange, Fate};
    use crate::scene_based::{resolve, resolve_with};
    use crate::story::FollowKind;
    use serde_json::json;
    use std::collections::BTreeMap;

    const DIST: &str = "camera.shot.wide.distance";

    fn doc(v: Value) -> SceneDocument {
        SceneDocument::from_value(v).unwrap()
    }

    fn key(id: u32, time: f64, value: f64) -> Value {
        json!({ "id": id, "time": time, "value": value, "mode": "linear" })
    }

    /// the canon's blocking at `version`: the pope at `spot`, the wide shot at `yaw`, its distance keyed by `keys`
    fn blocking(version: u32, spot: &str, yaw: f64, keys: Vec<Value>) -> SceneDocument {
        doc(json!({
            "format": 2, "id": "blocking", "version": version, "toons": ["catpope"],
            "holder": [{ "id": "pope", "ref": "character:catpope", "spot": spot }],
            "node": [{ "id": "space", "kind": "space", "set": "cathedral" }],
            "camera": { "shot": [{ "id": "wide", "target": [0.0, 1.0, 0.0], "yaw": yaw, "pitch": 5.0, "distance": 6.1 }] },
            "curve": { DIST: { "time": "beats", "next": 3, "key": keys } }
        }))
    }

    fn three() -> Vec<Value> {
        vec![key(0, 0.0, 6.1), key(1, 2.0, 4.0), key(2, 4.0, 5.0)]
    }

    fn over_key(id: u32, value: Value, seen: Option<Value>) -> Value {
        let mut o = json!({ "at": ["curve", DIST, "key", id.to_string()], "value": value });
        if let Some(s) = seen {
            o["seen"] = s;
        }
        o
    }

    /// webtoon scene 1, based on the blocking: key 1 of the wide shot's distance overwritten, a bubble of its own with its
    /// own keys
    fn webtoon(follow: Value) -> SceneDocument {
        doc(json!({
            "format": 2, "id": "webtoon-1", "version": 1, "toons": ["catpope"],
            "based": { "on": "blocking", "seen": 4, "follow": follow },
            "overwrite": [over_key(1, key(1, 2.0, 5.3), Some(key(1, 2.0, 4.0)))],
            "holder": [{ "id": "bubble", "ref": "item:bubble", "spot": "spot_back" }],
            "curve": { "holder.bubble.size": { "next": 2, "key": [key(0, 36.0, 0.25), key(1, 44.0, 0.7)] } }
        }))
    }

    fn rows(list: Vec<SceneDocument>) -> impl Fn(&str) -> Option<SceneDocument> {
        let by_id: BTreeMap<String, SceneDocument> = list.into_iter().map(|d| (d.id.clone(), d)).collect();
        move |id| by_id.get(id).cloned()
    }

    fn states(r: &Resolved) -> Vec<(String, u32, Held, Option<Marked>)> {
        r.keys.iter().map(|k| (k.field.clone(), k.id, k.held, k.mark.clone())).collect()
    }

    fn at_key(id: u32) -> Vec<String> {
        ["curve", DIST, "key", &id.to_string()].iter().map(|s| s.to_string()).collect()
    }

    fn distance_at(r: &Resolved, t: f64) -> f64 {
        r.doc.curves[DIST].value_at(t).unwrap()
    }

    #[test]
    fn a_representation_starts_from_its_bases_keys_overwrites_single_ones_and_keeps_its_own() {
        let w = webtoon(json!({}));
        assert_eq!(w.check(), Vec::<String>::new());
        assert_eq!(SceneDocument::parse_json(&w.to_json().unwrap()).unwrap(), w, "the row round-trips");
        let base = blocking(4, "spot_left", 0.0, three());
        assert_eq!(base.check(), Vec::<String>::new());
        let r = resolve(&w, &rows(vec![base])).unwrap();
        assert_eq!(r.marks, []);
        assert_eq!(
            states(&r),
            [
                (DIST.into(), 0, Held::Taken, None),
                (DIST.into(), 1, Held::Overwritten, None),
                (DIST.into(), 2, Held::Taken, None),
                ("holder.bubble.size".into(), 0, Held::Own, None),
                ("holder.bubble.size".into(), 1, Held::Own, None),
            ]
        );
        assert_eq!((distance_at(&r, 0.0), distance_at(&r, 2.0)), (6.1, 5.3), "taken, overwritten");
        assert!((distance_at(&r, 3.0) - 5.15).abs() < 1e-9, "between them, linear");
        assert!((r.doc.curves["holder.bubble.size"].value_at(40.0).unwrap() - 0.475).abs() < 1e-9, "its own keys play");
        assert_eq!(r.doc.check(), Vec::<String>::new(), "the resolved scene is whole");
        // a scene based on none: every key its own
        let alone = resolve(&blocking(4, "spot_left", 0.0, three()), &|_| None).unwrap();
        assert!(alone.keys.iter().all(|k| k.held == Held::Own && k.mark.is_none()) && alone.keys.len() == 3);
    }

    #[test]
    fn a_base_key_changed_under_an_overwrite_holds_it_with_a_mark_cleared_either_way() {
        let base = blocking(5, "spot_left", 0.0, vec![key(0, 0.0, 6.1), key(1, 2.0, 4.5), key(2, 4.0, 5.0)]);
        let r = resolve(&webtoon(json!({})), &rows(vec![base.clone()])).unwrap();
        let changed = Marked::Changed { now: Some(json!({ "id": 1, "time": 2.0, "value": 4.5, "mode": "linear" })) };
        assert_eq!(r.marks, [Mark { scene: "webtoon-1".into(), at: at_key(1), why: changed.clone() }]);
        assert_eq!(states(&r)[1], (DIST.into(), 1, Held::Overwritten, Some(changed)));
        assert_eq!(distance_at(&r, 2.0), 5.3, "it holds");
        let marked = r;

        let mut taken = webtoon(json!({}));
        assert!(clear_mark(&mut taken, &marked, &at_key(1), Clear::TakeBase));
        let r = resolve(&taken, &rows(vec![base.clone()])).unwrap();
        assert_eq!((r.marks.len(), states(&r)[1].2, distance_at(&r, 2.0)), (0, Held::Taken, 4.5), "take the base's: the overwrite goes");

        let mut kept = webtoon(json!({}));
        assert!(clear_mark(&mut kept, &marked, &at_key(1), Clear::KeepMine));
        let r = resolve(&kept, &rows(vec![base])).unwrap();
        assert_eq!((r.marks.len(), states(&r)[1].2, distance_at(&r, 2.0)), (0, Held::Overwritten, 5.3), "keep mine: seen is the base's key now");
        assert!(!clear_mark(&mut kept, &marked, &at_key(2), Clear::KeepMine), "no overwrite there");
    }

    #[test]
    fn a_base_key_deleted_under_an_overwrite_stays_as_an_own_key_with_a_mark() {
        let base = blocking(5, "spot_left", 0.0, vec![key(0, 0.0, 6.1), key(2, 4.0, 5.0)]);
        let r = resolve(&webtoon(json!({})), &rows(vec![base.clone()])).unwrap();
        let gone = Marked::Changed { now: None };
        assert_eq!(r.marks, [Mark { scene: "webtoon-1".into(), at: at_key(1), why: gone.clone() }]);
        assert_eq!(states(&r)[1], (DIST.into(), 1, Held::Own, Some(gone)), "counts as own, marked");
        assert_eq!(distance_at(&r, 2.0), 5.3, "it stays");
        let marked = r;

        let mut kept = webtoon(json!({}));
        assert!(clear_mark(&mut kept, &marked, &at_key(1), Clear::KeepMine));
        assert_eq!(kept.overwrites[0].seen, None, "keep mine: an own key now");
        let r = resolve(&kept, &rows(vec![base.clone()])).unwrap();
        assert_eq!((r.marks.len(), states(&r)[1].2, distance_at(&r, 2.0)), (0, Held::Own, 5.3));

        let mut taken = webtoon(json!({}));
        assert!(clear_mark(&mut taken, &marked, &at_key(1), Clear::TakeBase));
        let r = resolve(&taken, &rows(vec![base])).unwrap();
        assert_eq!((r.marks.len(), r.doc.curves[DIST].keys().len()), (0, 2), "take the base's: the key goes with it");
    }

    #[test]
    fn a_base_key_moved_onto_an_overwritten_one_gives_way_and_order_holds() {
        // the base moves key 0 to 2 beats, where key 1 is overwritten, and key 2 before it
        let base = blocking(4, "spot_left", 0.0, vec![key(0, 2.0, 1.0), key(1, 2.5, 4.0), key(2, 3.0, 5.0)]);
        let mut w = webtoon(json!({}));
        w.overwrites[0].value = key(1, 2.0, 5.3);
        let r = resolve(&w, &rows(vec![base])).unwrap();
        let ids: Vec<u32> = r.doc.curves[DIST].keys().iter().map(|k| k.id).collect();
        assert_eq!(ids, [1, 2], "the overwritten key keeps its time; the base's at the same time gives way");
        assert_eq!(distance_at(&r, 2.0), 5.3);
    }

    #[test]
    fn each_kind_follows_its_setting_take_applies_ask_waits_never_ignores() {
        let seen = blocking(4, "spot_left", 0.0, three());
        let now = blocking(5, "spot_back", 30.0, vec![key(0, 0.0, 6.1), key(1, 2.0, 4.0), key(2, 4.0, 2.0)]);
        let then = |id: &str, v: u32| (id == "blocking" && v == 4).then(|| seen.clone());
        let read = |follow: Value| resolve_with(&webtoon(follow), &rows(vec![now.clone()]), &then).unwrap();

        let r = read(json!({ "pieces": "take", "keys": "ask", "cameras": "never" }));
        assert_eq!(r.doc.holders[0].spot.as_deref(), Some("spot_back"), "pieces: take applies it");
        assert_eq!(distance_at(&r, 4.0), 5.0, "keys: ask holds it back");
        assert_eq!(r.doc.camera.as_ref().unwrap().shot("wide").unwrap().yaw, 0.0, "cameras: never holds it back");
        let mut listed: Vec<(String, FollowKind, Fate)> = r.review.iter().map(|c: &BaseChange| (c.at.join(" > "), c.kind, c.fate)).collect();
        listed.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(
            listed,
            [
                ("camera > shot > wide > yaw".into(), FollowKind::Cameras, Fate::NotTaken),
                (format!("curve > {DIST} > key > 2"), FollowKind::Keys, Fate::Waiting),
                ("holder > pope > spot".into(), FollowKind::Pieces, Fate::Taken),
            ]
        );
        assert!(r.marks.is_empty() && r.keys.iter().all(|k| k.mark.is_none()));

        let all = read(json!({ "pieces": "take", "keys": "take", "cameras": "take" }));
        assert_eq!((distance_at(&all, 4.0), all.doc.camera.as_ref().unwrap().shot("wide").unwrap().yaw), (2.0, 30.0), "take: the base now");
        let asked = read(json!({}));
        assert_eq!(asked.doc.holders[0].spot.as_deref(), Some("spot_left"), "ask by default: nothing moves by itself");
        assert!(asked.review.iter().all(|c| c.fate == Fate::Waiting) && asked.review.len() == 3);
        // a change under an overwrite is the mark's, not the review's
        let under = blocking(5, "spot_left", 0.0, vec![key(0, 0.0, 6.1), key(1, 2.0, 4.5), key(2, 4.0, 5.0)]);
        let r = resolve_with(&webtoon(json!({ "keys": "never" })), &rows(vec![under]), &then).unwrap();
        assert_eq!((r.review.len(), r.marks.len(), distance_at(&r, 2.0)), (0, 1, 5.3));
        // without the seen version at hand the base is read as it is now
        let r = resolve(&webtoon(json!({ "keys": "never" })), &rows(vec![now.clone()])).unwrap();
        assert_eq!((distance_at(&r, 4.0), r.review.len()), (2.0, 0));
    }

    #[test]
    fn what_the_core_refuses_in_keys() {
        let with = |extra: Value| {
            let mut v = json!({ "format": 2, "id": "w", "based": { "on": "blocking" } });
            v.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
            doc(v)
        };
        let said = |extra: Value| with(extra).check();
        let over = |at: Value, value: Value| said(json!({ "overwrite": [{ "at": at, "value": value }] }));
        assert!(over(json!(["curve"]), json!({}))[0].contains("not overwritten all at once"));
        assert!(over(json!(["curve", DIST, "key"]), json!([]))[0].contains("one by one and whole"));
        assert!(over(json!(["curve", DIST, "next"]), json!(9))[0].contains("one by one and whole"));
        assert!(over(json!(["curve", DIST, "key", "1", "value"]), json!(2))[0].contains("one by one and whole"));
        assert!(over(json!(["curve", DIST, "key", "1"]), key(2, 0.0, 1.0))[0].contains("keys with the id 1"));
        assert!(over(json!(["curve", "toons.x"]), json!({}))[0].contains("a key sits on a field of"));
        assert_eq!(over(json!(["curve", "holder.crow.size"]), json!({ "next": 1, "key": [key(0, 0.0, 1.0)] })), Vec::<String>::new(), "a field the base keys not");

        let base = rows(vec![blocking(4, "spot_left", 0.0, three())]);
        let own = with(json!({ "curve": { "holder.pope.size": { "next": 0 } } }));
        assert_eq!(resolve(&own, &base).unwrap_err(), ["w: curve on 'holder.pope.size' keys a field of the base's – key it by an overwrite"]);

        let alone = |curves: Value| doc(json!({ "format": 2, "id": "a", "holder": [{ "id": "pope", "ref": "character:catpope" }], "curve": curves })).check();
        assert_eq!(alone(json!({ "holder.nun.size": {} })), ["curve on 'holder.nun.size': the scene has no holder 'nun'"]);
        assert_eq!(alone(json!({ "holder.pope": {} })), ["curve on 'holder.pope': it names no field"]);
        assert_eq!(alone(json!({ "holder.pope.id": {} })), ["curve on 'holder.pope.id': an id names its entity and is not keyed"]);
        assert_eq!(alone(json!({ "camera.height": {} })), ["curve on 'camera.height': the scene has no camera"]);
        assert_eq!(alone(json!({ "stage.transition_secs": {}, "holder.pope.size": {} })), Vec::<String>::new());
        assert!(SceneDocument::parse_json(r#"{"format":2,"id":"a","curve":{"stage.x":{"next":0,"key":[{"id":0,"time":0,"value":1}]}}}"#).is_err(), "a malformed curve is refused");
    }

    #[test]
    fn a_kept_curve_whose_entity_left_the_base_is_marked_and_not_played() {
        let w = doc(json!({
            "format": 2, "id": "w", "based": { "on": "blocking", "seen": 4 },
            "overwrite": [{ "at": ["curve", "holder.pope.size"], "value": { "next": 1, "key": [key(0, 0.0, 1.0)] } }]
        }));
        let mut gone = blocking(5, "spot_left", 0.0, three());
        let r = resolve(&w, &rows(vec![gone.clone()])).unwrap();
        assert_eq!((r.marks.len(), r.keys.iter().filter(|k| k.held == Held::Own).count()), (0, 1), "an own curve of a field the base keys not");
        gone.holders.clear();
        let r = resolve(&w, &rows(vec![gone])).unwrap();
        assert!(!r.doc.curves.contains_key("holder.pope.size"));
        assert_eq!(r.marks, [Mark { scene: "w".into(), at: vec!["curve".into(), "holder.pope.size".into()], why: Marked::Gone }]);
    }

    fn edited(row: &mut SceneDocument, r: &Resolved, field: &str, change: impl FnOnce(&mut Curve)) -> Result<(), String> {
        let mut curve = r.doc.curves.get(field).cloned().unwrap_or_default();
        change(&mut curve);
        edit_curve(row, r, field, &curve)
    }

    /// U2 as it runs: one key overwritten, the base's key changed under it, the mark, cleared both ways – with the version
    /// the row has seen at hand, as the editor has it, under every setting for keys
    #[test]
    fn u2_overwrites_one_key_sees_the_base_change_and_clears_the_mark_both_ways() {
        for mode in ["take", "ask", "never"] {
            let seen = blocking(4, "spot_left", 0.0, three());
            let now = blocking(5, "spot_left", 0.0, vec![key(0, 0.0, 6.1), key(1, 2.0, 4.5), key(2, 4.0, 2.0)]);
            let then = |id: &str, v: u32| (id == "blocking" && v == 4).then(|| seen.clone());
            let read = |row: &SceneDocument, base: &SceneDocument| resolve_with(row, &rows(vec![base.clone()]), &then).unwrap();
            let mut row = webtoon(json!({ "keys": mode }));
            row.overwrites.clear();

            let r = read(&row, &seen);
            edited(&mut row, &r, DIST, |c| assert!(c.set_value(1, 5.3))).unwrap();
            assert_eq!(row.overwrites.len(), 1, "one key, not the curve");
            assert_eq!((row.overwrites[0].at.clone(), row.overwrites[0].seen.clone()), (at_key(1), Some(key(1, 2.0, 4.0))));
            let r = read(&row, &seen);
            assert_eq!((r.marks.len(), distance_at(&r, 2.0), r.base_curve(DIST).unwrap().value_at(2.0)), (0, 5.3, Some(4.0)));

            let marked = read(&row, &now);
            assert_eq!((states(&marked)[1].2, distance_at(&marked, 2.0)), (Held::Overwritten, 5.3), "{mode}: it holds");
            assert!(states(&marked)[1].3.is_some() && marked.marks.len() == 1, "{mode}: with a mark");
            assert_eq!(marked.base_curve(DIST).unwrap().value_at(2.0), Some(4.5), "the base's curve is the one now");

            let mut kept = row.clone();
            assert!(clear_mark(&mut kept, &marked, &at_key(1), Clear::KeepMine));
            let r = read(&kept, &now);
            assert_eq!((r.marks.len(), states(&r)[1].2, distance_at(&r, 2.0)), (0, Held::Overwritten, 5.3), "{mode}: keep mine");

            let mut taken = row.clone();
            assert!(clear_mark(&mut taken, &marked, &at_key(1), Clear::TakeBase));
            let r = read(&taken, &now);
            assert_eq!((r.marks.len(), states(&r)[1].2, distance_at(&r, 2.0)), (0, Held::Taken, 4.5), "{mode}: the base's key now");
            assert_eq!(distance_at(&r, 4.0), if mode == "take" { 2.0 } else { 5.0 }, "{mode}: no other change comes with it");
            assert_eq!(taken.overwrites.is_empty(), mode == "take");
            assert_eq!(taken.check(), Vec::<String>::new());
        }
    }

    #[test]
    fn an_edited_curve_is_written_where_its_keys_belong() {
        let base = blocking(4, "spot_left", 0.0, three());
        let read = |row: &SceneDocument| resolve(row, &rows(vec![base.clone()])).unwrap();
        let mut row = webtoon(json!({}));
        // put back to the base's key, and deleted: the base's again
        let r = read(&row);
        let mut back = row.clone();
        edited(&mut back, &r, DIST, |c| assert!(c.set_value(1, 4.0))).unwrap();
        let mut dropped = row.clone();
        edited(&mut dropped, &r, DIST, |c| assert!(c.remove(1))).unwrap();
        assert!(back.overwrites.is_empty() && dropped.overwrites.is_empty());
        // refused: the row stays as it was
        let was = row.clone();
        assert!(edited(&mut row, &r, DIST, |c| assert!(c.remove(0))).unwrap_err().contains("not deleted here"));
        assert!(edited(&mut row, &r, DIST, |c| assert!(c.insert(3.0, 1.0).is_some())).unwrap_err().contains("among the base's"));
        assert!(edited(&mut row, &r, "holder.ghost.size", |_| ()).unwrap_err().contains("no holder 'ghost'"));
        assert_eq!(row, was);
        // an added entity: its own curve, keys come and go freely
        edited(&mut row, &r, "holder.bubble.size", |c| assert!(c.remove(0) && c.insert(50.0, 1.0) == Some(2))).unwrap();
        assert_eq!((row.overwrites.len(), row.curves["holder.bubble.size"].keys().len()), (1, 2));
        assert!(is_own(&row, "holder.bubble.size") && !is_own(&row, DIST));
        // a field of the base's it keys not: a whole curve, gone with its last key
        edited(&mut row, &r, "holder.pope.size", |c| assert_eq!(c.insert(0.0, 1.0), Some(0))).unwrap();
        assert_eq!((row.overwrites[1].at.clone(), row.overwrites[1].seen.clone()), (curve_at("holder.pope.size"), None));
        let r = read(&row);
        assert!(r.marks.is_empty() && r.base_curve("holder.pope.size").is_none());
        // the base keys it later: marked, and kept over it
        let mut later = base.clone();
        later.curves.insert("holder.pope.size".into(), serde_json::from_value(json!({ "next": 1, "key": [key(0, 0.0, 3.0)] })).unwrap());
        let marked = resolve(&row, &rows(vec![later.clone()])).unwrap();
        assert_eq!(marked.marks.len(), 1);
        let mut kept = row.clone();
        assert!(clear_key_mark(&mut kept, &marked, "holder.pope.size", 0, Clear::KeepMine));
        assert_eq!(kept.check(), Vec::<String>::new());
        let kept = resolve(&kept, &rows(vec![later])).unwrap();
        assert_eq!((kept.marks.len(), kept.doc.curves["holder.pope.size"].value_at(0.0)), (0, Some(1.0)));
        edited(&mut row, &r, "holder.pope.size", |c| assert!(c.remove(0))).unwrap();
        assert_eq!(row.overwrites.len(), 1);
    }

    #[test]
    fn an_overwritten_key_stays_when_the_base_drops_its_last_one() {
        let base = blocking(5, "spot_left", 0.0, vec![]);
        let r = resolve(&webtoon(json!({})), &rows(vec![base])).unwrap();
        assert_eq!(states(&r)[0], (DIST.into(), 1, Held::Own, Some(Marked::Changed { now: None })));
        assert_eq!(distance_at(&r, 2.0), 5.3);
    }
}
