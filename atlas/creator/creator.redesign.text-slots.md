---
id: creator.redesign.text-slots
title: "Text and slot based edit views in the creator"
kind: research
area: creator
decision: chosen
built: partial
as_of: 2026-12-21
rank: 108
work: "#673 (closed)"
---

# Text and slot based edit views in the creator

- Decision: an analysis the owner asked for 2026-11-20 (the source's line 1); it fed draft round 2. Astra, 2026-12-21 review under the owner’s delegation: chosen. Keep the distinction between prose, metadata and media slots from #673 (RULES H6).
- Built: `creator/src/lib/components/writing/writing-page.svelte` separates prose and `shared/media/src/file-slot.svelte` handles media; not all 30 views were converted together.
- Source: [redesign/TEXT-SLOTS.md](../../agents/research/redesign/TEXT-SLOTS.md)
