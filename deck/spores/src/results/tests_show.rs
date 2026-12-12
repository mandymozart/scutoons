// #1211 U2: a show cell's slot-use core. A canvas can land on a direct play cell as an instance or a slot-owned copy,
// its stable id owns results and prompt values independently of row/column renames, and a picked artifact is what the
// cell shows.
use deck_space::story::MadeBy;
use serde_json::{json, Value};

use super::show::{self, pinned};
use super::{Artifact, Item, ItemId, Results, Take};
use crate::authoring::{self, CanvasDoc};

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
