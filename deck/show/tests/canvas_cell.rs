//! #1211: a show cell is a slot – a cell holding a canvas (`piece` = `generator:<id>`, its use's stable `slot`) plays
//! what the canvas picked when its row fires: a Library still as a picture (the outlet's decks are told to fetch it
//! first, `media.preload`), a scene as a piece. Nothing picked: black and a log line – a fire starts no run. A cell with
//! a scene plays as before.
use deck_show::{parse, Conductor, Logged, Now};
use protocol::{LayerSrc, Message};

const STILL: &str = "image:catpope/show/cell-opening-left-frame-1.png";

/// a results document of show `feilchen-live`'s slot `slot` whose pick is the passed take `work`
fn picked(slot: &str, work: &str) -> String {
    serde_json::json!({
        "owner": format!("show:feilchen-live/{slot}"),
        "issued": 1,
        "items": [{
            "id": { "run": 1, "take": null },
            "made_by": { "canvas": "generator:ink", "version": 1, "run": 1, "from": 1 },
            "producer": "frame",
            "take": { "passed": { "work": work, "preview": work } }
        }],
        "layout": {},
        "next_group": 0,
        "picked": { "run": 1, "take": null },
        "pick_revision": 1
    })
    .to_string()
}

/// four rows: a canvas cell with a picked still, one with a picked scene, one that has picked nothing, a plain scene
/// cell; `right` mirrors `left` in the first
fn show() -> String {
    let results = serde_json::json!({
        "cell-still": picked("cell-still", STILL),
        "cell-scene": picked("cell-scene", "scene:vigil"),
    });
    serde_json::json!({
        "id": "feilchen-live", "version": 1, "reads": 4, "toons": ["catpope"],
        "outlets": [{ "id": "left" }, { "id": "right" }],
        "rows": [
            { "id": "still", "cells": {
                "left": { "mode": "play", "piece": "generator:ink", "canvas": { "slot": "cell-still", "source": "scene:nave" } },
                "right": { "mode": "mirror", "of": "left" } } },
            { "id": "scene", "cells": { "left": { "mode": "play", "piece": "generator:ink", "canvas": { "slot": "cell-scene" } } } },
            { "id": "unpicked", "cells": { "left": { "mode": "play", "piece": "generator:ink", "canvas": { "slot": "cell-new" } } } },
            { "id": "plain", "cells": { "left": { "mode": "play", "piece": "scene:nave" } } },
            { "id": "file", "cells": { "left": { "mode": "play", "piece": STILL } } }
        ],
        "spore_results": results
    })
    .to_string()
}

fn conductor() -> Conductor {
    let mut c = Conductor::new(parse(&show()).expect("the show with cell canvases reads"));
    c.media_cdn("https://cdn.test/media/");
    c
}

fn messages(out: &[deck_show::Out]) -> Vec<&Message> {
    out.iter().filter_map(deck_show::Out::envelope).map(|e| &e.message).collect()
}

fn layer(out: &[deck_show::Out], outlet: &str) -> Option<LayerSrc> {
    messages(out).into_iter().find_map(|m| match m {
        Message::Cell(c) if c.outlet == outlet => c.cell.layers.as_deref()?.first().map(|l| l.src.clone()),
        _ => None,
    })
}

#[test]
fn a_canvas_cell_plays_its_picked_still_as_a_preloaded_picture() {
    let mut c = conductor();
    let out = c.fire("still", Now::at(0));
    let all = messages(&out);
    // the preload comes before the cell that shows it, with the file under the fed CDN base
    let preload = all.iter().position(|m| matches!(m, Message::MediaPreload(p) if p.outlet == "left")).expect("a preload for left");
    let cell = all.iter().position(|m| matches!(m, Message::Cell(c) if c.outlet == "left")).expect("a cell for left");
    assert!(preload < cell, "the decks are told to fetch it before they show it");
    let Message::MediaPreload(p) = all[preload] else { unreachable!() };
    assert_eq!(p.items.len(), 1);
    assert_eq!(p.items[0].id, STILL);
    assert_eq!(p.items[0].url.as_deref(), Some("https://cdn.test/media/catpope/show/cell-opening-left-frame-1.png"));
    let Some(LayerSrc::Image(m)) = layer(&out, "left") else { panic!("an image layer on left") };
    assert_eq!(m.media, STILL);
    assert!(matches!(&c.on_stage("left").unwrap().playing, deck_show::conductor::Playing::Picture { of, media } if of == "generator:ink" && media == STILL));
    // the mirror shows the same picture and is told to fetch it too
    assert!(matches!(layer(&out, "right"), Some(LayerSrc::Image(m)) if m.media == STILL));
    assert!(all.iter().any(|m| matches!(m, Message::MediaPreload(p) if p.outlet == "right" && p.items[0].id == STILL)));
}

#[test]
fn a_canvas_that_picked_a_scene_plays_it_as_a_piece() {
    let mut c = conductor();
    let out = c.fire("scene", Now::at(0));
    let Some(LayerSrc::Piece(p)) = layer(&out, "left") else { panic!("a piece layer") };
    assert_eq!(p.piece, "scene:vigil");
    assert!(!messages(&out).iter().any(|m| matches!(m, Message::MediaPreload(_))), "a scene needs no preload");
}

#[test]
fn a_canvas_with_nothing_picked_goes_black_and_says_why() {
    let mut c = conductor();
    c.fire("plain", Now::at(0));
    let out = c.fire("unpicked", Now::at(10));
    assert_eq!(c.on_stage("left").map(|s| &s.playing), Some(&deck_show::conductor::Playing::Black));
    assert!(matches!(&messages(&out)[..], [Message::Cell(c)] if c.outlet == "left" && c.cell.mode == protocol::CellMode::Black));
    assert!(c.log().any(|e| matches!(&e.what, Logged::CanvasMissed { row, column, canvas, why }
        if row == "unpicked" && column == "left" && canvas == "generator:ink" && why.contains("picked nothing"))));
}

#[test]
fn a_scene_cell_plays_as_before_and_a_file_cell_as_a_picture() {
    let mut c = conductor();
    let out = c.fire("plain", Now::at(0));
    let Some(LayerSrc::Piece(p)) = layer(&out, "left") else { panic!("a piece layer") };
    assert_eq!(p.piece, "scene:nave");
    assert!(!messages(&out).iter().any(|m| matches!(m, Message::MediaPreload(_))));
    let out = c.fire("file", Now::at(10));
    assert!(matches!(layer(&out, "left"), Some(LayerSrc::Image(m)) if m.media == STILL));
}

#[test]
fn without_a_cdn_the_preload_names_the_path_as_it_stands() {
    let mut c = Conductor::new(parse(&show()).unwrap());
    let out = c.fire("still", Now::at(0));
    let url = messages(&out).into_iter().find_map(|m| match m {
        Message::MediaPreload(p) => p.items[0].url.clone(),
        _ => None,
    });
    assert_eq!(url.as_deref(), Some("catpope/show/cell-opening-left-frame-1.png"));
}
