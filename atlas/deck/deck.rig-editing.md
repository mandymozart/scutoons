---
id: deck.rig-editing
title: "Rig editing: the designer lives in the creator"
kind: concept
area: deck
decision: superseded
built: partial
as_of: 2026-12-21
rank: 134
work: "#269, #280, #281, #350"
next: deck.editor.unification
---

# Rig editing: the designer lives in the creator

- Decision: 2026-11-02, the owner's design round #269; RULES A12 `[designer-in-creator]`. Astra, 2026-12-21 review under the owner’s delegation: superseded. The later owner decision puts rig editing only in the deck (decisions/creator.md, 2026-12-03, modules).
- Built: `deck/build/src/compile.rs` retains compilation; `creator/src/lib/shell/address.ts` retires the editor tabs in favour of `deck/editor/src/rigs.rs`.
- Source: [RIG-EDITING.md](../../agents/research/RIG-EDITING.md)
