---
id: deck.wasm-nan.option-c
title: "NaN canonicalization by a wasm pass, option C"
kind: architecture
area: deck
decision: chosen
built: prototype
as_of: 2026-12-21
rank: 91
work: "#396"
---

# NaN canonicalization by a wasm pass, option C

Options A and B of the paper have no record yet.

- Decision: 2026-11-05, [decisions/deck.md](../../agents/decisions/deck.md) `[modules]` "Option C of #396"
- Built: The paper says "the build is a ticket of its own". `deck/module-bench/src/nan.rs` tests the pass; `deck/module-host/src/wasmtime_backend.rs` still enables Cranelift canonicalization.
- Source: [WASM-RUNTIME-PAPER.md](../../agents/research/WASM-RUNTIME-PAPER.md) section 4
