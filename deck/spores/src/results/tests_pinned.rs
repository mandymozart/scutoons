// #1179 unit 3: an instance's pin (MASTERS.md rule 3). A pick pins the master's version taken, on every kind of slot; a
// master saved again leaves the instance on it and is reported as newer; the pin moves on a deliberate pick only and the
// use keeps what is its own.
use deck_space::masters::Pinned;
use deck_space::placement_edit::Entries;
use serde_json::{json, Value};

use super::story::{self, driver, master, pinned, TakeBack};
use super::tests_prompt::{master_in_two_slots, CHAPTER, MASTER};
use crate::authoring::review::{Answer, Answers, Change, Fate, What};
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

fn rest(take: bool) -> Answers {
    Answers { rest: Some(take), ..Default::default() }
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
        assert!(pinned::take_version(&mut doc, CHAPTER, "story-25", slot, &first).unwrap(), "{slot}");
        assert!(!pinned::take_version(&mut doc, CHAPTER, "story-25", slot, &first).unwrap(), "{slot}: taken already");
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
    pinned::take_version(&mut doc, CHAPTER, "story-25", "render", &first).unwrap();
    assert_eq!(pinned::selectors(&doc), [MASTER.to_string()]);
    let before = Entries::from([(MASTER.to_string(), first.clone()), (selector(V1), first.clone())]);
    assert_eq!(pinned::standing(&doc, "story-25", "render", &before).unwrap(), Some(Pinned::Newest));
    assert!(pinned::update(&doc, "story-25", "render", &before).unwrap().is_none());

    // another slot takes the master as it is now: each reads its own version
    pinned::take_version(&mut doc, CHAPTER, "story-26", "film", &second).unwrap();
    assert_eq!(prompt(&doc, "story-25", "render"), "{action}. {extra}");
    assert_eq!(prompt(&doc, "story-26", "film"), "{action}, at night. {extra}");
    let after = newest(&first, &second);
    let Some(Pinned::Older { newest }) = pinned::standing(&doc, "story-25", "render", &after).unwrap() else { panic!("a newer version exists") };
    assert_eq!(newest.version, V2);
    let update = pinned::update(&doc, "story-25", "render", &after).unwrap().unwrap();
    assert_eq!((update.placement, update.first), (second.clone(), false));
    assert!(pinned::update(&doc, "story-26", "film", &after).unwrap().is_none(), "on the newest");
    assert_eq!(pinned::standing(&doc, "story-25", "render", &Entries::new()).unwrap(), Some(Pinned::Gone));
    assert_eq!(pinned::standing(&chapter(), "story-25", "render", &after).unwrap(), None, "a shipped canvas has no pin");
}

#[test]
fn the_pin_moves_when_the_review_closes_and_the_use_keeps_its_own() {
    let (first, second) = versions();
    let mut doc = chapter();
    assert!(pinned::close_review(&mut doc, CHAPTER, "story-25", "render", &second, &rest(true)).unwrap_err().contains("no instance"));
    pinned::take_version(&mut doc, CHAPTER, "story-25", "render", &first).unwrap();
    story::set_own(&mut doc, "story-25", "render", "extra", None, "slow").unwrap();
    let own = Command::SetText { spore: "prompt".into(), text: "mine".into() };
    assert!(story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &own).unwrap());
    let before = doc.clone();
    let why = pinned::take_version(&mut doc, CHAPTER, "story-25", "render", &second).unwrap_err();
    assert!(why.contains("take or leave Prompt, text"), "{why}");
    assert_eq!(doc, before, "a pick of the newer version waits for the review");
    assert!(pinned::close_review(&mut doc, CHAPTER, "story-25", "render", &second, &rest(false)).unwrap());
    assert_eq!(pinned::pin(&doc, "story-25", "render").unwrap().unwrap().version, V2);
    assert!(doc["canvases"].get(selector(V1)).is_none(), "no slot is on the first version any more");
    assert_eq!(prompt(&doc, "story-25", "render"), "mine");
    assert!(story::overwrites(&doc, CHAPTER, "story-25", "render").unwrap()[0].mark.is_none(), "kept against the master's text now");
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
    assert_eq!(pinned::selectors(&doc), [MASTER.to_string()], "a draft's instances ask for its first version");
    // the deliberate pick pins it; the other slot stays on the chapter's copy
    let found = pinned::update(&doc, "story-25", "render", &Entries::from([(MASTER.to_string(), second.clone())])).unwrap().unwrap();
    assert!(found.first);
    assert!(pinned::close_review(&mut doc, CHAPTER, "story-25", "render", &found.placement, &rest(true)).unwrap());
    assert_eq!(prompt(&doc, "story-25", "render"), "{action}, at night. {extra}");
    assert_eq!(prompt(&doc, "story-26", "film"), "{action}. {extra}");

    doc["canvases"].as_object_mut().unwrap().remove(&selector(V2));
    let why = story::project(&doc, CHAPTER, "story-25", "render", "render").unwrap_err();
    assert!(why.contains(&selector(V2)) && why.contains("missing"), "{why}");
    let mut foreign = second.clone();
    foreign["data"]["home"] = json!("story:chapter:catpope:3/story-25/render");
    assert!(pinned::take_version(&mut doc, CHAPTER, "story-25", "render", &foreign).unwrap_err().contains("no master"));
    // taken again, the slot reads
    assert!(pinned::take_version(&mut doc, CHAPTER, "story-25", "render", &second).unwrap());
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
    pinned::take_version(&mut doc, CHAPTER, "story-25", "render", &first).unwrap();
    pinned::take_version(&mut doc, CHAPTER, "story-26", "film", &second).unwrap();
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
    pinned::take_version(&mut doc, CHAPTER, "story-25", "render", &first).unwrap();
    assert_eq!(offer(&doc, "story-25", "render", None, RunFor::Picked).unwrap(), None, "a video is made whole");
    let output = first["data"]["spores"].as_array_mut().unwrap().iter_mut().find(|s| s["id"] == crate::builtin::OUTPUT).unwrap();
    output["interface"]["items"][0]["kinds"] = json!(["scene"]);
    first["version"] = json!(V2);
    pinned::close_review(&mut doc, CHAPTER, "story-25", "render", &first, &rest(true)).unwrap();
    assert!(offer(&doc, "story-25", "render", None, RunFor::Picked).unwrap().is_some());
}

fn find<'a>(changes: &'a [Change], label: &str) -> &'a Change {
    changes.iter().find(|c| c.label == label).unwrap_or_else(|| panic!("no {label} in {:?}", changes.iter().map(|c| &c.label).collect::<Vec<_>>()))
}

fn cue(id: &str) -> protocol::spore_network::Spore {
    let candidate = crate::builtin::candidates().into_iter().find(|c| c.id == "event:hand").unwrap();
    crate::builtin::candidate_spore(&candidate, id, MASTER)
}

fn add(id: &str) -> Command {
    Command::Add { spore: Box::new(cue(id)), at: protocol::spore_network::Point { x: 1.0, y: 2.0 }, join: None }
}

/// The master one version on in every way: the prompt's text, a name dropped, the Render's words, a spore added with its
/// wire, the by-hand event taken out with its wire, a place moved.
fn much_newer(first: &Value) -> Value {
    let mut master: CanvasDoc = serde_json::from_value(first["data"].clone()).unwrap();
    let start = master.threads.iter().find(|t| t.from.spore == "by-hand").unwrap().to.clone();
    let end = |spore: &str| protocol::spore_network::End { spore: spore.into(), port: "events".into() };
    for command in [
        Command::SetText { spore: "prompt".into(), text: "{action}, at night.".into() },
        Command::Declare { name: "extra".into(), declared: false },
        add("cue"),
        Command::Connect { from: end("cue"), to: start },
        Command::Remove { ids: vec!["by-hand".into()] },
        Command::Move { at: vec![("render".into(), protocol::spore_network::Point { x: 9.0, y: 9.0 })] },
    ] {
        assert!(driver::edit_master(&mut master, &command).unwrap(), "{command:?}");
    }
    master.threads.retain(|t| t.from.spore != "by-hand");
    master.spores.iter_mut().find(|s| s.id == "render").unwrap().detail = Some("twice the size".into());
    entry(V2, &master)
}

#[test]
fn a_newer_version_lists_its_changes_and_taken_they_read_as_the_master_s() {
    let (first, _) = versions();
    let second = much_newer(&first);
    let mut doc = chapter();
    pinned::take_version(&mut doc, CHAPTER, "story-25", "render", &first).unwrap();
    story::set_own(&mut doc, "story-25", "render", "extra", None, "slow").unwrap();
    let review = pinned::review(&doc, "story-25", "render", &second, &Answers::default()).unwrap().unwrap();
    let listed: Vec<(&str, What)> = review.changes.iter().map(|c| (c.label.as_str(), c.what)).collect();
    assert_eq!(listed.len(), 5, "a spore's wires and the layout are no changes of their own: {listed:?}");
    assert_eq!(find(&review.changes, "Render").what, What::Changed);
    assert_eq!(find(&review.changes, "Prompt, text").now, Some(json!("{action}, at night.")));
    assert_eq!(find(&review.changes, "Names").now, Some(json!([])));
    assert!(review.waits());
    let taken = pinned::review(&doc, "story-25", "render", &second, &rest(true)).unwrap().unwrap();
    assert_eq!(taken.dropped, ["extra"], "the own value the master no longer declares");
    assert!(pinned::close_review(&mut doc, CHAPTER, "story-25", "render", &second, &rest(true)).unwrap());
    let master = pinned::master(&doc, "story-25", "render").unwrap().unwrap();
    assert_eq!(story::use_canvas(&doc, "story-25", "render").unwrap().unwrap(), master, "nothing of its own is left over it");
    assert_eq!(story::own_values(&doc, "story-25", "render").unwrap().0.len(), 1, "kept by its name");
    assert!(pinned::review(&doc, "story-25", "render", &second, &Answers::default()).unwrap().is_none());
}

#[test]
fn every_change_left_reads_as_before_on_the_newer_version_and_is_taken_later() {
    let (first, _) = versions();
    let second = much_newer(&first);
    let mut doc = chapter();
    pinned::take_version(&mut doc, CHAPTER, "story-25", "render", &first).unwrap();
    let before = story::use_canvas(&doc, "story-25", "render").unwrap().unwrap();
    assert!(pinned::close_review(&mut doc, CHAPTER, "story-25", "render", &second, &rest(false)).unwrap());
    assert_eq!(pinned::pin(&doc, "story-25", "render").unwrap().unwrap().version, V2);
    assert_eq!(story::canvas_use(&doc, CHAPTER, "story-25", "render").unwrap(), Some(crate::authoring::Use::Instance));
    let sorted = |mut canvas: CanvasDoc| {
        canvas.spores.sort_by(|a, b| a.id.cmp(&b.id));
        canvas.threads.sort_by(|a, b| a.id.cmp(&b.id));
        (canvas.spores, canvas.threads, canvas.variables)
    };
    let read = |doc: &Value| sorted(story::use_canvas(doc, "story-25", "render").unwrap().unwrap());
    assert_eq!(read(&doc), sorted(before), "the weave, the texts and the names stay");
    assert!(story::overwrites(&doc, CHAPTER, "story-25", "render").unwrap().iter().all(|o| o.mark.is_none()));
    let view = driver::view(&doc, CHAPTER, "story-25", "render").unwrap();
    assert!(view.left_out.contains(&"cue".to_string()), "{:?}", view.left_out);
    // a spore of its own under the left-out one's id is refused; a free id passes it by
    assert!(story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &add("cue")).unwrap_err().contains("left out"));
    assert_eq!(story::free_spore_id(&doc, "story-25", "render", "Cue").unwrap(), "cue-2");
    // the same version asked again lists what was left out; taking it back brings the spore and its wire
    let again = pinned::review(&doc, "story-25", "render", &second, &Answers::default()).unwrap().unwrap();
    assert_eq!(again.changes.iter().map(|c| c.fate).collect::<Vec<_>>(), [Fate::Left]);
    assert!(story::take_back(&mut doc, CHAPTER, "story-25", "render", &TakeBack::Spore("cue".into())).unwrap());
    let (spores, threads, _) = read(&doc);
    assert!(spores.iter().any(|s| s.id == "cue") && threads.iter().any(|t| t.from.spore == "cue"));
}

#[test]
fn single_answers_the_overwrite_s_mark_and_an_addition_under_a_taken_id() {
    let (first, _) = versions();
    let second = much_newer(&first);
    let mut doc = chapter();
    pinned::take_version(&mut doc, CHAPTER, "story-25", "render", &first).unwrap();
    for command in [Command::SetText { spore: "prompt".into(), text: "mine {extra}".into() }, add("cue")] {
        assert!(story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &command).unwrap());
    }
    let mut answers = Answers::default();
    let review = pinned::review(&doc, "story-25", "render", &second, &answers).unwrap().unwrap();
    let text = find(&review.changes, "Prompt, text");
    assert_eq!(text.yours, Some(json!("mine {extra}")));
    // keep mine, the master's names left, everything else taken
    answers.set(&text.at, false);
    answers.set(&find(&review.changes, "Names").at, false);
    let why = pinned::close_review(&mut doc, CHAPTER, "story-25", "render", &second, &answers).unwrap_err();
    assert!(why.contains("Render"), "{why}");
    let mut take = answers.clone();
    take.rest = Some(true);
    let mut kept = doc.clone();
    assert!(pinned::close_review(&mut kept, CHAPTER, "story-25", "render", &second, &take).unwrap());
    assert_eq!(prompt(&kept, "story-25", "render"), "mine {extra}");
    assert!(story::declared(&kept, "story-25", "render").unwrap().contains("extra"));
    let read = story::use_canvas(&kept, "story-25", "render").unwrap().unwrap();
    assert!(read.spores.iter().any(|s| s.id == "cue") && read.spores.iter().any(|s| s.id == "cue-2"), "the addition stays beside the master's");
    assert!(story::additions(&kept, CHAPTER, "story-25", "render").unwrap().iter().all(|a| !a.clash && !a.broken));
    assert!(!read.spores.iter().any(|s| s.id == "by-hand"));
    // take the master's: the overwrite goes
    assert!(pinned::close_review(&mut doc, CHAPTER, "story-25", "render", &second, &rest(true)).unwrap());
    assert_eq!(prompt(&doc, "story-25", "render"), "{action}, at night.");
    assert!(story::overwrites(&doc, CHAPTER, "story-25", "render").unwrap().is_empty());
    let unknown = Answers { changes: vec![Answer { at: vec!["spores".into(), "none".into()], take: true }], rest: None };
    assert!(pinned::review(&doc, "story-25", "render", &first, &unknown).unwrap_err().contains("changed nothing"));
}

#[test]
fn a_text_set_on_a_spore_left_as_it_was_holds_whatever_the_master_reads() {
    let (first, _) = versions();
    let mut master: CanvasDoc = serde_json::from_value(first["data"].clone()).unwrap();
    driver::edit_master(&mut master, &Command::SetText { spore: "prompt".into(), text: "two".into() }).unwrap();
    master.spores.iter_mut().find(|s| s.id == "prompt").unwrap().detail = Some("other".into());
    let second = entry(V2, &master);
    let mut doc = chapter();
    pinned::take_version(&mut doc, CHAPTER, "story-25", "render", &first).unwrap();
    pinned::close_review(&mut doc, CHAPTER, "story-25", "render", &second, &rest(false)).unwrap();
    assert_eq!(prompt(&doc, "story-25", "render"), "{action}. {extra}");
    for text in ["two", "three", "two"] {
        assert!(story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &Command::SetText { spore: "prompt".into(), text: text.into() }).unwrap());
        assert_eq!(prompt(&doc, "story-25", "render"), text);
    }
}

#[test]
fn the_driver_answers_a_newer_version_with_its_review_until_each_change_is_answered() {
    let (first, second) = versions();
    let mut doc = chapter();
    let mut ask = |answers: Value, placement: &Value| {
        let request = json!({ "op": "take_version", "scene": "story-25", "representation": "render", "placement": placement, "answers": answers });
        driver::request(&mut doc, CHAPTER, serde_json::from_value(request).unwrap()).unwrap()
    };
    ask(json!({}), &first);
    let asked = ask(json!({}), &second);
    assert_eq!((&asked["changed"], &asked["review"]["changes"][0]["fate"]), (&json!(false), &json!("waiting")));
    let at = asked["review"]["changes"][0]["at"].clone();
    let taken = ask(json!({ "changes": [{ "at": at, "take": true }] }), &second);
    assert_eq!((&taken["changed"], &taken["pin"]["version"]), (&json!(true), &json!(V2)));
    assert_eq!(prompt(&doc, "story-25", "render"), "{action}, at night. {extra}");
}

/// The Library's Open: the version meant, with the slots that stand on it.
#[test]
fn a_master_opens_at_the_version_meant_and_lists_the_slots_on_it() {
    let (first, second) = versions();
    let mut doc = chapter();
    pinned::take_version(&mut doc, CHAPTER, "story-25", "render", &first).unwrap();
    pinned::take_version(&mut doc, CHAPTER, "story-26", "film", &second).unwrap();
    let uses = |doc: &Value, key: &str| master::open(doc, key).unwrap().uses.into_iter().map(|u| u.representation).collect::<Vec<_>>();
    assert!(master::open(&doc, MASTER).is_err(), "no copy without a version here");
    assert_eq!(master::held_as(&doc, MASTER, None), Some(selector(V2)), "the furthest the chapter holds");
    assert_eq!(master::held_as(&doc, MASTER, Some(("story-25", "render"))), Some(selector(V1)), "the slot's own");
    assert_eq!((uses(&doc, &selector(V1)), uses(&doc, &selector(V2))), (vec!["render".to_string()], vec!["film".to_string()]));
    // a copy without a version beside them: it is no pinned slot's
    let mut draft: CanvasDoc = serde_json::from_value(second["data"].clone()).unwrap();
    draft.version += 1;
    crate::authoring::store(&mut doc, &draft).unwrap();
    assert_eq!(master::held_as(&doc, MASTER, None), Some(MASTER.to_string()));
    assert!(uses(&doc, MASTER).is_empty());
    assert_eq!(master::held_as(&doc, "generator:none", None), None);
}
