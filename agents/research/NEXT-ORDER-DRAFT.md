Status: draft for the planning session of the order after deck-unification (2026-12-14, #1266); a proposal, nothing decided.

# Next order: draft

Proposed epics, in the order I recommend (all of it my proposal unless a date is given):

1. **macOS build for the beta test** (#1230, open epic): the only fixed date, installable by 2026-12-25, beta 2026-12-26 to 2027-02-02 (owner 2026-12-09).
2. **Physical Tests** (#1162, open epic): the owner's device runs; "test first, then bug fixes and redesigns" (owner, notes).
3. **Performance Ready** (#1250, open epic): the stage side of the February events: decks play the authored rig, camera and phone as instruments, scene changes.
4. **Audience for the February sessions** (new epic, name from #205): the audience side: guest join, the relay in the room, invites by push (#1265).
5. **The Spore canvas: runs and handling** (new epic, follows the closed #1156): the #1200 audit's bugs, zoom and dragging, the event spore's address field.
6. **Universal weaves** (new epic, from #1252): what every canvas can run, MotionEvents, mappers and trimmers.
7. **Redesign lap 3** (#903, open epic): the deck review rows that are still open, the workspace switcher's fixed order.
8. **Library Refactor** (#1245 as the epic's root): OSCT's library as the example; takes the Library tickets carried from #626.
9. **Default character rig rework** (#1246 as the epic's root): a replaceable default, the four characters, #802's plain stand-in.

First, given February: epic 1 in its own lane now; #1263 then the camera run (#1215); and the design rounds of epics 3 and 4 at once, because their tickets wait for pictures. Epics 7 to 9 fill idle lanes.

## How to read this

"Decided" carries the owner's date. Everything else is my proposal. Sizes come from the tickets' complexity labels; "no estimate" where a ticket has none. Questions for the owner are numbered Q1 to Q18 through the whole file.

---

## 1. macOS build for the beta test (#1230, existing open epic)

Decided: installable by 2026-12-25 for four testers; beta 2026-12-26 to 2027-02-02; fixes ship during the beta; no Apple Developer account for now, ad-hoc signed, trusted testers only (owner 2026-12-09). Plan: `agents/research/MACOS.md` (M0 to M8, VT1 to VT4; candidate 1 on 17 Dec, candidate 2 on 21 Dec, freeze 23 Dec). The M1 baseline ran on 2026-12-12.

Stages:
- A, the deck plays video on a Mac: the VideoToolbox decode adapter (MACOS.md VT1 to VT4). No ticket yet.
- B, first run: #1239 (Three Crows Rave fails to load on a fresh install; the module builds are missing on the catalog path), #1238 (startup: Link a deck or Start locally).
- C, tester delivery: the bundle, the step list for testers, feedback (MACOS.md). No tickets yet.
- Beside it, my proposal: the three CI bugs filed in the same days, #1235 (Linux x86_64, VA-API headers), #1236 (Linux arm64 cross build), #1237 (Windows, ASIO headers). They have no epic. They belong to whatever keeps release builds green.

Needs first: #1239 touches the same ground as #1263 (what a deck loads from the catalog). Plan the two together so they do not build two ways.

Design pictures: #1238's startup overlay, one picture, night first. The owner gave the two choices in words (2026-12-12), so he can waive it.

Size: #1238 M, #1239 M, #1235 to #1237 S each. The VideoToolbox adapter and delivery: no estimate.

Questions:
- Q1. Is the macOS beta part of this order, in its own lane, with 2026-12-25 fixed? Recommendation: yes, its own lane from today; it must not wait for the planning of the rest.

## 2. Physical Tests (#1162, existing open epic)

Owner, notes: "test first, then bug fixes and redesigns".

Stages:
- A, runs that can happen now: #1161 (MIDI clock, CC and physical DMX on the owner's rig, carried from #929); the repeat of the #1108 phone run on the camera page (notes: shot sb-25-4 already steered from the phone, 2026-12-13).
- B, behind Performance Ready stage A: the owner's camera run of #1215 (needs #1263 first).
- C, before the February events: the S22 run over the LAN for the phone's voting screen (#549, still missing its phone numbers), and the test with 70 simulated clients that #205 names.

Notes that belong here and are not tickets: iOS stays untested until a newer iPhone is at hand (owner 2026-12-14, on #848: "my 7 is too old").

Design pictures: none.

Size: no estimate (#1161 and #1162 carry no labels; #549 is M).

Questions: none. The runs need the owner's hands and rig; the planning only has to give them dates.

## 3. Performance Ready (#1250, existing open epic)

Owner 2026-12-13: the deck ready for a live performance; plan and designs first, then tickets. The epic lists #272, #273, #669.

Stages:
- A, decks play what was authored: #1263 (both decks play the catalog rig, draft or published, not the compiled-in one), then #1215 (the camera as a sensor; the code is built, the owner's run is open, it "waits for" #1263). Needs first: the mappers and trimmers of epic 6 stage A, so the camera run can drive a knob in a useful range.
- B, the phone as camera: the take-over design round (owner 2026-12-13); the phone motion follow-ups (owner 2026-12-14, proof of concept approved).
- C, scene changes: #272 (crossfade between scenes), then #273 (directed transitions). #273 names #272 as its base. Decided 2026-12-02: the first set is fade to black, #582's intro and outro moves, and one wipe; the moves use the core's one curve type (2026-12-03).
- D, the world map builder: #669. Its text names lap 3 Stage F (#1046 to #1051) as "needs first"; of those, #1048 and #1051 are still open. The 2026-12-07 audit calls the path widget superseded, so check at the planning whether this relation still holds.

Notes that belong here and are not tickets yet:
- Phone camera take-over (owner 2026-12-13, the notes' wording): no QR on the phone's path, a lot of text that is long and not human readable, a take-over box whose button could not be seen. #1251's first part is merged; #1251 is closed since 2026-12-14, so the round needs a new ticket after its design.
- Phone motion: tilt read with the phone held like a gun ("its more like a gun. top is front"); the wires show not only in fullscreen ("the curves only in fullscreen is not cool"); a game-controller mode on the phone camera page to fly the camera like a drone, "use the controls setup of dji drones" (two sticks).
- The camera panel's typeaheads, four rough edges from #1244's check: raw addresses instead of the book's names, the empty holders a and b offered as targets, long picks cut off, the follow row scrolled out of view. #1244 is closed; these need one ticket.

Design pictures before tickets:
- The phone's way to a camera and the take-over box, with the two-stick drone mode on the same page (one round, night first).
- #273: where a director picks a scene's transition. The transition is scene data and is edited as a scene thing in the Scene workspace, not as a special field in another Inspector.
- #669: a new workspace layout needs its picture first (owner's rule, 2026-11-21).
- #272 and #1263 need none; they change no layout.

Size: #1215 L. #669 is labelled L, its text says "M, about $11 list". #1263, #272, #273: no estimate. The notes: no estimate.

Questions:
- Q2. #272 was parked on 2026-12-02 "until a show needs it". Does its place under Performance Ready unpark it for February? Recommendation: yes; unit 1 sits unmerged on `feature/272-crossfade` and can be picked up.
- Q3. #669: you said "the world map builder as a Scene tab" (2026-12-13), the ticket's text since 2026-12-03 says the map is the creator's own workspace, because Scene is the deck editor's workspace. Which one is meant, and what does the performance need from the map? Recommendation: say the performance use first; the design picture follows from it. Until then #669 is the last stage here.
- Q4. Should the two-stick drone mode be ready for February, or only the take-over? Recommendation: draw both in one round, build the take-over first.

## 4. Audience for the February sessions (new epic to file; the name is #205's)

No open epic fits: #205, #199 and #201 sit in the milestone "Cyberdecks" without an epic; #89 to #91 are the old LIVE phase tickets.

Decided: the local relay carries the sessions until February; the hosted relay (#199) is built and not deployed (owner 2026-10-31). The web conductor page is gone, its vote lives in Perform (owner 2026-11-14). Push is never automatic so far (owner 2026-10-16). The February events are the proof of concept for #1265 (owner 2026-12-14).

Stages:
- A, plan and pictures for #1265: who is invited, opt-in, Send or automatic. Nothing is built before the answers.
- B, the room: #201 (the relay on the venue LAN; missing are the LAN scan, the mDNS announce and the uplink), #205's missing parts (haptics, the choir part for phones, the venue Wi-Fi note; the 70-client test is in epic 2).
- C, invites by push: #1265, in its three parts: the invite with the newsletter, "we're live" at the show start, the timed reminder through a new `/api/push/cron`. Needs first: stage A. The start push opens #205's guest join, so stage B's join must work first.
- D, only if Q5 says so: #199's owner steps (the bunny app, DNS for live.scutoons.com, the workflow secrets, `LIVE_TOKEN_SECRET`).
- E, names: #532 (what conductor means). A `decide` ticket; the survey is drawn (2026-11-14), the names are not picked.

Notes that belong here and are not tickets: the host's cron entry "Push Notifications for PWAs" stays, paused is fine (owner 2026-12-14: "it will be foolish to remove it now"); #1265's reminder needs that 5-minute slot.

Design pictures before tickets: the invite in the reader and the conductor's Send (named in #1265). #532 is itself a drawing task.

Size: no estimate (#205, #1265, #201, #199, #532 carry no complexity label).

Questions:
- Q5. At the February events, is everyone who is called in the room on the show's Wi-Fi, or can people join from elsewhere? Recommendation: decide this first. In the room only: #199 stays deferred as decided. From elsewhere: #199's owner steps come into this order, because a phone on mobile data cannot reach a LAN relay.
- Q6. #1265: who counts as invited? Recommendation: the event's newsletter recipients and the readers who follow the toon, each only if they allowed push.
- Q7. #1265: does a reader opt in per event or per toon? Recommendation: per toon, with the event's invite as the place to switch it off.
- Q8. #1265: does the conductor press Send for the "we're live" push, or does the show start send it? Recommendation: the conductor presses Send; that keeps the rule that push is never automatic. The timed reminder is armed per event by a person and then runs from the cron.
- Q9. #532: will you pick the names at the planning session? Recommendation: yes, from the drawn survey; the rename in code waits until after February.

## 5. The Spore canvas: runs and handling (new epic to file; follows the closed #1156)

Stages:
- A, the list of what runs: one design picture, then #1259 (a superseded or stopped run ends at its host, a waiting run can be stopped) and #1261 (running loops seen and stopped in one place, an endless loop bounded). Both name the design of where Stop sits as "needs first".
- B, runs that wait: #1260 (a waiting run is made for any slot of the chapter, or says why not). It shows its state in the same list, so after stage A's picture.
- C, paid jobs: #1262 (a job belongs to the canvas run that asked for it). Its body files it under #1147 (budget control); the decision in Q10 comes first. It also shows in the list of what runs.
- D, handling on the canvas: zoom, free dragging, scrolling (owner's notes below); #1068 (outer-level cable bundling, carried from lap 3 Stage I, not built).
- E, the event spore: #1209's U7, Find becomes the event spore's address field. Decided 2026-12-13: a design picture of the card first. #1209 is closed, so U7 needs a new ticket after the picture.
- F, last: #1160 (opt-in, scoped reruns from a self onChanged spore). Its own text: keep it in the backlog until a later order, and design how the affected canvas set is named before building.

Notes that belong here and are not tickets yet (owner 2026-12-13, seen in the deck editor during the #1225 render proof; the notes' wording, not a quote):
- Zoom only jumps between 25 % and 400 %; nothing in between.
- Spores cannot be dragged freely on the canvas.
- Scrolling and layouting of the canvas need a follow-up as a whole.

Design pictures before tickets:
- The list of what runs (for #1259, #1261, and the states of #1260 and #1262).
- The event spore's card with its address field (U7).
- Zoom steps and free dragging are behaviour and need no picture (my proposal). "Layouting as a whole" needs a short plan first; a picture only if it adds controls.

Size: #1259 M, #1260 M, #1261 M, #1262 M, #1068 M. #1160: no estimate. The zoom and dragging notes and U7: no estimate.

Questions:
- Q10. #1262: when a run is superseded or stopped, does its paid job get cancelled by itself, or does the app ask? Recommendation: cancel by itself where the provider can cancel, and say in the list what was cancelled and what could not be; the superseded run's result is refused anyway.
- Q11. #1160: does it come into this order or stay parked? Recommendation: parked as the epic's last stage, as its text says.

## 6. Universal weaves (new epic to file; #1252 is its first ticket)

Owner 2026-12-13: "i am aiming for universal weaves"; "this goes together with the concept of modules as plugins. so slots where we hook them in can be very various". The open ticket for modules as plugins is #590 (slots in the core are in main; the browser deck's part is open).

Stages:
- A, mappers and trimmers: spores between a sensor's values and a synth knob (range, min, max, offset, curve). Owner 2026-12-14: "i think we will need a helper to convert values from the camera input to the synth spores. this would be mappers and trimmers. we need to add this." Performance Ready stage A needs it. No ticket yet.
- B, the plan for #1252: events, conditions and loops running on a rig; audio modules and rigs running from a slot or scene canvas; what stays "not running here" on purpose and how a canvas says so. Plan with #590.
- C, MotionEvents (the owner's name, 2026-12-14): a spore on top of Motion that turns its values into events by rules (acceleration above a value, a position reached, a position change), maybe in a factory bundle. The built-in Shake stays ("i think it is still useful"). No ticket yet.

Design pictures before tickets: the cards of the mapper, the trimmer and MotionEvents (spore faces on the canvas, night first); how a canvas shows a spore that does not run there. These are spores on the Spore canvas, not Inspector fields.

Size: no estimate (#1252 has no complexity label; the rest are notes).

Questions:
- Q12. Is only stage A wanted before February, with #1252 and MotionEvents planned now and built after? Recommendation: yes.

## 7. Redesign lap 3 (#903, existing open epic, carried from #626)

#903 says: collecting, no tickets before the planning session. Its sub-issues of stages A to D are closed. What is left is mostly the deck review round (#885, rows D3 to D13) and two stage tickets.

Stages:
- A, check and close: #906 (day look), #914 (small controls), #916 (no developer text), #918 (the rows band) were merged into local main on 2026-11-24 and are still open; each needs its leftover named or its close. #1028 (storyboard tools on the stage toolbar): the 2026-12-07 audit says superseded by #1110, the creator's Storyboard workspace is gone.
- B, the bar and the switcher: #910 (the switcher: cards as captures, every creator workspace, a fixed order), #911 (the bar: the workspace row alone in the middle, Publish beside Flash, Go live as a toggle). The owner's note on the fixed order belongs to #910.
- C, dead ends and dialogs: #909 (Spores and Cues taken full are empty; how a module opens), #912 (dialogs; a paused branch `fix/912-913-deck-dialogs-library` holds the work, not merged).
- D, the kit in the deck: #907 (sans by default, mono only for code), #908 (hint lines and legends out of panels), #915 (the deck's kit page complete).
- E, path words: #1051 (the deck's "fires on" pills take the path's level words; not built).
- F, last: #835 (full screen by the pad's shoulder button and a two-finger spread); it waits for pad input in the creator.

Notes that belong here and are not tickets yet (owner 2026-12-13, the notes' wording): the workspace positions in the top bar move around; they should stay in one fixed order, and the owner thinks it is Story, Scene, Rigging, Show.

Design pictures before tickets: none new for #906 to #916; they are measured against the drawn lap 2 rows and the kit. The switcher's order needs the owner's word (Q13), not a picture.

Size: M: #906, #907, #909, #910, #911, #912, #1051, #1028. S: #908, #914, #915, #916, #918, #835.

Questions:
- Q13. Is the fixed order Story, Scene, Rigging, Show, and do the creator's workspaces follow after them in a fixed order too? Recommendation: yes to both.
- Q14. #909: a relayed answer of 2026-11-26 says the module gets no workspace of its own and the deck editor gets more drag and drop instead. It did not reach the ticket from you directly. Is that the decision, and does a module open as a tab in Rigging? Recommendation: confirm it; then the unmerged fourth-workspace branch is dropped and #909 keeps only the two dead ends.
- Q15. #1028: close as superseded? Recommendation: yes.

## 8. Library Refactor (#1245 as the root; file an epic or make #1245 the epic)

Owner 2026-12-13: OSCT's library is the example, because it is more readable. #1245 itself says: step one is read-only (where each Library lists and filters today), then the unit plan with designs before any code, and it asks to settle #839 and #696.

Stages:
- A, the read-only analysis and the designs (#1245).
- B, places and filters: #1048 (Library places take the path, one chapter chip; not built), #913 (the deck's Library signed out; work sits on the paused branch, not merged), #839 (a Wanted filter).
- C, opening and dropping: #770 (Items to open: every asset opens in its own workspace), #800 (ask before a drop replaces a model or picture), #801 (incoming files take the naming rule's name; naming by slot is in main, the clash rule is open).
- D, stills: #872 (a scene's still, made once it has settled and uploaded under the signed-in member; the deck's producer is missing).
- E, Wanted: #696 (one central Wanted panel, as OSCT), after #839's answer.
- F, the admin: #771 (the newsletter's picture picker becomes the Library when the admin moves).

Notes that belong here: content in the UI is a Library pick (existing, upload, or made on a Spore canvas), with no gen-AI labels (owner 2026-12-09). #696's old text offers "Generate" as a way to fill a wanted row; under the one-generation rule (owner 2026-12-07) that can only mean opening a Spore canvas, never a field in the panel.

Design pictures before tickets: the Library on OSCT's shape (rail with counts, grouping, table, details), drawn with the current kit, night first (#1245 asks for it); the Wanted panel (#696 asks for a draft first).

Size: S: #913, #771, #800, #839. M: #1048, #801, #872. No estimate: #1245, #770, #696.

Questions:
- Q16. #801: when an incoming file's name is taken, does it get a .v2 suffix, or does the upload stay refused as today? Recommendation: one dialog with #800's question: Replace, Keep both (as .v2), Cancel.
- Q17. #771: does the admin's newsletter pick through the Library, or does the newsletter move into the creator? Recommendation: the Library in the admin, as this epic's last stage, because #1245 wants one Library for creator, deck and admin.

## 9. Default character rig rework (#1246 as the root; file an epic or make #1246 the epic)

Owner 2026-12-13: the default character shows something very specific and often cannot be replaced; analyse it, and rig and build Cat Pope, Yellow Bubu, Orange Bubu and the Fox Crow.

Stages:
- A, the analysis (#1246 step 1, read-only, one comment), answered by the owner.
- B, the characters: #1232 (the bubus: a rigged, merged GLB with a face rig, yellowbubu first; far along in Blender), #1257 (the shared "Rig" add-on; built 2026-12-14, check and close), #1256 (Mellow Mantis: head, six arms, face, kitty), #1258 (a figure poses up to 256 joints; decided 2026-12-14: "Raise the deck limit"; #1256 needs it to play in the deck), Cat Pope and Fox Crow rig checks (#1246 step 2).
- C, the default: the replaceable default from the analysis, and #802 (a plain fallback character instead of Cat Pope or Mellow Mantis as the stand-in; step 1 is the owner's art).

Design pictures: none; a character is a scene object and brings no new panel.

Size: L: #1232, #1256. M: #802, #1257, #1258. #1246: no estimate.

Questions:
- Q18. #802: until your plain character exists, is the mannequin the neutral default? Recommendation: yes, and the analysis of #1246 says where the cat is still assumed.

---

## Not in the next order (my proposal, with the reason)

- #849 Epic: what travels between containers. What is left is XR at a place (#682 world tracking, #714 geo-anchor) and #707's "fires on" picker. No tie to the February events; iOS is untested. Keep the epic open, schedule it after February. If #1051 is built (epic 7), plan #707's picker with it.
- #1229 Epic: the exporter. Decided 2026-12-09: parked, not before the February shows.
- #1241 Backend port. A `decide` research ticket; its own recommendation is to keep Slim through February and run a spike after Laravel Rust 1.0.
- #1231 Epic: Ink Renderer. No tie to February; three open questions in its body; its step 1 asks for a design picture of the canvas first. After February, unless the owner wants its map and local proof (steps 1 and 2) in an idle lane.
- #995 Epic: Generators and App Horizon. A plan for owner review; its first proof needs an artist's Tripo account. No tie to February.
- #1017 Epic (proposal): Adaptive Workspaces. A proposal; its lap 0 is concept and design. No tie to February.
- #764 Research plan: creator and deck editor. Research, nothing to build.
- For reference, already decided elsewhere: #1174 (annotations) and #924 (skills) form a later order together (owner 2026-12-08). #1147 (budget control) stays a proposal; only #1262's decision touches it here.

## Unclear

- #91 Performance mode: LIVE phases 4 to 5. An umbrella from 2026-10-20; the Show and Perform workspaces exist, and its last comment is from 2026-11-10. It has no closure audit, so I cannot say what is left. Proposal: a read-only audit, then it joins epic 3 or 4 or closes. The same holds for its siblings #89 and #90 (not carried, not read in full).
- #669's "needs first" (lap 3 Stage F) may be stale, see epic 3 stage D.
- The notes say "#1251 ... the ticket stays open for this round"; #1251 was closed on 2026-12-14 with the order. #1209, #1214, #1244, #1255 and #848 are closed the same way. Their follow-ups exist only as notes and are listed in epics 3 and 5 as "no ticket yet".
- The notes list the `user_toon_grants` migration (#301) with the deploy of main. I did not check whether it ran with the push of 2026-12-14.
- #190 (the sermon rehearsal with a simulated choir) and #440 (the audience's phones as speakers and light, first use a Rotor session) border epic 4. I did not place them; #205's choir part depends on #190's missing pieces.

## Every ticket, once

Carried over from the closed epics (33 tickets) are marked "carried".

| Ticket | Proposed epic | Stage |
|---|---|---|
| #1230 | 1 macOS build for the beta test | the epic itself |
| #1239 | 1 macOS build | B first run |
| #1238 | 1 macOS build | B first run |
| #1235 | 1 macOS build | beside it, CI |
| #1236 | 1 macOS build | beside it, CI |
| #1237 | 1 macOS build | beside it, CI |
| #1162 | 2 Physical Tests | the epic itself |
| #1161 | 2 Physical Tests | A runs now |
| #549 | 2 Physical Tests | C before February (its S22 run) |
| #1250 | 3 Performance Ready | the epic itself |
| #1263 | 3 Performance Ready | A decks play what was authored |
| #1215 (carried) | 3 Performance Ready | A, behind #1263; its run in epic 2 B |
| #272 (carried) | 3 Performance Ready | C scene changes |
| #273 (carried) | 3 Performance Ready | C, after #272 |
| #669 (carried) | 3 Performance Ready | D world map builder |
| #205 | 4 Audience for the February sessions | B the room |
| #201 | 4 Audience | B the room |
| #1265 | 4 Audience | A plan, then C |
| #199 | 4 Audience | D, only if Q5 says so |
| #532 | 4 Audience | E names |
| #1259 (carried) | 5 The Spore canvas: runs and handling | A the list of what runs |
| #1261 (carried) | 5 The Spore canvas | A the list of what runs |
| #1260 (carried) | 5 The Spore canvas | B runs that wait |
| #1262 (carried) | 5 The Spore canvas | C paid jobs (decision under #1147) |
| #1068 (carried) | 5 The Spore canvas | D handling |
| #1160 (carried) | 5 The Spore canvas | F last, parked |
| #1252 | 6 Universal weaves | B the plan |
| #590 | 6 Universal weaves | planned with B, not moved |
| #903 (carried) | 7 Redesign lap 3 | the epic itself, stays open |
| #906 (carried) | 7 Redesign lap 3 | A check and close |
| #914 (carried) | 7 Redesign lap 3 | A check and close |
| #916 (carried) | 7 Redesign lap 3 | A check and close |
| #918 | 7 Redesign lap 3 | A check and close |
| #1028 (carried) | 7 Redesign lap 3 | A, close as superseded |
| #910 (carried) | 7 Redesign lap 3 | B bar and switcher |
| #911 (carried) | 7 Redesign lap 3 | B bar and switcher |
| #909 (carried) | 7 Redesign lap 3 | C dead ends and dialogs |
| #912 (carried) | 7 Redesign lap 3 | C dead ends and dialogs |
| #907 (carried) | 7 Redesign lap 3 | D the kit in the deck |
| #908 (carried) | 7 Redesign lap 3 | D the kit in the deck |
| #915 (carried) | 7 Redesign lap 3 | D the kit in the deck |
| #1051 (carried) | 7 Redesign lap 3 | E path words |
| #835 (carried) | 7 Redesign lap 3 | F last |
| #1245 | 8 Library Refactor | A analysis and designs |
| #1048 (carried) | 8 Library Refactor | B places and filters |
| #913 (carried) | 8 Library Refactor | B places and filters |
| #839 | 8 Library Refactor | B places and filters |
| #770 (carried) | 8 Library Refactor | C opening and dropping |
| #800 (carried) | 8 Library Refactor | C opening and dropping |
| #801 (carried) | 8 Library Refactor | C opening and dropping |
| #872 (carried) | 8 Library Refactor | D stills |
| #696 | 8 Library Refactor | E Wanted |
| #771 (carried) | 8 Library Refactor | F the admin |
| #1246 | 9 Default character rig rework | A analysis, then B |
| #1232 | 9 Default character rig rework | B the characters |
| #1257 | 9 Default character rig rework | B, check and close |
| #1256 | 9 Default character rig rework | B the characters |
| #1258 | 9 Default character rig rework | B, before #1256 plays in the deck |
| #802 (carried) | 9 Default character rig rework | C the default |
| #849 (carried) | Not in the next order | after February |
| #1229 | Not in the next order | parked (decided 2026-12-09) |
| #1241 | Not in the next order | spike after February |
| #1231 | Not in the next order | after February |
| #995 | Not in the next order | no tie to February |
| #1017 | Not in the next order | proposal |
| #764 | Not in the next order | research |
| #91 | Unclear | audit first |

Notes without a ticket yet, so they are not lost: the VideoToolbox adapter and tester delivery (epic 1); the phone camera take-over round, the phone motion follow-ups and the camera panel's typeaheads (epic 3); canvas zoom, dragging and scrolling, and U7's address field (epic 5); mappers and trimmers, MotionEvents (epic 6); the workspace switcher's fixed order (epic 7, with #910).

Closed and only named here: #1251, #1209, #1214, #1244, #1255, #848, #685.
