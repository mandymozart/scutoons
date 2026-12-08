//! A run for one shot of a blocked scene (#1182, MASTERS.md rule 11): a scene made from a script is made of parts, its
//! shots, and a run can be for one of them. It writes only that shot's stretch – its camera (`camera.shot`, by id), the
//! moves that end on it and the keys on their fields – and takes everything else from the picked version: the other shots
//! and their moves, the holders with their fillers (the figures, by character) and keys, the stage. The names stay, by
//! construction: a shot is replaced in its place under its own id, so a pick, a key or a camera word
//! (`scene:<id> > shot:<id>`) that names a shot of the picked version still names it in the new one.
use crate::scene_camera::MoveDef;
use crate::scene_document::SceneDocument;
use crate::scene_keys::{entity, path};

/// The new version of a run for `shot`: `picked` with `shot`, the moves ending on it and their keys as `run` wrote them. Refused when
/// the picked version has no such shot (run all shots then), when the run wrote none, or when one of its moves for the
/// shot takes the name of a move the picked version keeps for another shot.
pub fn write_shot(picked: &SceneDocument, shot: &str, run: &SceneDocument) -> Result<SceneDocument, String> {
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
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rig::address::CameraWord;
    use crate::scene_camera::{Lens, MoveKind, MoveSpec, SceneCamera, ShotDef};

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

    fn json<T: serde::Serialize>(value: &T) -> String {
        serde_json::to_string(value).unwrap()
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
        let keyed = |yaw: f32, fields: &[&str]| {
            let mut doc = blocked(yaw);
            for field in fields {
                let curve = serde_json::json!({ "time": "seconds", "next": 1, "key": [{ "id": 0, "time": 0.0, "value": yaw, "mode": "linear" }] });
                doc.curves.insert((*field).into(), serde_json::from_value(curve).unwrap());
            }
            doc
        };
        let picked = keyed(20.0, &["camera.shot.25-2.distance", "camera.shot.25-3.distance", "holder.catpope.size"]);
        let run = keyed(75.0, &["camera.shot.25-2.yaw", "camera.shot.25-3.distance", "holder.catpope.size"]);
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
