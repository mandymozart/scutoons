//! #1214 U13: the ticket's last clauses end to end and without a sensor – a mapped tilt moves a rig parameter, and a
//! scripted motion shake starts the rig slot's event spore and fires the show row. The sample is a literal, the mapping
//! is deck-space's controls text, the show is a document.

use deck_core::sensors::{MotionSample, GRAVITY};
use deck_headless::{deck::Deck, motion_input};
use deck_show::conductor::Conductor;
use deck_space::controls::Controls;
use live_core::wire::Mode;

/// The rig on whose canvas the end-to-end proof plays: the motion input spore is its own silent track; the lamp track is
/// the slot whose event spore the shake starts, and its `knob.a` is the parameter the mapped tilt moves.
const RIG: &str = r#"
[rig]
subject = "character.movelamp"
track = [{ id = "input", instrument = "movein" }, { id = "lamp", instrument = "lamp" }]
route = [{ from = "input:move.events", to = "lamp:patch.start" }]

[[instrument]]
id = "movein"
kind = "pad"
node = [{ id = "move", kind = "world", source = "motion", listen = ["motion.shake"] }]

[[instrument]]
id = "lamp"
kind = "pad"
out = "voice"
node = [
  { id = "knob", kind = "add", a = 0.0, b = 0.0 },
  { id = "patch", kind = "events", start = "notes.notes", out = "notes.notes", generator = [{ id = "notes", kind = "arp", rate = 4.0 }] },
  { id = "voice", kind = "osc", gain = 0.12 },
]
link = [{ from = "patch.cv", to = "voice.cv" }]
"#;

const SHOW: &str = r#"{
  "id": "motion-tilt-show",
  "version": 1,
  "toons": ["catpope"],
  "outlets": [{ "id": "left" }],
  "rows": [
    {
      "id": "motion-row",
      "fire": { "event": "motion.shake", "how": "auto" },
      "cells": { "left": { "mode": "play", "piece": "scene:motion" } }
    }
  ]
}"#;

fn spike(at_ms: f64) -> MotionSample {
    MotionSample::new([0.0, 0.0, GRAVITY + 9.0], [0.0; 3], [0.0, 0.0, 0.0, 1.0], at_ms)
}

/// Half of gravity on the phone's x axis is a tilt of 0.5, which a control reads as 0.75 (deck-core's fold, deck-space's
/// `MotionAxis::norm`).
fn tilted(at_ms: f64) -> MotionSample {
    MotionSample::new([GRAVITY * 0.5, 0.0, GRAVITY], [0.0; 3], [0.0, 0.0, 0.0, 1.0], at_ms)
}

#[test]
fn a_mapped_tilt_moves_the_parameter_and_a_shake_fires_the_slot_and_row() {
    let rig: deck_space::rig::Bundle = toml::from_str(RIG).unwrap();
    let scene = rig.play(None, None).unwrap().engine.scene;
    let mut deck = Deck::new(48_000.0, 2);
    deck.load(&scene).unwrap();
    let show = deck_show::document::parse(SHOW).unwrap();
    let mut conductor = Conductor::new(show);

    // the mapping the deck's controls carry: `motion tilt.x <path>`
    let mut controls = Controls::new(&["lamp_knob.a"]);
    assert!(controls.load_text("motion tilt.x lamp_knob.a").is_empty());

    // a tilt sample is no shake, and the one bound path gets its control value
    let tilt = tilted(1_000.0);
    let (events, no_outs) = motion_input(&mut deck, Some(&mut conductor), &tilt).unwrap();
    assert_eq!((events, no_outs.len()), (0, 0), "a tilt is not a shake");
    assert_eq!(conductor.current(), None, "no row fires on a tilt");
    let hits: Vec<(&str, f32)> = controls.motion(&tilt).collect();
    assert_eq!(hits.len(), 1, "the one mapping drives exactly one path");
    assert_eq!(hits[0].0, "lamp_knob.a");
    assert!((hits[0].1 - 0.75).abs() < 1e-6, "tilt.x 0.5 is 0.75 on the control: {}", hits[0].1);
    for (path, norm) in hits {
        // the page's one line (U5): the control's norm → the knob's parameter value → the deck's send
        let value = controls.value(path, norm).expect("the mapped path is a knob");
        deck.send(path, value, Mode::Force, 1.0).unwrap();
    }
    deck.run(250.0);
    let moved = deck.heard("lamp_knob.a").unwrap();
    assert!((moved - 0.75).abs() < 1e-3, "the mapped tilt moved the rig parameter, heard {moved}");

    // a scripted shake starts the slot's event spore and fires the show row listening for motion.shake
    let (events, outs) = motion_input(&mut deck, Some(&mut conductor), &spike(2_000.0)).unwrap();
    assert_eq!(events, 1);
    assert_eq!(conductor.current(), Some("motion-row"));
    assert!(outs.iter().any(|out| out.envelope().is_some()), "the fired row sends its cell to the slot's outlet");
    let seen = deck.run(250.0);
    assert!(seen.peak > 1e-4, "the routed shake starts the lamp slot's event spore: its arp plays the voice (peak {})", seen.peak);

    // a second spike inside deck-core's cap is the same physical shake and fires neither
    let (capped, no_outs) = motion_input(&mut deck, Some(&mut conductor), &spike(2_100.0)).unwrap();
    assert_eq!((capped, no_outs.len()), (0, 0));
}
