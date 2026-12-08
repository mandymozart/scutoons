// #1180 unit 4: the canvas tab and New master (MASTERS.md rules 7 and 8).
use deck_space::masters::{self, Bundle};
use deck_space::placement_edit::Entries;
use serde_json::json;

use super::story::{self, pinned, tab};
use super::tests_prompt::{master_in_two_slots, texts, CHAPTER, MASTER};
use crate::authoring::{edit::Command, Use, LIBRARY};
use crate::builtin;

const SLOT: (&str, &str) = ("story-25", "render");
const NEW: &str = "generator:night-walk";

fn noir() -> Bundle {
    masters::new_bundle(&[], "Cat Pope noir").unwrap()
}

#[test]
fn the_tab_says_what_the_canvas_is() {
    let mut doc = master_in_two_slots();
    let read = |doc: &serde_json::Value| tab::tab(doc, CHAPTER, SLOT.0, SLOT.1).unwrap().unwrap();
    let instance = read(&doc);
    assert_eq!((instance.label.as_str(), instance.holds, instance.master_name.as_str()), ("Instance of Shot master", tab::Holds::Instance, "Shot master 2"));
    story::clone_for_slot(&mut doc, CHAPTER, SLOT.0, SLOT.1).unwrap();
    assert_eq!(read(&doc).holds, tab::Holds::Copy);
    story::weave_for_slot(&mut doc, CHAPTER, SLOT.0, SLOT.1).unwrap();
    assert_eq!((read(&doc).holds, read(&doc).label), (tab::Holds::Own, "Own canvas".into()));
}

#[test]
fn new_master_puts_the_canvas_as_used_here_into_a_bundle_and_the_canvas_is_its_first_instance() {
    let mut doc = master_in_two_slots();
    story::set_own(&mut doc, SLOT.0, SLOT.1, "extra", None, "slow").unwrap();
    let hand = crate::registry::shipped().into_iter().find(|c| c.id == "event:hand").unwrap();
    let add = Command::Add { spore: Box::new(builtin::candidate_spore(&hand, "cue", MASTER)), at: protocol::spore_network::Point { x: 1.0, y: 2.0 }, join: None };
    for command in [Command::SetText { spore: "prompt".into(), text: "{action}, at night. {extra}".into() }, add] {
        assert!(story::canvas_edit(&mut doc, CHAPTER, SLOT.0, SLOT.1, &command).unwrap());
    }
    let said = texts(&doc, SLOT.0, SLOT.1);
    let made = tab::new_master(&mut doc, CHAPTER, SLOT, ("night-walk", "Night walk"), &noir(), &[], &[MASTER.into()]).unwrap();
    assert_eq!((made.master.id.as_str(), made.master.home.as_str(), made.master.version), (NEW, LIBRARY, 1));
    assert!(made.master.spores.iter().any(|s| s.id == "cue"), "the addition is the master's");
    assert_eq!(made.master.spores.iter().find_map(builtin::prompt_text), Some("{action}, at night. {extra}"), "and the overwrite");
    assert_eq!(made.bundle.masters, [NEW]);
    // its first instance: nothing of its own over it but its values, no pin while the master is a draft
    assert_eq!(story::canvas(&doc, SLOT.0, SLOT.1), Some(NEW));
    assert_eq!(story::canvas_use(&doc, CHAPTER, SLOT.0, SLOT.1).unwrap(), Some(Use::Instance));
    assert_eq!(story::canvas_label(&doc, CHAPTER, SLOT.0, SLOT.1).unwrap(), Some("Instance of Night walk".into()));
    assert!(story::overwrites(&doc, CHAPTER, SLOT.0, SLOT.1).unwrap().is_empty() && story::additions(&doc, CHAPTER, SLOT.0, SLOT.1).unwrap().is_empty());
    assert_eq!(texts(&doc, SLOT.0, SLOT.1), said);
    assert_eq!(pinned::pin(&doc, SLOT.0, SLOT.1).unwrap(), None);
    assert_eq!(story::canvas(&doc, "story-26", "film"), Some(MASTER), "the other instance keeps its master");
    // published as it is: the version is offered and, with nothing to ask, pins at once
    let published = json!({ "id": "night-walk", "version": "00000000000000b1", "data": made.master });
    let offered = pinned::update(&doc, SLOT.0, SLOT.1, &Entries::from([(NEW.to_string(), published)])).unwrap().unwrap();
    assert!(offered.first);
    assert!(pinned::take_version(&mut doc, CHAPTER, SLOT.0, SLOT.1, &offered.placement).unwrap());
    assert_eq!(pinned::pin(&doc, SLOT.0, SLOT.1).unwrap().unwrap().version, "00000000000000b1");
    assert_eq!(texts(&doc, SLOT.0, SLOT.1), said);
}

#[test]
fn a_taken_id_and_a_shipped_bundle_make_no_master_and_a_shipped_canvas_may_become_one() {
    let mut doc = master_in_two_slots();
    let before = doc.clone();
    let shipped = Bundle { factory: true, ..noir() };
    let mut make = |id: &str, bundle: &Bundle, known: &[String]| tab::new_master(&mut doc, CHAPTER, SLOT, (id, "Night walk"), bundle, &[], known);
    for taken in [MASTER.trim_start_matches("generator:"), "render", "night-walk"] {
        assert!(make(taken, &noir(), &[NEW.into()]).unwrap_err().contains("taken"), "{taken}");
    }
    assert!(make("Night walk", &noir(), &[]).is_err());
    assert!(make("night-walk", &shipped, &[]).unwrap_err().contains("read only"));
    assert_eq!(doc, before);
    story::use_as_instance(&mut doc, SLOT.0, SLOT.1, builtin::RENDER).unwrap();
    let made = tab::new_master(&mut doc, CHAPTER, SLOT, ("night-walk", "Night walk"), &noir(), &[], &[]).unwrap();
    assert_eq!(made.master.clone_of.map(|of| of.canvas), Some(builtin::RENDER.into()), "changed through a copy; the shipped one stays");
}
