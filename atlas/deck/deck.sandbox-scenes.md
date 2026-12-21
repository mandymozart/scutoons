---
id: deck.sandbox-scenes
title: "The native deck's sandbox scenes"
kind: prototype
area: deck
decision: chosen
built: integrated
as_of: 2026-12-21
rank: 83
---

# The native deck's sandbox scenes

Twenty-two scene files for development and headless checks.

- Decision: Astra, 2026-12-21 review under the owner’s delegation: chosen. Keep the dev-only scene split directed in decisions/deck.md, 2026-11-08 (#427).
- Built: `deck/native/src/switcher.rs` loads `deck/native/scenes/sandbox/` in dev mode; `deck/headless/src/main.rs` also reads the fixtures.
- Source: [deck/native/scenes/sandbox/](../../deck/native/scenes/sandbox/)
