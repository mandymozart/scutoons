---
id: platform.scenes.what-travels
title: "Unify what travels between the containers"
kind: architecture
area: platform
decision: chosen
built: partial
as_of: 2026-12-21
rank: 33
preview: atlas/previews/platform.scenes.what-travels.jpg
work: "#703 (closed), #849 (epic, open)"
---

# Unify what travels between the containers

No renaming; the containers stay specific to their medium. Assets, sets, events and addresses are unified.

- Decision: 2026-11-20, the owner's answers in the concept's §0; D1–D4 and D6 of the plan decided
- Built: `deck/editor/src/book.rs` handles multiple toon books and `server/schema/api/address-book.schema.json` includes events; XR field work remains open (#849).
- Source: [scenes/CONCEPT.md](../../agents/research/scenes/CONCEPT.md), [scenes/PLAN.md](../../agents/research/scenes/PLAN.md)
- Material: [scenes/epic-drafts.html](../../agents/research/scenes/epic-drafts.html), [scenes/scenes-drafts.html](../../agents/research/scenes/scenes-drafts.html)
