---
id: deck.editor.one-editor
title: "The creator's one editor, growing from the rig designer"
kind: concept
area: deck
decision: superseded
built: partial
as_of: 2026-12-21
rank: 133
work: "#242, #280–#282"
next: deck.editor.unification
---

# The creator's one editor, growing from the rig designer

The workspace model continued in creator.workspace-host; editing moved to deck.editor.unification.

- Decision: in part, owner 2026-11-02: the name "workspace", the scene editor in the same editor, the routing of section 4 – "routing plus context is fine for me". Astra, 2026-12-21 review under the owner’s delegation: superseded. Rig and scene editing moved to the deck, not one creator editor (#1069).
- Built: `creator/src/routes/(app)/edit/[key]/+page.svelte` keeps the address but opens a Library record; editing runs in `deck/editor/src/rigs.rs`.
- Source: [EDITOR.md](../../agents/research/EDITOR.md)
