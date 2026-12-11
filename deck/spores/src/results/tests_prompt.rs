// #1177 unit 2: a prompt spore on a master, its text through the PROMPT dialect, each use's own values stored on the
// use in the chapter draft, and the run refused on a missing value or an unknown name.
use protocol::spore_network as sp;
use protocol::spore_network::Point;

use super::story;
use crate::authoring::{self, edit::Command, LIBRARY};
use crate::builtin;

pub(super) const CHAPTER: &str = "chapter:catpope:3";
pub(super) const MASTER: &str = "generator:shot-master";

/// Two story scenes with their shots, each with a video slot; both slots are instances of one master in the Library
/// that holds a prompt spore `{action}. {extra}` and declares `{extra}` its own.
pub(super) fn master_in_two_slots() -> serde_json::Value {
    let mut doc = serde_json::json!({
        "scenes": [
            { "id": "story-25", "canon": "blocking",
              "representations": [
                  { "kind": "scene", "id": "blocking", "ref": "scene:blocking-25" },
                  { "kind": "video", "id": "render", "ref": "generator:render",
                    "based": { "on": "blocking", "seen": 1 } }
              ],
              "shots": [
                  { "id": "25-1", "action": { "en": "PLF walks in" } },
                  { "id": "25-2", "action": { "en": "The cat looks up" } }
              ] },
            { "id": "story-26", "canon": "blocking",
              "representations": [
                  { "kind": "scene", "id": "blocking", "ref": "scene:blocking-26" },
                  { "kind": "video", "id": "film", "ref": "generator:render",
                    "based": { "on": "blocking", "seen": 1 } }
              ],
              "shots": [ { "id": "26-1", "action": { "en": "Rain starts" } } ] }
        ]
    });
    // the master keeps the shipped Render's source wire: its scene inlet is a required input (#1178)
    let base = builtin::Base { label: "blocking".into(), address: "scene:blocking".into(), kind: "scene".into() };
    let mut master = authoring::resolve(&doc, builtin::RENDER, Some(&base), "output").unwrap();
    master.id = MASTER.into();
    master.name = "Shot master".into();
    master.home = LIBRARY.into();
    let candidate = crate::registry::shipped().into_iter().find(|c| c.id == builtin::PROMPT).unwrap();
    master.spores.push(builtin::candidate_spore(&candidate, "prompt", MASTER));
    let check = story::project(&doc, CHAPTER, "story-25", "render", "render").unwrap();
    assert!(master.edit(LIBRARY, &check, &Command::Declare { name: "extra".into(), declared: true }).unwrap());
    assert!(master
        .edit(LIBRARY, &check, &Command::SetText { spore: "prompt".into(), text: "{action}. {extra}".into() })
        .unwrap());
    authoring::store(&mut doc, &master).unwrap();
    assert!(story::use_as_instance(&mut doc, "story-25", "render", MASTER).unwrap());
    assert!(story::use_as_instance(&mut doc, "story-26", "film", MASTER).unwrap());
    doc
}

pub(super) fn texts(doc: &serde_json::Value, scene: &str, rep: &str) -> Vec<(Option<String>, String)> {
    let prompts = story::prompts(doc, CHAPTER, scene, rep).unwrap();
    assert!(prompts.problems.is_empty(), "{:?}", prompts.problems);
    prompts.made.into_iter().map(|p| (p.part, p.text)).collect()
}

fn versions(doc: &serde_json::Value, scene: &str, rep: &str) -> usize {
    story::results(doc, CHAPTER, scene, rep).unwrap().map_or(0, |r| r.items().len())
}

fn by_hand() -> sp::End {
    sp::End { spore: "by-hand".into(), port: "events".into() }
}

#[test]
fn a_prompt_spore_holds_its_text_on_the_one_interface_and_the_master_declares_its_names() {
    let candidate = crate::registry::shipped().into_iter().find(|c| c.id == builtin::PROMPT).unwrap();
    let spore = builtin::candidate_spore(&candidate, "prompt", MASTER);
    assert!(protocol::spore_checks::interface_problems(&spore).is_empty());
    assert_eq!(builtin::prompt_text(&spore), Some(""));
    let item = &spore.interface.as_ref().unwrap().items[0];
    assert_eq!(item.kinds, Some(vec![sp::CarriedKind::Text]));
    let json = serde_json::to_value(item).unwrap();
    assert_eq!(json["text"], "", "the text travels on the interface item");

    let doc = master_in_two_slots();
    let master = story::canvas_doc(&doc, MASTER).unwrap().unwrap();
    assert_eq!(master.variables.iter().collect::<Vec<_>>(), ["extra"]);
    let check = story::project(&doc, CHAPTER, "story-25", "render", "render").unwrap();
    let mut changed = master.clone();
    // what the engine cannot read is refused when the text is set; a context name is no own name
    assert!(changed
        .edit(LIBRARY, &check, &Command::SetText { spore: "prompt".into(), text: "{upper(action)}".into() })
        .is_err());
    assert!(changed.edit(LIBRARY, &check, &Command::Declare { name: "action".into(), declared: true }).is_err());
    assert!(changed.edit(LIBRARY, &check, &Command::SetText { spore: "render".into(), text: "x".into() }).is_err());
    // an instance changes nothing of the master's weave: its prompt and names are overwrites on the use (#1180)
    assert_eq!(
        changed.edit("story:chapter:catpope:3/story-25/render", &check, &Command::Declare { name: "mood".into(), declared: true }),
        Err(authoring::edit::NOT_AT_HOME.into())
    );
    let own = changed
        .over("story:chapter:catpope:3/story-25/render", &check, &Command::Declare { name: "mood".into(), declared: true }, &Default::default())
        .unwrap()
        .unwrap();
    assert_eq!(own.overwrites.len(), 1);
    assert_eq!(own.overwrites[0].value, serde_json::json!(["extra", "mood"]));
    assert_eq!(changed.variables.iter().collect::<Vec<_>>(), ["extra"]);
}

#[test]
fn one_master_in_two_slots_gives_each_slot_and_each_shot_its_own_prompt() {
    let mut doc = master_in_two_slots();
    assert!(story::set_own(&mut doc, "story-25", "render", "extra", Some("25-1"), "slow dolly").unwrap());
    assert!(story::set_own(&mut doc, "story-25", "render", "extra", Some("25-2"), "close up").unwrap());
    assert!(story::set_own(&mut doc, "story-26", "film", "extra", None, "wide, night").unwrap());
    assert_eq!(
        texts(&doc, "story-25", "render"),
        [
            (Some("25-1".to_string()), "PLF walks in. slow dolly".to_string()),
            (Some("25-2".to_string()), "The cat looks up. close up".to_string()),
        ]
    );
    assert_eq!(texts(&doc, "story-26", "film"), [(Some("26-1".to_string()), "Rain starts. wide, night".to_string())]);

    // one shot's value changed: an overwrite on that use, the other shot and the other slot stay
    let master_before = story::canvas_doc(&doc, MASTER).unwrap().unwrap();
    assert!(story::set_own(&mut doc, "story-25", "render", "extra", Some("25-1"), "handheld").unwrap());
    assert!(!story::set_own(&mut doc, "story-25", "render", "extra", Some("25-1"), "handheld").unwrap());
    assert_eq!(texts(&doc, "story-25", "render")[0].1, "PLF walks in. handheld");
    assert_eq!(texts(&doc, "story-25", "render")[1].1, "The cat looks up. close up");
    assert_eq!(texts(&doc, "story-26", "film")[0].1, "Rain starts. wide, night");
    assert_eq!(story::canvas_doc(&doc, MASTER).unwrap().unwrap(), master_before, "never a copy: the master is untouched");
    assert_eq!(story::canvas(&doc, "story-25", "render"), Some(MASTER), "the slot stays an instance");

    // only a declared name of the slot's master, only a shot of the slot's scene
    assert!(story::set_own(&mut doc, "story-25", "render", "mood", None, "noir").is_err());
    assert!(story::set_own(&mut doc, "story-25", "render", "extra", Some("26-1"), "x").is_err());
    assert!(story::set_own(&mut doc, "story-25", "render", "action", None, "x").is_err());

    // a run with every value set starts (the stub's marked version lands)
    assert!(story::run(&mut doc, CHAPTER, "story-25", "render", &by_hand(), Point { x: 0.0, y: 0.0 }).unwrap());
    assert_eq!(versions(&doc, "story-25", "render"), 1);
}

#[test]
fn a_missing_value_or_an_unknown_name_refuses_the_run_with_no_version() {
    let mut doc = master_in_two_slots();
    // a fresh use: {extra} is declared and has no value yet – missing, not unknown
    let fresh = story::prompts(&doc, CHAPTER, "story-26", "film").unwrap();
    assert_eq!(fresh.problems.len(), 1);
    assert_eq!(fresh.problems[0].problem.code, "missing-value");
    assert_eq!(fresh.problems[0].part.as_deref(), Some("26-1"));
    assert!(story::run(&mut doc, CHAPTER, "story-26", "film", &by_hand(), Point { x: 0.0, y: 0.0 }).unwrap());
    assert_eq!(versions(&doc, "story-26", "film"), 0, "refused: no version");

    // one shot of two without its value refuses the whole run
    assert!(story::set_own(&mut doc, "story-25", "render", "extra", Some("25-1"), "slow dolly").unwrap());
    let one = story::prompts(&doc, CHAPTER, "story-25", "render").unwrap();
    assert_eq!(one.problems.iter().map(|p| p.part.as_deref()).collect::<Vec<_>>(), [Some("25-2")]);
    assert!(story::run(&mut doc, CHAPTER, "story-25", "render", &by_hand(), Point { x: 0.0, y: 0.0 }).unwrap());
    assert_eq!(versions(&doc, "story-25", "render"), 0);

    // a value taken back is missing again
    assert!(story::set_own(&mut doc, "story-26", "film", "extra", None, "wide").unwrap());
    assert!(story::prompts(&doc, CHAPTER, "story-26", "film").unwrap().problems.is_empty());
    assert!(story::clear_own(&mut doc, "story-26", "film", "extra", None).unwrap());
    assert!(!story::clear_own(&mut doc, "story-26", "film", "extra", None).unwrap());
    assert!(doc.get(story::OWN_VALUES).unwrap().get("story-26/film").is_none());

    // a typo in the master's prompt is an unknown name, with did-you-mean, and refuses too
    let mut master = story::canvas_doc(&doc, MASTER).unwrap().unwrap();
    let check = story::project(&doc, CHAPTER, "story-26", "film", "film").unwrap();
    master.edit(LIBRARY, &check, &Command::SetText { spore: "prompt".into(), text: "{action}. {extr}".into() }).unwrap();
    authoring::store(&mut doc, &master).unwrap();
    assert!(story::set_own(&mut doc, "story-26", "film", "extra", None, "wide").unwrap());
    let typo = story::prompts(&doc, CHAPTER, "story-26", "film").unwrap();
    assert_eq!(typo.problems[0].problem.code, "unknown-variable");
    assert!(typo.problems[0].problem.text.contains("Did you mean {extra}?"), "{}", typo.problems[0].problem.text);
    assert!(story::run(&mut doc, CHAPTER, "story-26", "film", &by_hand(), Point { x: 0.0, y: 0.0 }).unwrap());
    assert_eq!(versions(&doc, "story-26", "film"), 0);
}

#[test]
fn own_values_survive_a_save_and_a_reload_of_the_chapter() {
    let mut doc = master_in_two_slots();
    story::set_own(&mut doc, "story-25", "render", "extra", Some("25-1"), "slow dolly").unwrap();
    story::set_own(&mut doc, "story-25", "render", "extra", Some("25-2"), "close up").unwrap();
    story::set_own(&mut doc, "story-26", "film", "extra", None, "wide, night").unwrap();
    // the chapter's story as stored: the typed document keeps every use's values
    let typed: deck_space::story::StoryChapter = serde_json::from_value(doc.clone()).unwrap();
    assert_eq!(typed.own_values.len(), 2);
    assert_eq!(typed.own_values["story-25/render"].value("extra", Some("25-2")), Some("close up"));
    let stored = serde_json::to_value(&typed).unwrap();
    assert_eq!(stored[story::OWN_VALUES], doc[story::OWN_VALUES]);
    // saved as text and read back, the prompts are the same
    let reloaded: serde_json::Value = serde_json::from_str(&serde_json::to_string(&doc).unwrap()).unwrap();
    assert_eq!(texts(&reloaded, "story-25", "render"), texts(&doc, "story-25", "render"));
    assert_eq!(texts(&reloaded, "story-26", "film")[0].1, "Rain starts. wide, night");
}

#[test]
fn the_inspector_beside_the_canvas_reads_a_prompt_spores_lines_and_a_versions_result() {
    let mut doc = master_in_two_slots();
    // a prompt spore: the master's declared names its text reads, a line for each shot, each line's problem
    let fresh = story::spore_values(&doc, CHAPTER, "story-25", "render", "prompt").unwrap().unwrap();
    assert_eq!((fresh.label.as_str(), fresh.names.as_slice()), ("Prompt", ["extra".to_string()].as_slice()));
    assert_eq!(fresh.parts, [Some("25-1".to_string()), Some("25-2".to_string())]);
    assert_eq!(fresh.problems.iter().map(|p| (p.part.as_deref(), p.problem.code.as_str())).collect::<Vec<_>>(),
        [(Some("25-1"), "missing-value"), (Some("25-2"), "missing-value")]);
    story::set_own(&mut doc, "story-25", "render", "extra", Some("25-2"), "close up").unwrap();
    let typed = story::spore_values(&doc, CHAPTER, "story-25", "render", "prompt").unwrap().unwrap();
    assert_eq!(typed.own.value("extra", Some("25-2")), Some("close up"));
    assert_eq!(typed.problems.len(), 1);
    assert!(story::spore_values(&doc, CHAPTER, "story-25", "render", "render").unwrap().is_none(), "no prompt spore");
    assert!(story::spore_values(&doc, CHAPTER, "story-25", "blocking", "prompt").unwrap().is_none(), "no canvas");

    // a version: the item its card names and the spore that made it
    let level = story::level("story-25", "render");
    let mut results = super::Results::new(format!("story:{CHAPTER}/{level}"));
    let ticket = results
        .restart(Some(super::RunSpec {
            canvas: MASTER.into(),
            version: 3,
            from: 1,
            producer: "render".into(),
            near: Point { x: 0.0, y: 0.0 },
        }))
        .started
        .unwrap();
    let artifact = super::Artifact { work: "scene:blocking-25-v1".into(), preview: None };
    results.finish(&ticket, vec![super::Take::Passed(artifact.clone())], &super::pick::PickSpore::default());
    doc["spore_results"][level.as_str()] = serde_json::Value::String(serde_json::to_string(&results).unwrap());
    let read = story::version(&doc, CHAPTER, "story-25", "render", "result.1").unwrap().unwrap();
    assert_eq!(read.item.take.artifact(), Some(&artifact));
    assert_eq!((read.label.as_str(), read.item.made_by.run), ("Version 1", 1));
    assert_eq!(read.made_with.as_deref(), Some("Render"));
    assert!(story::version(&doc, CHAPTER, "story-25", "render", "result.2").unwrap().is_none());
    assert!(story::version(&doc, CHAPTER, "story-25", "render", "prompt").unwrap().is_none());
}
