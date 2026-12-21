---
id: deck.scene-package
title: "One graph format and a signed scene package"
kind: architecture
area: deck
decision: candidate
built: partial
as_of: 2026-12-21
rank: 92
work: "#288, #393"
---

# One graph format and a signed scene package

- Decision: Astra, 2026-12-21 review under the owner’s delegation: candidate. Version pinning is settled in decisions/deck.md, 2026-11-08; the signed container is not.
- Built: `deck/space/src/scene_document.rs` resolves a graph and `deck/show/src/flash.rs` pins versions; neither provides a signed scene package.
- Source: [SCENE-PACKAGE.md](../../agents/research/SCENE-PACKAGE.md), [SCENES.md](../../agents/research/SCENES.md)
