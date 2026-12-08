// #1186 unit 1: the driver's seam. An outside driver reads a slot's canvas and what a run would get, writes own values,
// runs by hand for one shot or all with its result as a new version, picks, takes a master as an instance – through the
// same rules the editor runs.
use protocol::spore_network as sp;
use serde_json::{json, Value};

use super::story::{self, driver};
use super::{Artifact, Take};
use crate::authoring::{self, edit::Command, CanvasDoc, LIBRARY};
use crate::builtin;

const CHAPTER: &str = "chapter:catpope:3";
const MASTER: &str = "generator:script-to-scene";

fn chapter() -> Value {
    json!({
        "scenes": [
            { "id": "story-25", "canon": "blocking",
              "representations": [
                  { "kind": "script", "id": "script", "ref": "script:catpope:3" },
                  { "kind": "scene", "id": "blocking", "ref": "scene:blocking-25", "based": { "on": "script", "seen": 1 } },
                  { "kind": "video", "id": "render", "ref": "generator:render", "based": { "on": "blocking", "seen": 1 } }
              ],
              "shots": [
                  { "id": "25-1", "action": { "en": "PLF walks in" } },
                  { "id": "25-2", "action": { "en": "The cat looks up" } }
              ] }
        ]
    })
}

/// a Library master whose output is a blocked scene (made of parts, the shots), with a prompt `{action}. {extra}` and
/// `{extra}` declared its own
fn master(doc: &Value) -> CanvasDoc {
    let mut master = authoring::resolve(doc, builtin::RENDER, None, "output").unwrap();
    master.id = MASTER.into();
    master.name = "Script to scene".into();
    master.home = LIBRARY.into();
    for spore in &mut master.spores {
        for item in spore.interface.iter_mut().flat_map(|i| i.items.iter_mut()) {
            if item.kinds == Some(vec![sp::CarriedKind::Video]) {
                item.kinds = Some(vec![sp::CarriedKind::Scene]);
            }
        }
    }
    let candidate = builtin::candidates().into_iter().find(|c| c.id == builtin::PROMPT).unwrap();
    master.spores.push(builtin::candidate_spore(&candidate, "prompt", MASTER));
    let check = story::project(doc, CHAPTER, "story-25", "render", "render").unwrap();
    assert!(master.edit(LIBRARY, &check, &Command::Declare { name: "extra".into(), declared: true }).unwrap());
    assert!(master.edit(LIBRARY, &check, &Command::SetText { spore: "prompt".into(), text: "{action}. {extra}".into() }).unwrap());
    master
}

fn ask(doc: &mut Value, request: Value) -> Result<Value, String> {
    driver::request(doc, CHAPTER, serde_json::from_value(request).unwrap())
}

fn passed(work: &str) -> Take {
    Take::Passed(Artifact { work: work.into(), preview: None })
}

/// the blocking slot an instance of the master, `{extra}` set for both shots
fn ready() -> Value {
    let mut doc = chapter();
    let m = master(&doc);
    assert!(driver::take_master(&mut doc, "story-25", "blocking", &m).unwrap());
    assert!(story::set_own(&mut doc, "story-25", "blocking", "extra", None, "wide").unwrap());
    doc
}

#[test]
fn a_master_taken_as_an_instance_reads_back_with_its_prompts_per_shot() {
    let mut doc = chapter();
    let m = master(&doc);
    let taken = ask(&mut doc, json!({ "op": "take_master", "scene": "story-25", "representation": "blocking", "master": m })).unwrap();
    assert_eq!(taken["changed"], true);
    assert_eq!(taken["canvas"], MASTER);
    let doc = taken["doc"].clone();
    let mut read = doc.clone();
    let view = ask(&mut read, json!({ "op": "view", "scene": "story-25", "representation": "blocking" })).unwrap();
    assert_eq!(view["canvas"], MASTER);
    assert_eq!(view["use"], "instance");
    assert_eq!(view["label"], "Instance of Script to scene");
    assert_eq!(view["output"], "scene");
    assert_eq!(view["declared"], json!(["extra"]));
    assert_eq!(view["shots"], json!(["25-1", "25-2"]));
    assert_eq!(view["problems"].as_array().unwrap().len(), 2, "{{extra}} has no value yet, for each shot");
    assert_eq!(view["problems"][0]["code"], "missing-value");
    assert_eq!(view["document"]["id"], MASTER);
    assert_eq!(read, doc, "a read changes nothing");
    let slots = ask(&mut read, json!({ "op": "slots" })).unwrap();
    assert!(slots.as_array().unwrap().iter().any(|s| s["representation"] == "blocking" && s["canvas"] == MASTER));

    // a canvas whose home is a slot is no master; another version of a held master is refused (rule 3)
    let mut other = m.clone();
    other.version += 1;
    let mut again = doc.clone();
    assert!(driver::take_master(&mut again, "story-25", "blocking", &other).unwrap_err().contains("already: its instances stay"));
    other.home = "story:chapter:catpope:3/story-25/blocking".into();
    assert!(driver::take_master(&mut again, "story-25", "blocking", &other).unwrap_err().contains("no master"));
}

#[test]
fn a_missing_own_value_refuses_the_run_and_changes_nothing() {
    let mut doc = chapter();
    let m = master(&doc);
    driver::take_master(&mut doc, "story-25", "blocking", &m).unwrap();
    let inputs = driver::inputs(&doc, CHAPTER, "story-25", "blocking", None, None).unwrap();
    assert_eq!(inputs.refusals.len(), 2, "{:?}", inputs.refusals);
    assert!(inputs.refusals[0].contains("shot 25-1"), "{:?}", inputs.refusals);
    let before = doc.clone();
    let refused = ask(&mut doc, json!({ "op": "drive", "scene": "story-25", "representation": "blocking", "takes": [{ "passed": { "work": "scene:blocking-25@2", "preview": null } }] }));
    assert!(refused.is_err());
    assert_eq!(doc, before, "a refused run writes no version");
    // set, it reads the text per shot
    let set = ask(&mut doc, json!({ "op": "set_own", "scene": "story-25", "representation": "blocking", "name": "extra", "part": "25-2", "text": "close up" })).unwrap();
    assert_eq!(set["changed"], true);
    let inputs = driver::inputs(&doc, CHAPTER, "story-25", "blocking", None, None).unwrap();
    assert_eq!(inputs.refusals.len(), 1, "25-1 still has none");
    let cleared = ask(&mut doc, json!({ "op": "clear_own", "scene": "story-25", "representation": "blocking", "name": "extra" })).unwrap();
    assert_eq!(cleared["changed"], true);
    assert_eq!(doc, before);
}

#[test]
fn a_run_by_hand_writes_its_result_as_a_version_and_the_pick_follows() {
    let mut doc = ready();
    let inputs = driver::inputs(&doc, CHAPTER, "story-25", "blocking", None, None).unwrap();
    assert!(inputs.refusals.is_empty(), "{:?}", inputs.refusals);
    assert_eq!(inputs.producer.as_deref(), Some("render"));
    assert_eq!(inputs.prompts.iter().map(|p| p.text.as_str()).collect::<Vec<_>>(), ["PLF walks in. wide", "The cat looks up. wide"]);
    let driven = ask(&mut doc, json!({ "op": "drive", "scene": "story-25", "representation": "blocking", "takes": [{ "passed": { "work": "scene:blocking-25@2", "preview": null } }] })).unwrap();
    assert_eq!(driven["run"]["versions"], json!(["result.1"]));
    assert_eq!(driven["run"]["picked"], "result.1");
    assert!(driven["run"]["events"].as_array().unwrap().contains(&json!("canvas.succeeded")));
    let doc = driven["doc"].clone();
    let view = driver::view(&doc, CHAPTER, "story-25", "blocking").unwrap();
    assert_eq!(view.versions.len(), 1);
    assert_eq!(view.versions[0].made_by.canvas, MASTER);
    assert_eq!(view.picked.as_deref(), Some("result.1"));

    // one shot alone: a version for that shot, the rest from the picked one
    let mut doc = doc;
    let one = driver::inputs(&doc, CHAPTER, "story-25", "blocking", None, Some("25-2")).unwrap();
    assert!(one.refusals.is_empty(), "{:?}", one.refusals);
    assert_eq!(one.rest.as_deref(), Some("result.1"));
    assert_eq!(one.rest_result.as_ref().map(|a| a.work.as_str()), Some("scene:blocking-25@2"));
    assert_eq!(one.prompts.iter().map(|p| p.part.as_deref()).collect::<Vec<_>>(), [Some("25-2")]);
    let ran = driver::drive(&mut doc, CHAPTER, "story-25", "blocking", None, Some("25-2"), vec![passed("scene:blocking-25@3")]).unwrap();
    assert_eq!(ran.run, 2);
    let view = driver::view(&doc, CHAPTER, "story-25", "blocking").unwrap();
    assert_eq!(view.versions[1].part.as_ref().map(|p| p.shot.as_str()), Some("25-2"));

    // the pick by hand back to the first; a version the slot lacks or one without a result is refused
    assert!(driver::pick(&mut doc, CHAPTER, "story-25", "blocking", 1, None).unwrap());
    assert_eq!(driver::view(&doc, CHAPTER, "story-25", "blocking").unwrap().picked.as_deref(), Some("result.1"));
    assert!(driver::pick(&mut doc, CHAPTER, "story-25", "blocking", 9, None).is_err());
    driver::drive(&mut doc, CHAPTER, "story-25", "blocking", None, None, vec![Take::Failed("no light".into())]).unwrap();
    assert!(driver::pick(&mut doc, CHAPTER, "story-25", "blocking", 3, None).unwrap_err().contains("no result"));
}

#[test]
fn a_run_for_one_shot_on_a_file_output_refuses() {
    let mut doc = ready();
    let before = doc.clone();
    let inputs = driver::inputs(&doc, CHAPTER, "story-25", "render", None, Some("25-2")).unwrap();
    assert!(inputs.refusals.iter().any(|r| r.contains("video is a file")), "{:?}", inputs.refusals);
    let refused = driver::drive(&mut doc, CHAPTER, "story-25", "render", None, Some("25-2"), vec![passed("video:x.mp4")]).unwrap_err();
    assert!(refused.contains("always made whole"), "{refused}");
    assert_eq!(doc, before);
    // and a one-shot run with nothing picked yet on a scene output
    let first = driver::inputs(&doc, CHAPTER, "story-25", "blocking", None, Some("25-1")).unwrap();
    assert!(first.refusals.iter().any(|r| r.contains("Nothing is picked")), "{:?}", first.refusals);
}

#[test]
fn an_instance_refuses_a_weave_change_until_it_is_cloned() {
    let mut doc = ready();
    let cut = json!({ "op": "edit", "scene": "story-25", "representation": "blocking", "command": { "op": "remove", "ids": ["prompt"] } });
    assert_eq!(ask(&mut doc, cut.clone()).unwrap_err(), authoring::edit::CLONE_FIRST);
    let cloned = ask(&mut doc, json!({ "op": "clone", "scene": "story-25", "representation": "blocking" })).unwrap();
    let clone = cloned["canvas"].as_str().unwrap().to_string();
    assert_ne!(clone, MASTER);
    let view = driver::view(&doc, CHAPTER, "story-25", "blocking").unwrap();
    assert_eq!(view.holds, Some("home"));
    assert!(view.label.as_deref().unwrap_or_default().starts_with("clone of Script to scene"), "{:?}", view.label);
    let edited = ask(&mut doc, cut).unwrap();
    assert_eq!(edited["changed"], true);
    assert!(story::canvas_doc(&doc, MASTER).unwrap().unwrap().spores.iter().any(|s| s.id == "prompt"), "the master keeps its prompt");
}

/// the MCP's tests (#1186, tools/mcp/test/canvas.test.ts) drive the same chapter and master through the wasm core: the
/// fixture is this file's `chapter()` and `master()`. `SCUTOONS_WRITE_FIXTURE=1` rewrites it.
#[test]
fn the_mcp_fixture_is_this_chapter_and_master() {
    let doc = chapter();
    let fixture = json!({ "chapter": doc, "master": master(&doc) });
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/mcp/test/canvas-fixture.json");
    if std::env::var_os("SCUTOONS_WRITE_FIXTURE").is_some() {
        std::fs::write(&path, serde_json::to_string_pretty(&fixture).unwrap() + "\n").unwrap();
    }
    let stored: Value = serde_json::from_str(&std::fs::read_to_string(&path).expect("the fixture: SCUTOONS_WRITE_FIXTURE=1")).unwrap();
    assert_eq!(stored, fixture, "the fixture is stale: SCUTOONS_WRITE_FIXTURE=1 cargo test -p deck-spores the_mcp_fixture");
}

/// #1182: a run for one shot needs only that shot's own values (MASTERS.md rule 11); a whole run needs every shot's. The
/// editor's run and the driver's run by hand record the same canvas version – the stored document's.
#[test]
fn a_run_for_one_shot_needs_only_its_own_value_and_both_runs_record_the_canvas_version() {
    let mut doc = ready();
    let fire = sp::End { spore: driver::BY_HAND.0.into(), port: driver::BY_HAND.1.into() };
    let near = sp::Point { x: 2.0, y: 3.0 };
    let version = story::canvas_doc(&doc, MASTER).unwrap().unwrap().version;
    assert!(version > 1, "the master's edits bumped its version: {version}");

    // a whole run to pick from, by the editor's run (the stub's failed take) and by hand (a result)
    assert_eq!(story::run_for(&mut doc, CHAPTER, "story-25", "blocking", &fire, near.clone(), None), Ok(true));
    driver::drive(&mut doc, CHAPTER, "story-25", "blocking", None, None, vec![passed("scene:blocking-25@2")]).unwrap();
    let view = driver::view(&doc, CHAPTER, "story-25", "blocking").unwrap();
    assert_eq!(view.versions.len(), 2);
    assert!(view.versions.iter().all(|v| v.made_by.version == version), "{:?}", view.versions);
    assert_eq!(driver::inputs(&doc, CHAPTER, "story-25", "blocking", None, None).unwrap().version, version);

    // only shot 25-2 has its value now
    assert!(story::clear_own(&mut doc, "story-25", "blocking", "extra", None).unwrap());
    assert!(story::set_own(&mut doc, "story-25", "blocking", "extra", Some("25-2"), "close up").unwrap());

    // the driver sees which shots are ready
    let whole = driver::inputs(&doc, CHAPTER, "story-25", "blocking", None, None).unwrap();
    assert_eq!(whole.refusals.len(), 1, "{:?}", whole.refusals);
    assert!(whole.refusals[0].contains("shot 25-1"), "{:?}", whole.refusals);
    let ready: Vec<(&str, bool)> = whole.shots.iter().map(|s| (s.shot.as_str(), s.ready)).collect();
    assert_eq!(ready, [("25-1", false), ("25-2", true)]);
    assert_eq!(whole.shots[0].problems[0].code, "missing-value");
    assert!(whole.shots[1].problems.is_empty());
    let one = driver::inputs(&doc, CHAPTER, "story-25", "blocking", None, Some("25-2")).unwrap();
    assert!(one.refusals.is_empty(), "{:?}", one.refusals);
    assert_eq!(one.shots, whole.shots, "readiness is reported for every shot either way");
    let other = driver::inputs(&doc, CHAPTER, "story-25", "blocking", None, Some("25-1")).unwrap();
    assert_eq!(other.refusals.len(), 1, "{:?}", other.refusals);

    // the whole run refuses: no new version, by either path
    let before = doc.clone();
    assert!(driver::drive(&mut doc, CHAPTER, "story-25", "blocking", None, None, vec![passed("scene:blocking-25@3")]).is_err());
    assert_eq!(doc, before);
    assert_eq!(story::run_for(&mut doc, CHAPTER, "story-25", "blocking", &fire, near.clone(), None), Ok(true));
    assert_eq!(driver::view(&doc, CHAPTER, "story-25", "blocking").unwrap().versions.len(), 2, "the refused run wrote no version");
    // shot 25-1 alone refuses too
    assert_eq!(story::run_for(&mut doc, CHAPTER, "story-25", "blocking", &fire, near.clone(), Some("25-1")), Ok(true));
    assert_eq!(driver::view(&doc, CHAPTER, "story-25", "blocking").unwrap().versions.len(), 2);

    // a run for shot 25-2 runs, by the editor and by hand, each recording the canvas's version
    assert_eq!(story::run_for(&mut doc, CHAPTER, "story-25", "blocking", &fire, near, Some("25-2")), Ok(true));
    let ran = driver::drive(&mut doc, CHAPTER, "story-25", "blocking", None, Some("25-2"), vec![passed("scene:blocking-25@4")]).unwrap();
    assert_eq!(ran.run, 4);
    let view = driver::view(&doc, CHAPTER, "story-25", "blocking").unwrap();
    assert_eq!(view.versions.len(), 4);
    for made in &view.versions[2..] {
        assert_eq!(made.part.as_ref().map(|p| p.shot.as_str()), Some("25-2"));
        assert_eq!(made.made_by.version, version, "{made:?}");
    }
}
