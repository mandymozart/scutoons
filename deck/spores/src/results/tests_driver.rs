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
    // the master keeps the shipped Render's source wire: its scene inlet is a required input (#1178)
    let base = builtin::Base { label: "blocking".into(), address: "scene:blocking".into(), kind: "scene".into() };
    let mut master = authoring::resolve(doc, builtin::RENDER, Some(&base), "output").unwrap();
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
    let candidate = crate::registry::shipped().into_iter().find(|c| c.id == builtin::PROMPT).unwrap();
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

/// #1186 unit 2 (MASTERS.md rule 7, #1180): a weave change on an instance makes it a copy for the slot, the change on
/// the copy, the master untouched; a command that changes nothing makes no copy; an added spore
/// lies over the master and makes no copy.
#[test]
fn a_weave_change_on_an_instance_makes_it_a_copy() {
    let mut doc = ready();
    let before = doc.clone();
    let nothing = ask(&mut doc, json!({ "op": "edit", "scene": "story-25", "representation": "blocking", "command": { "op": "remove", "ids": ["no-such-spore"] } })).unwrap();
    assert_eq!(nothing["changed"], false);
    assert!(nothing.get("copy").is_none());
    assert_eq!(doc, before, "no copy for a change of nothing");
    let cut = json!({ "op": "edit", "scene": "story-25", "representation": "blocking", "command": { "op": "remove", "ids": ["prompt"] } });
    let edited = ask(&mut doc, cut).unwrap();
    assert_eq!(edited["changed"], true);
    let copy = edited["copy"].as_str().unwrap().to_string();
    assert_ne!(copy, MASTER);
    let view = driver::view(&doc, CHAPTER, "story-25", "blocking").unwrap();
    assert_eq!(view.canvas.as_deref(), Some(copy.as_str()));
    assert_eq!(view.holds, Some("home"));
    assert!(view.label.as_deref().unwrap_or_default().starts_with("copy of Script to scene"), "{:?}", view.label);
    assert!(!view.document.unwrap().spores.iter().any(|s| s.id == "prompt"), "the copy lost its prompt");
    assert!(story::canvas_doc(&doc, MASTER).unwrap().unwrap().spores.iter().any(|s| s.id == "prompt"), "the master keeps its prompt");

    let mut doc = ready();
    let candidate = crate::registry::shipped().into_iter().find(|c| c.id == builtin::PROMPT).unwrap();
    let spore = builtin::candidate_spore(&candidate, "prompt-2", MASTER);
    let add = json!({ "op": "edit", "scene": "story-25", "representation": "blocking", "command": { "op": "add", "spore": spore, "at": { "x": 1.0, "y": 1.0 }, "join": null } });
    let added = ask(&mut doc, add).unwrap();
    assert_eq!(added["changed"], true);
    assert!(added.get("copy").is_none(), "an addition makes no copy");
    assert_eq!(driver::view(&doc, CHAPTER, "story-25", "blocking").unwrap().holds, Some("instance"));
}

/// #1186 unit 2: an instance's overwrite (a prompt's text, a place) is read back with `view.overwrites` and taken back
/// by place or by spore; the master's version never moves.
#[test]
fn an_overwrite_reads_back_and_is_taken_back() {
    let mut doc = ready();
    let version = story::canvas_doc(&doc, MASTER).unwrap().unwrap().version;
    let set = ask(&mut doc, json!({ "op": "edit", "scene": "story-25", "representation": "blocking", "command": { "op": "set_text", "spore": "prompt", "text": "{action}, slowly. {extra}" } })).unwrap();
    assert_eq!(set["changed"], true);
    assert!(set.get("copy").is_none(), "an overwrite makes no copy");
    let view = driver::view(&doc, CHAPTER, "story-25", "blocking").unwrap();
    assert_eq!(view.holds, Some("instance"));
    assert_eq!(view.overwrites.len(), 1, "{:?}", view.overwrites);
    let o = &view.overwrites[0];
    assert_eq!(o.spore.as_deref(), Some("prompt"));
    assert_eq!(o.value, json!("{action}, slowly. {extra}"));
    assert_eq!(o.seen, Some(json!("{action}. {extra}")));
    assert_eq!(o.mark, None);
    assert_eq!(view.prompts[0].text, "PLF walks in, slowly. wide", "the overwrite is what the use reads");
    assert_eq!(story::canvas_doc(&doc, MASTER).unwrap().unwrap().version, version, "the master stays");
    let at = o.at.clone();
    let back = ask(&mut doc, json!({ "op": "take_back", "scene": "story-25", "representation": "blocking", "at": at })).unwrap();
    assert_eq!(back["changed"], true);
    assert!(driver::view(&doc, CHAPTER, "story-25", "blocking").unwrap().overwrites.is_empty());
    // by spore, and the take-back needs one of the two
    ask(&mut doc, json!({ "op": "edit", "scene": "story-25", "representation": "blocking", "command": { "op": "move", "at": [["prompt", { "x": 9.0, "y": 9.0 }]] } })).unwrap();
    assert_eq!(driver::view(&doc, CHAPTER, "story-25", "blocking").unwrap().overwrites.len(), 1);
    assert!(ask(&mut doc, json!({ "op": "take_back", "scene": "story-25", "representation": "blocking" })).is_err());
    let back = ask(&mut doc, json!({ "op": "take_back", "scene": "story-25", "representation": "blocking", "spore": "prompt" })).unwrap();
    assert_eq!(back["changed"], true);
    assert!(driver::view(&doc, CHAPTER, "story-25", "blocking").unwrap().overwrites.is_empty());
}

/// #1186: an instance's added spores and wires are read back with `view.additions`, each with its mark, beside the
/// overwrites (the place of an added spore is none of them), and taken back by wire or by spore.
#[test]
fn additions_read_back_with_their_marks_and_are_taken_back() {
    let mut doc = ready();
    let slot = |op: &str, more: Value| {
        let mut request = json!({ "op": op, "scene": "story-25", "representation": "blocking" });
        request.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        request
    };
    let candidate = crate::registry::shipped().into_iter().find(|c| c.id == "event:hand").unwrap();
    for command in [
        json!({ "op": "add", "spore": builtin::candidate_spore(&candidate, "cue", MASTER), "at": { "x": 1.0, "y": 1.0 }, "join": null }),
        json!({ "op": "connect", "from": { "spore": "cue", "port": "events" }, "to": { "spore": "render", "port": "start" } }),
        json!({ "op": "set_text", "spore": "prompt", "text": "{action}, slowly. {extra}" }),
    ] {
        assert_eq!(ask(&mut doc, slot("edit", json!({ "command": command }))).unwrap()["changed"], true);
    }
    let view = driver::view(&doc, CHAPTER, "story-25", "blocking").unwrap();
    // the added spore's place comes first in the stored list: the overwrite still carries its own value
    assert_eq!(view.overwrites.len(), 1, "{:?}", view.overwrites);
    assert_eq!(view.overwrites[0].value, json!("{action}, slowly. {extra}"));
    let [spore, wire] = view.additions.as_slice() else { panic!("{:?}", view.additions) };
    assert_eq!((spore.spore.as_deref(), &spore.thread, spore.mark), (Some("cue"), &None, None));
    assert_eq!(spore.value["kind"], json!(builtin::candidate_spore(&candidate, "cue", MASTER).kind));
    assert_eq!((&wire.spore, &wire.value["to"]["spore"], wire.mark), (&None, &json!("render"), None));
    let thread = wire.thread.clone().unwrap();

    // the master takes the id `cue` and loses `render`
    let mut moved = doc.clone();
    let mut master = story::canvas_doc(&moved, MASTER).unwrap().unwrap();
    master.spores.push(builtin::candidate_spore(&candidate, "cue", MASTER));
    master.spores.retain(|s| s.id != "render");
    authoring::store(&mut moved, &master).unwrap();
    let marks: Vec<_> = driver::view(&moved, CHAPTER, "story-25", "blocking").unwrap().additions.iter().map(|a| a.mark).collect();
    assert_eq!(marks, [Some("clash"), Some("broken")]);

    assert!(ask(&mut doc, slot("take_back", json!({ "spore": "cue", "thread": thread }))).is_err(), "one of them");
    assert_eq!(ask(&mut doc, slot("take_back", json!({ "thread": thread }))).unwrap()["changed"], true);
    assert_eq!(driver::view(&doc, CHAPTER, "story-25", "blocking").unwrap().additions.len(), 1);
    assert_eq!(ask(&mut doc, slot("take_back", json!({ "spore": "cue" }))).unwrap()["changed"], true);
    let view = driver::view(&doc, CHAPTER, "story-25", "blocking").unwrap();
    assert!(view.additions.is_empty());
    assert_eq!(view.overwrites.len(), 1, "the overwrite stays");
}

/// #1186 unit 2: a Library master's weave changes at its home, its version bumped; a canvas at a slot's home and a
/// shipped one are refused.
#[test]
fn a_master_is_edited_at_its_library_home() {
    let doc = chapter();
    let m = master(&doc);
    let mut empty = json!({});
    let edited = ask(&mut empty, json!({ "op": "edit_master", "master": m, "command": { "op": "set_text", "spore": "prompt", "text": "{action}! {extra}" } })).unwrap();
    assert_eq!(edited["changed"], true);
    let after: CanvasDoc = serde_json::from_value(edited["doc"].clone()).unwrap();
    assert_eq!(after.version, m.version + 1);
    assert_eq!(after.home, LIBRARY);
    let cut = ask(&mut empty, json!({ "op": "edit_master", "master": after, "command": { "op": "remove", "ids": ["prompt"] } })).unwrap();
    assert!(!cut["doc"]["spores"].as_array().unwrap().iter().any(|s| s["id"] == "prompt"));
    let mut slot = m.clone();
    slot.home = "story:chapter:catpope:3/story-25/blocking".into();
    assert!(driver::edit_master(&mut slot, &Command::Remove { ids: vec!["prompt".into()] }).unwrap_err().contains("no master"));
    let mut shipped = authoring::resolve(&doc, builtin::RENDER, None, "output").unwrap();
    assert!(driver::edit_master(&mut shipped, &Command::Remove { ids: vec!["pick".into()] }).unwrap_err().contains("read only"));
}

/// #1186 unit 2: a master is added to and taken out of a bundle; a bundle that would hold a master twice – in itself or
/// beside another bundle of the universe – is refused, and so is a master that is none.
#[test]
fn a_bundle_takes_a_master_once() {
    let bundle = json!({ "id": "noir", "name": "Noir", "masters": ["generator:render"] });
    let other = json!({ "id": "day", "name": "Day", "masters": ["generator:other"] });
    let mut empty = json!({});
    let mut call = |master: &str, add: bool, bundle: &Value| {
        ask(&mut empty, json!({ "op": "bundle_master", "bundle": bundle, "master": master, "add": add, "others": [other], "masters": [MASTER, "generator:other"] }))
    };
    let added = call(MASTER, true, &bundle).unwrap();
    assert_eq!(added["doc"]["masters"], json!(["generator:render", MASTER]));
    assert!(call(MASTER, true, &added["doc"]).unwrap_err().contains("a bundle holds a master once"));
    assert!(call("generator:other", true, &bundle).unwrap_err().contains("a master is in one bundle"));
    assert!(call("generator:nothing", true, &bundle).unwrap_err().contains("is no master"));
    let removed = call(MASTER, false, &added["doc"]).unwrap();
    assert_eq!(removed["doc"], bundle);
    assert!(call(MASTER, false, &bundle).unwrap_err().contains("no master of"));
}

/// two shots, each with a move onto it; `yaw` tells one run from the other
fn blocked(yaw: f32) -> deck_space::scene_document::SceneDocument {
    use deck_space::scene_camera::{Lens, MoveDef, MoveKind, MoveSpec, SceneCamera, ShotDef};
    let mut doc = deck_space::scene_document::SceneDocument::new("blocking-25", "Nave", vec!["catpope".into()]);
    let shot = |id: &str| ShotDef { id: id.into(), label: Default::default(), target: [0.0, 1.0, 0.0], yaw, pitch: 8.0, distance: 3.0, lens: Lens::default(), aim: Some("character:catpope".into()), focus_on: None, phones: None };
    let glide = |id: &str| MoveDef { id: format!("onto-{id}"), to: id.into(), spec: MoveSpec::of(MoveKind::Glide), then: None };
    doc.camera = Some(SceneCamera { shots: vec![shot("25-1"), shot("25-2")], moves: vec![glide("25-1"), glide("25-2")], ..SceneCamera::default() });
    doc
}

/// #1186 unit 2: a run for shot 25-2 of the blocked scene merged into the picked version – shot 25-1 and its move byte
/// for byte the picked one's.
#[test]
fn a_one_shot_scene_merge_keeps_the_other_shots() {
    let (picked, run) = (blocked(20.0), blocked(75.0));
    let mut empty = json!({});
    let merged = ask(&mut empty, json!({ "op": "merge_shot", "picked": picked, "shot": "25-2", "run": run })).unwrap();
    let (was, is, ran) = (serde_json::to_value(&picked).unwrap(), &merged["doc"], serde_json::to_value(&run).unwrap());
    assert_eq!(is["camera"]["shot"][0].to_string(), was["camera"]["shot"][0].to_string());
    assert_eq!(is["camera"]["move"][0].to_string(), was["camera"]["move"][0].to_string());
    assert_eq!(is["camera"]["shot"][1], ran["camera"]["shot"][1]);
    assert!(ask(&mut empty, json!({ "op": "merge_shot", "picked": picked, "shot": "25-9", "run": run })).unwrap_err().contains("run all shots"));
}



#[test]
fn a_fanned_out_event_reads_as_more_than_the_driver_can_run() {
    let mut doc = chapter();
    let id = story::clone_for_slot(&mut doc, CHAPTER, "story-25", "render").unwrap().unwrap();
    let candidate = crate::registry::shipped().into_iter().find(|c| c.id == "render").unwrap();
    assert!(story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &Command::Add {
        spore: Box::new(builtin::candidate_spore(&candidate, "render-two", &id)),
        at: sp::Point { x: 20.0, y: 0.0 },
        join: None,
    }).unwrap());
    for (from, to) in [
        (sp::End { spore: builtin::SOURCE.into(), port: "out".into() }, sp::End { spore: "render-two".into(), port: "scene".into() }),
        (sp::End { spore: "by-hand".into(), port: "events".into() }, sp::End { spore: "render-two".into(), port: "start".into() }),
    ] {
        assert!(story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &Command::Connect { from, to }).unwrap());
    }

    let inputs = driver::inputs(&doc, CHAPTER, "story-25", "render", None, None).unwrap();
    assert_eq!(inputs.producer, None, "one field cannot name the fan-out");
    assert_eq!(inputs.refusals.len(), 1, "{:?}", inputs.refusals);
    assert!(inputs.refusals[0].contains("starts more than one producer"), "{:?}", inputs.refusals);
    assert!(!inputs.refusals.iter().any(|r| r.contains("starts nothing")), "{:?}", inputs.refusals);
    assert!(driver::drive(&mut doc, CHAPTER, "story-25", "render", None, None, vec![passed("video:cat/run.mp4")])
        .unwrap_err().contains("starts more than one producer"));
}

/// the MCP's tests (#1186, tools/mcp/test/canvas.test.ts) drive the same chapter and master through the wasm core: the
/// fixture is this file's `chapter()`, `master()` and two runs of the blocked scene (`blocked`). `SCUTOONS_WRITE_FIXTURE=1` rewrites it.
#[test]
fn the_mcp_fixture_is_this_chapter_and_master() {
    let doc = chapter();
    let fixture = json!({ "chapter": doc, "master": master(&doc), "scenes": { "picked": blocked(20.0), "run": blocked(75.0) } });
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
