---
id: deck.unification.model
title: "One model: how a chapter's story scenes are stored"
kind: architecture
area: deck
decision: chosen
built: integrated
as_of: 2026-12-21
rank: 3
work: "#1081 (closed)"
---

# One model: how a chapter's story scenes are stored

- Decision: 2026-12-02, [unification/PLAN.md](../../agents/research/redesign/unification/PLAN.md) line 1: the model's round 2 accepted by the owner; points marked *(my reading)* in the source are not decisions
- Built: `deck/story/src/story.rs` owns scenes, canon, representations and picks; `server/migrations/mysql/2026-12-03-story-scenes.mysql.sql` migrates chapter storage.
- Source: [unification/MODEL.md](../../agents/research/redesign/unification/MODEL.md)
