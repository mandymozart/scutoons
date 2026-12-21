---
id: deck.unification.masters
title: "Masters: a shot's action and its view"
kind: architecture
area: deck
decision: chosen
built: partial
as_of: 2026-12-21
rank: 18
preview: atlas/previews/deck.unification.masters.jpg
work: "#1173 (closed)"
---

# Masters: a shot's action and its view

Changes deck.unification.transforms in five places.

- Decision: Astra, 2026-12-21 review under the owner’s delegation: chosen. Reusable masters and shot slots follow the answers in MASTERS.md and #1173.
- Built: `deck/story/src/masters.rs` defines pinned instances and bundles; `deck/editor/src/story/masters.rs` edits them. This covers the reuse model, not every shot proposal.
- Source: [unification/MASTERS.md](../../agents/research/redesign/unification/MASTERS.md)
- Material: [unification/canvas-flow-prototype.html](../../agents/research/redesign/unification/canvas-flow-prototype.html)
