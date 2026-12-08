// #1178 (MASTERS rule 9): an input can be optional – a hand-drawn sketch for a shot – and the canvas runs without it.
// A required input with nothing wired in still refuses the run; a wire into an optional input is a wire like any other.
use protocol::spore_network as sp;
use protocol::spore_network::Point;

use super::story;
use crate::authoring::{self, LIBRARY};
use crate::{builtin, inputs};

const CHAPTER: &str = "chapter:catpope:3";
const MASTER: &str = "generator:sketch-master";

/// One story scene whose video slot uses a master in the Library: the shipped Render with a sketch inlet on it,
/// `optional` as given, wired from the sketches wildcard when `wired`, and "this shot" on it when `shot`.
fn slot_with_sketch_inlet(optional: Option<bool>, wired: bool, shot: bool) -> serde_json::Value {
    let mut doc = serde_json::json!({
        "scenes": [
            { "id": "story-25", "canon": "blocking",
              "representations": [
                  { "kind": "scene", "id": "blocking", "ref": "scene:blocking-25" },
                  { "kind": "video", "id": "render", "ref": "generator:render",
                    "based": { "on": "blocking", "seen": 1 } }
              ] }
        ]
    });
    // the master keeps the shipped Render's source wire: its scene inlet is a required input (#1178)
    let base = builtin::Base { label: "blocking".into(), address: "scene:blocking".into(), kind: "scene".into() };
    let mut master = authoring::resolve(&doc, builtin::RENDER, Some(&base), "output").unwrap();
    master.id = MASTER.into();
    master.name = "Sketch master".into();
    master.home = LIBRARY.into();
    let render = master.spores.iter_mut().find(|s| s.id == "render").unwrap();
    render.ports.push(sp::Port {
        id: "sketch".into(), label: "Sketch".into(), signal: sp::Signal::Picture, dir: sp::Direction::In,
        many: Some(true), hidden: None, matter: None,
    });
    render.interface.as_mut().unwrap().items.push(serde_json::from_value(serde_json::json!({
        "id": "sketch", "label": "Sketch", "signal": "picture", "dir": "in", "kinds": ["still"], "accepts": "many",
    })).unwrap());
    render.interface.as_mut().unwrap().items.last_mut().unwrap().optional = optional;
    let add = |kind: &str, id: &str| {
        let candidate = crate::registry::shipped().into_iter().find(|c| c.id == kind).unwrap();
        builtin::candidate_spore(&candidate, id, MASTER)
    };
    if wired {
        master.spores.push(add("wildcard:sketches", "sketches"));
        master.threads.push(sp::Thread {
            id: "sketch".into(), from: sp::End { spore: "sketches".into(), port: "out".into() },
            to: sp::End { spore: "render".into(), port: "sketch".into() }, signal: sp::Signal::Picture,
            label: None, home: None, crosses: None, count: None,
        });
    }
    if shot {
        master.spores.push(add("wildcard:shot", "shot"));
    }
    authoring::store(&mut doc, &master).unwrap();
    assert!(story::use_as_instance(&mut doc, "story-25", "render", MASTER).unwrap());
    doc
}

/// one run by hand; the versions the slot holds after it
fn run(doc: &mut serde_json::Value) -> usize {
    let fire = sp::End { spore: "by-hand".into(), port: "events".into() };
    assert!(story::run(doc, CHAPTER, "story-25", "render", &fire, Point { x: 0.0, y: 0.0 }).unwrap());
    story::results(doc, CHAPTER, "story-25", "render").unwrap().map_or(0, |r| r.items().len())
}

fn sketch_input(doc: &serde_json::Value) -> inputs::Input {
    let weave = story::project(doc, CHAPTER, "story-25", "render", "render").unwrap();
    inputs::inputs(&weave, "render").into_iter().find(|input| input.item == "sketch").unwrap()
}

#[test]
fn an_empty_optional_input_runs_and_the_spore_sees_it_empty() {
    let mut doc = slot_with_sketch_inlet(Some(true), false, false);
    let weave = story::project(&doc, CHAPTER, "story-25", "render", "render").unwrap();
    assert!(weave.problems.iter().all(|p| p.severity != sp::Severity::Error), "{:?}", weave.problems);
    assert!(inputs::missing(&weave, "render").is_empty());
    let sketch = sketch_input(&doc);
    assert!(sketch.optional && sketch.is_empty(), "the spore gets an empty sketch input: {sketch:?}");
    assert_eq!(run(&mut doc), 1, "the canvas runs without its optional sketch: the stub's marked version lands");
}

#[test]
fn an_empty_required_input_still_refuses_the_run() {
    for optional in [None, Some(false)] {
        let mut doc = slot_with_sketch_inlet(optional, false, false);
        let weave = story::project(&doc, CHAPTER, "story-25", "render", "render").unwrap();
        assert_eq!(inputs::missing(&weave, "render"), ["sketch"]);
        assert_eq!(run(&mut doc), 0, "a required input with nothing wired in refuses the run: no version");
    }
}

#[test]
fn a_wire_into_an_optional_input_carries_like_one_into_a_required_input() {
    let end = sp::End { spore: "sketches".into(), port: "out".into() };
    for optional in [Some(true), None] {
        let mut doc = slot_with_sketch_inlet(optional, true, false);
        let sketch = sketch_input(&doc);
        assert_eq!(sketch.from, std::slice::from_ref(&end), "the wire reaches the spore");
        assert_eq!(run(&mut doc), 1, "wired, the input runs as a required one does ({optional:?})");
    }
}

#[test]
fn an_empty_optional_input_does_not_lift_another_refusal() {
    // "this shot" in a slot for no shot stays unresolved: the run is refused, an empty optional input or not
    let mut doc = slot_with_sketch_inlet(Some(true), false, true);
    assert_eq!(run(&mut doc), 0);
}

#[test]
fn the_required_source_of_the_shipped_render_still_refuses_when_empty() {
    // the shipped Render's scene inlet is required: a slot based on nothing leaves it unwired and the run refuses
    let mut doc = serde_json::json!({
        "scenes": [ { "id": "story-25", "representations": [
            { "kind": "video", "id": "render", "ref": "generator:render" }
        ] } ]
    });
    let weave = story::project(&doc, CHAPTER, "story-25", "render", "render").unwrap();
    assert_eq!(inputs::missing(&weave, "render"), ["scene"]);
    assert_eq!(run(&mut doc), 0);
}
