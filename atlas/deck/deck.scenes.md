---
id: deck.scenes
title: "Scenes: sources, storage, loading on a deck"
kind: architecture
area: deck
decision: chosen
built: partial
as_of: 2026-12-21
rank: 17
work: "#267, #427, #488, #243, #487, #489"
---

# Scenes: sources, storage, loading on a deck

- Decision: Astra, 2026-12-21 review under the owner’s delegation: chosen. Keep versioned scene documents and the shared loader (decisions/deck.md, 2026-11-11); not every proposal in §§2–6.
- Built: `deck/space/src/scene_document.rs` defines and validates scenes; `deck/space/src/published.rs` loads versioned scenes on native and browser decks. The wider plan goes further.
- Source: [SCENES.md](../../agents/research/SCENES.md)
- Now: server/docs/API.md "Scenes"
