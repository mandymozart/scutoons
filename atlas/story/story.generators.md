---
id: story.generators
title: "Image and video generation in the storyboard studio"
kind: concept
area: story
decision: chosen
built: partial
as_of: 2026-12-21
rank: 88
work: "#61 (closed)"
---

# Image and video generation in the storyboard studio

- Decision: Astra, 2026-12-21 review under the owner’s delegation: chosen. Keep pluggable providers and generation provenance (decisions/story.md, 2026-10-19 and 20), not every vendor.
- Built: `server/src/Domain/Storyboard/Generators/GeneratorRegistry.php` lists providers and `shared/content/src/storyboard/generations.ts` keeps generation records; #1110 removed the old forms.
- Source: [GENERATORS.md](../../agents/research/GENERATORS.md)
