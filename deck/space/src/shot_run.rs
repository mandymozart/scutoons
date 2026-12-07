//! A run for one shot of a blocked scene (#1182, MASTERS.md rule 11): a scene made from a script is made of parts, its
//! shots, and a run can be for one of them. It writes only that shot's stretch – its camera (`camera.shot`, by id) and
//! the moves that end on it – and takes everything else from the picked version: the other shots and their moves, the
//! holders with their fillers (the figures, by character), the stage, the curves. The names stay as they were, by
//! construction: a shot is replaced in its place under its own id, so a pick, a key or a camera word
//! (`scene:<id> > shot:<id>`) that names a shot of the picked version still names it in the new one.
use crate::scene_camera::MoveDef;
use crate::scene_document::SceneDocument;

/// The new version of a run for `shot`: `picked` with `shot` and the moves ending on it as `run` wrote them. Refused when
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
    camera.moves.retain(|m| m.to != shot);
    camera.moves.splice(at..at, moves);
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
    fn a_shot_the_picked_version_or_the_run_lacks_is_refused() {
        let picked = blocked(20.0);
        assert!(write_shot(&picked, "25-9", &blocked(75.0)).unwrap_err().contains("run all shots"));
        let mut run = blocked(75.0);
        run.camera.as_mut().unwrap().shots.retain(|s| s.id != "25-2");
        assert!(write_shot(&picked, "25-2", &run).unwrap_err().contains("wrote no shot 25-2"));
        assert!(write_shot(&SceneDocument::new("x", "X", Vec::new()), "25-2", &run).is_err(), "no camera, no shot");
    }
}
