// #1121 (H3): a previs stretch of story scene 25 captured and handed to a generator, the video kept as a representation.
// The slot's canvas is the built-in Render canvas taken for the slot, with a driver for a video beside it: the Render
// draws the scene in the previs look to a video (the capture), and the member's own AI over the MCP (decision 2: no
// model is called by the app) gets that video with the prompts and hands back a video. Both land as versions on the
// canvas; the pick (the latest) names the slot's video, which is what its lane plays (`shown`).
use protocol::spore_network::{self as sp, Point};
use serde_json::{json, Value};

use super::story::{self, driver};
use super::tests_script_scene::passed;
use crate::authoring::edit::Command;
use crate::builtin;

const CHAPTER: &str = "chapter:catpope:3";
const SCENE: &str = "story-25";
const SLOT: &str = "previs-video";
const CAPTURED: &str = "video:catpope/3/previs-video-render-1.mp4";
const GENERATED: &str = "video:catpope/3/story-25-previs-gen-1.mp4";

fn edit(doc: &mut Value, command: Command) {
    assert!(story::canvas_edit(doc, CHAPTER, SCENE, SLOT, &command).unwrap(), "{command:?}");
}

/// story scene 25 with its blocking and a video slot based on it, its canvas the Render canvas taken for the slot, the
/// Render drawing the previs look, a driver for a video fed by the Render and a prompt, started by its own event
fn canvas() -> Value {
    let mut doc = json!({
        "scenes": [{
            "id": SCENE,
            "canon": "blocking",
            "representations": [
                { "kind": "scene", "id": "blocking", "ref": "scene:catpope-3-25-blocking" },
                { "kind": "video", "id": SLOT, "ref": builtin::RENDER, "based": { "on": "blocking", "seen": 2 } }
            ]
        }]
    });
    story::clone_for_slot(&mut doc, CHAPTER, SCENE, SLOT).unwrap().unwrap();
    let canvas = story::canvas(&doc, SCENE, SLOT).unwrap().to_string();
    let shipped = crate::registry::shipped();
    let mut add = |kind: &str, (id, label): (&str, &str), (x, y): (f64, f64)| {
        let candidate = shipped.iter().find(|c| c.id == kind).unwrap_or_else(|| panic!("{kind} is offered"));
        let mut spore = builtin::candidate_spore(candidate, id, &canvas);
        spore.label = label.into();
        edit(&mut doc, Command::Add { spore: Box::new(spore), at: Point { x, y }, join: None });
    };
    add(builtin::VIDEO_DRIVER, ("generator", "Generator"), (34.0, 4.0));
    add(builtin::PROMPT, ("prompt", "Prompt"), (16.0, 24.0));
    add(builtin::HAND, ("generate", "Generate"), (16.0, 32.0));
    let end = |(spore, port): (&str, &str)| sp::End { spore: spore.into(), port: port.into() };
    for (from, to) in [
        (("render", "out"), ("generator", "video")),
        (("prompt", builtin::PROMPT_ITEM), ("generator", "prompts")),
        (("generate", "events"), ("generator", "start")),
        (("generator", "out"), ("pick", super::pick::TAKES)),
    ] {
        edit(&mut doc, Command::Connect { from: end(from), to: end(to) });
    }
    edit(&mut doc, Command::SetText { spore: "prompt".into(), text: "snow at night, ink and grain".into() });
    edit(&mut doc, Command::SetItemText { spore: "render".into(), item: builtin::FRAME_LOOK.into(), text: "previs".into() });
    doc
}

fn fire(spore: &str) -> sp::End {
    sp::End { spore: spore.into(), port: "events".into() }
}

#[test]
fn the_driver_for_a_video_is_offered_with_a_video_in_and_a_video_out() {
    let candidate = crate::registry::shipped().into_iter().find(|c| c.id == builtin::VIDEO_DRIVER).expect("offered");
    assert_eq!(candidate.label, "Driver for a video");
    let item = |id: &str| candidate.items.iter().find(|item| item.id == id).unwrap_or_else(|| panic!("{id}"));
    assert_eq!(item("video").kinds, Some(vec![sp::CarriedKind::Video]));
    assert_eq!((item("video").dir, item("out").dir), (sp::Direction::In, sp::Direction::Out));
    assert_eq!(item("out").kinds, Some(vec![sp::CarriedKind::Video]));
    assert_eq!(item("references").optional, Some(true));
    let spore = builtin::candidate_spore(&candidate, "generator", "generator:render");
    assert_eq!(spore.detail.as_deref(), Some("your own AI, over the MCP"));
    assert!(spore.clearance.is_none(), "the member's own AI is not a paid service of the app");
}

#[test]
fn a_previs_stretch_comes_back_as_a_video_on_its_slot() {
    story::render::TEST_HOSTED.with(|hosted| hosted.set(true));
    let mut doc = canvas();
    let weave = story::project(&doc, CHAPTER, SCENE, SLOT, SLOT).unwrap();
    for t in &weave.threads {
        protocol::spore_checks::check_thread(&weave, t).unwrap_or_else(|why| panic!("{}: {why:?}", t.id));
    }

    // before the Render made anything there is no capture to hand on: the generator's run is refused and says why
    let early = driver::inputs(&doc, CHAPTER, SCENE, SLOT, Some(&fire("generate")), None).unwrap();
    assert_eq!(early.producer.as_deref(), Some("generator"));
    assert!(early.refusals.contains(&story::render::not_captured("render")), "{:?}", early.refusals);
    assert!(driver::drive(&mut doc, CHAPTER, SCENE, SLOT, Some(&fire("generate")), None, vec![passed(GENERATED)]).is_err());

    // the Render's event's play makes the capture in the previs look
    assert!(story::run(&mut doc, CHAPTER, SCENE, SLOT, &fire("by-hand"), Point { x: 0.0, y: 0.0 }).unwrap());
    let wanted = story::render::wanted(&doc, CHAPTER, SCENE, SLOT).unwrap().unwrap();
    assert_eq!(wanted.scene, "scene:catpope-3-25-blocking");
    assert_eq!(wanted.look, deck_space::story::SceneLook::Previs.into(), "the stretch is drawn in the previs look");
    assert!(story::render::land(&mut doc, CHAPTER, SCENE, SLOT, wanted.run, Ok(CAPTURED.into()), Vec::new()).unwrap());
    assert_eq!(story::shown(&doc, CHAPTER, SCENE, SLOT).unwrap().as_deref(), Some(CAPTURED), "the capture is a version too");

    // what the generator gets: the captured video and the prompt
    let inputs = driver::inputs(&doc, CHAPTER, SCENE, SLOT, Some(&fire("generate")), None).unwrap();
    assert!(inputs.refusals.is_empty(), "{:?}", inputs.refusals);
    let video = inputs.fed.iter().find(|fed| fed.item == "video").unwrap();
    assert_eq!(video.from.iter().map(|from| from.address.as_str()).collect::<Vec<_>>(), [CAPTURED]);
    assert!(inputs.prompts.iter().any(|prompt| prompt.text == "snow at night, ink and grain"), "{:?}", inputs.prompts);

    // its video lands as the next version; the pick takes the latest and the slot shows it, its based names the run
    let driven = driver::drive(&mut doc, CHAPTER, SCENE, SLOT, Some(&fire("generate")), None, vec![passed(GENERATED)]).unwrap();
    assert_eq!((driven.run, driven.picked.as_deref()), (2, Some("result.2")));
    assert_eq!(story::shown(&doc, CHAPTER, SCENE, SLOT).unwrap().as_deref(), Some(GENERATED));
    let results = story::results(&doc, CHAPTER, SCENE, SLOT).unwrap().unwrap();
    let producers: Vec<&str> = results.items().iter().map(|item| item.producer.as_str()).collect();
    assert_eq!(producers, ["render", "generator"], "both versions stay on the canvas");
    let made_by = &doc["scenes"][0]["representations"][1]["based"]["made_by"];
    assert_eq!(made_by["run"], 2, "{made_by}");

    // the capture is still what a next generation gets, whatever the pick names; picking it back shows it again
    let again = driver::inputs(&doc, CHAPTER, SCENE, SLOT, Some(&fire("generate")), None).unwrap();
    assert_eq!(again.fed.iter().find(|fed| fed.item == "video").unwrap().from[0].address, CAPTURED);
    assert!(driver::pick(&mut doc, CHAPTER, SCENE, SLOT, 1, None).unwrap());
    assert_eq!(story::shown(&doc, CHAPTER, SCENE, SLOT).unwrap().as_deref(), Some(CAPTURED));
}
