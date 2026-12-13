// The master "Shot picture" (U17) on story scene 25, blocked by its Script to scene instance (#1183): this shot
// through its camera, the built-in Frame, a reference, a canon prompt and a prompt into a driver for a still or into
// instructions for a designer, the pick (the latest) and this slot. A shot of the blocked scene gets its picture from an
// instance; an unblocked shot's canvas refuses with the sentence why; Frame alone to the pick makes a picture with no driver.
use protocol::spore_network as sp;
use serde_json::{json, Value};

use super::story::{self, driver, start, tab};
use super::tests_script_scene::{passed, proof, SHOTS};
use super::Take;
use crate::authoring::{edit::Command, CanvasDoc};
use crate::builtin;
use deck_space::masters::{self, Bundle, Uses};

const CHAPTER: &str = "chapter:catpope:3";
const SCENE: &str = "story-25";
const PICTURE: &str = "generator:shot-picture";
/// the blocking's picked version: one scene, a camera for each of the seven shots
const BLOCKED: &str = "scene:catpope-3-25-blocking@2";
const NOT_BLOCKED: &str = "Nothing to frame yet: shot sb-25-3 is not blocked. Make the Blocking first.";

fn picture(shot: &str) -> String {
    format!("shots/{shot}/asset")
}

fn edit(doc: &mut Value, slot: &str, command: Command) {
    assert!(story::canvas_edit(doc, CHAPTER, SCENE, slot, &command).unwrap(), "{command:?}");
}

fn add(doc: &mut Value, slot: &str, kind: &str, (id, label): (&str, &str), (x, y): (f64, f64)) {
    let canvas = story::canvas(doc, SCENE, slot).unwrap().to_string();
    let candidate = crate::registry::shipped().into_iter().find(|c| c.id == kind).unwrap_or_else(|| panic!("{kind} is offered"));
    let mut spore = builtin::candidate_spore(&candidate, id, &canvas);
    spore.label = label.into();
    edit(doc, slot, Command::Add { spore: Box::new(spore), at: sp::Point { x, y }, join: None });
}

fn wire(doc: &mut Value, slot: &str, from: (&str, &str), to: (&str, &str)) {
    let end = |(spore, port): (&str, &str)| sp::End { spore: spore.into(), port: port.into() };
    edit(doc, slot, Command::Connect { from: end(from), to: end(to) });
}

/// scene 25 with its Blocking run once: all seven shots blocked in one scene, picked
fn blocked() -> Value {
    let mut doc = proof();
    for shot in SHOTS {
        story::set_own(&mut doc, SCENE, "blocking", "extra", Some(shot), "").unwrap();
    }
    driver::drive(&mut doc, CHAPTER, SCENE, "blocking", None, None, vec![passed(BLOCKED)]).unwrap();
    doc
}

/// the Blocking's versions gone: the scene is not blocked
fn unblocked(mut doc: Value) -> Value {
    doc["spore_results"].as_object_mut().unwrap().remove("story-25/blocking");
    doc
}

/// shot sb-25-1's picture woven and built into Shot picture (U17), kept as the master in Cat Pope noir, which new
/// shot pictures start with
fn master(doc: &mut Value) -> (CanvasDoc, Bundle) {
    let slot = picture("sb-25-1");
    story::weave_for_slot(doc, CHAPTER, SCENE, &slot).unwrap().unwrap();
    add(doc, &slot, "wildcard:shot", ("shot", "This shot"), (0.0, 6.0));
    add(doc, &slot, builtin::FRAME, ("frame", "Frame"), (16.0, 0.0));
    add(doc, &slot, builtin::PROMPT, ("reference", "Reference"), (0.0, 16.0));
    add(doc, &slot, builtin::PROMPT, ("canon-prompt", "Canon prompt"), (0.0, 24.0));
    add(doc, &slot, builtin::PROMPT, ("prompt", "Prompt"), (0.0, 32.0));
    add(doc, &slot, builtin::STILL_DRIVER, ("driver", "Driver"), (34.0, 4.0));
    add(doc, &slot, builtin::STILL_INSTRUCTIONS, ("instructions", "Instructions"), (34.0, 28.0));
    add(doc, &slot, builtin::HAND, ("designer", "By a designer"), (16.0, 40.0));
    wire(doc, &slot, ("by-hand", "events"), ("driver", "start"));
    wire(doc, &slot, ("shot", "out"), ("frame", "scene"));
    wire(doc, &slot, ("frame", "out"), ("driver", "frame"));
    wire(doc, &slot, ("reference", builtin::PROMPT_ITEM), ("driver", "references"));
    for prompt in ["canon-prompt", "prompt"] {
        wire(doc, &slot, (prompt, builtin::PROMPT_ITEM), ("driver", "prompts"));
        wire(doc, &slot, (prompt, builtin::PROMPT_ITEM), ("instructions", "brief"));
    }
    wire(doc, &slot, ("driver", "out"), ("pick", super::pick::TAKES));
    wire(doc, &slot, ("designer", "events"), ("instructions", "start"));
    wire(doc, &slot, ("instructions", "out"), ("pick", super::pick::TAKES));
    edit(doc, &slot, Command::SetText { spore: "reference".into(), text: "character:catpope".into() });
    edit(doc, &slot, Command::SetText { spore: "canon-prompt".into(), text: "noir ink, hard light, snow".into() });
    edit(doc, &slot, Command::SetText { spore: "prompt".into(), text: "{action}. {extra}".into() });
    edit(doc, &slot, Command::Declare { name: "extra".into(), declared: true });
    let noir = masters::new_bundle(&[], "Cat Pope noir").unwrap();
    let made = tab::new_master(doc, CHAPTER, (SCENE, &slot), ("shot-picture", "Shot picture"), &noir, &[], &[]).unwrap();
    assert_eq!(story::canvas(doc, SCENE, &slot), Some(PICTURE), "the slot is its first instance");
    let mut bundle = made.bundle;
    assert!(bundle.set_start("still", Some(PICTURE)).unwrap());
    (made.master, bundle)
}

#[test]
fn a_shot_of_the_blocked_scene_gets_its_picture_from_an_instance_of_shot_picture() {
    let mut doc = blocked();
    let (shot_picture, noir) = master(&mut doc);
    assert_eq!(story::output_of(&shot_picture).as_deref(), Some("still"));

    // a new shot picture of this toon starts with it
    let catpope = Uses { add: vec![noir.id.clone()], leave: Vec::new() };
    let found = start::master_for(&doc, SCENE, &picture("sb-25-4"), std::slice::from_ref(&noir), &[&Uses::default(), &catpope]).unwrap();
    assert_eq!(found, Some((noir.id.clone(), PICTURE.to_string())));

    // shot sb-25-3's picture takes it as an instance: this shot is the blocking's scene through its camera
    let slot = picture("sb-25-3");
    assert!(driver::take_master(&mut doc, SCENE, &slot, &shot_picture).unwrap());
    let view = driver::view(&doc, CHAPTER, SCENE, &slot).unwrap();
    assert_eq!((view.label.as_deref(), view.output.as_deref()), (Some("Instance of Shot picture"), Some("still")));
    assert!(view.shots.is_empty(), "a shot's picture is one output, not made of parts");
    assert!(view.wildcards.is_empty(), "{:?}", view.wildcards);
    let weave = story::project(&doc, CHAPTER, SCENE, &slot, "picture").unwrap();
    let shot = weave.spores.iter().find(|s| s.id == "shot").unwrap();
    assert_eq!(shot.address, format!("{BLOCKED} > shot:sb-25-3"));
    assert_eq!(shot.detail.as_deref(), Some("here: sb-25-3, through sb-25-3"));

    // its own extra line is one value for the one output
    assert!(story::set_own(&mut doc, SCENE, &slot, "extra", Some("sb-25-3"), "x").is_err());
    let refused = driver::inputs(&doc, CHAPTER, SCENE, &slot, None, None).unwrap();
    assert_eq!(refused.refusals.len(), 1, "{{extra}} has no value yet: {:?}", refused.refusals);
    assert!(story::set_own(&mut doc, SCENE, &slot, "extra", None, "Snow on the hat brim.").unwrap());

    // what the driver gets: the frame, the reference and the prompts, all for this shot
    let inputs = driver::inputs(&doc, CHAPTER, SCENE, &slot, None, None).unwrap();
    assert!(inputs.refusals.is_empty(), "{:?}", inputs.refusals);
    assert_eq!(inputs.producer.as_deref(), Some("driver"));
    let fed = |item: &str| -> Vec<String> { inputs.fed.iter().find(|f| f.item == item).unwrap().from.iter().map(|f| f.address.clone()).collect() };
    assert_eq!(fed("frame"), [format!("{BLOCKED} > shot:sb-25-3")]);
    assert_eq!(inputs.fed.iter().find(|f| f.item == "references").unwrap().from[0].spore, "reference");
    assert_eq!(inputs.fed.iter().find(|f| f.item == "prompts").unwrap().from.len(), 2);
    let texts: Vec<(&str, &str)> = inputs.prompts.iter().map(|p| (p.spore.as_str(), p.text.as_str())).collect();
    assert!(texts.contains(&("prompt", "Handlung 3. Snow on the hat brim.")), "{texts:?}");
    assert!(texts.contains(&("reference", "character:catpope")) && texts.contains(&("canon-prompt", "noir ink, hard light, snow")));
    assert!(inputs.prompts.iter().all(|p| p.part.is_none()));

    // the driver's still lands as a version, the latest is picked and the shot's picture shows it
    let driven = driver::drive(&mut doc, CHAPTER, SCENE, &slot, None, None, vec![passed("image:catpope/3/sb-25-3-noir.webp")]).unwrap();
    assert_eq!(driven.picked.as_deref(), Some("result.1"));
    assert_eq!(story::shown(&doc, CHAPTER, SCENE, &slot).unwrap().as_deref(), Some("image:catpope/3/sb-25-3-noir.webp"));
    assert_eq!(doc["scenes"][0]["shots"][2]["asset"], PICTURE, "the shot holds the canvas; its pick is the picture");
    // a designer's picture through the instructions lands beside it and, the latest, is picked
    let designer = sp::End { spore: "designer".into(), port: "events".into() };
    let drawn = driver::drive(&mut doc, CHAPTER, SCENE, &slot, Some(&designer), None, vec![passed("image:catpope/3/sb-25-3-drawn.webp")]).unwrap();
    assert_eq!(drawn.picked.as_deref(), Some("result.2"));
    // the other shots are untouched
    assert!(story::results(&doc, CHAPTER, SCENE, &picture("sb-25-2")).unwrap().is_none());
}

#[test]
fn an_unblocked_shots_canvas_refuses_with_the_sentence_that_says_why() {
    let mut doc = blocked();
    let (shot_picture, _) = master(&mut doc);
    let slot = picture("sb-25-3");
    assert!(driver::take_master(&mut doc, SCENE, &slot, &shot_picture).unwrap());
    story::set_own(&mut doc, SCENE, &slot, "extra", None, "").unwrap();
    let mut doc = unblocked(doc);

    let weave = story::project(&doc, CHAPTER, SCENE, &slot, "picture").unwrap();
    let problem = weave.problems.iter().find(|p| p.at == "shot").unwrap();
    assert_eq!((problem.severity, problem.text.as_str()), (sp::Severity::Error, format!("This shot stands for nothing here: {NOT_BLOCKED}").as_str()));
    let inputs = driver::inputs(&doc, CHAPTER, SCENE, &slot, None, None).unwrap();
    assert_eq!(inputs.refusals, [format!("shot: {NOT_BLOCKED}")]);
    let why = driver::drive(&mut doc, CHAPTER, SCENE, &slot, None, None, vec![passed("image:x.webp")]).unwrap_err();
    assert!(why.contains(NOT_BLOCKED), "{why}");

    // the play in the app refuses the same way: no version
    let pressed = driver::request(&mut doc, CHAPTER, serde_json::from_value(json!({ "op": "press", "scene": SCENE, "representation": slot })).unwrap()).unwrap();
    assert_eq!(pressed["refusals"], json!([format!("shot: {NOT_BLOCKED}")]));
    assert!(story::results(&doc, CHAPTER, SCENE, &slot).unwrap().is_none_or(|r| r.items().is_empty()));

    // a scene with no blocking at all says the same
    let mut bare = doc.clone();
    bare["scenes"][0]["representations"].as_array_mut().unwrap().retain(|rep| rep["kind"] != "scene");
    assert_eq!(story::frame::framed(&bare, CHAPTER, SCENE, "sb-25-3").unwrap_err(), NOT_BLOCKED);
}

/// shot `shot`'s picture woven with This shot, the Frame and the pick alone: no driver
fn frame_alone(doc: &mut Value, shot: &str) -> String {
    let slot = picture(shot);
    story::weave_for_slot(doc, CHAPTER, SCENE, &slot).unwrap().unwrap();
    add(doc, &slot, "wildcard:shot", ("shot", "This shot"), (0.0, 8.0));
    add(doc, &slot, builtin::FRAME, ("frame", "Frame"), (22.0, 2.0));
    wire(doc, &slot, ("by-hand", "events"), ("frame", "start"));
    wire(doc, &slot, ("shot", "out"), ("frame", "scene"));
    wire(doc, &slot, ("frame", "out"), ("pick", super::pick::TAKES));
    slot
}

#[test]
fn a_frame_look_set_on_an_instance_is_visible_and_serialized_as_an_overwrite() {
    let mut doc = blocked();
    let _ = master(&mut doc);
    let slot = picture("sb-25-1");
    edit(&mut doc, &slot, Command::SetText { spore: "frame".into(), text: deck_space::story::INK.into() });

    let results = story::results(&doc, CHAPTER, SCENE, &slot).unwrap().unwrap();
    let own = results.over(PICTURE);
    let at = ["spores", "frame", "interface", "items", "look", "text"];
    let overwrite = own.overwrites.iter().find(|overwrite| overwrite.at.iter().map(String::as_str).eq(at)).expect("the look overwrite");
    assert_eq!(overwrite.value, json!(deck_space::story::INK));
    assert_eq!(overwrite.seen, Some(json!("blocking")));

    let weave = story::project(&doc, CHAPTER, SCENE, &slot, "picture").unwrap();
    let frame = weave.spores.iter().find(|spore| spore.id == "frame").unwrap();
    let look = frame.interface.as_ref().unwrap().items.iter().find(|item| item.id == builtin::FRAME_LOOK).unwrap();
    assert_eq!(look.text.as_deref(), Some(deck_space::story::INK), "the instance's cards and run read the overwrite");

    let no_look = story::canvas_edit(&mut doc, CHAPTER, SCENE, &slot, &Command::SetText { spore: "frame".into(), text: "toon".into() }).unwrap_err();
    assert!(no_look.contains("\"toon\" is no look"), "{no_look}");
    edit(&mut doc, &slot, Command::SetText { spore: "frame".into(), text: "blocking".into() });
    let results = story::results(&doc, CHAPTER, SCENE, &slot).unwrap().unwrap();
    assert!(results.over(PICTURE).overwrites.is_empty(), "back at the master's look, no overwrite is stored");
}

#[test]
fn frame_alone_to_the_pick_gives_a_picture_with_no_driver() {
    let mut doc = blocked();
    let slot = frame_alone(&mut doc, "sb-25-5");
    let unblocked = unblocked(doc.clone());

    // pressed, the Frame's run waits for its still, drawn by the host's stage: no version yet
    let press = json!({ "op": "press", "scene": SCENE, "representation": slot });
    let pressed = driver::request(&mut doc, CHAPTER, serde_json::from_value(press.clone()).unwrap()).unwrap();
    assert_eq!(pressed["refusals"], json!([]));
    assert_eq!(pressed["picked"], Value::Null);
    let wanted = story::frame::wanted(&doc, CHAPTER, SCENE, &slot).unwrap().expect("the run waits for its still");
    assert_eq!(wanted, story::frame::Wanted {
        run: 1,
        scene: BLOCKED.into(),
        camera: "sb-25-5".into(),
        look: deck_space::story::SceneLook::Blocking.into(),
        controls: Default::default(),
        shot: Some("sb-25-5".into()),
    });
    assert_eq!(story::frame::file_name(&slot, wanted.run), "sb-25-5-frame-1.png");
    // the frame is made here: a driver hands nothing for it
    let why = driver::drive(&mut doc, CHAPTER, SCENE, &slot, None, None, vec![passed("image:x.webp")]).unwrap_err();
    assert!(why.contains("makes its still in the app"), "{why}");

    // the still lands as a Library picture: the slot's version, picked, shown
    let still = "image:catpope/3/sb-25-5-frame-1.png";
    assert!(story::frame::land(&mut doc, CHAPTER, SCENE, &slot, 1, Ok(still.into())).unwrap());
    assert_eq!(story::frame::wanted(&doc, CHAPTER, SCENE, &slot).unwrap(), None);
    let results = story::results(&doc, CHAPTER, SCENE, &slot).unwrap().unwrap();
    assert!(matches!(&results.items()[0].take, Take::Passed(a) if a.work == still && a.preview.as_deref() == Some(still)));
    assert_eq!(results.items()[0].producer, "frame");
    assert_eq!(story::shown(&doc, CHAPTER, SCENE, &slot).unwrap().as_deref(), Some(still));
    assert!(!story::frame::land(&mut doc, CHAPTER, SCENE, &slot, 1, Ok(still.into())).unwrap(), "landed once");
    assert!(story::frame::land(&mut doc, CHAPTER, SCENE, &slot, 1, Ok("scene:x".into())).is_ok_and(|landed| !landed));

    // a still that cannot be made is a failed version that says why; the pick stays
    driver::request(&mut doc, CHAPTER, serde_json::from_value(press.clone()).unwrap()).unwrap();
    assert!(story::frame::land(&mut doc, CHAPTER, SCENE, &slot, 2, Err("Frame: the upload was refused.".into())).unwrap());
    let results = story::results(&doc, CHAPTER, SCENE, &slot).unwrap().unwrap();
    assert!(matches!(&results.items()[1].take, Take::Failed(why) if why == "Frame: the upload was refused."));
    assert_eq!(story::shown(&doc, CHAPTER, SCENE, &slot).unwrap().as_deref(), Some(still));

    // a newer press takes the waiting run's place: the older still lands nowhere
    driver::request(&mut doc, CHAPTER, serde_json::from_value(press.clone()).unwrap()).unwrap();
    driver::request(&mut doc, CHAPTER, serde_json::from_value(press.clone()).unwrap()).unwrap();
    assert_eq!(story::frame::wanted(&doc, CHAPTER, SCENE, &slot).unwrap().map(|w| w.run), Some(4));
    assert!(!story::frame::land(&mut doc, CHAPTER, SCENE, &slot, 3, Ok(still.into())).unwrap());

    // not blocked, the Frame refuses before it runs
    let mut unblocked = unblocked;
    let pressed = driver::request(&mut unblocked, CHAPTER, serde_json::from_value(press).unwrap()).unwrap();
    assert_eq!(pressed["refusals"], json!(["shot: Nothing to frame yet: shot sb-25-5 is not blocked. Make the Blocking first."]));
    assert_eq!(pressed["picked"], Value::Null);
    assert_eq!(story::frame::wanted(&unblocked, CHAPTER, SCENE, &slot).unwrap(), None);
}

#[test]
fn a_frame_draws_in_its_look_and_refuses_a_look_this_build_lacks_by_its_name() {
    let frame = |text: Option<&str>| {
        let candidate = crate::registry::shipped().into_iter().find(|c| c.id == builtin::FRAME).unwrap();
        let mut spore = builtin::candidate_spore(&candidate, "frame", "generator:x");
        let items = &mut spore.interface.as_mut().unwrap().items;
        match text {
            Some(text) => items.iter_mut().find(|i| i.id == builtin::FRAME_LOOK).unwrap().text = Some(text.into()),
            None => items.retain(|i| i.id != builtin::FRAME_LOOK),
        }
        spore
    };
    let blocking = Ok(deck_space::story::SceneLook::Blocking.into());
    assert_eq!(builtin::frame_look(&frame(None)), blocking, "a Frame stored before its look draws in the blocking");
    assert_eq!(builtin::frame_look(&frame(Some("blocking"))), blocking, "the shipped Frame's look");
    assert!(builtin::frame_look(&frame(Some("toon"))).unwrap_err().contains("\"toon\" is no look"));
    // Line and Hold: the shipped Frame's and one stored before them draw the defaults; a value set is read
    use deck_space::look::ink::Controls;
    assert_eq!(builtin::ink_controls(&frame(Some("blocking"))), Controls::default());
    let mut old = frame(Some("blocking"));
    old.interface.as_mut().unwrap().items.retain(|i| i.id != "line" && i.id != "hold");
    assert_eq!(builtin::ink_controls(&old), Controls::default());
    let mut set = frame(Some(deck_space::story::INK));
    for item in &mut set.interface.as_mut().unwrap().items {
        match item.id.as_str() {
            "line" => item.value = Some(3.0),
            "hold" => item.value = Some(2.0),
            _ => {}
        }
    }
    assert_eq!(builtin::ink_controls(&set), Controls::new(3.0, 2));
    assert!(set.ports.iter().any(|p| p.id == "hold"), "Hold is an inlet like any module's control");

    // the look Ink on the Frame of shot sb-25-5's canvas: a build without Ink refuses its run by the look's name, no still
    let mut doc = blocked();
    let slot = frame_alone(&mut doc, "sb-25-5");
    let mut weave = story::project(&doc, CHAPTER, SCENE, &slot, "picture").unwrap();
    assert_eq!(story::frame::made(&doc, CHAPTER, SCENE, &slot, &weave, "frame").unwrap(), Ok(format!("{BLOCKED} > shot:sb-25-5")));
    let look = weave.spores.iter_mut().find(|s| s.id == "frame").and_then(|s| s.interface.as_mut())
        .and_then(|i| i.items.iter_mut().find(|i| i.id == builtin::FRAME_LOOK)).expect("the Frame holds a look item");
    look.text = Some(deck_space::story::INK.into());
    let made = story::frame::made(&doc, CHAPTER, SCENE, &slot, &weave, "frame").unwrap();
    let ink = deck_space::story::Look::parse(deck_space::story::INK).unwrap();
    match deck_space::look::carried(&ink, Default::default()) {
        Ok(_) => assert_eq!(made, Ok(format!("{BLOCKED} > shot:sb-25-5"))),
        Err(_) => assert_eq!(made, Err("The look Ink is not built into this deck.".into())),
    }
}

/// The editor's check runs (deck-editor `--gesture story,shot-picture`, `shot-frame`, `shot-unblocked`) open these
/// canvases: scene 25 blocked, shot sb-25-3's picture an instance of Shot picture with the driver's and a designer's
/// version, sb-25-5's Frame alone pressed, and story scene 26 not blocked, its shot's picture an instance too.
/// `SCUTOONS_WRITE_FIXTURE=1` rewrites it.
#[test]
fn the_editor_fixture_is_this_proof() {
    let mut doc = blocked();
    let (shot_picture, _) = master(&mut doc);
    let slot = picture("sb-25-3");
    driver::take_master(&mut doc, SCENE, &slot, &shot_picture).unwrap();
    story::set_own(&mut doc, SCENE, &slot, "extra", None, "Snow on the hat brim.").unwrap();
    driver::drive(&mut doc, CHAPTER, SCENE, &slot, None, None, vec![passed("image:catpope/3/sb-25-3-noir.webp")]).unwrap();
    let designer = sp::End { spore: "designer".into(), port: "events".into() };
    driver::drive(&mut doc, CHAPTER, SCENE, &slot, Some(&designer), None, vec![passed("image:catpope/3/sb-25-3-drawn.webp")]).unwrap();
    let alone = frame_alone(&mut doc, "sb-25-5");
    let press = json!({ "op": "press", "scene": SCENE, "representation": alone });
    driver::request(&mut doc, CHAPTER, serde_json::from_value(press).unwrap()).unwrap();
    story::frame::land(&mut doc, CHAPTER, SCENE, &alone, 1, Ok("image:catpope/3/sb-25-5-frame-1.png".into())).unwrap();
    doc["scenes"].as_array_mut().unwrap().push(json!({ "id": "story-26", "canon": "script",
        "representations": [{ "kind": "script", "id": "script", "ref": "season-script:catpope:1", "scene": 26 }],
        "shots": [{ "id": "sb-26-1", "action": { "de": "Schnee auf dem Dach." } }] }));
    driver::take_master(&mut doc, "story-26", "shots/sb-26-1/asset", &shot_picture).unwrap();
    story::set_own(&mut doc, "story-26", "shots/sb-26-1/asset", "extra", None, "").unwrap();
    doc["number"] = json!(3);
    doc["title"] = json!({ "en": "Shot picture fixture" });
    let fixture = json!({
        "toons": [{ "id": "catpope", "title": { "en": "Cat Pope" } }],
        "details": { "catpope": { "seasons": [{ "number": 1, "chapters": [{ "number": 3 }] }],
            "entry": { "sourceLanguage": "de", "languages": ["de", "en"] }, "toon": { "language": "de" } } },
        "chapters": { CHAPTER: doc }
    });
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../ui/src/story_editor/fixtures/shot-picture.json");
    if std::env::var_os("SCUTOONS_WRITE_FIXTURE").is_some() {
        std::fs::write(&path, serde_json::to_string_pretty(&fixture).unwrap() + "
").unwrap();
    }
    let stored: Value = serde_json::from_str(&std::fs::read_to_string(&path).expect("the fixture: SCUTOONS_WRITE_FIXTURE=1")).unwrap();
    assert_eq!(stored, fixture, "the fixture is stale: SCUTOONS_WRITE_FIXTURE=1 cargo test -p deck-spores the_editor_fixture");
}

#[test]
fn ink_set_on_a_frame_instance_is_its_text_overwrite_and_taken_back_to_the_masters() {
    let mut doc = blocked();
    let (shot_picture, _noir) = master(&mut doc);
    let slot = picture("sb-25-3");
    assert!(driver::take_master(&mut doc, SCENE, &slot, &shot_picture).unwrap());
    let frame_look = |doc: &Value| {
        let weave = story::project(doc, CHAPTER, SCENE, &slot, "picture").unwrap();
        let frame = weave.spores.iter().find(|s| s.id == "frame").unwrap();
        builtin::frame_look(frame).unwrap()
    };
    let version = story::canvas_doc(&doc, PICTURE).unwrap().unwrap().version;
    assert_eq!(frame_look(&doc), deck_space::story::SceneLook::Blocking.into());

    let ink = Command::SetText { spore: "frame".into(), text: deck_space::story::INK.into() };
    assert!(story::canvas_edit(&mut doc, CHAPTER, SCENE, &slot, &ink).unwrap());
    assert_eq!(frame_look(&doc), deck_space::story::Look::parse(deck_space::story::INK).unwrap());
    assert_eq!(story::canvas_doc(&doc, PICTURE).unwrap().unwrap().version, version, "the master is untouched");
    assert_eq!(story::canvas_label(&doc, CHAPTER, SCENE, &slot).unwrap(), Some("Instance of Shot picture".into()));
    let overwrites = story::overwrites(&doc, CHAPTER, SCENE, &slot).unwrap();
    assert_eq!(overwrites.len(), 1);
    assert_eq!(overwrites[0].spore.as_deref(), Some("frame"));
    assert_eq!(overwrites[0].at, ["spores", "frame", "interface", "items", "look", "text"].iter().map(|part| part.to_string()).collect::<Vec<_>>());

    assert!(!story::canvas_edit(&mut doc, CHAPTER, SCENE, &slot, &ink).unwrap(), "the same look changes nothing");
    assert_eq!(story::canvas_edit(&mut doc, CHAPTER, SCENE, &slot, &Command::SetText { spore: "frame".into(), text: "ink".into() }).unwrap_err(),
        "Frame: its look \"ink\" is no look.");
    let blocking = Command::SetText { spore: "frame".into(), text: "blocking".into() };
    assert!(story::canvas_edit(&mut doc, CHAPTER, SCENE, &slot, &blocking).unwrap());
    assert!(story::overwrites(&doc, CHAPTER, SCENE, &slot).unwrap().is_empty(), "the master's look again takes the overwrite back");
}

/// #1114: a webtoon slice's picture takes the shot's canvas as an instance and is framed through the shot it lies
/// under – the same canvas makes a shot's still and a slice's picture; a slice under no shot refuses with why.
#[test]
fn a_slice_picture_under_a_shot_is_framed_on_the_same_canvas_as_the_shots() {
    let mut doc = blocked();
    let shot_slot = frame_alone(&mut doc, "sb-25-5");
    let canvas = story::canvas(&doc, SCENE, &shot_slot).unwrap().to_string();
    doc["scenes"][0]["representations"].as_array_mut().unwrap().push(json!({
        "kind": "webtoon", "id": "pages", "based": { "on": "blocking", "seen": 1 },
        "slices": [ { "shot": "sb-25-5", "image": "image:cat/p1.png" }, { "image": "image:cat/p2.png" } ]
    }));
    let under = "pages/slices/0/image";
    let bare = "pages/slices/1/image";
    assert_eq!(story::slot_shot(&doc, SCENE, under).as_deref(), Some("sb-25-5"));
    assert_eq!(story::slot_shot(&doc, SCENE, &shot_slot).as_deref(), Some("sb-25-5"));
    assert_eq!(story::slot_shot(&doc, SCENE, bare), None);
    for slice in [under, bare] {
        assert!(story::use_as_instance(&mut doc, SCENE, slice, &canvas).unwrap());
        assert_eq!(story::canvas(&doc, SCENE, slice), Some(canvas.as_str()), "the one canvas at both slots");
    }

    // This shot on the slice's canvas is the shot the slice lies under, through its camera
    let weave = story::project(&doc, CHAPTER, SCENE, under, "Slice 1").unwrap();
    let shot = weave.spores.iter().find(|s| s.id == "shot").unwrap();
    assert_eq!(shot.address, format!("{BLOCKED} > shot:sb-25-5"));

    // pressed, the slice's Frame waits for its still like the shot's, and the still lands as the slice's version
    let press = |slot: &str| serde_json::from_value(json!({ "op": "press", "scene": SCENE, "representation": slot })).unwrap();
    let pressed = driver::request(&mut doc, CHAPTER, press(under)).unwrap();
    assert_eq!(pressed["refusals"], json!([]));
    let wanted = story::frame::wanted(&doc, CHAPTER, SCENE, under).unwrap().expect("the slice's run waits for its still");
    assert_eq!((wanted.run, wanted.scene.as_str(), wanted.camera.as_str(), wanted.shot.as_deref()), (1, BLOCKED, "sb-25-5", Some("sb-25-5")));
    assert_eq!(story::frame::file_name(under, wanted.run), "pages-slices-0-image-frame-1.png");
    let still = "image:catpope/3/pages-slices-0-image-frame-1.png";
    assert!(story::frame::land(&mut doc, CHAPTER, SCENE, under, 1, Ok(still.into())).unwrap());
    assert_eq!(story::shown(&doc, CHAPTER, SCENE, under).unwrap().as_deref(), Some(still));
    assert!(story::results(&doc, CHAPTER, SCENE, &shot_slot).unwrap().is_none_or(|r| r.items().is_empty()), "the shot's own slot is untouched");

    // the shot's own slot runs on the same canvas and waits for its own still
    driver::request(&mut doc, CHAPTER, press(&shot_slot)).unwrap();
    assert_eq!(story::frame::wanted(&doc, CHAPTER, SCENE, &shot_slot).unwrap().map(|w| w.camera), Some("sb-25-5".into()));

    // a slice under no shot has no camera to look through: refused, no version
    let pressed = driver::request(&mut doc, CHAPTER, press(bare)).unwrap();
    assert_eq!(pressed["refusals"], json!(["shot: The slot is for no shot."]));
    assert_eq!(story::frame::wanted(&doc, CHAPTER, SCENE, bare).unwrap(), None);
    assert!(story::results(&doc, CHAPTER, SCENE, bare).unwrap().is_none_or(|r| r.items().is_empty()));
}
