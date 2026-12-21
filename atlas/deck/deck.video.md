---
id: deck.video
title: "Video: the eight recommendations, the final cut in DaVinci Resolve"
kind: concept
area: deck
decision: chosen
built: partial
as_of: 2026-12-21
rank: 34
work: "#1228, #1225"
---

# Video: the eight recommendations, the final cut in DaVinci Resolve

- Decision: 2026-12-09, the owner on #1228: "the other recommendations are good for this moment"; an exporter is its own epic, not before the February 2027 shows
- Built: `deck/spores/src/results/story/render.rs` renders shots through `deck/video/src/ffmpeg.rs`; #1228 leaves the final exporter separate.
- Source: [VIDEO.md](../../agents/research/VIDEO.md)
