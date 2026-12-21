---
id: creator.redesign.inventory
title: "The creator's areas mapped to Scene, Asset, Show, Perform"
kind: reference
area: creator
decision: chosen
built: partial
as_of: 2026-12-21
rank: 107
work: "#654 (closed)"
---

# The creator's areas mapped to Scene, Asset, Show, Perform

The map the rollout tickets worked from; a row is refreshed when its area moves.

- Decision: Astra, 2026-12-21 review under the owner’s delegation: chosen. Keep #654 as the rollout reference, not a separate design mandate.
- Built: `creator/src/lib/shell/address.ts` maps items to workspaces; `creator/src/lib/shell/workspaces.ts` builds the row. The inventory includes earlier layouts.
- Source: [redesign/INVENTORY.md](../../agents/research/redesign/INVENTORY.md)
