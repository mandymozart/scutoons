// #1180 unit 1: an instance's overwrites over its master (MASTERS.md rule 7) – a prompt's text, a declared name, a
// place – kept on the use, marked when the master moves under them, taken back to the master's again.
use deck_space::scene_based::Marked;
use protocol::spore_network::Point;

use super::story::{self, TakeBack};
use super::tests_prompt::{master_in_two_slots, texts, CHAPTER, MASTER};
use crate::authoring::{self, edit::Command, LIBRARY};

fn set_text(text: &str) -> Command {
    Command::SetText { spore: "prompt".into(), text: text.into() }
}

/// The master changed at its home in the Library, as its own editor changes it.
fn change_master(doc: &mut serde_json::Value, command: &Command) {
    let mut master = story::canvas_doc(doc, MASTER).unwrap().unwrap();
    let check = story::project(doc, CHAPTER, "story-25", "render", "render").unwrap();
    assert!(master.edit(LIBRARY, &check, command).unwrap());
    authoring::store(doc, &master).unwrap();
}

fn render_texts(doc: &serde_json::Value) -> Vec<String> {
    texts(doc, "story-25", "render").into_iter().map(|(_, text)| text).collect()
}

#[test]
fn a_prompt_changed_on_an_instance_is_its_overwrite_marked_and_taken_back() {
    let mut doc = master_in_two_slots();
    assert!(story::set_own(&mut doc, "story-25", "render", "extra", None, "slow").unwrap());
    assert!(story::set_own(&mut doc, "story-26", "film", "extra", None, "wide").unwrap());
    let version = story::canvas_doc(&doc, MASTER).unwrap().unwrap().version;

    assert!(story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &set_text("{action}, at night. {extra}")).unwrap());
    assert_eq!(render_texts(&doc), ["PLF walks in, at night. slow", "The cat looks up, at night. slow"]);
    // the master and the other instance are untouched; the slot is still an instance
    assert_eq!(story::canvas_doc(&doc, MASTER).unwrap().unwrap().version, version);
    assert_eq!(texts(&doc, "story-26", "film"), [(Some("26-1".to_string()), "Rain starts. wide".to_string())]);
    assert_eq!(story::canvas_label(&doc, CHAPTER, "story-25", "render").unwrap(), Some("Instance of Shot master".into()));
    let marked = story::overwrites(&doc, CHAPTER, "story-25", "render").unwrap();
    assert_eq!(marked.len(), 1);
    assert_eq!(marked[0].spore.as_deref(), Some("prompt"));
    assert_eq!(marked[0].mark, None);

    // the master moves on under the overwrite: it holds, marked with the master's value now
    change_master(&mut doc, &set_text("{action}. {extra}!"));
    assert_eq!(render_texts(&doc), ["PLF walks in, at night. slow", "The cat looks up, at night. slow"]);
    assert_eq!(texts(&doc, "story-26", "film"), [(Some("26-1".to_string()), "Rain starts. wide!".to_string())]);
    let marked = story::overwrites(&doc, CHAPTER, "story-25", "render").unwrap();
    assert_eq!(marked[0].mark, Some(Marked::Changed { now: Some(serde_json::json!("{action}. {extra}!")) }));

    // taken back: the master's again
    assert!(story::take_back(&mut doc, CHAPTER, "story-25", "render", &TakeBack::Spore("prompt".into())).unwrap());
    assert!(!story::take_back(&mut doc, CHAPTER, "story-25", "render", &TakeBack::Spore("prompt".into())).unwrap());
    assert_eq!(render_texts(&doc), ["PLF walks in. slow!", "The cat looks up. slow!"]);
    assert!(story::overwrites(&doc, CHAPTER, "story-25", "render").unwrap().is_empty());
}

#[test]
fn setting_the_master_s_value_again_takes_the_overwrite_back() {
    let mut doc = master_in_two_slots();
    assert!(story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &set_text("{action}")).unwrap());
    assert_eq!(story::overwrites(&doc, CHAPTER, "story-25", "render").unwrap().len(), 1);
    assert!(story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &set_text("{action}. {extra}")).unwrap());
    assert!(story::overwrites(&doc, CHAPTER, "story-25", "render").unwrap().is_empty());
    // the same text again changes nothing; a text the engine cannot read is refused as at home
    assert!(!story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &set_text("{action}. {extra}")).unwrap());
    assert!(story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &set_text("{upper(action)}")).is_err());
}

#[test]
fn a_name_declared_on_an_instance_is_its_own_and_the_master_keeps_its_names() {
    let mut doc = master_in_two_slots();
    let declare = Command::Declare { name: "mood".into(), declared: true };
    assert!(story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &declare).unwrap());
    assert!(story::declared(&doc, "story-25", "render").unwrap().contains("mood"));
    assert!(!story::declared(&doc, "story-26", "film").unwrap().contains("mood"));
    assert_eq!(story::canvas_doc(&doc, MASTER).unwrap().unwrap().variables.iter().collect::<Vec<_>>(), ["extra"]);
    assert!(story::set_own(&mut doc, "story-25", "render", "mood", None, "grim").unwrap());
    assert!(story::set_own(&mut doc, "story-26", "film", "mood", None, "grim").is_err());
    // taking the name back by its place: the master's names again
    assert!(story::take_back(&mut doc, CHAPTER, "story-25", "render", &TakeBack::At(vec!["variables".into()])).unwrap());
    assert!(!story::declared(&doc, "story-25", "render").unwrap().contains("mood"));
    // a name the master declares, taken out on the instance, is an overwrite too (an empty set of its own)
    let drop = Command::Declare { name: "extra".into(), declared: false };
    assert!(story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &drop).unwrap());
    assert!(story::declared(&doc, "story-25", "render").unwrap().is_empty());
    assert_eq!(story::overwrites(&doc, CHAPTER, "story-25", "render").unwrap()[0].mark, None);
}

#[test]
fn an_overwrite_whose_spore_left_the_master_is_kept_marked_and_not_read() {
    let mut doc = master_in_two_slots();
    assert!(story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &set_text("{action}")).unwrap());
    assert!(story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &Command::Move {
        at: vec![("prompt".into(), Point { x: 2.0, y: 5.0 })],
    }).unwrap());
    assert_eq!(story::overwrites(&doc, CHAPTER, "story-25", "render").unwrap().len(), 2);
    change_master(&mut doc, &Command::Remove { ids: vec!["prompt".into()] });
    let marked = story::overwrites(&doc, CHAPTER, "story-25", "render").unwrap();
    assert!(marked.iter().all(|o| o.mark == Some(Marked::Gone)), "{marked:?}");
    assert!(texts(&doc, "story-25", "render").is_empty());
    let weave = story::project(&doc, CHAPTER, "story-25", "render", "render").unwrap();
    assert!(!weave.spores.iter().any(|spore| spore.id == "prompt"));
}

#[test]
fn a_copy_takes_the_instance_s_overwrites_as_its_own_weave() {
    let mut doc = master_in_two_slots();
    assert!(story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &set_text("{action}, close")).unwrap());
    let copy = story::clone_for_slot(&mut doc, CHAPTER, "story-25", "render").unwrap().unwrap();
    assert!(story::overwrites(&doc, CHAPTER, "story-25", "render").unwrap().is_empty());
    let stored = story::canvas_doc(&doc, &copy).unwrap().unwrap();
    let prompt = stored.spores.iter().find(|spore| spore.id == "prompt").unwrap();
    assert_eq!(crate::builtin::prompt_text(prompt), Some("{action}, close"));
    assert_eq!(render_texts(&doc), ["PLF walks in, close", "The cat looks up, close"]);
    // pointed at the master anew, the slot is a fresh instance: nothing of its own
    assert!(story::canvas_edit(&mut doc, CHAPTER, "story-26", "film", &set_text("{action}")).unwrap());
    assert!(story::use_as_instance(&mut doc, "story-26", "film", crate::builtin::RENDER).unwrap());
    assert!(story::use_as_instance(&mut doc, "story-26", "film", MASTER).unwrap());
    assert!(story::overwrites(&doc, CHAPTER, "story-26", "film").unwrap().is_empty());
}

// #1180 unit 2: a spore added on an instance, and the wires to and from it, lie over the master as additions of the use.

fn by_hand_spore(id: &str) -> protocol::spore_network::Spore {
    let candidate = crate::builtin::candidates().into_iter().find(|c| c.id == "event:hand").unwrap();
    crate::builtin::candidate_spore(&candidate, id, MASTER)
}

fn add(id: &str) -> Command {
    Command::Add { spore: Box::new(by_hand_spore(id)), at: Point { x: 1.0, y: 2.0 }, join: None }
}

fn wire_to_render(from: &str) -> Command {
    Command::Connect {
        from: protocol::spore_network::End { spore: from.into(), port: "events".into() },
        to: protocol::spore_network::End { spore: "render".into(), port: "start".into() },
    }
}

fn spores_of(doc: &serde_json::Value, scene: &str, rep: &str) -> Vec<String> {
    story::project(doc, CHAPTER, scene, rep, rep).unwrap().spores.into_iter().map(|spore| spore.id).collect()
}

fn added_wire(doc: &serde_json::Value) -> Option<String> {
    story::additions(doc, CHAPTER, "story-25", "render").unwrap().into_iter().find_map(|a| a.thread)
}

#[test]
fn a_spore_added_on_an_instance_lies_over_the_master_and_stays_through_a_newer_version() {
    let mut doc = master_in_two_slots();
    let master = story::canvas_doc(&doc, MASTER).unwrap().unwrap();
    assert!(story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &add("cue")).unwrap());
    assert!(story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &wire_to_render("cue")).unwrap());
    // the master and the other instance are untouched; the slot is still an instance
    assert_eq!(story::canvas_doc(&doc, MASTER).unwrap().unwrap(), master);
    assert!(spores_of(&doc, "story-25", "render").contains(&"cue".to_string()));
    assert!(!spores_of(&doc, "story-26", "film").contains(&"cue".to_string()));
    assert_eq!(story::canvas_label(&doc, CHAPTER, "story-25", "render").unwrap(), Some("Instance of Shot master".into()));
    let weave = story::project(&doc, CHAPTER, "story-25", "render", "render").unwrap();
    assert_eq!(weave.canvas.and_then(|c| c.placed).and_then(|p| p.get("cue").cloned()), Some(Point { x: 1.0, y: 2.0 }));
    assert!(weave.threads.iter().any(|t| t.from.spore == "cue" && t.to.spore == "render"));
    let added = story::additions(&doc, CHAPTER, "story-25", "render").unwrap();
    assert_eq!(added.len(), 2, "{added:?}");
    assert!(added.iter().all(|a| !a.clash && !a.broken));
    // its place is the addition's, not an overwrite of the master's
    assert!(story::overwrites(&doc, CHAPTER, "story-25", "render").unwrap().is_empty());

    // the master moves on: the addition stays
    change_master(&mut doc, &set_text("{action}!"));
    assert!(spores_of(&doc, "story-25", "render").contains(&"cue".to_string()));
    assert!(added_wire(&doc).is_some());

    // its own wire is the use's to cut and draw again; the master's own weave stays refused
    let wire = added_wire(&doc).unwrap();
    assert!(story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &Command::Cut { thread: wire }).unwrap());
    assert!(added_wire(&doc).is_none());
    assert!(story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &wire_to_render("cue")).unwrap());
    let master_wire = master.threads[0].id.clone();
    assert_eq!(
        story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &Command::Cut { thread: master_wire }),
        Err(authoring::edit::CLONE_FIRST.into())
    );
    assert_eq!(
        story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &Command::Remove { ids: vec!["cue".into(), "prompt".into()] }),
        Err(authoring::edit::CLONE_FIRST.into())
    );
    // taking the added spore out takes its wire and its place with it: nothing of it is left
    assert!(story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &Command::Remove { ids: vec!["cue".into()] }).unwrap());
    assert!(story::additions(&doc, CHAPTER, "story-25", "render").unwrap().is_empty());
    assert!(story::results(&doc, CHAPTER, "story-25", "render").unwrap().unwrap().over(MASTER).is_empty());
}

#[test]
fn an_added_spore_whose_id_the_master_takes_is_kept_apart_and_its_broken_wire_marked() {
    let mut doc = master_in_two_slots();
    assert!(story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &add("cue")).unwrap());
    assert!(story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &add("cue-2")).unwrap());
    assert!(story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &wire_to_render("cue-2")).unwrap());
    // the master takes the id `cue` and loses `render`
    let mut master = story::canvas_doc(&doc, MASTER).unwrap().unwrap();
    master.spores.push(by_hand_spore("cue"));
    master.spores.retain(|spore| spore.id != "render");
    authoring::store(&mut doc, &master).unwrap();
    let added = story::additions(&doc, CHAPTER, "story-25", "render").unwrap();
    assert!(added.iter().any(|a| a.spore.as_deref() == Some("cue") && a.clash), "{added:?}");
    assert!(added.iter().any(|a| a.thread.is_some() && a.broken), "{added:?}");
    assert_eq!(spores_of(&doc, "story-25", "render").iter().filter(|id| *id == "cue").count(), 1);
    // taken back, the master's `cue` is the only one
    assert!(story::take_back(&mut doc, CHAPTER, "story-25", "render", &TakeBack::Spore("cue".into())).unwrap());
    assert!(!story::additions(&doc, CHAPTER, "story-25", "render").unwrap().iter().any(|a| a.spore.as_deref() == Some("cue")));
}

#[test]
fn a_copy_takes_the_instance_s_additions_as_its_own_weave() {
    let mut doc = master_in_two_slots();
    assert!(story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &add("cue")).unwrap());
    assert!(story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &wire_to_render("cue")).unwrap());
    let copy = story::clone_for_slot(&mut doc, CHAPTER, "story-25", "render").unwrap().unwrap();
    let stored = story::canvas_doc(&doc, &copy).unwrap().unwrap();
    assert!(stored.spores.iter().any(|spore| spore.id == "cue"));
    assert!(stored.threads.iter().any(|t| t.from.spore == "cue"));
    assert!(story::additions(&doc, CHAPTER, "story-25", "render").unwrap().is_empty());
}

#[test]
fn the_driver_s_edit_lays_overwrites_and_additions_over_the_master_as_the_editor_does() {
    let mut doc = master_in_two_slots();
    let master = story::canvas_doc(&doc, MASTER).unwrap().unwrap();
    for command in [add("cue"), set_text("{action}")] {
        let request = serde_json::json!({ "op": "edit", "scene": "story-25", "representation": "render", "command": command });
        let answer = story::driver::request(&mut doc, CHAPTER, serde_json::from_value(request).unwrap()).unwrap();
        assert_eq!(answer["changed"], true);
    }
    assert_eq!(story::canvas_doc(&doc, MASTER).unwrap().unwrap(), master);
    assert_eq!(story::additions(&doc, CHAPTER, "story-25", "render").unwrap().len(), 1);
    assert_eq!(story::overwrites(&doc, CHAPTER, "story-25", "render").unwrap().len(), 1);
    // its view reads the prompt as the use reads it; the document it shows is the master's
    let view = story::driver::view(&doc, CHAPTER, "story-25", "render").unwrap();
    assert!(view.prompts.iter().all(|p| p.text == "PLF walks in" || p.text == "The cat looks up"), "{:?}", view.prompts);
    assert!(!view.document.unwrap().spores.iter().any(|spore| spore.id == "cue"));
}
