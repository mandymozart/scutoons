//! #1213 units 6–8: an Art-Net packet on loopback reaches the headless deck's DMX input path; its threshold crossing is
//! handed to the show conductor as `dmx.cross`, starts the rig slot's event spore, and fires the row whose
//! `fire.event` names that event – while the same frame moves the rig parameter cabled to `dmx:ch12`.

use adapters_core::Adapter;
use adapters_dmx_artnet::DmxArtNetAdapter;
use deck_headless::{deck::Deck, dmx_input};
use deck_show::conductor::Conductor;
use protocol::artnet::{ID, MIN_PROTOCOL_VERSION, OP_DMX};
use protocol::DeviceMsg;
use std::time::Duration;
use tokio::sync::mpsc;

/// The rig on whose canvas the end-to-end proof plays: the DMX input spore is its own silent track; the lamp track is
/// the slot whose event spore the crossing starts and whose `knob.a` the channel moves. The literal `dmx:ch12` route
/// carries no universe – the spore's universe stays device-layer routing metadata.
const RIG: &str = r#"
[rig]
subject = "character.dmxlamp"
track = [{ id = "input", instrument = "dmxin" }, { id = "lamp", instrument = "lamp" }]
route = [
  { from = "dmx:ch12", to = "lamp:knob.a" },
  { from = "input:dmx.events", to = "lamp:patch.start" },
]

[[instrument]]
id = "dmxin"
kind = "pad"
node = [{ id = "dmx", kind = "world", source = "dmx", channel = 12, universe = 2, threshold = 128, listen = ["dmx.cross"] }]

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

fn rig_scene() -> String {
    let rig: deck_space::rig::Bundle = toml::from_str(RIG).unwrap();
    rig.play(None, None).unwrap().engine.scene
}

const SHOW: &str = r#"{
  "id": "dmx-show",
  "version": 1,
  "toons": ["catpope"],
  "outlets": [{ "id": "left" }],
  "rows": [
    {
      "id": "dmx-row",
      "fire": { "event": "dmx.cross", "how": "auto" },
      "cells": { "left": { "mode": "play", "piece": "scene:dmx" } }
    }
  ]
}"#;

fn packet(universe: u16, channels: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&ID);
    out.extend_from_slice(&OP_DMX.to_le_bytes());
    out.extend_from_slice(&MIN_PROTOCOL_VERSION.to_be_bytes());
    out.extend_from_slice(&[0, 0]);
    out.push((universe & 0xff) as u8);
    out.push((universe >> 8) as u8);
    out.extend_from_slice(&(channels.len() as u16).to_be_bytes());
    out.extend_from_slice(channels);
    out
}

#[tokio::test]
async fn an_artnet_packet_on_loopback_fires_the_dmx_show_row() {
    let mut deck = Deck::new(48_000.0, 2);
    deck.load(&rig_scene()).unwrap();
    assert_eq!(deck.dmx_status_line().as_deref(), Some("dmx · ch 12 · nothing connected"), "before the first frame the spore says its source is absent");
    let show = deck_show::document::parse(SHOW).unwrap();
    let mut conductor = Conductor::new(show);

    let peer = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let mut adapter = DmxArtNetAdapter::new("lights", "127.0.0.1:0", 2).unwrap();
    let (tx, mut rx) = mpsc::channel(4);
    adapter.start(tx).unwrap();
    let listen = adapter.local_addr().unwrap();
    assert!(listen.ip().is_loopback());

    let mut levels = vec![0; 12];
    levels[11] = 255;
    peer.send_to(&packet(2, &levels), listen).await.unwrap();
    let inbound = tokio::time::timeout(Duration::from_secs(2), rx.recv()).await.unwrap().expect("the loopback packet");
    adapter.stop().unwrap();
    let DeviceMsg::Dmx(msg) = inbound.msg else { panic!("Art-Net input is a DMX range") };
    assert_eq!(msg.ch, 1);
    assert_eq!(msg.values, levels);

    let (report, outs) = dmx_input(&mut deck, Some(&mut conductor), 2, msg.ch as u16, &msg.values).unwrap();
    assert_eq!((report.written, report.events), (1, 1), "the frame writes the channel's control value and crosses threshold 128 once");
    assert_eq!(deck.dmx_status_line(), None, "the first frame connects the spore's source");
    assert_eq!(conductor.current(), Some("dmx-row"));
    assert!(outs.iter().any(|out| out.envelope().is_some()), "the fired row sends its cell to the slot's outlet");

    let seen = deck.run(250.0);
    let moved = deck.heard("lamp_knob.a").unwrap();
    assert!((moved - 1.0).abs() < 0.01, "255 is 1.0 on the rig parameter cabled to dmx:ch12, heard {moved}");
    assert!(seen.peak > 1e-4, "the crossing starts the lamp slot's event spore: its arp plays the cabled voice (peak {})", seen.peak);
}

/// #1213 unit 7 (nothing connected is said): without any listener feeding the deck, the DMX spore's level reads as
/// zero and one status line says its source never connected – on the deck and in the HUD's report lines. Once a frame
/// arrives the line is gone, and a scene without a DMX spore has no line and no crash.
#[test]
fn without_a_listener_the_nothing_connected_line_is_shown() {
    let mut deck = Deck::new(48_000.0, 2);
    assert_eq!(deck.dmx_status_line(), None, "before a scene is loaded there is nothing to say – and no crash");
    deck.load(&rig_scene()).unwrap();
    assert_eq!(deck.dmx_status_line().as_deref(), Some("dmx · ch 12 · nothing connected"));
    let status = deck.hud_status("dmx", 60.0, false);
    assert!(
        status.report.lines.iter().any(|line| line == "dmx · ch 12 · nothing connected"),
        "the flash report / HUD carries the one line: {:?}",
        status.report.lines
    );
    // the absent source reads as zero + flag, never as a live zero
    let state = deck.dmx_channel_state(Some(2), 12);
    assert_eq!(state.map(|s| (s.value, s.connected)), Some((0, false)));

    deck.dmx(2, 1, &[0; 12]).unwrap();
    assert_eq!(deck.dmx_status_line(), None, "a first frame on the spore's universe connects its source");
    let state = deck.dmx_channel_state(Some(2), 12);
    assert_eq!(state.map(|s| (s.value, s.connected)), Some((0, true)), "a live zero is not nothing connected");

    let mut plain = Deck::new(48_000.0, 2);
    plain.load("[[node]]\nid = \"out\"\nkind = \"audio_out\"\n").unwrap();
    assert_eq!(plain.dmx_status_line(), None, "a scene without a DMX spore says nothing – and does not crash");
}
