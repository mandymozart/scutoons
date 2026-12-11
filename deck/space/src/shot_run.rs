//! A run for one shot of a blocked scene (#1182, MASTERS.md rule 11): a scene made from a script is made of parts, its
//! shots, and a run can be for one of them. It writes only that shot's stretch – its camera (`camera.shot`, by id), the
//! moves that end on it, the keys on their fields, and the figures' keys inside the shot's time (#1216) – and takes
//! everything else from the picked version: the other shots and their moves, the holders with their fillers (the figures,
//! by character) outside the shot's time, the stage. The names stay, by construction: a shot is replaced in its place under
//! its own id, so a pick, a key or a camera word (`scene:<id> > shot:<id>`) that names a shot of the picked version still
//! names it in the new one.
use crate::scene_camera::MoveDef;
use crate::scene_document::SceneDocument;
use crate::scene_keys::{entity, path};
use crate::story::StoryChapter;
use deck_core::curve::{Curve, Key, TimeBase};
use serde_json::Value;
use std::collections::BTreeSet;

/// The new version of a run for `shot`: `picked` with `shot`, the moves ending on it and their keys as `run` wrote them,
/// and – when `span` (the shot's time, `shot_span`) is given – the figures' keys inside that time as `run` wrote them.
/// Refused when the picked version has no such shot (run all shots then), when the run wrote none, or when one of its
/// moves for the shot takes the name of a move the picked version keeps for another shot.
pub fn write_shot_in(picked: &SceneDocument, shot: &str, run: &SceneDocument, span: Option<(f64, f64)>) -> Result<SceneDocument, String> {
    if picked.camera.as_ref().and_then(|c| c.shot(shot)).is_none() {
        return Err(format!("The picked version has no shot {shot}: run all shots."));
    }
    let Some(written) = run.camera.as_ref().and_then(|c| c.shot(shot)) else {
        return Err(format!("The run wrote no shot {shot}."));
    };
    let moves: Vec<MoveDef> = run.camera.iter().flat_map(|c| &c.moves).filter(|m| m.to == shot).cloned().collect();
    let mut out = picked.clone();
    let camera = out.camera.as_mut().expect("the picked version has a camera with the shot");
    if let Some(taken) = moves.iter().find(|m| camera.moves.iter().any(|k| k.to != shot && k.id == m.id)) {
        return Err(format!("The run's move {} for shot {shot} has the name of a move of another shot.", taken.id));
    }
    if let Some(place) = camera.shots.iter_mut().find(|s| s.id == shot) {
        *place = written.clone();
    }
    // the shot's moves where its first one stood (all before it are other shots'), else at the end
    let at = camera.moves.iter().position(|m| m.to == shot).unwrap_or(camera.moves.len());
    // the keys follow their camera: the picked version's old keys would play over the shot the run wrote
    let names: Vec<String> = camera.moves.iter().filter(|m| m.to == shot).chain(&moves).map(|m| m.id.clone()).collect();
    let of_shot = |field: &str| match entity(&path(field)) {
        Some(("camera shot", id)) => id == shot,
        Some(("camera move", id)) => names.iter().any(|name| name == id),
        _ => false,
    };
    camera.moves.retain(|m| m.to != shot);
    camera.moves.splice(at..at, moves);
    out.curves.retain(|field, _| !of_shot(field));
    out.curves.extend(run.curves.iter().filter(|(field, _)| of_shot(field)).map(|(field, curve)| (field.clone(), curve.clone())));
    // the figures' keys are the shot's only inside its time: there the run wrote them, elsewhere the picked version's stay
    if let Some((start, end)) = span {
        write_figures(&mut out, run, start, end)?;
    }
    Ok(out)
}

/// The new version of a run for `shot`, with nothing of the story's timing at hand: the figures' keys are the picked
/// version's, as a run without a span always took them (`write_shot_in`).
pub fn write_shot(picked: &SceneDocument, shot: &str, run: &SceneDocument) -> Result<SceneDocument, String> {
    write_shot_in(picked, shot, run, None)
}

/// The span of `shot` in the story's timing, in seconds: where it starts and where it ends.
///
/// A shot's length is the length `Timing.lengths` resolves for it: the one the story scene or the chapter sets, the
/// nearest level counting (`StoryChapter::timing`, `Timed.length`; a shot's own `length` counts too). It starts at the sum
/// of the lengths of the shots before it in its story scene's shot order, so shot 3 of five shots of 2 s each spans
/// [4 s, 6 s). None when the story holds no such shot, or when it or any shot before it resolves to no length above
/// zero: then a run for that shot keeps today's behaviour and the figures' keys stay the picked version's.
pub fn shot_span(story: &StoryChapter, shot: &str) -> Option<(f64, f64)> {
    let scene = story.scenes.iter().find(|scene| scene.shots.iter().any(|s| s.id == shot))?;
    let mut at = 0.0;
    for s in &scene.shots {
        let length = story.timing(&scene.id, Some(&s.id), None, &|_, _| None)?.length?;
        if !length.is_finite() || length <= 0.0 {
            return None;
        }
        if s.id == shot {
            return Some((at, at + length));
        }
        at += length;
    }
    None
}

/// Whether `field` keys a figure (a holder, by character) rather than a camera, a node or the stage.
fn figure(field: &str) -> bool {
    matches!(entity(&path(field)), Some(("holder", _)))
}

/// Writes the figures' keys of `out`: inside [start, end) the run's, outside it the picked version's, key for key.
/// A curve in beats or bars cannot be placed in the span (the story's timing is in seconds, the shot's tempo is not
/// here), so it stays the picked version's.
fn write_figures(out: &mut SceneDocument, run: &SceneDocument, start: f64, end: f64) -> Result<(), String> {
    let fields: BTreeSet<String> = out.curves.keys().filter(|field| figure(field)).chain(run.curves.keys().filter(|field| figure(field))).cloned().collect();
    for field in fields {
        let seconds = |curve: &Curve| curve.time_base() == TimeBase::Seconds;
        if out.curves.get(&field).is_some_and(|curve| !seconds(curve)) || run.curves.get(&field).is_some_and(|curve| !seconds(curve)) {
            continue;
        }
        let kept = out.curves.get(&field).map(|curve| curve.keys().to_vec()).unwrap_or_default();
        let written = run.curves.get(&field);
        match merged_keys(&kept, written, start, end)? {
            Some(curve) => {
                out.curves.insert(field, curve);
            }
            None => {
                out.curves.remove(&field);
            }
        }
    }
    Ok(())
}

/// The picked version's keys outside [start, end) and the run's inside it, in time order, as one curve of seconds; none
/// for no key at all. A key of the run's whose id the picked version keeps elsewhere takes a fresh one.
fn merged_keys(kept: &[Key], written: Option<&Curve>, start: f64, end: f64) -> Result<Option<Curve>, String> {
    let mut keys: Vec<Key> = kept.iter().copied().filter(|key| !(start..end).contains(&key.time)).collect();
    let mut used: BTreeSet<u32> = keys.iter().map(|key| key.id).collect();
    let mut next = used.iter().next_back().map_or(0, |id| id + 1);
    let mut added: Vec<Key> = written.iter().flat_map(|curve| curve.keys()).copied().filter(|key| (start..end).contains(&key.time)).collect();
    for key in &mut added {
        while !used.insert(key.id) {
            key.id = next;
            next += 1;
        }
    }
    keys.extend(added);
    keys.sort_by(|a, b| a.time.total_cmp(&b.time));
    if keys.is_empty() {
        return Ok(None);
    }
    let next = keys.iter().map(|key| key.id).max().map_or(0, |id| id + 1).max(next);
    let stored = keys.iter().map(|key| serde_json::to_value(key)).collect::<Result<Vec<Value>, _>>().map_err(|e| e.to_string())?;
    let doc = serde_json::json!({ "time": "seconds", "next": next, "key": stored });
    serde_json::from_value(doc).map(Some).map_err(|e| format!("a run's figure keys at the shot's time: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rig::address::CameraWord;
    use crate::scene_camera::{Lens, MoveKind, MoveSpec, SceneCamera, ShotDef};
    use serde_json::json;

    fn json<T: serde::Serialize>(value: &T) -> String {
        serde_json::to_string(value).unwrap()
    }

    fn shot(id: &str, yaw: f32) -> ShotDef {
        ShotDef { id: id.into(), label: Default::default(), target: [0.0, 1.0, 0.0], yaw, pitch: 8.0, distance: 3.0, lens: Lens::default(), aim: Some("character:catpope".into()), focus_on: None, phones: None }
    }

    fn glide(id: &str, to: &str) -> MoveDef {
        MoveDef { id: id.into(), to: to.into(), spec: MoveSpec::of(MoveKind::Glide), then: None }
    }

    /// a blocked scene of five shots, each with a move onto it; `yaw` tells one run from the other
    fn blocked(yaw: f32) -> SceneDocument {
        let mut doc = SceneDocument::new("blocking-25", "Nave", vec!["catpope".into()]);
        doc.recast(&["character:catpope".into(), "character:plf".into()]);
        let ids = ["25-1", "25-2", "25-3", "25-4", "25-5"];
        doc.camera = Some(SceneCamera {
            shots: ids.iter().map(|id| shot(id, yaw)).collect(),
            moves: ids.iter().map(|id| glide(&format!("onto-{id}"), id)).collect(),
            ..SceneCamera::default()
        });
        doc
    }

    /// a story of one scene of five shots, `lengths` set on the chapter and the scene's own `over` over them (the
    /// nearest level counts; none: that shot has no length)
    fn five_shot_story(lengths: Value, over: Option<Value>) -> StoryChapter {
        let shots: Vec<Value> = ["25-1", "25-2", "25-3", "25-4", "25-5"].iter().map(|id| json!({ "id": id })).collect();
        let mut scene = json!({
            "id": "story-25",
            "canon": "blocking",
            "representations": [{ "kind": "scene", "id": "blocking", "ref": "scene:blocking-25" }],
            "shots": shots
        });
        if let Some(over) = over {
            scene["timing"] = over;
        }
        serde_json::from_value(json!({ "number": 3, "timing": { "length": lengths }, "scenes": [scene] })).unwrap()
    }

    /// the story of five shots of `length` seconds, all the same
    fn five_shot_story_of(length: f64) -> StoryChapter {
        five_shot_story(json!({ "25-1": length, "25-2": length, "25-3": length, "25-4": length, "25-5": length }), None)
    }

    fn keyed(doc: &mut SceneDocument, field: &str, keys: Value) {
        let next = keys.as_array().unwrap().iter().filter_map(|k| k["id"].as_u64()).max().map_or(0, |id| id + 1);
        doc.curves.insert(field.into(), serde_json::from_value(json!({ "time": "seconds", "next": next, "key": keys })).unwrap());
    }

    fn key(id: u32, time: f64, value: f64) -> Value {
        json!({ "id": id, "time": time, "value": value, "mode": "linear" })
    }

    #[test]
    fn the_shot_span_sums_the_earlier_lengths_and_needs_one_for_every_shot_up_to_it() {
        let story = five_shot_story_of(2.0);
        assert_eq!(shot_span(&story, "25-1"), Some((0.0, 2.0)));
        assert_eq!(shot_span(&story, "25-2"), Some((2.0, 4.0)));
        assert_eq!(shot_span(&story, "25-5"), Some((8.0, 10.0)), "four lengths before it");
        assert_eq!(shot_span(&story, "25-9"), None, "no such shot");
        // the nearest level counts: the scene's own 3 s for the first shot, the chapter's 2 s for the rest
        let nearer = five_shot_story(json!({ "25-1": 2.0, "25-2": 2.0, "25-3": 2.0, "25-4": 2.0, "25-5": 2.0 }), Some(json!({ "length": { "25-1": 3.0 } })));
        assert_eq!(shot_span(&nearer, "25-2"), Some((3.0, 5.0)), "shot 1 plays 3 s");
        // a shot before it without a length: the shot cannot be placed, so no span
        let gap = five_shot_story(json!({ "25-1": 2.0, "25-3": 2.0, "25-4": 2.0, "25-5": 2.0 }), None);
        assert_eq!(shot_span(&gap, "25-3"), None, "shot 2 has no length");
        assert_eq!(shot_span(&gap, "25-1"), Some((0.0, 2.0)), "nothing before it");
        // no timing at all
        let none = five_shot_story(json!({}), None);
        assert_eq!(shot_span(&none, "25-2"), None, "no resolved length, no span");
    }

    #[test]
    fn a_run_for_shot_two_of_five_gives_the_figures_new_keys_in_its_time_and_keeps_the_other_four_byte_for_byte() {
        let story = five_shot_story_of(2.0);
        let span = shot_span(&story, "25-2");
        assert_eq!(span, Some((2.0, 4.0)));
        // the picked version keys the figure every second; the run keys it inside the shot's time, with new keys at
        // 2.5 s and 3.5 s that the picked version has not
        let mut picked = blocked(20.0);
        let every_second: Vec<Value> = (0..10).map(|i| key(i, f64::from(i), 20.0 + f64::from(i))).collect();
        keyed(&mut picked, "holder.catpope.size", json!(every_second));
        // a second figure, keyed only in the other shots' time: the run changes it, the merge may not
        let elsewhere: Vec<Value> = vec![key(0, 5.0, 30.0), key(1, 7.0, 31.0)];
        keyed(&mut picked, "holder.plf.size", json!(elsewhere));
        let mut run = blocked(75.0);
        let inside = vec![key(0, 2.5, 1.0), key(1, 3.5, 2.0)];
        keyed(&mut run, "holder.catpope.size", json!(inside));
        let moved: Vec<Value> = vec![key(0, 5.0, 90.0), key(1, 7.0, 91.0)];
        keyed(&mut run, "holder.plf.size", json!(moved));

        let made = write_shot_in(&picked, "25-2", &run, span).unwrap();
        let made_curve = &made.curves["holder.catpope.size"];
        let times: Vec<f64> = made_curve.keys().iter().map(|k| k.time).collect();
        assert_eq!(times, [0.0, 1.0, 2.5, 3.5, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0], "the run's keys stand where its shot plays");
        assert_eq!((made_curve.value_at(2.5), made_curve.value_at(3.5)), (Some(1.0), Some(2.0)), "the figures move as the run wrote them");
        assert!(made_curve.keys().iter().all(|k| k.time != 2.0 && k.time != 3.0), "the picked version's keys inside the shot's time are gone");
        // every key of the other four shots: the picked version's, byte for byte
        for key in picked.curves["holder.catpope.size"].keys().iter().filter(|k| !(2.0..4.0).contains(&k.time)) {
            let here = made_curve.keys().iter().find(|k| k.time == key.time).unwrap_or_else(|| panic!("key at {} s", key.time));
            assert_eq!(json(here), json(key), "the key at {} s is the picked version's", key.time);
        }
        // without a span (no resolved length) the figure keys stay the picked version's, as before
        let untouched = write_shot(&picked, "25-2", &run).unwrap();
        assert_eq!(json(&untouched.curves["holder.catpope.size"]), json(&picked.curves["holder.catpope.size"]), "no span, no new keys");
        // a figure keyed only in the other four shots' time is the picked version's curve, byte for byte
        assert_eq!(json(&made.curves["holder.plf.size"]), json(&picked.curves["holder.plf.size"]), "the run's changes there are not taken");
        // the rest of the document is the picked version's, as a run for one shot always leaves it
        assert_eq!(json(&made.holders), json(&picked.holders));
        assert_eq!(json(made.camera.as_ref().unwrap().shot("25-2").unwrap()), json(run.camera.as_ref().unwrap().shot("25-2").unwrap()));
    }

    #[test]
    fn a_run_for_shot_two_of_five_writes_only_shot_two_and_keeps_the_rest_byte_for_byte() {
        let picked = blocked(20.0);
        let mut run = blocked(75.0);
        run.recast(&["character:someone-else".into()]);
        let made = write_shot(&picked, "25-2", &run).unwrap();
        let (was, is, ran) = (picked.camera.as_ref().unwrap(), made.camera.as_ref().unwrap(), run.camera.as_ref().unwrap());
        for id in ["25-1", "25-3", "25-4", "25-5"] {
            assert_eq!(json(is.shot(id).unwrap()), json(was.shot(id).unwrap()), "shot {id} is the picked version's");
            let onto = format!("onto-{id}");
            assert_eq!(json(is.find_move(&onto).unwrap()), json(was.find_move(&onto).unwrap()), "its move too");
        }
        assert_eq!(json(is.shot("25-2").unwrap()), json(ran.shot("25-2").unwrap()), "shot 2 is the run's");
        assert_eq!(json(&made.holders), json(&picked.holders), "the figures are the picked version's");
        let names = |c: &SceneCamera| (c.shots.iter().map(|s| s.id.clone()).collect::<Vec<_>>(), c.moves.iter().map(|m| m.id.clone()).collect::<Vec<_>>());
        assert_eq!(names(is), names(was), "the cameras keep their names and their order");
        assert_eq!(made.cast(), picked.cast(), "the figures keep their names (by character)");
    }

    #[test]
    fn a_camera_word_for_shot_three_still_resolves_after_a_run_for_shot_two() {
        let picked = blocked(20.0);
        let made = write_shot(&picked, "25-2", &blocked(75.0)).unwrap();
        let Some(Ok(CameraWord::Shot(id))) = CameraWord::parse("shot:25-3") else { panic!("a camera word") };
        assert_eq!(json(made.camera.as_ref().unwrap().shot(&id).unwrap()), json(picked.camera.as_ref().unwrap().shot(&id).unwrap()));
        // a second run for shot 2 on the new version: shot 3 holds again
        let again = write_shot(&made, "25-2", &blocked(40.0)).unwrap();
        assert_eq!(json(again.camera.as_ref().unwrap().shot(&id).unwrap()), json(picked.camera.as_ref().unwrap().shot(&id).unwrap()));
    }

    #[test]
    fn the_shots_moves_are_replaced_in_place_and_a_taken_move_name_is_refused() {
        let picked = blocked(20.0);
        let mut run = blocked(75.0);
        let camera = run.camera.as_mut().unwrap();
        camera.moves.retain(|m| m.to != "25-2");
        camera.moves.push(glide("push-in", "25-2"));
        camera.moves.push(glide("whip", "25-2"));
        let made = write_shot(&picked, "25-2", &run).unwrap();
        let ids: Vec<&str> = made.camera.as_ref().unwrap().moves.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, ["onto-25-1", "push-in", "whip", "onto-25-3", "onto-25-4", "onto-25-5"]);

        run.camera.as_mut().unwrap().moves.push(glide("onto-25-4", "25-2"));
        let refused = write_shot(&picked, "25-2", &run).unwrap_err();
        assert!(refused.contains("onto-25-4") && refused.contains("another shot"), "{refused}");
    }

    #[test]
    fn the_shots_camera_keys_are_the_runs_and_every_other_key_the_picked_versions() {
        let keyed_ = |yaw: f32, fields: &[&str]| {
            let mut doc = blocked(yaw);
            for field in fields {
                let only = vec![key(0, 0.0, f64::from(yaw))];
                keyed(&mut doc, field, json!(only));
            }
            doc
        };
        let picked = keyed_(20.0, &["camera.shot.25-2.distance", "camera.shot.25-3.distance", "holder.catpope.size"]);
        let run = keyed_(75.0, &["camera.shot.25-2.yaw", "camera.shot.25-3.distance", "holder.catpope.size"]);
        let made = write_shot(&picked, "25-2", &run).unwrap();
        let fields: Vec<&str> = made.curves.keys().map(String::as_str).collect();
        assert_eq!(fields, ["camera.shot.25-2.yaw", "camera.shot.25-3.distance", "holder.catpope.size"], "the old key on 25-2 went with its camera");
        assert_eq!(json(&made.curves["camera.shot.25-2.yaw"]), json(&run.curves["camera.shot.25-2.yaw"]));
        for field in ["camera.shot.25-3.distance", "holder.catpope.size"] {
            assert_eq!(json(&made.curves[field]), json(&picked.curves[field]), "{field}");
        }
    }

    #[test]
    fn a_shot_the_picked_version_or_the_run_lacks_is_refused() {
        let picked = blocked(20.0);
        assert!(write_shot(&picked, "25-9", &blocked(75.0)).unwrap_err().contains("run all shots"));
        let mut run = blocked(75.0);
        run.camera.as_mut().unwrap().shots.retain(|s| s.id != "25-2");
        assert!(write_shot(&picked, "25-2", &run).unwrap_err().contains("wrote no shot 25-2"));
        assert!(write_shot(&SceneDocument::new("x", "X", Vec::new()), "25-2", &run).is_err(), "no camera, no shot");
    }
}
