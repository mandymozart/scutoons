---
id: reader.lab
title: "The reader's dev lab"
kind: prototype
area: reader
decision: chosen
built: prototype
as_of: 2026-12-20
rank: 102
---

# The reader's dev lab

Dev-only pages under `/account/lab`: a camera test harness and trial pages for the home (items.cave), the room (map.location-scenes), the score view (items.scores), a player and a vote.

- Decision: Astra, 2026-12-21 review under the owner’s delegation: chosen. Keep the dev-only test space, without adopting every experiment in it.
- Built: the folder on this branch; the harness shows only in a dev build (`import.meta.env.DEV`), the sub-pages were not checked
- Source: `viewer/src/routes/(account)/account/lab/`: `cave/`, `player/`, `room/`, `score/`, `vote/`
