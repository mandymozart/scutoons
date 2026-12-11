// #1179 units 4 and 5: a new slot starts as an instance of the nearest master for its kind, pinned to its newest
// version; another toon without the bundle starts empty. The Library lays the masters out by bundle, with what each
// makes, its uses, its start, the toons that use the bundle.
use std::collections::BTreeMap;

use deck_space::masters::{self, Bundle, Uses};
use serde_json::{json, Value};

use super::story::{self, driver, pinned, shelf, start};
use crate::authoring::{CanvasDoc, LIBRARY};
use crate::builtin;

const CHAPTER: &str = "chapter:catpope:3";
const PICTURE: &str = "generator:shot-picture";
const V1: &str = "00000000000000b1";

fn chapter() -> Value {
    json!({ "scenes": [{ "id": "story-25", "canon": "script",
        "representations": [
            { "kind": "script", "id": "script", "ref": "season-script:catpope:1", "scene": 25 },
            { "kind": "scene", "id": "blocking", "ref": "scene:blocking-25" },
            { "kind": "scene", "id": "staging" }
        ],
        "shots": [{ "id": "25-1" }, { "id": "25-2", "asset": "image:drawn.webp" }] }] })
}

/// a Library master that makes a still, woven as a shot's picture slot weaves one
fn picture_master() -> CanvasDoc {
    let mut doc = chapter();
    let id = story::weave_for_slot(&mut doc, CHAPTER, "story-25", "shots/25-1/asset").unwrap().unwrap();
    let mut master = story::canvas_doc(&doc, &id).unwrap().unwrap();
    master.id = PICTURE.into();
    master.name = "Shot picture".into();
    master.home = LIBRARY.into();
    master
}

fn entry(master: &CanvasDoc) -> Value {
    json!({ "id": masters::master_id(&master.id).unwrap(), "version": V1, "data": master })
}

/// "Cat Pope noir": new shot pictures start with Shot picture
fn noir() -> Bundle {
    let mut bundle = masters::new_bundle(&[], "Cat Pope noir").unwrap();
    bundle.add_master(PICTURE).unwrap();
    bundle.set_start("still", Some(PICTURE)).unwrap();
    bundle
}

fn toon(uses: &[&str]) -> Uses {
    Uses { add: uses.iter().map(|b| b.to_string()).collect(), leave: Vec::new() }
}

#[test]
fn a_new_shot_picture_starts_as_an_instance_of_its_bundles_master_pinned_to_its_newest_version() {
    let (bundles, universe, catpope) = (vec![noir()], Uses::default(), toon(&["cat-pope-noir"]));
    let mut doc = chapter();
    let slot = "shots/25-1/asset";
    assert_eq!(start::takes(&doc, "story-25", slot), Some("still"));
    let found = start::master_for(&doc, "story-25", slot, &bundles, &[&universe, &catpope]).unwrap();
    assert_eq!(found, Some(("cat-pope-noir".to_string(), PICTURE.to_string())));
    let master = picture_master();
    assert!(start::start(&mut doc, CHAPTER, "story-25", slot, &entry(&master)).unwrap());
    assert_eq!(story::canvas(&doc, "story-25", slot), Some(PICTURE));
    assert_eq!(pinned::pin(&doc, "story-25", slot).unwrap().unwrap().version, V1, "pinned to the version taken");
    assert_eq!(driver::view(&doc, CHAPTER, "story-25", slot).unwrap().label.as_deref(), Some("Instance of Shot picture"));
    // started once: it holds the master now, so nothing starts it again
    assert_eq!(start::master_for(&doc, "story-25", slot, &bundles, &[&universe, &catpope]).unwrap(), None);
    assert!(!start::start(&mut doc, CHAPTER, "story-25", slot, &entry(&master)).unwrap());
}

#[test]
fn a_new_video_slot_starts_on_the_factorys_shipped_master_versionless_and_ink_is_a_shipped_master() {
    let mut shipped = masters::new_bundle(&[], "Shipped").unwrap();
    shipped.add_master(builtin::RENDER).unwrap();
    shipped.add_master(builtin::INK).unwrap();
    shipped.set_start("video", Some(builtin::RENDER)).unwrap();
    shipped.factory = true;
    let universe = Uses { add: vec!["shipped".into()], leave: Vec::new() };
    let mut doc = chapter();
    doc["scenes"][0]["representations"].as_array_mut().unwrap().push(json!({ "kind": "video", "id": "factory", "based": { "on": "blocking", "seen": 1 } }));

    let found = start::master_for(&doc, "story-25", "factory", std::slice::from_ref(&shipped), &[&universe]).unwrap();
    assert_eq!(found, Some(("shipped".to_string(), builtin::RENDER.to_string())));
    assert!(start::start_shipped(&mut doc, "story-25", "factory", builtin::RENDER).unwrap());
    assert_eq!(story::canvas(&doc, "story-25", "factory"), Some(builtin::RENDER));
    assert_eq!(pinned::pin(&doc, "story-25", "factory").unwrap(), None, "a shipped master has no catalog version to pin");
    assert!(doc.get("canvases").is_none(), "the chapter stores no copy of the platform's canvas");
    let weave = story::project(&doc, CHAPTER, "story-25", "factory", "video").unwrap();
    assert!(weave.spores.iter().any(|spore| spore.id == "render"), "the built-in weave is projected versionless");
    assert!(!start::start_shipped(&mut doc, "story-25", "factory", builtin::RENDER).unwrap(), "started once: it holds the master now");

    let ink = crate::authoring::resolve(&Value::Null, builtin::INK, None, "output").unwrap();
    assert_eq!((ink.name.as_str(), ink.home.as_str()), ("Ink", LIBRARY));
    assert_eq!(story::output_of(&ink).as_deref(), Some("still"), "Ink is the factory's inked-still master");
    let ids: Vec<&str> = ink.spores.iter().map(|spore| spore.id.as_str()).collect();
    assert_eq!(ids, ["by-hand", "frame", "pick", "output"]);
    let look = ink.spores.iter().find(|spore| spore.id == "frame").unwrap().interface.as_ref().unwrap().items.iter().find(|item| item.id == builtin::FRAME_LOOK).unwrap();
    assert_eq!(look.text.as_deref(), Some(builtin::INK), "the master's Frame is fixed in the Ink look");
    assert!(masters::master_problems("ink", &serde_json::to_value(&ink).unwrap()).is_empty());
    assert_eq!(crate::authoring::free_id(&Value::Null, "ink"), "generator:ink-2", "the shipped Ink's address stays taken");
    assert_eq!(crate::authoring::free_name(&Value::Null, "Ink"), "Ink 2", "the shipped Ink's name stays taken");
    let refused = start::start_shipped(&mut chapter(), "story-25", "staging", builtin::RENDER).unwrap_err();
    assert!(refused.contains("makes video, the slot takes scene"), "{refused}");

    let mut inked = chapter();
    let slot = "shots/25-1/asset";
    assert!(start::start_shipped(&mut inked, "story-25", slot, builtin::INK).unwrap());
    assert_eq!(story::canvas(&inked, "story-25", slot), Some(builtin::INK));
    assert_eq!(pinned::pin(&inked, "story-25", slot).unwrap(), None, "Ink is versionless too");
    assert!(inked.get("canvases").is_none(), "the chapter stores no copy of Ink");
    let weave = story::project(&inked, CHAPTER, "story-25", slot, "picture").unwrap();
    let frame = weave.spores.iter().find(|spore| spore.id == "frame").unwrap();
    let look = frame.interface.as_ref().unwrap().items.iter().find(|item| item.id == builtin::FRAME_LOOK).unwrap();
    assert_eq!(look.text.as_deref(), Some(builtin::INK));
    assert!(weave.threads.iter().any(|thread| thread.from.spore == "frame" && thread.to.spore == "pick"), "Frame's still reaches the pick");
}

#[test]
fn another_toon_without_the_bundle_and_a_slot_that_holds_something_start_as_they_are() {
    let (bundles, universe, doc) = (vec![noir()], Uses::default(), chapter());
    let other = toon(&[]);
    assert_eq!(start::master_for(&doc, "story-25", "shots/25-1/asset", &bundles, &[&universe, &other]).unwrap(), None);
    // the universe uses it, the toon leaves it out
    let everywhere = toon(&["cat-pope-noir"]);
    let left = Uses { add: Vec::new(), leave: vec!["cat-pope-noir".into()] };
    assert_eq!(start::master_for(&doc, "story-25", "shots/25-1/asset", &bundles, &[&everywhere, &left]).unwrap(), None);
    // the toon uses it and the chapter leaves it out
    let mut leaving = doc.clone();
    leaving["bundles"] = json!({ "leave": ["cat-pope-noir"] });
    let catpope = toon(&["cat-pope-noir"]);
    assert_eq!(start::master_for(&leaving, "story-25", "shots/25-1/asset", &bundles, &[&universe, &catpope]).unwrap(), None);
    // a shot that shows a drawn picture holds something: it is never touched
    let mut drawn = doc.clone();
    assert_eq!(start::master_for(&drawn, "story-25", "shots/25-2/asset", &bundles, &[&universe, &catpope]).unwrap(), None);
    assert!(!start::start(&mut drawn, CHAPTER, "story-25", "shots/25-2/asset", &entry(&picture_master())).unwrap());
    assert_eq!(drawn, doc);
}

#[test]
fn a_slot_takes_its_kind_and_a_master_that_makes_another_is_refused() {
    let doc = chapter();
    assert_eq!(start::takes(&doc, "story-25", "script"), None, "a script takes no canvas");
    assert_eq!(start::takes(&doc, "story-25", "staging"), Some("scene"));
    assert!(start::holds_nothing(&doc, "story-25", "staging"));
    assert!(!start::holds_nothing(&doc, "story-25", "blocking"));
    let mut staging = doc.clone();
    let refused = start::start(&mut staging, CHAPTER, "story-25", "staging", &entry(&picture_master())).unwrap_err();
    assert!(refused.contains("makes still, the slot takes scene"), "{refused}");
    assert_eq!(staging, doc, "refused, nothing changed");
    // a scene slot weaves a canvas that makes a scene (a blocking, U18)
    let mut woven = doc.clone();
    let id = story::weave_for_slot(&mut woven, CHAPTER, "story-25", "staging").unwrap().unwrap();
    assert_eq!(story::canvas_output(&woven, &id).unwrap().as_deref(), Some("scene"));
}

#[test]
fn the_driver_starts_a_slot_and_makes_a_bundle() {
    let mut doc = chapter();
    let started = driver::request(
        &mut doc,
        CHAPTER,
        serde_json::from_value(json!({ "op": "start", "scene": "story-25", "representation": "shots/25-1/asset", "placement": entry(&picture_master()) })).unwrap(),
    )
    .unwrap();
    assert_eq!((started["changed"].as_bool(), started["canvas"].as_str()), (Some(true), Some(PICTURE)));
    assert_eq!(started["pin"]["version"], V1);
    let made = driver::request(&mut Value::Null, CHAPTER, serde_json::from_value(json!({ "op": "new_bundle", "name": "Animatic, rough", "others": [noir()] })).unwrap()).unwrap();
    assert_eq!(made["doc"], json!({ "id": "animatic-rough", "name": "Animatic, rough" }));
    let taken = driver::request(&mut Value::Null, CHAPTER, serde_json::from_value(json!({ "op": "new_bundle", "name": "cat pope NOIR", "others": [noir()] })).unwrap());
    assert!(taken.unwrap_err().contains("named cat pope NOIR already"));
}

fn shipped_bundle() -> Bundle {
    let mut shipped = masters::new_bundle(&[], "Shipped").unwrap();
    shipped.factory = true;
    shipped
}

#[test]
fn the_library_lays_the_masters_out_by_bundle() {
    let mut rough = masters::new_bundle(&[noir()], "Animatic, rough").unwrap();
    rough.add_master("generator:sketch-to-scene").unwrap();
    let mut shipped = masters::new_bundle(&[], "Shipped").unwrap();
    shipped.factory = true;
    let known = |address: &str, name: &str, makes: &str| shelf::Known { address: address.into(), name: name.into(), makes: Some(makes.into()) };
    let library = [
        known(PICTURE, "Shot picture", "still"),
        known("generator:sketch-to-scene", "Sketch to scene", "scene"),
        known("generator:script-to-scene", "Script to scene", "scene"),
    ];
    let mut doc = chapter();
    start::start(&mut doc, CHAPTER, "story-25", "shots/25-1/asset", &entry(&picture_master())).unwrap();
    let uses = shelf::uses_in(&doc);
    assert_eq!(uses, BTreeMap::from([(PICTURE.to_string(), 1)]));
    let universe = Uses::default();
    let toons = [("catpope".to_string(), toon(&["cat-pope-noir"])), ("sandbox".to_string(), toon(&["animatic-rough"]))];
    let chapter_uses = toon(&["animatic-rough"]);
    let laid = shelf::shelf(&[noir(), rough, shipped], &library, &uses, &universe, &toons, &[&universe, &toons[0].1, &chapter_uses]);
    let names: Vec<&str> = laid.groups.iter().map(|g| g.name.as_str()).collect();
    assert_eq!(names, ["Cat Pope noir", "Animatic, rough", "Shipped"]);
    let noir_shelf = &laid.groups[0];
    assert_eq!(noir_shelf.masters[0].name, "Shot picture");
    assert_eq!((noir_shelf.masters[0].starts.as_deref(), noir_shelf.masters[0].uses), (Some("still"), 1));
    assert_eq!(noir_shelf.used_by, ["catpope"]);
    assert!(noir_shelf.here && laid.groups[1].here, "the chapter adds the rough one to its toon's");
    assert!(laid.groups[2].factory && !laid.groups[2].here);
    assert!(laid.groups.iter().all(|g| !g.universe), "the universe uses nothing yet");
    let wide = toon(&["cat-pope-noir"]);
    let lit = shelf::shelf(&[noir(), shipped_bundle()], &library, &uses, &wide, &toons, &[&wide]);
    assert_eq!(lit.groups.iter().map(|g| g.universe).collect::<Vec<_>>(), [true, false]);
    assert_eq!(lit.groups[0].used_by, ["catpope", "sandbox"], "every toon inherits the universe's bundle");
    assert_eq!(laid.loose.iter().map(|m| m.address.as_str()).collect::<Vec<_>>(), ["generator:script-to-scene"]);

    // "new slots start here", and no longer
    let mut bundle = noir();
    let script = known("generator:script-to-scene", "Script to scene", "scene");
    assert!(shelf::start_here(&mut bundle, &script, true).is_err(), "only a master of the bundle");
    bundle.add_master(&script.address).unwrap();
    assert!(shelf::start_here(&mut bundle, &script, true).unwrap());
    assert_eq!(bundle.starts.get("scene").map(String::as_str), Some("generator:script-to-scene"));
    assert!(shelf::start_here(&mut bundle, &library[0], false).unwrap());
    assert!(!bundle.starts.contains_key("still"));
    assert!(shelf::start_here(&mut bundle, &script, false).unwrap());
    assert!(!bundle.starts.contains_key("scene"));
}
