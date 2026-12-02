Status 2026-11-23: plan for tonight's kickoff – D1–D4 and D6 decided, D5 open – the #703 follow-ups (what travels between containers) plus XR world tracking and the geo-anchor. Drafts: epic-drafts.html (`?s=706|cleanup|707|708|714|714m|714r`; to be redrawn later to lap 2's rules H4/H11 – palette D, no borders on tabs at rest, see-through grounds). Nothing built. Epic: #849.

# Epic plan: unify what travels (scenes follow-ups) + XR at a place

## 1. The tickets

| # | What | Size | Model (models.json) | Design | Blocked by |
|---|---|---|---|---|---|
| #711 | drop the legacy map output (server + types) | S | code.S | none | – |
| #710 | place → chapter link, its card link, Flow place boxes, route toons go; migration | S | code.S | none (panels get shorter) | after #711 (map.ts) |
| #709 | unread relation fields go (items 1–7), saved data stripped | S | code.S | none | after #710 (content.ts) |
| #706 | group label = id: migration, core validation, `chapter:<n>.<id>`, creator Id field + rename-along dialog | M | code.M | draft `?s=706`, D1 decided | after #709 (content.ts) |
| #707 | events + choices as address-book kind `event`; the deck's "fires on" picker + VN typeahead read the book; story-events endpoint goes | M | code.M | D2 decided; picker: the lap 2 Show draft replaces `?s=707` | #706 only if form B |
| #708 | a show names several toons; one request for several books | M | code.M | draft `?s=708`, D3 decided | – (deck/show, server) |
| #848 | XR world-tracking spike: `@8thwall/engine-binary` SLAM on a sandbox page, cube on the floor, S22 + iPhone | S | code.M (device work) | none | – (sandbox, not the reader) |
| #682 | XR world tracking in the copied engine: `IWorldTracker` beside `IImageTracker`, `tracking: image\|world` per scene, attribution | M | code.M | – | #482's engine copy (planned from 2026-11-25) + the spike |
| #714 | geo-anchor: a place on the floor (pin, radius, facing, marker), GPS gate, reader way in, XR editor's Place tab | L | code.L | **draft `?s=714` (Map as a view in a panel), `?s=714m` (the Map on the stage, 1/2/2), `?s=714r`, D5** | #682 |

## 2. Order (two local sessions at a time, one worker after another; RULES / ORCHESTRATION.md)

**Tonight, lane A (content model, one after another, same files):** #711 → #710 → #709 → #706 (D1 decided: engine part and the creator dialog; the dialog redrawn to lap 2's rules when built).
**Tonight, lane B (independent files):** the XR spike #848 (sandbox page, its own folder; a phone test by the owner in the morning), then #708 (D3 decided).
**State 2026-11-30 (epic #1016 Scenes, night run):** the triage on #1016 found 32 of 48 sub-issues built in main and 4 stale (close candidates, the owner's word). Merged into the epic branch `feature/1016-scenes` (not main): #510 (scene defaults from the core), #707's data half (address-book kind `event`); deck:ci --full green at 4cc385d5. Filed: #1039 (check:core-only on shared/api), #1040, #1041, #1042.
**Next:** #707's picker UI after the lap 2 Show draft; #848 needs the owner (the SLAM binary's download, the S22); the five decide tickets on #1016; then XR: #482's build → #682 → #714.

Lane A and lane B never touch the same files: A is `shared/content`, `server/src/Domain/Library`, `creator/`; B is a new `scripts/xr-spike/` (or `viewer/static/xr-spike/`), and for #708 `deck/show`, `deck/editor/src/book.rs`, `server/src/Domain/Addresses`.

## 3. Decisions the owner gives before kickoff (each has a recommendation in the drafts)

- **D1 · #706: decided 2026-11-24** (owner: *"Yes, take them"*): the rename-along dialog as drawn (toon, shows and XR, one undoable save); the Id only, no separate Name for now.
- **D2 · #707: decided 2026-11-24** (read from the owner's ticks on `?s=707`, then confirmed: *"Yes, D2 confirmed"*): form A, `event:<id>`; read by creators and the `live` role only, readers never get the list; the story-events endpoint goes once the picker and the VN typeahead read the book. **Open: the "fires on" picker is to be rethought** – owner: *"this list … is not much more than a selection tool of which event the row should fire on … can we handle this easier without a tab?"* The creator orchestrator drafts it in the Show view (lap 2, `agents/research/redesign/lap2/show.html` on `docs/626-redesign-lap`); #707's UI follows that draft, not `?s=707`.
- **D3 · #708: decided 2026-11-24** (owner: *"Yes, take them"*): show `toon` → `toons: [home, …]`, saved shows migrated once, no old reader kept.
- **D4 · #714: decided (owner 2026-11-23)** – no VPS (we have no scan library like 8th Wall's): our own **surveyed markers** – tracking targets and QR codes put up around a location, each at an exactly known position and facing; any one the phone finds aligns the world, SLAM holds it between them. GPS narrows it in, the markers refine. **Content QR codes carry their geolocation in their query parameters** (owner: *"gps is used to narrow it in. and than we refine with the available targets and qr codes... ideally content qr codes can also have information on geolocation. so best we add it to their query params"*): position, height, facing and printed size on new codes (`?c=<code>&g=…`, the old `?c=` codes unchanged by `[urls]`); a scanned code places the phone at once, offline. Open: the parameter format; whether the server's record of a code's position overrides the printed one when a poster is moved. *"8thwall uses an extensive library of IRL pictures and scan to make it really precise ... we dont have that data. so what we can do is that we use our tracking targets and qr codes we put around a location of which we know exactly where they are and adjust our world to it."*
- **D5 · #714: decided 2026-12-02** (owner: *"Locked, switch per scene"*): away from its place the scene is locked and says where to go; the creator can allow "watch it on any floor" per scene.
- **D6 · licence (#682): decided 2026-11-24** (owner: *"Yes, take them"*): the binary is used unmodified, **no reverse engineering**, attribution inside the experience (credits: Niantic notice + LICENSE link), not as the substantial value of a paid product, revocable on 5 days' notice. #682's "reverse engineer lots of stuff from 8th Wall" means studying their docs and demos, never the binary.

## 4. XR world tracking: what the research found (2026-11-23)

- Main has no XR engine yet; #482 plans to copy OSCT's (`@8thwall/engine` 0.1.0, MIT: image targets only, its `xr-tracking.js` has no SLAM).
- SLAM, absolute scale, sky and face effects are in **`@8thwall/engine-binary`** (`xr-slam.js`), a closed binary that loads into the same open engine: `XR8.loadChunk({ name: 'slam', url })`, `XrController.configure({ disableWorldTracking: false, scale: 'absolute' })`, floor via `XrController.hitTest`. No VPS in it.
- OSCT's shared-core research (osct `agents/research/2026-11-20-shared-xr-core.md` §4) already proposes the seam: `IWorldTracker { worldTracking, onCameraPose, onTargetInWorld, hitTest }` beside `IImageTracker`; image-only scenes never load SLAM; the 3DoF look-around is the fallback. OSCT's own epic #299 wants the same – one implementation, shared later (#682).
- Browser GPS is 3–10 m outdoors, compass 10–20°: a gate ("you are near"), never the anchor. The marker, found in a SLAM session, gives the target's pose in the world at centimetre precision; SLAM keeps the scene there.

**Build steps:** (1) spike, sandbox, S · (2) image target + SLAM in one session: the poster's pose hands over to the floor, S–M · (3) the tracker seam in the copied engine, M (#682) · (4) geo-anchor data: a **site** = a set of surveyed markers (target or QR, position, height, facing) + the scene's anchor in the site's frame; GPS gate; reader way in (find any marker → aligned; each further marker refines); the XR editor's Place tab with the site's markers; M–L (#714) · (5) attribution in the credits, S · (6) VPS dropped (owner 2026-11-23: no scan data of our own).

## 5. Brief notes for tonight's orchestrator

- Every brief from ORCHESTRATION.md's template; keys to grep: `[scenes]` in decisions/deck.md, `[xr]` in decisions/xr.md and deck.md.
- #709 / #710 / #711 strip saved data: a migration each (`[migrations]`: the owner never runs them; plan_migrations shows row counts first, applied on staging, production by the owner's word).
- #706: check scripts with hand-typed labels (scripts/check-*.mjs, scripts/dev/*) follow the migration's ids; the deck's linked-reader link already builds `?label=` from the group, nothing to change there but the name.
- The spike: no product code; a page, a three.js cube, the two engine files from npm in a gitignored or static folder; the report lists frame rate, download size, any request to Niantic hosts (network log), and whether the cube holds on both phones. The owner tests on his phones in the morning (a worker never drives his phones).
- #706 creator UI and #714 UI: build only after the owner's answer on the drafts (memory "design before a new workspace").
