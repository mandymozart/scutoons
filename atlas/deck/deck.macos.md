---
id: deck.macos
title: "The macOS build for the beta test"
kind: concept
area: deck
decision: chosen
built: prototype
as_of: 2026-12-21
rank: 86
work: "#1230"
---

# The macOS build for the beta test

- Decision: Astra, 2026-12-21 review under the owner’s delegation: chosen. Target an arm64 beta for trusted collaborators (#1230), without committing to every acceleration proposal.
- Built: #1230 reports local arm64 releases and Metal trials; `deck/editor/src/home.rs` has Mac handling, but the tested beta package is not established on main.
- Source: [MACOS.md](../../agents/research/MACOS.md)
