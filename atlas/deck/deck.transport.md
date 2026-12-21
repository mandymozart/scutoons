---
id: deck.transport
title: "The deck's transport: start, stop, continue, position"
kind: architecture
area: deck
decision: chosen
built: integrated
as_of: 2026-12-21
rank: 42
work: "#359"
---

# The deck's transport: start, stop, continue, position

- Decision: Astra, 2026-12-21 review under the owner’s delegation: chosen. Core transport with optional followers matches decisions/deck.md, 2026-11-03, clock.
- Built: `deck/core/src/tempo/transport.rs` models transport changes and `deck/engine/src/blocks.rs` applies them; `deck/headless/scenarios/19-transport-midi.toml` covers MIDI.
- Source: [TRANSPORT.md](../../agents/research/TRANSPORT.md)
