Status: notes for the order after deck-unification, collected during its run; to be planned (plan + designs → tickets), not tickets yet.

# Next order: notes

The owner's remarks while deck-unification ran. One planning session turns them into a plan and designs first, then tickets
(feedback bursts are not a ticket each).

## Spore canvas: zoom, layout, dragging (owner 2026-12-13, seen in the deck editor during the #1225 render proof)

- Zoom only jumps between 25 % and 400 %; nothing in between.
- Spores cannot be dragged freely on the canvas.
- Scrolling and layouting of the canvas need a follow-up as a whole.

## Workspace switcher in the top bar (owner 2026-12-13)

- The workspace positions in the top bar move around. They should stay in one fixed order; the owner thinks it is
  **Story, Scene, Rigging, Show**.

## Phone camera take-over: a design round (owner 2026-12-13, after the #1108 phone run)

- How a phone takes a camera needs a redesign: no QR on the phone's path, a lot of text that is long and not human
  readable, a take-over box whose button could not be seen.
- Design first (a design round), then tickets. #1251's first part is merged in this order (92b5e0b91: the page in
  the night look, buttons visible, tap to start, a state chip); the ticket stays open for this round.
- The #1108 phone run can be repeated on that page: shot sb-25-4 already steered from the phone (2026-12-13).

## Already filed for the next order

- #1245 Library Refactor, with OSCT's library as the example.
- #1246 Default character rig rework: a replaceable default; Cat Pope, Yellow Bubu, Orange Bubu and Fox Crow rigged and built.
- #1252 Universal weaves: what every canvas can run (owner 2026-12-13: "i am aiming for universal weaves"); follows
  #1208 U7 (b), the rig's stored canvas part, which is built in this order.
- MotionEvents (owner 2026-12-14, on #1255; his name for it): a spore on top of Motion that turns its values into events by rules
  (acceleration above a value, a position reached, a position change), maybe in a factory bundle. The built-in Shake
  stays ("i think it is still useful"). Plan with #1252.
- #1244's check showed four rough edges in the camera panel's typeaheads: raw addresses instead of the book's names,
  the empty holders a and b offered as targets, long picks cut off, the follow row scrolled out of view.
- #1209 U7: Find becomes the event spore's address field; a design picture of the card first (owner 2026-12-13).
- From the #1200 audit (2026-12-14): #1259 a superseded or stopped run ends at its host, a waiting run can be stopped;
  #1260 a waiting run is made for any slot of the chapter, or says why not; #1261 running loops seen and stopped in one
  place, an endless loop bounded; #1262 a paid job belongs to the canvas run that asked for it (decide: cancel by itself
  or ask). #1259 and #1261 need a design picture of the list of what runs.
- Phone motion (#1214 run, owner 2026-12-14, proof of concept approved): tilt read with the phone held like a gun, top
  points forward; the wires show not only in fullscreen; a game-controller mode on the phone camera page to fly the
  camera like a drone, "use the controls setup of dji drones" (two sticks; the browser deck had such knobs early on).
- #1263 Decks play the catalog rig (draft or published), not the compiled-in one (found 2026-12-14): the browser deck and
  deck-native play Bundle::core, so a rig canvas wire reaches neither; the #1215 camera run waits for it. Related
  (owner 2026-12-14): mappers and trimmers, spores that map and trim a sensor's values (camera, motion) onto a synth
  knob's range; plan with MotionEvents and #1252.
- #1250 Epic: Performance Ready (owner 2026-12-13): #272 crossfade between scenes, #273 directed scene transitions,
  #669 the world map builder as a Scene tab ("highly useful for the performance").

## Carried over from the closed epics (owner 2026-12-14: "close the epics, and move the remaining tickets to the new order. we will need to allocate them to epics with that orders planning")

The epics of deck-unification are closed (#1069, #1156, #1016, #626). Their open tickets keep the relation to the closed
epic (sub-issue link or the body's "Part of epic") and wait here; the next order's planning gives each one its new epic.

- From #1156 The Spore canvas: #1215 (the camera run, behind #1263), #1259, #1260, #1261 (from the #1200 audit), #1160
  (proposal: scoped reruns from a self onChanged spore). Also from the audit: #1262.
- From #1016 Scenes: #272, #273 (both planned under #1250 Performance Ready), #849 (epic: what travels between containers).
- From #626 Web backend redesign: #903 (epic: Redesign lap 3) with the deck review tickets #906 to #916; #1028, #1048,
  #1051, #1068 (stages C, F, I); #872; #835; #800, #801, #802; #770, #771; #669 (planned under #1250).

## After this order (owner: test first, then bug fixes and redesigns)

- Device runs: #1214, #1215, #848 (phone and camera).
- Production: the `user_toon_grants` migration (#301) goes with the deploy of main. #1087 (the one-model migration) is
  now in this order (owner 2026-12-13, stage handed).
- #672: the host cron entry "Push Notifications for PWAs" stays (paused is fine): its URL is gone since #672, but
  #1265 needs the 5-minute slot again (owner 2026-12-14: "it will be foolish to remove it now").
- #1265 Show invites by push (owner 2026-12-14): the invite push with the invite newsletter, a "we're live" push at the
  show start into the guest join (#205, #685), a timed reminder through a new /api/push/cron. Proof of concept: the
  February events. Plan first: who counts as invited, opt-in, automatic or Send (push is never automatic so far).
