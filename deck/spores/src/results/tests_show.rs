// #1211 U2: a show cell's slot-use core. A canvas can land on a direct play cell as an instance or a slot-owned copy,
// its stable id owns results and prompt values independently of row/column renames, and a picked artifact is what the
// cell shows.
use deck_space::story::MadeBy;
use protocol::spore_network as sp;
use serde_json::{json, Value};

use super::show::{self, pinned};
use super::{Artifact, Item, ItemId, Results, Take};
use crate::authoring::{self, CanvasDoc};
use crate::{builtin, startup};

const ROW: &str = "opening";
const COLUMN: &str = "left";
const SLOT: &str = "cell-opening-left";
const V1: &str = "00000000000000a1";

fn show_doc() -> Value {
    json!({
        "id": "s", "version": 1, "toons": ["catpope"], "outlets": [{ "id": "left" }],
        "rows": [{ "id": ROW, "cells": { COLUMN: { "mode": "play", "piece": "scene:nave" } } }]
    })
}

fn cell(doc: &Value) -> Value {
    doc["rows"][0]["cells"][COLUMN].clone()
}

fn picked_results(owner: &str, work: &str) -> Results {
    let mut results = Results::new(owner);
    let id = ItemId { run: 1, take: None };
    results.issued = 1;
    results.items.push(Item {
        id,
        made_by: MadeBy {
            canvas: crate::builtin::INK.into(),
            version: 1,
            run: 1,
            take: None,
            from: 1,
        },
        producer: "frame".into(),
        take: Take::Passed(Artifact {
            work: work.into(),
            preview: None,
        }),
        part: None,
        tools: Vec::new(),
    });
    results.picked = Some(id);
    results.pick_revision = 1;
    results
}

fn store_results(doc: &mut Value, slot: &str, results: &Results) {
    doc.as_object_mut()
        .unwrap()
        .entry("spore_results")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .unwrap()
        .insert(
            slot.into(),
            Value::String(serde_json::to_string(results).unwrap()),
        );
}

fn master() -> CanvasDoc {
    CanvasDoc {
        canvas: authoring::FORMAT,
        id: "generator:shot-picture".into(),
        name: "Shot picture".into(),
        home: authoring::LIBRARY.into(),
        version: 1,
        clone_of: None,
        archived: false,
        listeners_off: Default::default(),
        variables: ["extra".into()].into_iter().collect(),
        spores: Vec::new(),
        threads: Vec::new(),
        stubs: Vec::new(),
        layout: None,
    }
}

fn placement(master: &CanvasDoc) -> Value {
    json!({ "id": "shot-picture", "version": V1, "data": master })
}

#[test]
fn a_shipped_canvas_lands_on_a_direct_cell_with_a_stable_slot_and_its_source() {
    let mut doc = show_doc();
    assert_eq!(
        show::shown(&doc, ROW, COLUMN).unwrap().as_deref(),
        Some("scene:nave")
    );
    assert!(show::use_as_instance(&mut doc, ROW, COLUMN, crate::builtin::INK).unwrap());
    assert!(!show::use_as_instance(&mut doc, ROW, COLUMN, crate::builtin::INK).unwrap());
    let cell = cell(&doc);
    assert_eq!(cell["piece"].as_str(), Some(crate::builtin::INK));
    assert_eq!(cell["canvas"]["slot"].as_str(), Some(SLOT));
    assert_eq!(cell["canvas"]["source"].as_str(), Some("scene:nave"));
    assert_eq!(show::slot(&doc, ROW, COLUMN).unwrap().unwrap().level, SLOT);
    assert_eq!(show::owner("s", SLOT), format!("show:s/{SLOT}"));
    assert_eq!(
        show::canvas_use(&doc, ROW, COLUMN).unwrap(),
        Some(authoring::Use::Instance)
    );
    assert_eq!(
        show::canvas_output(&doc, crate::builtin::INK)
            .unwrap()
            .as_deref(),
        Some("still")
    );
}

#[test]
fn the_picked_artifact_is_what_a_canvas_cell_shows_and_a_file_leaves_the_use_orphaned() {
    let mut doc = show_doc();
    show::use_as_instance(&mut doc, ROW, COLUMN, crate::builtin::INK).unwrap();
    assert_eq!(
        show::shown(&doc, ROW, COLUMN).unwrap(),
        None,
        "no pick: nothing plays yet"
    );
    let results = picked_results(&show::owner("s", SLOT), "image:library/ink.webp");
    store_results(&mut doc, SLOT, &results);
    assert_eq!(
        show::shown(&doc, ROW, COLUMN).unwrap().as_deref(),
        Some("image:library/ink.webp")
    );
    assert!(show::use_file(&mut doc, ROW, COLUMN, "image:library/direct.webp").unwrap());
    let cell = cell(&doc);
    assert_eq!(cell["piece"].as_str(), Some("image:library/direct.webp"));
    assert!(
        cell.get("canvas").is_none(),
        "the direct file replaces the use on the cell"
    );
    assert!(
        doc["spore_results"].get(SLOT).is_some(),
        "the use's results stay orphaned, not dropped"
    );
    assert_eq!(
        show::shown(&doc, ROW, COLUMN).unwrap().as_deref(),
        Some("image:library/direct.webp")
    );
    assert!(!show::use_file(&mut doc, ROW, COLUMN, "image:library/direct.webp").unwrap());
}

#[test]
fn clone_for_slot_folds_the_use_into_a_show_owned_copy_and_keeps_results() {
    let mut doc = show_doc();
    show::use_as_instance(&mut doc, ROW, COLUMN, crate::builtin::INK).unwrap();
    let results = picked_results(&show::owner("s", SLOT), "image:library/ink.webp");
    store_results(&mut doc, SLOT, &results);
    let copy = show::clone_for_slot(&mut doc, ROW, COLUMN)
        .unwrap()
        .unwrap();
    assert_eq!(copy, "generator:opening-left");
    let stored = show::canvas_doc(&doc, &copy).unwrap().unwrap();
    assert_eq!(stored.home, show::owner("s", SLOT));
    assert_eq!(cell(&doc)["piece"].as_str(), Some(copy.as_str()));
    assert!(cell(&doc)["canvas"].get("pin").is_none());
    assert_eq!(
        show::canvas_use(&doc, ROW, COLUMN).unwrap(),
        Some(authoring::Use::Home)
    );
    assert_eq!(
        show::shown(&doc, ROW, COLUMN).unwrap().as_deref(),
        Some("image:library/ink.webp")
    );
}

#[test]
fn weaving_an_empty_cell_starts_with_a_by_hand_event_pick_and_locked_still_output() {
    let mut doc = show_doc();
    doc["rows"][0]["cells"][COLUMN] = json!({ "mode": "play" });
    let id = show::weave_for_slot(&mut doc, ROW, COLUMN).unwrap();
    assert_eq!(show::canvas(&doc, ROW, COLUMN), Some(id.as_str()));
    assert_eq!(show::canvas_use(&doc, ROW, COLUMN).unwrap(), Some(authoring::Use::Home));

    let stored = show::canvas_doc(&doc, &id).unwrap().unwrap();
    assert_eq!(stored.home, show::owner("s", SLOT));
    let ids: Vec<_> = stored.spores.iter().map(|spore| spore.id.as_str()).collect();
    assert_eq!(ids, ["by-hand", "pick", builtin::OUTPUT]);
    let [thread] = stored.threads.as_slice() else { panic!("expected one pick wire") };
    assert_eq!((thread.from.spore.as_str(), thread.to.spore.as_str()), ("pick", builtin::OUTPUT));
    assert_eq!(show::output_of(&stored).as_deref(), Some("still"));

    let base = show::base(&doc, ROW, COLUMN);
    assert!(base.is_none());
    let requires = startup::slot(base.as_ref(), "opening left", "still");
    let [output] = requires.as_slice() else { panic!("expected only the output") };
    assert_eq!(output.locked, Some(true));
    assert_eq!(output.item.kinds, Some(vec![sp::CarriedKind::Still]));
}

#[test]
fn weaving_a_scene_cell_injects_its_source_and_a_reweave_keeps_the_old_canvas() {
    let mut doc = show_doc();
    let first = show::weave_for_slot(&mut doc, ROW, COLUMN).unwrap();
    let original = doc["canvases"][&first].clone();
    let second = show::weave_for_slot(&mut doc, ROW, COLUMN).unwrap();
    assert_ne!(first, second);
    assert_eq!(doc["canvases"][&first], original);
    assert_eq!(show::slot(&doc, ROW, COLUMN).unwrap().unwrap().level, SLOT);
    assert_eq!(show::canvas(&doc, ROW, COLUMN), Some(second.as_str()));
    assert_eq!(cell(&doc)["canvas"]["source"].as_str(), Some("scene:nave"));

    let stored = show::canvas_doc(&doc, &second).unwrap().unwrap();
    assert!(stored.spores.iter().all(|spore| spore.id != builtin::SOURCE));
    let base = show::base(&doc, ROW, COLUMN);
    let requires = startup::slot(base.as_ref(), "opening left", "still");
    let mut weave: sp::Weave = serde_json::from_value(json!({
        "scope": "rig", "context": SLOT, "levels": [], "spores": [], "threads": [], "stubs": [], "problems": [],
    })).unwrap();
    authoring::author(&mut weave, &stored, &requires);
    let source = weave.spores.iter().find(|spore| spore.id == builtin::SOURCE).unwrap();
    assert_eq!(source.address, "scene:nave");
    assert!(weave.problems.is_empty(), "{:?}", weave.problems);
}

#[test]
fn long_cell_names_still_produce_valid_unique_generator_addresses() {
    let row = "opening".repeat(8);
    let column = "left".repeat(8);
    let mut doc = show_doc();
    doc["rows"][0] = json!({ "id": row, "cells": { (&column): { "mode": "play" } } });
    let first = show::weave_for_slot(&mut doc, &row, &column).unwrap();
    let second = show::weave_for_slot(&mut doc, &row, &column).unwrap();
    assert_ne!(first, second);
    assert!(deck_space::masters::master_id(&first).is_some());
    assert!(deck_space::masters::master_id(&second).is_some());
}

#[test]
fn a_master_version_is_pinned_and_its_own_values_stay_with_the_stable_slot() {
    let mut doc = show_doc();
    let master = master();
    assert!(pinned::take_version(&mut doc, ROW, COLUMN, &placement(&master)).unwrap());
    assert!(!pinned::take_version(&mut doc, ROW, COLUMN, &placement(&master)).unwrap());
    let pin = pinned::pin(&doc, ROW, COLUMN).unwrap().unwrap();
    assert_eq!(
        pin.selector("generator"),
        format!("generator:shot-picture@{V1}")
    );
    let cell = cell(&doc);
    assert_eq!(cell["piece"].as_str(), Some("generator:shot-picture"));
    assert_eq!(cell["canvas"]["slot"].as_str(), Some(SLOT));
    assert_eq!(cell["canvas"]["source"].as_str(), Some("scene:nave"));
    assert!(doc["canvases"]
        .get(format!("generator:shot-picture@{V1}"))
        .is_some());
    assert!(show::declared(&doc, ROW, COLUMN).unwrap().contains("extra"));
    assert!(show::set_own(&mut doc, ROW, COLUMN, "extra", None, "close").unwrap());
    assert_eq!(
        show::own_values(&doc, ROW, COLUMN)
            .unwrap()
            .value("extra", None),
        Some("close")
    );
    assert!(
        doc["own_values"].get(SLOT).is_some(),
        "keyed by the stable slot, not row/column"
    );
    assert!(show::set_own(&mut doc, ROW, COLUMN, "extra", Some("shot"), "close").is_err());
    assert!(show::clear_own(&mut doc, ROW, COLUMN, "extra", None).unwrap());
    assert!(
        doc.get("own_values").is_none(),
        "empty own values leave no map"
    );
}
