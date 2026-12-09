//! #1213 unit 6: an Art-Net packet on loopback reaches the headless deck's DMX input path; its threshold crossing is
//! handed to the show conductor as `dmx.cross`, and the row whose `fire.event` names that event fires.

use adapters_core::Adapter;
use adapters_dmx_artnet::DmxArtNetAdapter;
use deck_headless::{deck::Deck, dmx_input};
use deck_show::conductor::Conductor;
use protocol::artnet::{ID, MIN_PROTOCOL_VERSION, OP_DMX};
use protocol::DeviceMsg;
use std::time::Duration;
use tokio::sync::mpsc;

const SCENE: &str = r#"[[node]]
id = "dmx"
kind = "world"
source = "dmx"
channel = 12
universe = 2
threshold = 128
listen = ["dmx.cross"]

[[node]]
id = "patch"
kind = "events"
start = "notes.notes"
out = "notes.notes"
generator = [{ id = "notes", kind = "arp" }]

[[node]]
id = "knob"
kind = "add"
a = 0.0
b = 0.0

[[node]]
id = "out"
kind = "audio_out"

[[link]]
from = "dmx.value"
to = "knob.a"

[[link]]
from = "dmx.events"
to = "patch.start"
"#;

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
    deck.load(SCENE).unwrap();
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
    assert_eq!(report.events, 1, "0 → 255 crosses the scene spore's threshold 128");
    assert_eq!(conductor.current(), Some("dmx-row"));
    assert!(outs.iter().any(|out| out.envelope().is_some()), "the fired row sends its cell to the slot's outlet");
}

/// #1213 unit 7 (nothing connected is said): without any listener feeding the deck, the DMX spore's level reads as
/// zero and one status line says its source never connected – on the deck and in the HUD's report lines. Once a frame
/// arrives the line is gone, and a scene without a DMX spore has no line and no crash.
#[test]
fn without_a_listener_the_nothing_connected_line_is_shown() {
    let mut deck = Deck::new(48_000.0, 2);
    assert_eq!(deck.dmx_status_line(), None, "before a scene is loaded there is nothing to say – and no crash");
    deck.load(SCENE).unwrap();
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
