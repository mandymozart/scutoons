//! Story's way into the picked shot (#1192): read from the shown scene's row by the core (way_in.rs) for the shot
//! Inspector, and its edits written into the row's camera. A scene that follows a base shows it and takes no edit here.
use super::Stage;
use crate::scene_camera::{MoveKind, SceneCamera};
use deck_ui::story_editor::{Story, WayIn, WayInChange, WayInEdit};
use serde_json::Value;

impl Stage {
    /// Writes the way-in edits Story asks for, then reads the picked shot's way in for its Inspector.
    pub fn sync_way_in(&mut self, story: &mut Story) {
        for edit in story.take_way_in_edits() {
            let row = written(story.scene_draft(&edit.scene), &edit);
            if row.is_ok() {
                self.rebuild.insert(edit.scene.clone());
            }
            story.finish_way_in_edit(&edit.scene, row);
        }
        let read = story.way_in_wanted().and_then(|(scene, camera)| {
            let row = story.scene_draft(&scene)?;
            read(row, scene, camera)
        });
        story.receive_way_in(read);
    }
}

fn camera_of(row: &Value) -> Option<SceneCamera> {
    serde_json::from_value(row.get("camera")?.clone()).ok()
}

/// the way into `camera` as the row's own camera has it; none when the row has no such shot
fn read(row: &Value, scene: String, camera: String) -> Option<WayIn> {
    let own = camera_of(row)?;
    own.shot(&camera)?;
    let way = own.way_in(&camera);
    let kind = way.map_or(MoveKind::Cut, |m| m.spec.kind);
    Some(WayIn {
        kinds: MoveKind::WAYS_IN.iter().map(|k| k.word()).collect(),
        on: MoveKind::WAYS_IN.iter().position(|k| *k == kind).unwrap_or(0),
        length: way.map(|m| {
            let v = m.spec.length.value();
            let unit = match m.spec.length.unit() {
                "beats" if v == 1.0 => "beat",
                "bars" if v == 1.0 => "bar",
                unit => unit,
            };
            format!("{} {unit}", (v * 100.0).round() / 100.0)
        }),
        editable: row.get("based").is_none_or(Value::is_null),
        scene,
        camera,
    })
}

/// the row with the edit written into its camera, or why the core refused it
fn written(row: Option<&Value>, edit: &WayInEdit) -> Result<Value, String> {
    let mut row = row.ok_or_else(|| format!("scene:{} is still loading", edit.scene))?.clone();
    if !row.get("based").is_none_or(Value::is_null) {
        return Err(format!("scene:{} follows a base: its camera is set in the Scene workspace", edit.scene));
    }
    let mut camera = camera_of(&row).ok_or_else(|| format!("scene:{} has no camera", edit.scene))?;
    match edit.change {
        WayInChange::Kind(at) => {
            let kind = *MoveKind::WAYS_IN.get(at).ok_or("No such way in")?;
            camera.set_way_in(&edit.camera, kind)?;
        }
        WayInChange::Length(longer) => camera.step_way_in(&edit.camera, longer)?,
    }
    // what the core says of the way in's own move refuses it (a fly-through without a track); the rest is the scene's
    if let Some(who) = camera.moves.iter().find(|m| m.to == edit.camera).map(|m| format!("move {}:", m.id)) {
        let mut problems = Vec::new();
        camera.problems_on_clock(crate::rig::address::AimHere::default(), 4, 120.0, &mut problems);
        if let Some(problem) = problems.into_iter().find(|p| p.starts_with(&who) && !p.contains("follow")) {
            return Err(problem);
        }
    }
    row["camera"] = serde_json::to_value(&camera).map_err(|why| why.to_string())?;
    Ok(row)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn row(based: bool) -> Value {
        let shot = |id: &str, yaw: f32| json!({ "id": id, "target": [0.0, 1.0, 0.0], "yaw": yaw, "pitch": 5.0, "distance": 4.0 });
        let mut row = json!({ "id": "fixture-main", "camera": { "shot": [shot("wide", 0.0), shot("close", 40.0)] } });
        if based {
            row["based"] = json!({ "on": "base" });
        }
        row
    }

    fn edit(change: WayInChange) -> WayInEdit {
        WayInEdit { scene: "fixture-main".into(), camera: "close".into(), change }
    }

    #[test]
    fn a_shot_reads_as_a_cut_and_takes_a_glide_and_a_longer_length() {
        let cut = read(&row(false), "fixture-main".into(), "close".into()).unwrap();
        assert_eq!((cut.kinds[cut.on], cut.length.as_deref(), cut.editable), ("cut", None, true));
        let glide = MoveKind::WAYS_IN.iter().position(|k| *k == MoveKind::Glide).unwrap();
        let written_row = written(Some(&row(false)), &edit(WayInChange::Kind(glide))).unwrap();
        assert_eq!(written_row["camera"]["move"][0]["to"], "close");
        assert_eq!(written_row["camera"]["move"][0]["kind"], "glide");
        let longer = written(Some(&written_row), &edit(WayInChange::Length(true))).unwrap();
        let shown = read(&longer, "fixture-main".into(), "close".into()).unwrap();
        assert_eq!((shown.kinds[shown.on], shown.length.as_deref()), ("glide", Some("3 bars")));
        assert!(read(&row(false), "fixture-main".into(), "nowhere".into()).is_none());
    }

    #[test]
    fn a_scene_that_follows_a_base_shows_its_way_in_and_takes_no_edit() {
        assert!(!read(&row(true), "fixture-main".into(), "close".into()).unwrap().editable);
        assert!(written(Some(&row(true)), &edit(WayInChange::Kind(1))).unwrap_err().contains("follows a base"));
        assert!(written(Some(&row(false)), &edit(WayInChange::Length(true))).unwrap_err().contains("cut"));
    }
}
