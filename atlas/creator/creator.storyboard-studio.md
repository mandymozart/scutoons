---
id: creator.storyboard-studio
title: "The storyboard studio as part of the creator"
kind: architecture
area: creator
decision: superseded
built: removed
as_of: 2026-12-21
rank: 121
work: "#118 (open), #128 (open)"
next: deck.editor.unification
---

# The storyboard studio as part of the creator

It replaced the local studio of story.storyboard.

- Decision: Astra, 2026-12-21 review under the owner’s delegation: superseded. Story in the deck replaces the creator studio (#1110).
- Built: 04fa758e9 deleted `creator/src/lib/components/storyboard/storyboard-editor.svelte`; `creator/src/routes/(app)/[toonId]/chapter/[chapterNumber]/storyboard/+page.svelte` opens Story instead.
- Source: [STUDIO-IN-CREATOR.md](../../agents/research/STUDIO-IN-CREATOR.md)
