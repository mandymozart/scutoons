// #1179 unit 3: an instance's pin (MASTERS.md rule 3). A pick pins the master's version taken, on every kind of slot; a
// master saved again leaves the instance on it and is reported as newer; the pin moves on a deliberate pick only and the
// use keeps what is its own.
use deck_space::masters::Pinned;
use deck_space::placement_edit::Entries;
use serde_json::{json, Value};

use super::story::{self, driver, pinned};
use super::tests_prompt::{master_in_two_slots, CHAPTER, MASTER};
use crate::authoring::{edit::Command, CanvasDoc};

const V1: &str = "00000000000000a1";
const V2: &str = "00000000000000a2";

/// what scene-content's `placements` answers for the master at `version`
fn entry(version: &str, master: &CanvasDoc) -> Value {
    json!({ "id": MASTER.strip_prefix("generator:").unwrap(), "version": version, "data": master })
}

fn selector(version: &str) -> String {
    format!("{MASTER}@{version}")
}

/// the master as published first and as saved again: another prompt, one version on
fn versions() -> (Value, Value) {
    let first = story::canvas_doc(&master_in_two_slots(), MASTER).unwrap().unwrap();
    let mut second = first.clone();
    driver::edit_master(&mut second, &Command::SetText { spore: "prompt".into(), text: "{action}, at night. {extra}".into() }).unwrap();
    assert_eq!(second.version, first.version + 1);
    (entry(V1, &first), entry(V2, &second))
}

/// the fixture's chapter holding no master yet, with a page and a shot that have picture slots
fn chapter() -> Value {
    let mut doc = master_in_two_slots();
    doc.as_object_mut().unwrap().remove("canvases");
    for (scene, slot) in [("story-25", "render"), ("story-26", "film")] {
        story::use_as_instance(&mut doc, scene, slot, crate::builtin::RENDER).unwrap();
    }
    let scene = doc["scenes"].as_array_mut().unwrap().iter_mut().find(|s| s["id"] == "story-25").unwrap();
    scene["representations"].as_array_mut().unwrap().push(json!({ "kind": "webtoon", "id": "pages", "slices": [{ "image": "a.webp", "width": 390, "height": 624 }] }));
    scene.as_object_mut().unwrap().entry("shots").or_insert_with(|| json!([])).as_array_mut().unwrap().push(json!({ "id": "pin-shot", "length": 2 }));
    doc
}

fn prompt(doc: &Value, scene: &str, slot: &str) -> String {
    let read = story::use_canvas(doc, scene, slot).unwrap().unwrap();
    read.spores.iter().find_map(crate::builtin::prompt_text).unwrap().to_string()
}

fn newest(first: &Value, second: &Value) -> Entries {
    Entries::from([(MASTER.to_string(), second.clone()), (selector(V1), first.clone())])
}

#[test]
fn a_pick_pins_the_version_taken_on_every_kind_of_slot() {
    let (first, _) = versions();
    for (slot, field, at) in [
        ("render", "ref", "representations"),
        ("pages/slices/0/image", "image", "slices"),
        ("shots/pin-shot/asset", "asset", "shots"),
    ] {
        let mut doc = chapter();
        assert!(pinned::take_version(&mut doc, "story-25", slot, &first).unwrap(), "{slot}");
        assert!(!pinned::take_version(&mut doc, "story-25", slot, &first).unwrap(), "{slot}: taken already");
        let pin = pinned::pin(&doc, "story-25", slot).unwrap().unwrap();
        assert_eq!(pin.selector("generator"), selector(V1));
        let scene = doc["scenes"].as_array().unwrap().iter().find(|s| s["id"] == "story-25").unwrap();
        let find = |list: &Value, id: &str| list.as_array().unwrap().iter().find(|x| x["id"] == id).unwrap().clone();
        let place = match at {
            "slices" => find(&scene["representations"], "pages")["slices"][0].clone(),
            "shots" => find(&scene["shots"], "pin-shot"),
            _ => find(&scene["representations"], "render"),
        };
        assert_eq!((place[field].as_str(), place["pin"]["version"].as_str()), (Some(MASTER), Some(V1)), "{slot}");
        assert_eq!(story::canvas_use(&doc, CHAPTER, "story-25", slot).unwrap(), Some(crate::authoring::Use::Instance));
        assert!(story::orphans(&doc).is_empty(), "a pinned version is no orphan");
        // a copy is the slot's own: the pin and the version it held go
        let copy = story::clone_for_slot(&mut doc, CHAPTER, "story-25", slot).unwrap().unwrap();
        assert_ne!(copy, MASTER);
        assert_eq!(pinned::pin(&doc, "story-25", slot).unwrap(), None);
        assert!(doc["canvases"].get(selector(V1)).is_none());
    }
}

#[test]
fn a_master_saved_again_leaves_the_instance_on_its_version_and_is_reported() {
    let (first, second) = versions();
    let mut doc = chapter();
    pinned::take_version(&mut doc, "story-25", "render", &first).unwrap();
    assert_eq!(pinned::selectors(&doc), [MASTER.to_string(), selector(V1)]);
    let before = Entries::from([(MASTER.to_string(), first.clone()), (selector(V1), first.clone())]);
    assert_eq!(pinned::standing(&doc, "story-25", "render", &before).unwrap(), Some(Pinned::Newest));
    assert!(pinned::update(&doc, "story-25", "render", &before).unwrap().is_none());

    // another slot takes the master as it is now: each reads its own version
    pinned::take_version(&mut doc, "story-26", "film", &second).unwrap();
    assert_eq!(prompt(&doc, "story-25", "render"), "{action}. {extra}");
    assert_eq!(prompt(&doc, "story-26", "film"), "{action}, at night. {extra}");
    let after = newest(&first, &second);
    let Some(Pinned::Older { newest }) = pinned::standing(&doc, "story-25", "render", &after).unwrap() else { panic!("a newer version exists") };
    assert_eq!(newest.version, V2);
    let update = pinned::update(&doc, "story-25", "render", &after).unwrap().unwrap();
    assert!(update.differences.iter().any(|(_, change)| change.contains("at night")), "{:?}", update.differences);
    assert_eq!(pinned::standing(&doc, "story-25", "render", &Entries::new()).unwrap(), Some(Pinned::Gone));
    assert_eq!(pinned::standing(&chapter(), "story-25", "render", &after).unwrap(), None, "a shipped canvas has no pin");
}

#[test]
fn the_pin_moves_on_a_deliberate_pick_and_the_use_keeps_its_own() {
    let (first, second) = versions();
    let mut doc = chapter();
    assert!(pinned::move_pin(&mut doc, "story-25", "render", &second).unwrap_err().contains("no instance"));
    pinned::take_version(&mut doc, "story-25", "render", &first).unwrap();
    story::set_own(&mut doc, "story-25", "render", "extra", None, "slow").unwrap();
    let own = Command::SetText { spore: "prompt".into(), text: "mine".into() };
    assert!(story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &own).unwrap());
    assert!(pinned::move_pin(&mut doc, "story-25", "render", &second).unwrap());
    assert_eq!(pinned::pin(&doc, "story-25", "render").unwrap().unwrap().version, V2);
    assert!(doc["canvases"].get(selector(V1)).is_none(), "no slot is on the first version any more");
    assert_eq!(prompt(&doc, "story-25", "render"), "mine");
    assert!(story::overwrites(&doc, CHAPTER, "story-25", "render").unwrap()[0].mark.is_some(), "the master's text moved under it");
    assert_eq!(story::own_values(&doc, "story-25", "render").unwrap().0.len(), 1);
    let master = pinned::master(&doc, "story-25", "render").unwrap().unwrap();
    assert_eq!(serde_json::to_value(&master).unwrap()["version"], second["data"]["version"]);

    // another canvas is a fresh use: the pin goes with the old one
    story::use_as_instance(&mut doc, "story-25", "render", crate::builtin::RENDER).unwrap();
    assert_eq!(pinned::pin(&doc, "story-25", "render").unwrap(), None);
}

#[test]
fn a_chapter_without_pins_reads_as_before_and_a_missing_version_is_refused() {
    let (_, second) = versions();
    let mut doc = master_in_two_slots();
    assert_eq!(pinned::pin(&doc, "story-25", "render").unwrap(), None);
    assert_eq!(prompt(&doc, "story-25", "render"), "{action}. {extra}");
    assert!(pinned::selectors(&doc).is_empty());
    // the deliberate pick pins it; the other slot stays on the chapter's copy
    assert!(pinned::move_pin(&mut doc, "story-25", "render", &second).unwrap());
    assert_eq!(prompt(&doc, "story-25", "render"), "{action}, at night. {extra}");
    assert_eq!(prompt(&doc, "story-26", "film"), "{action}. {extra}");

    doc["canvases"].as_object_mut().unwrap().remove(&selector(V2));
    let why = story::project(&doc, CHAPTER, "story-25", "render", "render").unwrap_err();
    assert!(why.contains(&selector(V2)) && why.contains("missing"), "{why}");
    let mut foreign = second.clone();
    foreign["data"]["home"] = json!("story:chapter:catpope:3/story-25/render");
    assert!(pinned::take_version(&mut doc, "story-25", "render", &foreign).unwrap_err().contains("no master"));
    // taken again, the slot reads
    assert!(pinned::take_version(&mut doc, "story-25", "render", &second).unwrap());
    assert!(story::project(&doc, CHAPTER, "story-25", "render", "render").is_ok());
}

#[test]
fn the_driver_takes_a_published_version_and_reads_the_pin_back() {
    let (first, _) = versions();
    let mut doc = chapter();
    let mut ask = |request: Value| driver::request(&mut doc, CHAPTER, serde_json::from_value(request).unwrap()).unwrap();
    let taken = ask(json!({ "op": "take_version", "scene": "story-25", "representation": "render", "placement": first }));
    assert_eq!((&taken["changed"], &taken["canvas"], &taken["pin"]["version"]), (&json!(true), &json!(MASTER), &json!(V1)));
    let view = ask(json!({ "op": "view", "scene": "story-25", "representation": "render" }));
    assert_eq!(view["pin"]["version"], V1);
    assert_eq!(view["document"]["id"], MASTER);
}

/// #1180 with #1179: what an instance lays over its master lies over the pinned version, not the newest; a change of the
/// master's own weave copies that version, and the copy has no pin.
#[test]
fn overwrites_additions_and_the_copy_stand_on_the_pinned_version() {
    let (first, second) = versions();
    let mut doc = chapter();
    pinned::take_version(&mut doc, "story-25", "render", &first).unwrap();
    pinned::take_version(&mut doc, "story-26", "film", &second).unwrap();
    let candidate = crate::builtin::candidates().into_iter().find(|c| c.id == "event:hand").unwrap();
    let cue = crate::builtin::candidate_spore(&candidate, "cue", MASTER);
    for command in [
        Command::Add { spore: Box::new(cue), at: protocol::spore_network::Point { x: 1.0, y: 2.0 }, join: None },
        Command::Move { at: vec![("prompt".into(), protocol::spore_network::Point { x: 5.0, y: 5.0 })] },
    ] {
        assert!(story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &command).unwrap());
    }
    assert_eq!(pinned::pin(&doc, "story-25", "render").unwrap().unwrap().version, V1, "still an instance on its version");
    let view = driver::view(&doc, CHAPTER, "story-25", "render").unwrap();
    assert_eq!((view.overwrites.len(), view.additions.len()), (1, 1));
    assert!(view.overwrites[0].mark.is_none() && view.additions[0].mark.is_none());
    assert_eq!(prompt(&doc, "story-25", "render"), "{action}. {extra}");

    // nothing changed: the pin stays; the master's own spore taken out: a copy of the pinned version, without a pin
    let before = doc.clone();
    assert!(!story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &Command::Remove { ids: vec!["none".into()] }).unwrap());
    assert_eq!(doc, before);
    assert!(story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &Command::Remove { ids: vec!["by-hand".into()] }).unwrap());
    assert_eq!(pinned::pin(&doc, "story-25", "render").unwrap(), None);
    let label = format!("copy of Shot master v{}", first["data"]["version"]);
    assert_eq!(story::canvas_label(&doc, CHAPTER, "story-25", "render").unwrap(), Some(label));
    assert_eq!(prompt(&doc, "story-25", "render"), "{action}. {extra}");
    let copy = story::use_canvas(&doc, "story-25", "render").unwrap().unwrap();
    assert!(copy.spores.iter().any(|s| s.id == "cue") && !copy.spores.iter().any(|s| s.id == "by-hand"));
    assert!(doc["canvases"].get(selector(V1)).is_none(), "no slot is on the first version any more");
    assert_eq!(pinned::pin(&doc, "story-26", "film").unwrap().unwrap().version, V2, "the other instance is untouched");
}

/// #1182 with #1179: "By hand" reads what the pinned version makes.
#[test]
fn by_hand_offers_the_shots_on_a_pinned_instance() {
    use super::story::by_hand::{offer, RunFor};
    let (mut first, _) = versions();
    let mut doc = chapter();
    pinned::take_version(&mut doc, "story-25", "render", &first).unwrap();
    assert_eq!(offer(&doc, "story-25", "render", None, RunFor::Picked).unwrap(), None, "a video is made whole");
    let output = first["data"]["spores"].as_array_mut().unwrap().iter_mut().find(|s| s["id"] == crate::builtin::OUTPUT).unwrap();
    output["interface"]["items"][0]["kinds"] = json!(["scene"]);
    pinned::take_version(&mut doc, "story-25", "render", &first).unwrap();
    assert!(offer(&doc, "story-25", "render", None, RunFor::Picked).unwrap().is_some());
}
