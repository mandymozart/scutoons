---
id: xr.scene-format
title: "What goes in an XR scene"
kind: architecture
area: xr
decision: chosen
built: integrated
as_of: 2026-12-21
rank: 22
work: "#1124 (closed)"
---

# What goes in an XR scene

- Decision: the source's line 1: option 1 is decided
- Built: `deck/space/src/scene_parts.rs` defines Target, Surface and Geo on ordinary scenes; `deck/space/src/scene_targets.rs` handles tracking and `deck/editor/src/scene_parts.rs` adds the items (#1136).
- Source: [redesign/xr/FORMAT.md](../../agents/research/redesign/xr/FORMAT.md)
