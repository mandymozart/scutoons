---
id: xr.geo-anchor
title: "Tie an XR scene to a place in the real world"
kind: concept
area: xr
decision: chosen
built: partial
as_of: 2026-12-21
rank: 89
work: "#714 (open)"
---

# Tie an XR scene to a place in the real world

- Decision: Astra, 2026-12-21 review under the owner’s delegation: chosen. Use surveyed markers with GPS narrowing and SLAM between them (decisions/xr.md, 2026-11-23); D5 remains open.
- Built: `deck/space/src/scene_parts.rs` stores Geo markers and `deck/editor/src/scene_parts.rs` adds them; field positioning between markers remains open (#714).
- Source: [scenes/PLAN.md](../../agents/research/scenes/PLAN.md)
