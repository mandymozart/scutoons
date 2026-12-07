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
