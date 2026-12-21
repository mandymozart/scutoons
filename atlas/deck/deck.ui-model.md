---
id: deck.ui-model
title: "The deck UI model crate"
kind: architecture
area: deck
decision: chosen
built: partial
as_of: 2026-12-21
rank: 54
work: "#374, #386"
---

# The deck UI model crate

- Decision: Astra, 2026-12-21 review under the owner’s delegation: chosen. Share the HUD and menu model rather than duplicate platform logic (RULES A1, A6; #386).
- Built: `deck/ui/src/menu.rs` now includes Live, Scenes and Settings beyond the HUD; Avatar, Equip and Mappings remain placeholders.
- Source: [DECK-UI-MODEL.md](../../agents/research/DECK-UI-MODEL.md)
