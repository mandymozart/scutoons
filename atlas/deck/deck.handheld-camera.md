---
id: deck.handheld-camera
title: "The handheld camera: a phone steers the camera"
kind: concept
area: deck
decision: chosen
built: integrated
as_of: 2026-12-21
rank: 51
work: "#469, #213"
---

# The handheld camera: a phone steers the camera

The earlier WebRTC road is gone.

- Decision: Astra, 2026-12-21 review under the owner’s delegation: chosen. Keep phone steering over the live relay, as directed in decisions/deck.md on 2026-11-10.
- Built: `viewer/src/routes/live/cameras/[id]/+page.svelte` and `deck/editor/src/take.rs` support phone steering; #1110 removed the old creator phone page. No S22 run verified here.
- Source: [HANDHELD-CAMERA.md](../../agents/research/HANDHELD-CAMERA.md)
