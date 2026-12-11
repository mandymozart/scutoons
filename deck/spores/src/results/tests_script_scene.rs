// #1183: the master "Script to scene" as the proof builds it (MASTERS.md section 5, U18) – woven on story scene 25's
// Blocking slot, kept as a master in a bundle, the slot its first instance. Scene 25 has seven shots; its canon is the
// script (owner 2026-12-08: "in this case no. the script is"), so the canon wildcard reads the script, never the slot.
// One run gives the whole scene, one shot runs alone with its own extra line, a designer's upload lands beside it.
use protocol::spore_network as sp;
use serde_json::{json, Value};

use super::story::{self, driver, tab};
use super::{Artifact, Take};
use crate::authoring::edit::Command;
use crate::builtin;

const CHAPTER: &str = "chapter:catpope:3";
const SLOT: (&str, &str) = ("story-25", "blocking");
pub(super) const SHOTS: [&str; 7] = ["sb-25-1", "sb-25-2", "sb-25-3", "sb-25-4", "sb-25-5", "sb-25-6", "sb-25-7"];

fn chapter() -> Value {
    let shots: Vec<Value> = SHOTS.iter().enumerate().map(|(i, id)| json!({ "id": id, "action": { "de": format!("Handlung {}", i + 1) } })).collect();
    json!({ "scenes": [{ "id": "story-25", "canon": "script",
        "representations": [
            { "kind": "script", "id": "script", "ref": "season-script:catpope:1", "scene": 25 },
            { "kind": "scene", "id": "blocking", "ref": "scene:catpope-3-25-blocking" }
        ],
        "shots": shots }] })
}

fn edit(doc: &mut Value, command: Command) {
    assert!(story::canvas_edit(doc, CHAPTER, SLOT.0, SLOT.1, &command).unwrap(), "{command:?}");
}

fn add(doc: &mut Value, kind: &str, id: &str, label: &str, y: f64) {
    let canvas = story::canvas(doc, SLOT.0, SLOT.1).unwrap().to_string();
    let candidate = crate::registry::shipped().into_iter().find(|c| c.id == kind).unwrap_or_else(|| panic!("{kind} is offered"));
    let mut spore = builtin::candidate_spore(&candidate, id, &canvas);
    spore.label = label.into();
    edit(doc, Command::Add { spore: Box::new(spore), at: sp::Point { x: 10.0, y }, join: None });
}

fn wire(doc: &mut Value, from: (&str, &str), to: (&str, &str)) {
    let end = |(spore, port): (&str, &str)| sp::End { spore: spore.into(), port: port.into() };
    edit(doc, Command::Connect { from: end(from), to: end(to) });
}

/// the blocking slot woven and built into Script to scene, then kept as the master in Cat Pope noir
pub(super) fn proof() -> Value {
    let mut doc = chapter();
    story::weave_for_slot(&mut doc, CHAPTER, SLOT.0, SLOT.1).unwrap().unwrap();
    add(&mut doc, "wildcard:canon", "canon", "This scene's canon", 0.0);
    add(&mut doc, "wildcard:sketches", "sketches", "Its sketches", 4.0);
    add(&mut doc, builtin::PROMPT, "cast", "Cast and set", 8.0);
    add(&mut doc, builtin::PROMPT, "canon-prompt", "Canon prompt", 12.0);
    add(&mut doc, builtin::PROMPT, "prompt", "Prompt", 16.0);
    add(&mut doc, builtin::DRIVER, "driver", "Driver", 6.0);
    add(&mut doc, builtin::INSTRUCTIONS, "instructions", "Instructions", 18.0);
    add(&mut doc, builtin::HAND, "designer", "By a designer", 22.0);
    wire(&mut doc, ("by-hand", "events"), ("driver", "start"));
    wire(&mut doc, ("canon", "out"), ("driver", "canon"));
    wire(&mut doc, ("sketches", "out"), ("driver", "sketches"));
    for prompt in ["cast", "canon-prompt", "prompt"] {
        wire(&mut doc, (prompt, builtin::PROMPT_ITEM), ("driver", "prompts"));
    }
    wire(&mut doc, ("driver", "out"), ("pick", super::pick::TAKES));
    wire(&mut doc, ("designer", "events"), ("instructions", "start"));
    wire(&mut doc, ("prompt", builtin::PROMPT_ITEM), ("instructions", "brief"));
    wire(&mut doc, ("instructions", "out"), ("pick", super::pick::TAKES));
    edit(&mut doc, Command::SetText { spore: "canon-prompt".into(), text: "Block at the figures' scale, eye lines held across the cut.".into() });
    edit(&mut doc, Command::SetText { spore: "prompt".into(), text: "{action}. {extra}".into() });
    edit(&mut doc, Command::Declare { name: "extra".into(), declared: true });
    let noir = deck_space::masters::new_bundle(&[], "Cat Pope noir").unwrap();
    let made = tab::new_master(&mut doc, CHAPTER, SLOT, ("script-to-scene", "Script to scene"), &noir, &[], &[]).unwrap();
    assert_eq!(made.bundle.masters, ["generator:script-to-scene"]);
    assert_eq!(story::canvas(&doc, SLOT.0, SLOT.1), Some("generator:script-to-scene"), "the slot is its first instance");
    doc
}

pub(super) fn passed(work: &str) -> Take {
    Take::Passed(Artifact { work: work.into(), preview: None })
}

#[test]
fn the_canon_is_the_script_and_the_blocking_slot_reads_it() {
    let doc = proof();
    let view = driver::view(&doc, CHAPTER, SLOT.0, SLOT.1).unwrap();
    assert_eq!((view.label.as_deref(), view.output.as_deref()), (Some("Instance of Script to scene"), Some("scene")));
    assert_eq!(view.shots, SHOTS, "scene 25 has seven shots");
    let canon = view.wildcards.iter().find(|w| w.spore == "canon");
    assert!(canon.is_none(), "the canon resolves here: {canon:?}");
    // the blocking as its own canon would feed itself: the run refuses (why the old fixtures were wrong for the proof)
    let mut wrong = doc.clone();
    wrong["scenes"][0]["canon"] = json!("blocking");
    let inputs = driver::inputs(&wrong, CHAPTER, SLOT.0, SLOT.1, None, None).unwrap();
    assert!(inputs.refusals.iter().any(|r| r.contains("the canon cannot feed itself")), "{:?}", inputs.refusals);
}

#[test]
fn one_run_blocks_all_seven_shots_then_one_shot_runs_alone_and_an_upload_lands_beside() {
    let mut doc = proof();
    // cast and set are this scene's: an overwrite on the instance, the master untouched
    let cast = Command::SetText { spore: "cast".into(), text: "character:plf, character:catpope; location:village".into() };
    assert!(story::canvas_edit(&mut doc, CHAPTER, SLOT.0, SLOT.1, &cast).unwrap());
    assert_eq!(story::canvas_doc(&doc, "generator:script-to-scene").unwrap().unwrap().spores.iter().find(|s| s.id == "cast").and_then(builtin::prompt_text), Some(""));
    let refused = driver::inputs(&doc, CHAPTER, SLOT.0, SLOT.1, None, None).unwrap();
    assert_eq!(refused.refusals.len(), 7, "{{extra}} has no value for any shot yet: {:?}", refused.refusals);
    // a line for each shot (U18): most stay empty
    for (i, shot) in SHOTS.iter().enumerate() {
        let line = if i == 1 { "Keep PLF small against the village." } else { "" };
        story::set_own(&mut doc, SLOT.0, SLOT.1, "extra", Some(shot), line).unwrap();
    }

    let whole = driver::inputs(&doc, CHAPTER, SLOT.0, SLOT.1, None, None).unwrap();
    assert!(whole.refusals.is_empty(), "{:?}", whole.refusals);
    assert_eq!(whole.producer.as_deref(), Some("driver"));
    let texts: Vec<&str> = whole.prompts.iter().filter(|p| p.spore == "prompt").map(|p| p.text.as_str()).collect();
    assert_eq!(texts.len(), 7);
    assert_eq!(texts[1], "Handlung 2. Keep PLF small against the village.");
    let driven = driver::drive(&mut doc, CHAPTER, SLOT.0, SLOT.1, None, None, vec![passed("scene:catpope-3-25-blocking@2")]).unwrap();
    assert_eq!((driven.versions.clone(), driven.picked.clone()), (vec!["result.1".to_string()], Some("result.1".to_string())));

    // one shot gets its own extra line and runs alone: only its prompt, the rest from the picked version
    assert!(story::set_own(&mut doc, SLOT.0, SLOT.1, "extra", Some("sb-25-3"), "PLF keeps left of the well.").unwrap());
    let one = driver::inputs(&doc, CHAPTER, SLOT.0, SLOT.1, None, Some("sb-25-3")).unwrap();
    assert!(one.refusals.is_empty(), "{:?}", one.refusals);
    let shot: Vec<&str> = one.prompts.iter().filter(|p| p.spore == "prompt").map(|p| p.text.as_str()).collect();
    assert_eq!(shot, ["Handlung 3. PLF keeps left of the well."]);
    assert_eq!(one.rest.as_deref(), Some("result.1"));
    assert_eq!(one.rest_result.as_ref().map(|a| a.work.as_str()), Some("scene:catpope-3-25-blocking@2"));
    let alone = driver::drive(&mut doc, CHAPTER, SLOT.0, SLOT.1, None, Some("sb-25-3"), vec![passed("scene:catpope-3-25-blocking@3")]).unwrap();
    assert_eq!(alone.picked.as_deref(), Some("result.2"));

    // a designer's upload through the instructions lands as a version beside them, and the pick by hand goes back
    let designer = sp::End { spore: "designer".into(), port: "events".into() };
    let upload = driver::inputs(&doc, CHAPTER, SLOT.0, SLOT.1, Some(&designer), None).unwrap();
    assert_eq!(upload.producer.as_deref(), Some("instructions"));
    let landed = driver::drive(&mut doc, CHAPTER, SLOT.0, SLOT.1, Some(&designer), None, vec![passed("scene:catpope-3-25-blocking@4")]).unwrap();
    assert_eq!(landed.versions, ["result.3"]);
    assert!(driver::pick(&mut doc, CHAPTER, SLOT.0, SLOT.1, 2, None).unwrap());
    let view = driver::view(&doc, CHAPTER, SLOT.0, SLOT.1).unwrap();
    assert_eq!(view.versions.len(), 3);
    assert_eq!(view.picked.as_deref(), Some("result.2"));
    // the stage shows the picked version's scene
    assert_eq!(story::shown(&doc, CHAPTER, SLOT.0, SLOT.1).unwrap().as_deref(), Some("scene:catpope-3-25-blocking@3"));
    assert_eq!(story::shown(&chapter(), CHAPTER, SLOT.0, SLOT.1).unwrap().as_deref(), Some("scene:catpope-3-25-blocking"));
}
