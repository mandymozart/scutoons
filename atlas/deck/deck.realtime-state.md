---
id: deck.realtime-state
title: "A real-time game-state backend instead of the relay"
kind: research
area: deck
decision: parked
built: not built
as_of: 2026-12-21
rank: 116
work: "#222, #221"
---

# A real-time game-state backend instead of the relay

- Decision: Astra, 2026-12-21 review under the owner’s delegation: parked. Keep the relay and its #223 fixes; #222 found no need for a new backend.
- Built: `deck/relay/` remains the live transport; #223 corrected it rather than introducing a game-state database.
- Source: [REALTIME-STATE.md](../../agents/research/REALTIME-STATE.md)
