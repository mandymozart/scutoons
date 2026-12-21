---
id: deck.text-engine
title: "A text engine for the deck-kit widgets"
kind: research
area: deck
decision: chosen
built: partial
as_of: 2026-12-21
rank: 41
work: "#775"
---

# A text engine for the deck-kit widgets

- Decision: Astra, 2026-12-21 review under the owner’s delegation: chosen. Use cached Parley for lettering, not spore labels (owner’s answer on #775).
- Built: `deck/story/src/lettering.rs` uses cached Parley layouts for slice lettering (#1112); this is not a replacement for every kit widget.
- Source: [text-engine/TEXT-ENGINE.md](../../agents/research/text-engine/TEXT-ENGINE.md), [text-engine/EGUI-COST.md](../../agents/research/text-engine/EGUI-COST.md)
- Material: [text-engine/proto/](../../agents/research/text-engine/proto/), [text-engine/probes/](../../agents/research/text-engine/probes/), [text-engine/egui-cost/](../../agents/research/text-engine/egui-cost/)
