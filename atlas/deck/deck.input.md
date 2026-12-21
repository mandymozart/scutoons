---
id: deck.input
title: "Input: one adapter code, a helper for heavy inputs"
kind: architecture
area: deck
decision: chosen
built: partial
as_of: 2026-12-21
rank: 37
work: "#468"
---

# Input: one adapter code, a helper for heavy inputs

- Decision: 2026-11-16, [decisions/deck.md](../../agents/decisions/deck.md) `[inputs]`: section 8 as recommended, 8.1 and 8.4 refined
- Built: `deck/adapters/` includes MIDI, DMX and OSC; `deck/space/src/resolver/mapping.rs` maps inputs, not every device in the survey.
- Source: [INPUT.md](../../agents/research/INPUT.md)
