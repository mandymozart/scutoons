//! #1214: an injected motion sample reaches the headless deck's device input path; its rate-capped shake starts the
//! rig slot's event spore and is handed to the show conductor as `motion.shake`, without a phone or sensor.

use deck_core::sensors::{MotionSample, GRAVITY};
use deck_headless::{deck::Deck, motion_input};
use deck_show::conductor::Conductor;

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
  { id = "patch", kind = "events", start = "notes.notes", out = "notes.notes", generator = [{ id = "notes", kind = "arp", rate = 4.0 }] },
  { id = "voice", kind = "osc", gain = 0.12 },
]
link = [{ from = "patch.cv", to = "voice.cv" }]
"#;

const SHOW: &str = r#"{
  "id": "motion-show",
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

#[test]
fn an_injected_motion_sample_burst_fires_the_motion_show_row_once() {
    let rig: deck_space::rig::Bundle = toml::from_str(RIG).unwrap();
    let scene = rig.play(None, None).unwrap().engine.scene;
    let mut deck = Deck::new(48_000.0, 2);
    deck.load(&scene).unwrap();
    let show = deck_show::document::parse(SHOW).unwrap();
    let mut conductor = Conductor::new(show);

    let (events, outs) = motion_input(&mut deck, Some(&mut conductor), &spike(100.0)).unwrap();
    assert_eq!(events, 1);
    assert_eq!(conductor.current(), Some("motion-row"));
    assert!(outs.iter().any(|out| out.envelope().is_some()), "the fired row sends its cell to the slot's outlet");

    let (capped, no_outs) = motion_input(&mut deck, Some(&mut conductor), &spike(200.0)).unwrap();
    assert_eq!((capped, no_outs.len()), (0, 0), "inside deck-core's cap the burst is one physical shake");
    let seen = deck.run(250.0);
    assert!(seen.peak > 1e-4, "the routed shake starts the lamp slot's event spore: its arp plays the voice (peak {})", seen.peak);
}
