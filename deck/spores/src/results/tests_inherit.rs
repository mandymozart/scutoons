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
    let candidate = crate::registry::shipped().into_iter().find(|c| c.id == "event:hand").unwrap();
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

    // its own wire is the use's to cut and draw again; the master's own weave makes a copy (below)
    let wire = added_wire(&doc).unwrap();
    assert!(story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &Command::Cut { thread: wire }).unwrap());
    assert!(added_wire(&doc).is_none());
    assert!(story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &wire_to_render("cue")).unwrap());
    let master_wire = master.threads[0].id.clone();
    for change in [Command::Cut { thread: master_wire }, Command::Remove { ids: vec!["cue".into(), "prompt".into()] }] {
        let mut copied = doc.clone();
        assert!(story::canvas_edit(&mut copied, CHAPTER, "story-25", "render", &change).unwrap());
        assert_ne!(story::canvas(&copied, "story-25", "render"), Some(MASTER), "{change:?}");
    }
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

// #1180 unit 3: a change of the master's own spores or wires on an instance makes its canvas a copy.

fn ends(from: (&str, &str), to: (&str, &str)) -> (protocol::spore_network::End, protocol::spore_network::End) {
    let end = |(spore, port): (&str, &str)| protocol::spore_network::End { spore: spore.into(), port: port.into() };
    (end(from), end(to))
}

#[test]
fn a_change_of_the_master_s_own_weave_lands_on_a_copy_with_overwrites_and_additions_folded_in() {
    let mut start = master_in_two_slots();
    for command in [set_text("{action}, close"), add("cue"), wire_to_render("cue")] {
        assert!(story::canvas_edit(&mut start, CHAPTER, "story-25", "render", &command).unwrap());
    }
    let master = story::canvas_doc(&start, MASTER).unwrap().unwrap();
    let wire = |from: &str, to: &str| master.threads.iter().find(|t| t.from.spore == from && t.to.spore == to).unwrap().id.clone();
    let (from, to) = ends(("by-hand", "events"), ("pick", "pick"));
    let changes = [
        Command::Remove { ids: vec!["by-hand".into()] },
        Command::Cut { thread: wire("by-hand", "render") },
        Command::Connect { from, to: to.clone() },
        Command::Reconnect { thread: wire("by-hand", "render"), to },
    ];
    for change in changes {
        let mut doc = start.clone();
        assert!(story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &change).unwrap(), "{change:?}");
        let id = story::canvas(&doc, "story-25", "render").unwrap().to_string();
        let copy = story::canvas_doc(&doc, &id).unwrap().unwrap();
        // named after its slot, its note the master's name and version
        assert_eq!(copy.name, "render");
        let label = format!("copy of Shot master v{}", master.version);
        assert_eq!(story::canvas_label(&doc, CHAPTER, "story-25", "render").unwrap(), Some(label));
        // folded in: the overwritten prompt, the added spore, its wire and its place; nothing lies over the copy
        assert_eq!(render_texts(&doc), ["PLF walks in, close", "The cat looks up, close"]);
        assert!(copy.spores.iter().any(|spore| spore.id == "cue"));
        assert!(copy.threads.iter().any(|t| t.from.spore == "cue" && t.to.spore == "render"));
        assert_eq!(copy.layout.as_ref().and_then(|l| l.placed.as_ref()).and_then(|p| p.get("cue")), Some(&Point { x: 1.0, y: 2.0 }));
        assert!(story::results(&doc, CHAPTER, "story-25", "render").unwrap().unwrap().over(&id).is_empty());
        // the change is the copy's alone: the master and its other instance are untouched
        assert_eq!(story::canvas_doc(&doc, MASTER).unwrap().unwrap(), master, "{change:?}");
        assert_eq!(story::canvas(&doc, "story-26", "film"), Some(MASTER));
        match &change {
            Command::Remove { .. } => assert!(!copy.spores.iter().any(|spore| spore.id == "by-hand")),
            Command::Cut { thread } => assert!(!copy.threads.iter().any(|t| t.id == *thread)),
            Command::Connect { from, to } => assert!(copy.threads.iter().any(|t| t.from == *from && t.to == *to)),
            Command::Reconnect { thread, to } => assert!(copy.threads.iter().any(|t| t.id == *thread && t.to == *to)),
            _ => unreachable!(),
        }
        // the copy is at home: the next change makes no second one
        assert!(story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &Command::Remove { ids: vec!["cue".into()] }).unwrap());
        assert_eq!(story::canvas(&doc, "story-25", "render"), Some(id.as_str()));
    }
}

#[test]
fn a_weave_change_that_changes_nothing_or_is_refused_makes_no_copy() {
    let mut doc = master_in_two_slots();
    let before = doc.clone();
    let wire = story::canvas_doc(&doc, MASTER).unwrap().unwrap().threads[0].clone();
    for nothing in [
        Command::Remove { ids: vec!["no-such-spore".into()] },
        Command::Remove { ids: Vec::new() },
        Command::Cut { thread: "no-such-wire".into() },
        Command::Reconnect { thread: wire.id.clone(), to: wire.to.clone() },
    ] {
        assert_eq!(story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &nothing), Ok(false), "{nothing:?}");
    }
    let (from, to) = ends(("by-hand", "events"), ("render", "scene"));
    for refused in [Command::Remove { ids: vec!["output".into()] }, Command::Connect { from, to }] {
        assert!(story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &refused).is_err(), "{refused:?}");
    }
    assert_eq!(doc, before);
}

#[test]
fn an_added_wire_moved_between_two_of_the_master_s_spores_makes_the_copy() {
    let mut doc = master_in_two_slots();
    // an added Render started by the master's own "by hand"
    let candidate = crate::registry::shipped().into_iter().find(|c| c.id == "render").unwrap();
    let second = crate::builtin::candidate_spore(&candidate, "second", MASTER);
    let (from, to) = ends(("by-hand", "events"), ("second", "start"));
    for command in [Command::Add { spore: Box::new(second), at: Point { x: 1.0, y: 2.0 }, join: None }, Command::Connect { from, to }] {
        assert!(story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &command).unwrap());
    }
    assert_eq!(story::canvas(&doc, "story-25", "render"), Some(MASTER));
    let (_, to) = ends(("by-hand", "events"), ("pick", "pick"));
    let moved = Command::Reconnect { thread: added_wire(&doc).unwrap(), to };
    assert!(story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &moved).unwrap());
    assert_ne!(story::canvas(&doc, "story-25", "render"), Some(MASTER));
}

#[test]
fn a_copy_made_by_a_change_keeps_the_broken_wires_and_the_listeners_the_use_switched_on() {
    let mut doc = master_in_two_slots();
    let heard = story::listen_address(CHAPTER, "story-26", "film", "canvas.failed");
    let outside = crate::builtin::candidate_spore(&crate::builtin::address_candidate(&heard, "Film failed"), "outside", MASTER);
    assert!(story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &Command::Add {
        spore: Box::new(outside.clone()), at: Point { x: 1.0, y: 2.0 }, join: None,
    }).unwrap());
    assert!(story::switch_listener(&mut doc, CHAPTER, "story-25", "render", "outside").unwrap());
    // the master loses its "by hand": its wire is broken there
    change_master(&mut doc, &Command::Remove { ids: vec!["by-hand".into()] });
    let broken = story::canvas_doc(&doc, MASTER).unwrap().unwrap().threads.iter().find(|t| t.from.spore == "by-hand").unwrap().id.clone();
    let mut other = doc.clone();
    assert!(story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &Command::Remove { ids: vec!["prompt".into()] }).unwrap());
    let copy = story::canvas_doc(&doc, story::canvas(&doc, "story-25", "render").unwrap()).unwrap().unwrap();
    assert!(copy.threads.iter().any(|t| t.id == broken), "a broken wire stays the broken wire it is");
    assert!(story::listener_on(&doc, CHAPTER, "story-25", "render", &outside).unwrap());
    // cutting the master's broken wire is a change of its weave like any other
    assert!(story::canvas_edit(&mut other, CHAPTER, "story-25", "render", &Command::Cut { thread: broken.clone() }).unwrap());
    let copy = story::canvas_doc(&other, story::canvas(&other, "story-25", "render").unwrap()).unwrap().unwrap();
    assert!(!copy.threads.iter().any(|t| t.id == broken));
}

#[test]
fn taking_back_a_master_s_spore_keeps_the_wire_drawn_to_it_and_an_added_wire_is_taken_back_alone() {
    let mut doc = master_in_two_slots();
    let place = Command::Move { at: vec![("render".into(), Point { x: 7.0, y: 7.0 })] };
    for command in [add("cue"), wire_to_render("cue"), place] {
        assert!(story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &command).unwrap());
    }
    let take_back = |doc: &mut serde_json::Value, which| story::take_back(doc, CHAPTER, "story-25", "render", &which).unwrap();
    assert!(take_back(&mut doc, TakeBack::Spore("render".into())));
    assert!(story::overwrites(&doc, CHAPTER, "story-25", "render").unwrap().is_empty());
    let wire = added_wire(&doc).expect("the use's wire to the master's render stays");
    assert!(take_back(&mut doc, TakeBack::Thread(wire.clone())));
    assert!(!take_back(&mut doc, TakeBack::Thread(wire)));
    assert!(added_wire(&doc).is_none());
    assert!(spores_of(&doc, "story-25", "render").contains(&"cue".to_string()), "its spore stays");
}

#[test]
fn line_and_hold_set_on_an_instance_are_its_overwrites_and_render_reads_them() {
    use deck_space::look::ink::Controls;
    let mut doc = master_in_two_slots();
    let set = |item: &str, value: f64| Command::SetValue { spore: "render".into(), item: item.into(), value };
    let controls = |doc: &serde_json::Value, scene: &str, slot: &str| {
        let weave = story::project(doc, CHAPTER, scene, slot, slot).unwrap();
        crate::builtin::ink_controls(weave.spores.iter().find(|s| s.id == "render").unwrap())
    };
    assert_eq!(controls(&doc, "story-25", "render"), Controls::default(), "the shipped Render draws the defaults");
    let version = story::canvas_doc(&doc, MASTER).unwrap().unwrap().version;

    assert!(story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &set("hold", 2.0)).unwrap());
    assert!(story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &set("line", 4.0)).unwrap());
    assert_eq!(controls(&doc, "story-25", "render"), Controls::new(4.0, 2));
    // the master and the other instance keep the defaults; the slot is still an instance with two overwrites
    assert_eq!(controls(&doc, "story-26", "film"), Controls::default());
    assert_eq!(story::canvas_doc(&doc, MASTER).unwrap().unwrap().version, version);
    assert_eq!(story::canvas_label(&doc, CHAPTER, "story-25", "render").unwrap(), Some("Instance of Shot master".into()));
    assert_eq!(story::overwrites(&doc, CHAPTER, "story-25", "render").unwrap().len(), 2);

    // the same value changes nothing; out of its range or no control is refused
    assert!(!story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &set("hold", 2.0)).unwrap());
    assert_eq!(story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &set("hold", 5.0)).unwrap_err(), "Hold takes 1 to 4.");
    assert_eq!(story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &set("line", f64::NAN)).unwrap_err(), "Line takes 0 to 8.");
    assert!(story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &set("scene", 1.0)).is_err());

    // taken back: the master's again
    assert!(story::take_back(&mut doc, CHAPTER, "story-25", "render", &TakeBack::Spore("render".into())).unwrap());
    assert_eq!(controls(&doc, "story-25", "render"), Controls::default());
}

/// #1225 unit 11: the Render's preset is a named text item, so an instance sets it as an overwrite and the next run
/// reads the new name; taking it back gives the master's default again.
#[test]
fn the_renders_preset_set_on_an_instance_is_its_overwrite_and_the_next_run_reads_it() {
    let mut doc = master_in_two_slots();
    let preset = |doc: &serde_json::Value, scene: &str, slot: &str| {
        let weave = story::project(doc, CHAPTER, scene, slot, slot).unwrap();
        crate::builtin::render_preset(weave.spores.iter().find(|spore| spore.id == "render").unwrap())
    };
    assert_eq!(preset(&doc, "story-25", "render"), crate::builtin::RENDER_PRESET_DEFAULT);
    let version = story::canvas_doc(&doc, MASTER).unwrap().unwrap().version;
    let at = vec![
        "spores".to_string(),
        "render".into(),
        "interface".into(),
        "items".into(),
        "preset".into(),
        "text".into(),
    ];
    let set = Command::SetItemText { spore: "render".into(), item: "preset".into(), text: "master-png".into() };

    assert!(story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &set).unwrap());
    assert_eq!(preset(&doc, "story-25", "render"), "master-png", "the run reads the chosen preset");
    // the master and the other instance are untouched; the slot is still an instance with one overwrite
    assert_eq!(preset(&doc, "story-26", "film"), crate::builtin::RENDER_PRESET_DEFAULT);
    assert_eq!(story::canvas_doc(&doc, MASTER).unwrap().unwrap().version, version);
    assert_eq!(story::canvas_label(&doc, CHAPTER, "story-25", "render").unwrap(), Some("Instance of Shot master".into()));
    let marked = story::overwrites(&doc, CHAPTER, "story-25", "render").unwrap();
    assert_eq!(marked.len(), 1);
    assert_eq!(marked[0].at, at);
    assert_eq!(marked[0].spore.as_deref(), Some("render"));
    assert_eq!(marked[0].mark, None);
    // the same text again changes nothing; an item the spore has not is refused
    assert!(!story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &set).unwrap());
    assert!(story::canvas_edit(
        &mut doc,
        CHAPTER,
        "story-25",
        "render",
        &Command::SetItemText { spore: "render".into(), item: "no-such".into(), text: "x".into() }
    )
    .is_err());

    // taken back by its place: the master's default, nothing of the use's left
    assert!(story::take_back(&mut doc, CHAPTER, "story-25", "render", &TakeBack::At(at)).unwrap());
    assert_eq!(preset(&doc, "story-25", "render"), crate::builtin::RENDER_PRESET_DEFAULT);
    assert!(story::overwrites(&doc, CHAPTER, "story-25", "render").unwrap().is_empty());
    // and one spore's whole take-back gives it back too
    assert!(story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &set).unwrap());
    assert!(story::take_back(&mut doc, CHAPTER, "story-25", "render", &TakeBack::Spore("render".into())).unwrap());
    assert_eq!(preset(&doc, "story-25", "render"), crate::builtin::RENDER_PRESET_DEFAULT);
}

