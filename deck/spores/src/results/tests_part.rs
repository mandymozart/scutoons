// #1182 unit 1: a run for one part (MASTERS.md rule 11). A run for one shot of a blocked scene writes only that shot and
// takes the rest from the picked version; the names hold from run to run; a file always runs whole.
use std::collections::HashMap;

use deck_space::scene_camera::{Lens, MoveDef, MoveKind, MoveSpec, SceneCamera, ShotDef};
use deck_space::scene_document::SceneDocument;
use deck_space::shot_run::write_shot;
use protocol::spore_network as sp;
use protocol::spore_network::Point;

use super::pick::PickSpore;
use super::*;

const SHOTS: [&str; 5] = ["25-1", "25-2", "25-3", "25-4", "25-5"];

fn spec() -> RunSpec {
    RunSpec { canvas: "generator:blocking".into(), version: 1, from: 1, producer: "block".into(), near: Point { x: 4.0, y: 6.0 } }
}

/// a blocked scene of five shots, a move onto each; `yaw` tells one run's camera from another's
fn blocked(yaw: f32) -> SceneDocument {
    let mut doc = SceneDocument::new("blocking-25", "Nave", vec!["catpope".into()]);
    doc.recast(&["character:catpope".into(), "character:plf".into()]);
    doc.camera = Some(SceneCamera {
        shots: SHOTS
            .iter()
            .map(|id| ShotDef { id: (*id).into(), label: Default::default(), target: [0.0, 1.0, 0.0], yaw, pitch: 8.0, distance: 3.0, lens: Lens::default(), aim: Some("character:catpope".into()), focus_on: None, phones: None })
            .collect(),
        moves: SHOTS.iter().map(|id| MoveDef { id: format!("onto-{id}"), to: (*id).into(), spec: MoveSpec::of(MoveKind::Glide), then: None }).collect(),
        ..SceneCamera::default()
    });
    doc
}

/// the durable work store a driver writes into, by the artifact's `work`
#[derive(Default)]
struct Works(HashMap<String, SceneDocument>);

impl Works {
    fn put(&mut self, name: &str, doc: SceneDocument) -> Take {
        let work = format!("private/{name}.json");
        self.0.insert(work.clone(), doc);
        Take::Passed(Artifact { work, preview: None })
    }

    fn of(&self, results: &Results, id: ItemId) -> &SceneDocument {
        &self.0[&results.item(id).unwrap().take.artifact().unwrap().work]
    }
}

/// a driver that can write one part: given the shot, it blocks only that one and merges it over the version the run
/// takes the rest from (`write_shot`)
fn run_part(results: &mut Results, works: &mut Works, shot: &str, made: SceneDocument, name: &str) -> Finish {
    let ticket = results.restart_for(Some(spec()), Some(shot.into())).started.expect("a run for one shot starts");
    let rest = results.rest().unwrap();
    let merged = write_shot(works.of(results, rest), shot, &made).unwrap();
    let take = works.put(name, merged);
    results.finish(&ticket, vec![take], &PickSpore::default())
}

fn json<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_string(value).unwrap()
}

fn shot_json(doc: &SceneDocument, id: &str) -> String {
    json(doc.camera.as_ref().unwrap().shot(id).unwrap())
}

#[test]
fn a_run_for_shot_two_of_five_is_a_version_that_keeps_the_other_four_from_the_picked_one() {
    let mut results = Results::new("story:chapter:catpope:3/story-25/blocking");
    let mut works = Works::default();
    let ticket = results.restart(Some(spec())).started.unwrap();
    let whole = works.put("blocking-1", blocked(20.0));
    assert!(matches!(results.finish(&ticket, vec![whole], &PickSpore::default()), Finish::Finished { .. }));
    let first = ItemId { run: 1, take: None };
    assert_eq!(results.picked().map(|item| item.id), Some(first));
    assert_eq!(results.item(first).unwrap().part, None, "a whole run writes no part");

    assert!(matches!(run_part(&mut results, &mut works, "25-2", blocked(75.0), "blocking-2"), Finish::Finished { .. }));
    let second = ItemId { run: 2, take: None };
    assert_eq!(results.items().len(), 2, "a run never overwrites: it is a version");
    assert_eq!(results.picked().map(|item| item.id), Some(second), "the pick points at the new version");
    assert_eq!(results.item(second).unwrap().part, Some(Part { shot: "25-2".into(), rest: first }));

    let (was, is) = (works.of(&results, first), works.of(&results, second));
    for id in ["25-1", "25-3", "25-4", "25-5"] {
        assert_eq!(shot_json(is, id), shot_json(was, id), "shot {id} byte for byte the picked version's");
        let onto = format!("onto-{id}");
        let moves = |d: &SceneDocument| json(d.camera.as_ref().unwrap().find_move(&onto).unwrap());
        assert_eq!(moves(is), moves(was), "and its move");
    }
    assert_ne!(shot_json(is, "25-2"), shot_json(was, "25-2"), "shot 2 is the run's");
    assert_eq!(is.cast(), was.cast(), "the figures keep their names, by character");
    let cameras = |d: &SceneDocument| d.camera.as_ref().unwrap().shots.iter().map(|s| s.id.clone()).collect::<Vec<_>>();
    assert_eq!(cameras(is), cameras(was), "the cameras keep their names, by shot");
    // the stored document round-trips the part
    let stored: Results = serde_json::from_str(&serde_json::to_string(&results).unwrap()).unwrap();
    assert_eq!(stored, results);
}

#[test]
fn the_names_hold_so_a_pick_or_key_on_shot_three_still_resolves_after_runs_for_shot_two() {
    let mut results = Results::new("story:chapter:catpope:3/story-25/blocking");
    let mut works = Works::default();
    let ticket = results.restart(Some(spec())).started.unwrap();
    let whole = works.put("blocking-1", blocked(20.0));
    results.finish(&ticket, vec![whole], &PickSpore::default());
    let first = ItemId { run: 1, take: None };
    // what is based on shot 3 of the picked version: its camera word and its key
    let key = shot_json(works.of(&results, first), "25-3");
    let Some(Ok(deck_space::rig::address::CameraWord::Shot(word))) = deck_space::rig::address::CameraWord::parse("shot:25-3") else {
        panic!("a camera word")
    };
    run_part(&mut results, &mut works, "25-2", blocked(75.0), "blocking-2");
    run_part(&mut results, &mut works, "25-2", blocked(40.0), "blocking-3");
    let third = results.picked().unwrap().id;
    assert_eq!(third, ItemId { run: 3, take: None });
    assert_eq!(results.item(third).unwrap().part.as_ref().unwrap().rest, ItemId { run: 2, take: None }, "each takes the rest from the one picked");
    assert_eq!(shot_json(works.of(&results, third), &word), key, "shot 3 still resolves, unchanged");
}

#[test]
fn a_run_for_one_part_with_nothing_picked_is_refused_and_still_supersedes_the_running_one() {
    let mut results = Results::new("story:chapter:catpope:3/story-25/blocking");
    let running = results.restart(Some(spec())).started.unwrap();
    let refused = results.restart_for(Some(spec()), Some("25-2".into()));
    assert_eq!(refused.started, None, "no version to take the other shots from");
    assert_eq!(refused.cancelled, Some(running));
    assert!(results.running().is_none());
    // a failed version is no rest either
    let ticket = results.restart(Some(spec())).started.unwrap();
    results.finish(&ticket, vec![Take::Failed("no driver".into())], &PickSpore::default());
    assert_eq!(results.rest(), None);
    assert_eq!(results.restart_for(Some(spec()), Some("25-2".into())).started, None);
}

/// a story scene of five shots with a video slot on the shipped Render canvas, based on the blocking
fn render_slot() -> serde_json::Value {
    serde_json::json!({
        "scenes": [
            { "id": "story-25", "canon": "blocking",
              "representations": [
                  { "kind": "scene", "id": "blocking", "ref": "scene:blocking-25" },
                  { "kind": "video", "id": "render", "ref": "generator:render",
                    "based": { "on": "blocking", "seen": 1 } }
              ],
              "shots": SHOTS.iter().map(|id| serde_json::json!({ "id": id })).collect::<Vec<_>>() }
        ]
    })
}

#[test]
fn a_file_output_refuses_a_run_for_one_shot_with_a_clear_problem_and_runs_whole() {
    let chapter = "chapter:catpope:3";
    let by_hand = sp::End { spore: "by-hand".into(), port: "events".into() };
    let mut doc = render_slot();
    let before = doc.clone();
    let problem = story::part_problem(&doc, chapter, "story-25", "render", "25-2").unwrap().unwrap();
    assert!(problem.contains("video is a file") && problem.contains("always made whole"), "{problem}");
    let near = Point { x: 0.0, y: 0.0 };
    let refused = story::run_for(&mut doc, chapter, "story-25", "render", &by_hand, near.clone(), Some("25-2"));
    assert_eq!(refused, Err(problem));
    assert_eq!(doc, before, "a refused run for one shot changes nothing");
    // for all shots in order it runs, as every run does
    assert_eq!(story::run_for(&mut doc, chapter, "story-25", "render", &by_hand, near, None), Ok(true));
    let results = story::results(&doc, chapter, "story-25", "render").unwrap().unwrap();
    assert_eq!(results.items().len(), 1);
    assert_eq!(results.items()[0].part, None);
    assert!(story::part_problem(&doc, chapter, "story-9", "render", "25-2").is_err(), "no slot, no canvas");
}
