---
id: deck.render-tiers
title: "Render tiers: lean, full, showpiece"
kind: architecture
area: deck
decision: chosen
built: partial
as_of: 2026-12-21
rank: 45
preview: atlas/previews/deck.render-tiers.jpg
work: "#921, #922, #920"
---

# Render tiers: lean, full, showpiece

- Decision: Astra, 2026-12-21 review under the owner’s delegation: chosen. Adopt the three targets under RULES L1–L6; L7 stays open.
- Built: `deck/os/profiles.toml` defines lean and full, with no showpiece profile; `deck/scene-features/src/main.rs` selects scene features.
- Source: [RENDER-TIERS.md](../../agents/research/RENDER-TIERS.md), [RENDER-AUDIO-BUDGET.md](../../agents/research/RENDER-AUDIO-BUDGET.md)
- Material: [SPORES-EFFECTS.html](../../agents/research/SPORES-EFFECTS.html) (the concept sketches)
