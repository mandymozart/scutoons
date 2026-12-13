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
- Design first (a design round), then tickets. #1251 (the camera page in the reader's styles, readable, buttons
  visible) belongs to this round as a whole (owner 2026-12-13: "its not part of this order. it goes into the next").
  Unfinished work of the stopped worker: local branch `claude-a/1251` (3452d0426, not pushed).
- The #1108 phone run finishes after it: shot sb-25-4 already steered from the phone (2026-12-13).

## Already filed for the next order

- #1245 Library Refactor, with OSCT's library as the example.
- #1246 Default character rig rework: a replaceable default; Cat Pope, Yellow Bubu, Orange Bubu and Fox Crow rigged and built.
- #1252 Universal weaves: what every canvas can run (owner 2026-12-13: "i am aiming for universal weaves"); follows
  #1208 U7 (b), the rig's stored canvas part, which is built in this order.
- #1250 Epic: Performance Ready (owner 2026-12-13): #272 crossfade between scenes, #273 directed scene transitions,
  #669 the world map builder as a Scene tab ("highly useful for the performance").

## After this order (owner: test first, then bug fixes and redesigns)

- Device runs: #1214, #1215, #848 (phone and camera).
- Production: the `user_toon_grants` migration (#301) goes with the deploy of main. #1087 (the one-model migration) is
  now in this order (owner 2026-12-13, stage handed).
- #672: the host cron entry goes with the next push of main, if nothing still needs it.
