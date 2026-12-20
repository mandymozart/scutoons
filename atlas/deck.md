# Atlas — Deck

Read from the sources on 2026-12-20; how a record is written: [README.md](README.md).

## deck.lab — Deck lab, the experiments of the Live night
- Kind: prototype
- Decision: unreviewed
- Built: prototype (builds only at commit 96f1ae99 of 2026-11-03, not on `main`; no longer maintained)
- As of: 2026-11-04
- Work: #182, #184, #324
- Source: [deck/lab/README.md](../deck/lab/README.md)
- Material: [deck/lab/](../deck/lab/)

Audio and core experiments, native against wasm against the browser. Its README says what broke and how to build it at the pinned commit.

## deck.module-bench — Module runtime benchmark
- Kind: prototype
- Decision: unreviewed (the source records no decision; the runtime question went on in #396)
- Built: prototype (the harness ran on the dev PC: native, Node, Chrome; the X1 and the S22 were the owner's step)
- As of: 2026-11-04
- Work: #306
- Source: [MODULE-BENCH.md](../agents/research/MODULE-BENCH.md)
- Material: [deck/module-bench/](../deck/module-bench/)
- Next: deck.wasm-nan.option-c

## deck.wasm-nan.option-c — NaN canonicalization by a wasm pass, option C
- Kind: architecture
- Decision: chosen (2026-11-05, [decisions/deck.md](../agents/decisions/deck.md) `[modules]` "Option C of #396")
- Built: not established (the source: "the build is a ticket of its own")
- As of: 2026-11-05
- Work: #396
- Source: [WASM-RUNTIME-PAPER.md](../agents/research/WASM-RUNTIME-PAPER.md) section 4

Options A and B of the paper have no record yet.

## deck.render-tiers — Render tiers: lean, full, showpiece
- Kind: architecture
- Decision: candidate (the three targets and their conventions are decided, RULES L1–L6 `[graphics]` 2026-11-25; pipelines, goldens per tier and an own Vulkan layer are not, RULES L7)
- Built: not built
- As of: 2026-11-25
- Work: #921, #922, #920
- Source: [RENDER-TIERS.md](../agents/research/RENDER-TIERS.md), [RENDER-AUDIO-BUDGET.md](../agents/research/RENDER-AUDIO-BUDGET.md)
- Material: [SPORES-EFFECTS.html](../agents/research/SPORES-EFFECTS.html) (the concept sketches)

## deck.scene-package — One graph format and a signed scene package
- Kind: architecture
- Decision: unreviewed (undecided on 2026-11-08 by the source's line 1; #288 has closed since and was not re-read)
- Built: not established
- As of: 2026-11-08
- Work: #288, #393
- Source: [SCENE-PACKAGE.md](../agents/research/SCENE-PACKAGE.md), [SCENES.md](../agents/research/SCENES.md)

## deck.relay.quic — QUIC for every client, WebSocket last
- Kind: architecture
- Decision: chosen (2026-11-08 and 2026-11-09, [decisions/deck.md](../agents/decisions/deck.md) `[live]`; RUDP is not built on)
- Built: integrated (the source's line 1: built; it was off on the hosted relay until #441, closed since – the hosted relay's state is not checked)
- As of: 2026-11-09
- Work: #438, #441
- Source: [RELAY-TRANSPORTS.md](../agents/research/RELAY-TRANSPORTS.md)

## deck.text-engine — A text engine for the deck-kit widgets
- Kind: research
- Decision: unreviewed (waiting for the owner's answers on 2026-12-03, section 7; #775 has closed since and was not re-read)
- Built: prototype (a Rust prototype, eight probes and the egui cost measurements; nothing in deck/kit, deck/editor or the creator)
- As of: 2026-12-04
- Work: #775
- Source: [text-engine/TEXT-ENGINE.md](../agents/research/text-engine/TEXT-ENGINE.md), [text-engine/EGUI-COST.md](../agents/research/text-engine/EGUI-COST.md)
- Material: [text-engine/proto/](../agents/research/text-engine/proto/), [text-engine/probes/](../agents/research/text-engine/probes/), [text-engine/egui-cost/](../agents/research/text-engine/egui-cost/)

## deck.default-scene — The default scene, draft 2
- Kind: visual design
- Decision: chosen (2026-12-09, the owner on the five recommendations of section 9: "Accept them")
- Built: partial (#1222 and #1225 are closed; the whole scope is not checked)
- As of: 2026-12-14
- Work: #1221, #1222, #1225
- Source: [redesign/default-scene/DEFAULT-SCENE.md](../agents/research/redesign/default-scene/DEFAULT-SCENE.md)
- Material: [redesign/default-scene/draft.html](../agents/research/redesign/default-scene/draft.html) (screens D1 to D12, night and day), [shots/](../agents/research/redesign/default-scene/shots/)
