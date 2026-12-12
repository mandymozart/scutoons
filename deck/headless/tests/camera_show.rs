//! #1215 U12: the ticket's close without a camera – a mapped jaw moves a rig parameter, and a scripted blink starts the
//! rig slot's event spore and fires the show row. The sample is a literal, the mapping is deck-space's controls text, the
//! show is a document; the camera's own hardware proof is the owner's (U11's measured run).
use deck_core::sensors::{CameraSample, FACE_EYE_BLINK_LEFT, FACE_EYE_BLINK_RIGHT, FACE_JAW_OPEN};
use deck_headless::{camera_input, deck::Deck};
use deck_show::conductor::Conductor;
use deck_space::controls::Controls;
use live_core::wire::Mode;

/// The rig on whose canvas the proof plays: the camera input spore is its own silent track; the lamp track is the slot
/// whose event spore the blink starts, and its `knob.a` is the parameter the mapped jaw moves.
const RIG: &str = r#"
[rig]
subject = "character.movelamp"
track = [{ id = "input", instrument = "movein" }, { id = "lamp", instrument = "lamp" }]
route = [{ from = "input:move.events", to = "lamp:patch.start" }]

[[instrument]]
id = "movein"
kind = "pad"
node = [{ id = "move", kind = "world", source = "camera", listen = ["face.blink"] }]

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
  "id": "camera-show",
  "version": 1,
  "toons": ["catpope"],
  "outlets": [{ "id": "left" }],
  "rows": [
    {
      "id": "camera-row",
      "fire": { "event": "face.blink", "how": "auto" },
      "cells": { "left": { "mode": "play", "piece": "scene:camera" } }
    }
  ]
}"#;

/// the mouth's expression, already 0..1 in deck-core's fold; the eyes open unless `blink` is above the threshold
fn sample(at_ms: f64, jaw: f32, blink: f32) -> CameraSample {
    let mut shapes = [0.0; 52];
    shapes[FACE_JAW_OPEN] = jaw;
    shapes[FACE_EYE_BLINK_LEFT] = blink;
    shapes[FACE_EYE_BLINK_RIGHT] = blink;
    CameraSample { shapes, yaw: 0.0, pitch: 0.0, roll: 0.0, energy: 0.0, centroid: [0.5, 0.5], luma: 0.5, at_ms }
}

#[test]
fn a_mapped_jaw_moves_the_parameter_and_a_blink_fires_the_slot_and_row() {
    let rig: deck_space::rig::Bundle = toml::from_str(RIG).unwrap();
    let scene = rig.play(None, None).unwrap().engine.scene;
    let mut deck = Deck::new(48_000.0, 2);
    deck.load(&scene).unwrap();
    let show = deck_show::document::parse(SHOW).unwrap();
    let mut conductor = Conductor::new(show);

    // the mapping the deck's controls carry: `camera jaw.open <path>` (U6's text, the same in the browser)
    let mut controls = Controls::new(&["lamp_knob.a"]);
    assert!(controls.load_text("camera jaw.open lamp_knob.a").is_empty());

    // the mouth opens: no blink, and the one bound path gets the expression's own control value
    let open = sample(1_000.0, 0.8, 0.0);
    let (events, no_outs) = camera_input(&mut deck, Some(&mut conductor), &open).unwrap();
    assert_eq!((events, no_outs.len()), (0, 0), "open eyes are no event");
    assert_eq!(conductor.current(), None, "no row fires on a mouth");
    let hits: Vec<(&str, f32)> = controls.camera(&open).collect();
    assert_eq!(hits.len(), 1, "the one mapping drives exactly one path");
    assert_eq!(hits[0].0, "lamp_knob.a");
    assert!((hits[0].1 - 0.8).abs() < 1e-6, "an expression is already 0..1 on the control: {}", hits[0].1);
    for (path, norm) in hits {
        // the deck's one line (U5's shape): the control's norm → the knob's parameter value → the deck's send
        let value = controls.value(path, norm).expect("the mapped path is a knob");
        deck.send(path, value, Mode::Force, 1.0).unwrap();
    }
    deck.run(250.0);
    let moved = deck.heard("lamp_knob.a").unwrap();
    assert!((moved - 0.8).abs() < 1e-3, "the mapped jaw moved the rig parameter, heard {moved}");

    // a closed burst is exactly one blink: the first shut frame, none while it stays shut, none inside deck-core's cap
    let (first, _) = camera_input(&mut deck, Some(&mut conductor), &sample(2_000.0, 0.0, 0.9)).unwrap();
    let (held, _) = camera_input(&mut deck, Some(&mut conductor), &sample(2_050.0, 0.0, 0.9)).unwrap();
    let (inside, _) = camera_input(&mut deck, Some(&mut conductor), &sample(2_100.0, 0.0, 0.9)).unwrap();
    assert_eq!((first, held, inside), (1, 0, 0), "one closed burst is one face.blink and the cap refuses the next");
    assert_eq!(conductor.current(), Some("camera-row"), "the blink fired the show row listening for face.blink");
    let seen = deck.run(250.0);
    assert!(seen.peak > 1e-4, "the routed blink starts the lamp slot's event spore: its arp plays the voice (peak {})", seen.peak);
}
