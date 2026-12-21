---
id: deck.engine.one-engine
title: "One engine for the stage and the browser"
kind: architecture
area: deck
decision: chosen
built: partial
as_of: 2026-12-21
rank: 2
work: "#305–#310, #317–#322"
---

# One engine for the stage and the browser

- Decision: owner 2026-11-02: two audio engines "can not be and is a fundamental design flaw"; RULES A4 `[one-engine]`
- Built: `deck/native/src/audio/` and `deck/space-web/src/scene.rs` use the shared `deck/engine/`; this establishes the common engine, not every phase of the refactor.
- Source: [ENGINE-ALIGNMENT.md](../../agents/research/ENGINE-ALIGNMENT.md), [ENGINE-REFACTOR-PLAN.md](../../agents/research/ENGINE-REFACTOR-PLAN.md)
