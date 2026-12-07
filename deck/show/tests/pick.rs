//! #1106 (unify E6): a row's cell picks a representation of a story scene – its `piece` is `chapter:<n>.<id>` (the
//! story scene or one of its representations) and `pick` the storyfront. The conductor resolves it against the
//! chapters fed it: the pick's scene in its look, the script as text. Missed: logged, the piece plays as it is.
use deck_show::{parse, Conductor, Logged, Now};
use protocol::{LayerSrc, Message};

/// story scene 25 of catpope's chapter 3: the blocking scene (the show's pick) and the script.
const CHAPTER: &str = r#"{
    "number": 3,
    "scenes": [{
        "id": "story-25",
        "canon": "story-25-blocking",
        "representations": [
            { "kind": "script", "id": "story-25-script", "ref": "season-script:catpope:1", "scene": 25,
              "text": { "en": "EXT. VILLAGE – DAY\nSnow." } },
            { "kind": "scene", "id": "story-25-blocking", "ref": "scene:catpope-3-25-blocking" }
        ],
        "picks": [
            { "by": "show:feilchen-live", "rep": "story-25-blocking", "look": "blocking" },
            { "by": "show:feilchen-live", "rep": "story-25-script" }
        ]
    }]
}"#;

const SHOW: &str = r#"{
    "id": "feilchen-live", "version": 1, "toons": ["catpope"],
    "outlets": [{ "id": "left" }],
    "rows": [
        { "id": "blocking", "cells": { "left": { "mode": "play", "piece": "chapter:3.story-25", "pick": "" } } },
        { "id": "script", "cells": { "left": { "mode": "play", "piece": "chapter:3.story-25-script", "pick": "show:feilchen-live" } } },
        { "id": "nobody-picked", "cells": { "left": { "mode": "play", "piece": "chapter:3.story-25", "pick": "show:other-show" } } },
        { "id": "plain", "cells": { "left": { "mode": "play", "piece": "scene:nave" } } }
    ]
}"#;

fn conductor() -> Conductor {
    let mut c = Conductor::new(parse(SHOW).unwrap());
    c.chapter(CHAPTER).unwrap();
    c
}

/// the outlet's first layer src
fn layer(cells: &[deck_show::Out], outlet: &str) -> Option<LayerSrc> {
    cells
        .iter()
        .filter_map(deck_show::Out::envelope)
        .find_map(|e| match &e.message {
            Message::Cell(c) if c.outlet == outlet => c.cell.layers.as_deref()?.first().map(|l| l.src.clone()),
            _ => None,
        })
}

#[test]
fn a_row_plays_the_storyfronts_scene_in_its_look() {
    let mut c = conductor();
    let out = c.fire("blocking", Now::at(0));
    let Some(LayerSrc::Piece(p)) = layer(&out, "left") else { panic!("a piece layer") };
    // the storyfront's pick resolved: the picked scene, its look and the story's lights on the wire
    assert_eq!(p.piece, "scene:catpope-3-25-blocking");
    assert_eq!(p.pick.as_ref().map(|p| p.look.as_str()), Some("blocking"));
    // the stage marks the show's own front, "" read as show:<id>
    let on = c.on_stage("left").unwrap();
    assert!(matches!(&on.playing, deck_show::conductor::Playing::Piece { piece, pick: Some(_), .. } if piece == "scene:catpope-3-25-blocking"));
}

#[test]
fn a_row_shows_a_script_representation_as_text() {
    let mut c = conductor();
    let out = c.fire("script", Now::at(0));
    let Some(LayerSrc::Text(t)) = layer(&out, "left") else { panic!("a text layer") };
    assert_eq!(t.text.get("en").map(|s| s.as_str()), Some("EXT. VILLAGE – DAY\nSnow."));
    assert!(matches!(&c.on_stage("left").unwrap().playing, deck_show::conductor::Playing::Text { of, .. } if of == "chapter:3.story-25-script"));
}

#[test]
fn a_front_that_picked_nothing_falls_back_to_the_canon() {
    let mut c = conductor();
    let out = c.fire("nobody-picked", Now::at(0));
    let Some(LayerSrc::Piece(p)) = layer(&out, "left") else { panic!("a piece layer") };
    assert_eq!(p.piece, "scene:catpope-3-25-blocking", "the canon plays for a front without a pick of the scene");
    assert_eq!(p.pick.as_ref().map(|p| p.look.as_str()), Some("detail"), "in the canon's own look");
}

#[test]
fn a_missed_pick_is_logged_and_the_piece_plays_as_it_is() {
    let mut c = Conductor::new(parse(SHOW).unwrap());
    // no chapter fed
    let out = c.fire("blocking", Now::at(0));
    let Some(LayerSrc::Piece(p)) = layer(&out, "left") else { panic!("a piece layer") };
    assert_eq!(p.piece, "chapter:3.story-25");
    assert!(p.pick.is_none());
    assert!(matches!(c.log().last().map(|e| &e.what), Some(Logged::PickMissed { row, .. }) if row == "blocking"));
}

#[test]
fn no_pick_plays_the_piece_as_it_is() {
    let mut c = conductor();
    let out = c.fire("plain", Now::at(0));
    let Some(LayerSrc::Piece(p)) = layer(&out, "left") else { panic!("a piece layer") };
    assert_eq!((p.piece.as_str(), p.pick.is_none()), ("scene:nave", true));
    assert!(!c.log().any(|e| matches!(e.what, Logged::PickMissed { .. })));
}
