// #1197 unit 1: the loop warning of the three moments (wiring, picking a canvas, switching a listener on), found by
// walking who listens to whom, with no spore run.
use protocol::spore_network::{self as sp, End, Point};
use serde_json::{json, Value};

use super::story::{self, loops};
use crate::authoring::{self, edit::Command, LIBRARY};
use crate::builtin;

const CHAPTER: &str = "chapter:catpope:3";
const MASTER: &str = "generator:looped";

fn end(spore: &str, port: &str) -> End {
    End { spore: spore.into(), port: port.into() }
}

/// two films that each have a canvas of their own, wired to nothing yet
fn two_films() -> (Value, String, String) {
    let mut doc = json!({
        "scenes": [
            { "id": "story-25", "representations": [
                { "kind": "scene", "id": "blocking", "ref": "scene:blocking" },
                { "kind": "video", "id": "render", "ref": "generator:render", "based": { "on": "blocking", "seen": 6 } }
            ] },
            { "id": "story-26", "representations": [
                { "kind": "scene", "id": "blocking-26", "ref": "scene:blocking-26" },
                { "kind": "video", "id": "render", "ref": "generator:render", "based": { "on": "blocking-26", "seen": 2 } }
            ] }
        ]
    });
    let first = story::clone_for_slot(&mut doc, CHAPTER, "story-25", "render").unwrap().unwrap();
    let second = story::clone_for_slot(&mut doc, CHAPTER, "story-26", "render").unwrap().unwrap();
    (doc, first, second)
}

/// the command that adds a listener of `other`'s failed runs to the canvas `canvas`
fn listen(other: &str, spore: &str, canvas: &str) -> Command {
    let candidate = builtin::address_candidate(&story::listen_address(CHAPTER, other, "render", "canvas.failed"), "failed");
    Command::Add { spore: Box::new(builtin::candidate_spore(&candidate, spore, canvas)), at: Point { x: 10.0, y: 0.0 }, join: None }
}

fn to_start(spore: &str) -> Command {
    Command::Connect { from: end(spore, "events"), to: end("render", "start") }
}

fn apply(doc: &mut Value, scene: &str, command: &Command) {
    assert!(story::canvas_edit(doc, CHAPTER, scene, "render", command).unwrap());
}

#[test]
fn a_chapter_without_a_loop_has_no_warning() {
    let (mut doc, first, _) = two_films();
    assert!(loops::loop_warnings(&doc, CHAPTER).unwrap().is_empty());
    // one film hearing the other is a chain, not a loop
    apply(&mut doc, "story-25", &listen("story-26", "on-other", &first));
    apply(&mut doc, "story-25", &to_start("on-other"));
    assert!(loops::loop_warnings(&doc, CHAPTER).unwrap().is_empty());
}

#[test]
fn wiring_the_second_listener_closes_the_loop_and_names_both_canvases() {
    let (mut doc, first, second) = two_films();
    apply(&mut doc, "story-25", &listen("story-26", "on-other", &first));
    apply(&mut doc, "story-25", &to_start("on-other"));
    apply(&mut doc, "story-26", &listen("story-25", "on-other", &second));
    // the first moment: the wire that closes it is asked about before it is drawn, and the document is not touched
    let before = doc.clone();
    let warnings = loops::wiring(&doc, CHAPTER, "story-26", "render", &to_start("on-other")).unwrap();
    assert_eq!(doc, before, "asking changes nothing, no spore runs");
    assert_eq!(warnings.len(), 1);
    let scenes: Vec<&str> = warnings[0].steps.iter().map(|step| step.scene.as_str()).collect();
    assert!(scenes.contains(&"story-25") && scenes.contains(&"story-26"), "{scenes:?}");
    assert!(warnings[0].text.starts_with("this would close a loop: "), "{}", warnings[0].text);
    assert!(warnings[0].text.contains("story-25/render") && warnings[0].text.contains("story-26/render"));
    // the core names the wire each step lands on (#1197 u3): the one wire of each canvas the loop closes through
    assert!(warnings[0].steps.iter().all(|step| !step.wire.is_empty()), "{warnings:?}");
    assert_eq!(loops::wires(&warnings, "story-25", "render").len(), 1);
    assert_eq!(loops::wires(&warnings, "story-26", "render").len(), 1);
    assert!(loops::wires(&warnings, "story-25", "blocking").is_empty(), "a slot not in the loop is not marked");
    // once drawn, the walk finds the same loop, and a wire that adds none warns of none
    apply(&mut doc, "story-26", &to_start("on-other"));
    assert_eq!(loops::loop_warnings(&doc, CHAPTER).unwrap(), warnings);
    assert!(loops::wiring(&doc, CHAPTER, "story-26", "render", &to_start("on-other")).unwrap().is_empty());
}

#[test]
fn a_canvas_that_hears_its_own_failed_run_is_a_loop_of_one() {
    let (mut doc, first, _) = two_films();
    apply(&mut doc, "story-25", &listen("story-25", "again", &first));
    let warnings = loops::wiring(&doc, CHAPTER, "story-25", "render", &to_start("again")).unwrap();
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0].steps.len(), 1);
    assert_eq!(warnings[0].steps[0].spore, "render");
    assert_eq!(loops::wires(&warnings, "story-25", "render").len(), 1);
    assert_eq!(loops::wires(&warnings, "story-25", "render"), vec![warnings[0].steps[0].wire.clone()]);
}

/// a Library master whose listener hears its own use's failed run and starts Render again; `slot` is the film that may
/// use it. The listener is an outside one: off in an instance until it is switched on.
fn master_in(doc: &mut Value, own: &str) {
    let base = builtin::Base { label: "blocking".into(), address: "scene:blocking".into(), kind: "scene".into() };
    let mut master = authoring::resolve(doc, builtin::RENDER, Some(&base), "output").unwrap();
    master.id = MASTER.into();
    master.name = "Looped".into();
    master.home = LIBRARY.into();
    let candidate = builtin::address_candidate(&story::listen_address(CHAPTER, own, "film", "canvas.failed"), "Failed");
    master.spores.push(builtin::candidate_spore(&candidate, "again", MASTER));
    let at = master.threads.iter().position(|t| t.to == end("render", "start")).unwrap();
    master.threads.push(sp::Thread {
        id: "heard".into(),
        from: end("again", "events"),
        to: end("render", "start"),
        signal: sp::Signal::Event,
        label: None,
        home: None,
        crosses: None,
        count: None,
    });
    let _ = at;
    authoring::store(doc, &master).unwrap();
}

fn film() -> Value {
    json!({
        "scenes": [ { "id": "story-26", "canon": "blocking", "representations": [
            { "kind": "scene", "id": "blocking", "ref": "scene:blocking-26" },
            { "kind": "video", "id": "film", "ref": "generator:render", "based": { "on": "blocking", "seen": 1 } }
        ] } ]
    })
}

#[test]
fn picking_a_canvas_into_a_slot_and_switching_its_listener_on_each_warn_with_the_canvas_name() {
    let mut doc = film();
    master_in(&mut doc, "story-26");
    // the second moment: the canvas is not in the slot yet; the pick would bring an outside listener, off by default
    let picked = loops::picking(&doc, CHAPTER, "story-26", "film", MASTER).unwrap();
    assert!(picked.is_empty(), "an outside listener starts off: nothing closes yet");
    assert!(story::use_as_instance(&mut doc, "story-26", "film", MASTER).unwrap());
    // the third moment: switching the outside listener on
    let on = loops::listening(&doc, CHAPTER, "story-26", "film", "again").unwrap();
    assert_eq!(on.len(), 1);
    assert_eq!(on[0].steps[0].canvas, "Looped");
    assert!(on[0].text.contains("Looped at story-26/film"), "{}", on[0].text);
    assert!(story::switch_listener(&mut doc, CHAPTER, "story-26", "film", "again").unwrap());
    assert_eq!(loops::loop_warnings(&doc, CHAPTER).unwrap().len(), 1);
    // switching it off again brings nothing new
    assert!(loops::listening(&doc, CHAPTER, "story-26", "film", "again").unwrap().is_empty());
}

#[test]
#[ignore = "writes the editor's loop fixture (#1197 u3)"]
fn build_the_editor_loop_fixture() {
    let text = include_str!("../../../ui/src/story_editor/fixtures/canvas.json");
    let mut fixture: Value = serde_json::from_str(text).unwrap();
    // the story functions read a chapter, as the editor's draft holds it
    let mut doc = fixture["chapters"][CHAPTER].clone();
    let copy = story::clone_for_slot(&mut doc, CHAPTER, "story-25", "render").unwrap().unwrap();
    let listener = builtin::address_candidate(&story::listen_address(CHAPTER, "story-25", "render", "canvas.failed"), "Failed");
    let spore = builtin::candidate_spore(&listener, "again", &copy);
    let at = Point { x: 11.0, y: 0.0 };
    assert!(story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &Command::Add { spore: Box::new(spore), at, join: None }).unwrap());
    // the fixture brings no loop yet: the listener has no wire
    assert!(loops::loop_warnings(&doc, CHAPTER).unwrap().is_empty());
    // and the wire the replay draws closes one, whose marker names the wire
    let mut check = doc.clone();
    let wire = Command::Connect { from: end("again", "events"), to: end("render", "start") };
    assert!(story::canvas_edit(&mut check, CHAPTER, "story-25", "render", &wire).unwrap());
    let warnings = loops::loop_warnings(&check, CHAPTER).unwrap();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].steps.iter().all(|step| !step.wire.is_empty()), "{warnings:?}");
    assert_eq!(loops::wires(&warnings, "story-25", "render").len(), 1);
    fixture["chapters"][CHAPTER] = doc;
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../ui/src/story_editor/fixtures/loop-marker.json");
    std::fs::write(path, serde_json::to_string_pretty(&fixture).unwrap()).unwrap();
}

#[test]
fn a_loop_spore_on_the_way_is_a_loop_on_purpose_and_no_warning() {
    let mut doc = film();
    master_in(&mut doc, "story-26");
    let mut master = story::canvas_doc(&doc, MASTER).unwrap().unwrap();
    master.spores.push(builtin::loop_spore("around", MASTER, "3"));
    for thread in master.threads.iter_mut().filter(|thread| thread.id == "heard") {
        thread.to = end("around", builtin::LOOP_IN);
    }
    master.threads.push(sp::Thread {
        id: "round".into(),
        from: end("around", builtin::LOOP_ITEM),
        to: end("render", "start"),
        signal: sp::Signal::Event,
        label: None,
        home: None,
        crosses: None,
        count: None,
    });
    authoring::store(&mut doc, &master).unwrap();
    assert!(story::use_as_instance(&mut doc, "story-26", "film", MASTER).unwrap());
    assert!(loops::listening(&doc, CHAPTER, "story-26", "film", "again").unwrap().is_empty());
}
