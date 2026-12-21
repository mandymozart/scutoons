---
id: creator.spores.view
title: "The Spores view and the picker at an inlet"
kind: visual design
area: creator
decision: chosen
built: partial
as_of: 2026-12-21
rank: 48
preview: atlas/previews/creator.spores.view.jpg
---

# The Spores view and the picker at an inlet

- Decision: the source's line 1: draft round 1, nothing decided except what is marked "owner's word". Astra, 2026-12-21 review under the owner’s delegation: chosen. Keep the inlet and listener model agreed in decisions/creator.md on 2026-11-24, not every draft detail.
- Built: `creator/src/lib/components/shell/spores-panel.svelte` hosts the view; `deck/spores/src/registry.rs` ranks offers by context, not a separate picker for each draft.
- Source: [redesign/lap2/SPORES-VIEW.md](../../agents/research/redesign/lap2/SPORES-VIEW.md)
- Material: [redesign/lap2/spores-view.html](../../agents/research/redesign/lap2/spores-view.html), [redesign/lap2/spores-demo.html](../../agents/research/redesign/lap2/spores-demo.html)
