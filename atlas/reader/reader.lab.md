---
id: reader.lab
title: "The reader's dev lab"
kind: prototype
area: reader
decision: unreviewed
built: prototype
as_of: 2026-12-20
rank:
---

# The reader's dev lab

Dev-only pages under `/account/lab`: a camera test harness and trial pages for the home (items.cave), the room (map.location-scenes), the score view (items.scores), a player and a vote.

- Decision: not a proposal of its own; each page's concept has its own record
- Built: the folder on this branch; the harness shows only in a dev build (`import.meta.env.DEV`), the sub-pages were not checked
- Source: `viewer/src/routes/(account)/account/lab/`: `cave/`, `player/`, `room/`, `score/`, `vote/`
