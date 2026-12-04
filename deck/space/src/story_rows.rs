//! The migrated story rows read back with the scene documents and the takes, which live here (the story types are deck-story's).
use crate::story::{Representation, StoryChapter};
use serde_json::Value;
use std::collections::HashMap;

/// The rows the migration 2026-12-03-story-scenes wrote, read back by the core: every chapter version reads as story
/// scenes without a problem and its webtoon scenes are its old groups, field for field and in order; every blocking
/// row reads as a scene and passes its check; a webtoon scene's base is a blocking the chapter lists, `seen` its
/// version; each take's keys look the way take.rs reads the recorded rotation. The export (not in git, it is production
/// content) is JSON lines `{ id, kind, key, json, before }` (`before`: a chapter's groups before the run; a legacy
/// storyboard row as it was): `SCUTOONS_STORY_ROWS=<file> cargo test -p deck-space migrated_story_rows -- --ignored`
#[test]
#[ignore = "needs an export of a migrated database"]
fn migrated_story_rows_read_back() {
    use crate::scene_document::SceneDocument;
    let path = std::env::var("SCUTOONS_STORY_ROWS").expect("SCUTOONS_STORY_ROWS names the export");
    let rows: Vec<Value> = std::fs::read_to_string(&path).unwrap().lines().filter(|l| !l.trim().is_empty()).map(|l| serde_json::from_str(l).unwrap()).collect();
    let mut scenes: HashMap<String, SceneDocument> = HashMap::new();
    let mut boards = Vec::new();
    for r in rows.iter().filter(|r| r["kind"] != "chapter") {
        if r["kind"] == "storyboard" {
            boards.push(r["json"].clone());
            continue;
        }
        let d = SceneDocument::from_value(r["json"].clone()).unwrap_or_else(|e| panic!("{}: {e:#}", r["key"]));
        assert_eq!(d.check(), Vec::<String>::new(), "{}", r["key"]);
        scenes.insert(format!("scene:{}", d.id), d);
    }
    let (mut versions, mut groups, mut slices, mut story) = (0, 0, 0, 0);
    for r in rows.iter().filter(|r| r["kind"] == "chapter") {
        let who = format!("{} v{}", r["key"], r["id"]);
        let Ok(chapter) = StoryChapter::read(&r["json"]) else { panic!("{who}: not story scenes") };
        assert_eq!(chapter.problems(), Vec::<String>::new(), "{who}");
        let mut webtoon = Vec::new();
        for s in &chapter.scenes {
            for rep in &s.representations {
                let Representation::Webtoon { id, based, group, .. } = rep else { continue };
                let mut g = group.clone();
                g.insert("id".into(), Value::String(id.clone()));
                webtoon.push(Value::Object(g));
                if let Some(b) = based {
                    let Some(Representation::Scene { reference, .. }) = s.representations.iter().find(|x| x.id() == b.on) else { panic!("{who}: {id} is based on no scene") };
                    let row = scenes.get(reference).unwrap_or_else(|| panic!("{who}: no row {reference}"));
                    assert_eq!(b.seen, row.version, "{who}: {id} saw another version of {reference}");
                }
            }
        }
        assert_eq!(Value::Array(webtoon.clone()), r["before"], "{who}: the webtoon scenes are not the old groups");
        versions += 1;
        story += chapter.scenes.len();
        groups += webtoon.len();
        slices += webtoon.iter().map(|g| g["slices"].as_array().map_or(0, Vec::len)).sum::<usize>();
    }
    #[cfg(feature = "being")]
    let takes = {
        let samples: HashMap<String, &Value> = boards
            .iter()
            .flat_map(|b| b["scenes"].as_array().into_iter().flatten())
            .flat_map(|s| s["groups"].as_array().into_iter().flatten())
            .flat_map(|g| g["shots"].as_array().into_iter().flatten())
            .flat_map(|shot| shot["takes"]["takes"].as_array().into_iter().flatten().map(move |t| (format!("{}-{}", shot["id"].as_str().unwrap(), t["id"].as_str().unwrap()), &t["samples"])))
            .collect();
        let mut n = 0;
        for m in scenes.values().flat_map(|d| d.camera.iter().flat_map(|c| &c.moves)).filter(|m| m.spec.take.is_some()) {
            let first = &samples[&m.id][0];
            let q: Vec<f32> = first["quaternion"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap() as f32).collect();
            let (yaw, pitch) = crate::space::dop::take::angles(glam::Quat::from_xyzw(q[0], q[1], q[2], q[3]).normalize());
            let key = m.spec.take.as_ref().unwrap().keys[0];
            assert!((key.yaw - yaw.to_degrees()).abs() < 0.01 && (key.pitch - pitch.to_degrees()).abs() < 0.01, "{}: {key:?} against {yaw} {pitch}", m.id);
            n += 1;
        }
        n
    };
    #[cfg(not(feature = "being"))]
    let takes = 0;
    println!("{versions} chapter versions, {groups} groups as {story} story scenes, {slices} slices unchanged; {} blocking rows; {takes} takes", scenes.len());
    assert!(versions > 0);
}
