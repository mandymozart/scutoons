<!-- status: draft for review by the 626 lane pair, 2026-11-30. Written by 626.b on branch feature/903-plan-2 from feature/903-stage-tools @ 90a9d418e. -->
# Lap 3 build plan, part 2

Part 1 covered menus, trees, stage tools, Library, slots and tokens (Stages A–E). Part 2 covers the four cards the owner answered on 2026-11-30 ([DECISIONS](DECISIONS.md) "The open cards answered"):

- **P2b · the path is the scope** – the tree's head shows where you are; lists take its levels; the Map's toon chip goes and the bar gets no toon select. Settles T3 and P2. [P2b shot](shots/P2b-night.png)
- **S1 · one workspace, named Chapter** – "Storyboard" lives on as its Blocked lens; one strip, every section in the furthest state it has, a lens per state. [S1 shot](shots/S1-night.png)
- **C1b · products and editions are the Sold part of an item** – the product link is the link to the product stored in the DB; the shop front is generated from the database (`shop.scutoons.com` is an alias of the shop sub-app); physical sales go through Bandcamp. [C1b shot](shots/C1b-night.png)
- **P1b · following a connection** – edge ports naming the far end, the Inspector's list of connections, a Levels map, and both ways in from the right click: **unfold in place** (to wire something inside to an outside or far port or pore) and **step in** (to fix something inside a spore), modeled on OSCT's Logic panel. [P1b shot](shots/P1b-night.png)

Review against those answers, the day/night shot pairs in [shots](shots/) and the green cards in [the draft](draft.html). The parent epic is #903; child tickets carry no board status (RULES C2/C8).

## Model and ownership

| Term | Data, owner and lifetime |
|---|---|
| Path (P2b) | The open item's address path is the scope: Universe → toon → season → chapter → section/thing. The **toon tree** owns its head (it draws the path); the Library, Log and Map take the path's levels instead of offering their own scope selects. The bar keeps its workspace row and gets no toon select. |
| Lens (S1) | A section develops through states it holds — Written (text), Blocked (frame/place/camera), Sketched (rough picture or take), Made (real material), Placed (its place in a medium), Out — read from what it holds, never a status field, never flagged missing (STORY-TO-FINISHED, RULES H17). A lens shows every section of the chapter in one chosen state: the Written lens is today's script step, the **Blocked lens is today's Storyboard**, Made is the finished thing. The strip itself shows each section in its furthest state. The lens picker belongs to the Chapter workspace; it is not a second workspace and not a panel. |
| Sold (C1b) | An item document gains a `sold` part carrying price, link, sizes/limited/remaining, credits and the edition fields. The link's value is the DB product's link (the shop row), not an external URL. `products` and `editions` stop being separately edited kinds; the shop front is generated from the DB as today. Physical fulfilment links out to Bandcamp. |
| Levels (P1b) | A spore network already models `Level`, `Port`, `Stub` (a border port holding a `far` address) and `Thread`. New on top of it: a stub draws the far end's name (and which direction it leaves), the Inspector lists a spore's connections with where each goes, a Levels map shows the level tree of the open network, and right-click on a border stub or nested card offers **Unfold in place** (the level drawn inline, OSCT-style) and **Step in** (the level becomes the view). |

## What an implementation must preserve

Paths are relative to this checkout. **C** = `creator/src/lib/components/`, **E** = `creator/src/lib/editor/`, **W** = `shared/ui/src/editor/`, **D** = `deck/editor/src/`, **R** = `deck/spores/src/`, **P** = `deck/protocol/src/`, **S** = `shared/`. Verified at `90a9d418e`.

| Surface today | Abilities to exercise before replacing it |
|---|---|
| `creator/src/lib/shell/workspaces.ts` | The workspace row (`toon, chapter, storyboard, character, scene, catalog, map, experience, spores, sound, text, generate`), its seed search per workspace (`chapter:` for both chapter and storyboard), the + add-menu and workspace switching by item address. |
| `C/shell/toon-tree.svelte`, `creator/src/lib/shell/toon-tree.svelte.ts` | The toon tree already lists universe→toon→season→chapter→section with fold/select/open; the head area and active-path highlighting are where the path must land. |
| `C/map/map.svelte`, `E/map.svelte.ts` | `toonFilter` + `?toon=` query today; comment already says "the map's list is its Tree, the toon filter at its top". Removing the chip must keep the underlying entries/roads data untouched and keep the map navigable without a toon scope. |
| `C/library/library-places.svelte`, `E/library-list.ts` | Places chips (`This item · This season's cast · This toon · Everything` …) are the seven scope shapes today; the type select has 11 kinds + file kinds. P2b replaces the place set with path levels; L3 slot-fit filtering stays. |
| `C/shell/log-panel.svelte`, `shared/content/src/log.ts` | The Log's scope pills (`Selection · Item · Chapter · Season · Toon · Show · All`) already name path levels — the model to align on, not to rewrite. |
| `creator/src/lib/shell/presets.ts` | `chapter` and `storyboard` presets both exist (chapter: tree/filmstrip/inspector+log+weave+library; storyboard: filmstrip/inspector+script+rhythm+generate+handheld+output+log/timeline+library). S1 merges them; the Storyboard editor's six-step studio (`E/storyboard-steps.ts`, `C/storyboard/storyboard-editor.svelte`) keeps its panels and steppers while becoming the Blocked lens. |
| `S/catalog/src/components/item-form.svelte`, `product-form.svelte`, `edition-form.svelte`, `S/catalog/src/kinds.ts`, `shop/` | Item already has a `product` select; product carries `item_id`, `edition_id`, `link`, `price`, `limited`, `remaining`, `sizes`, `soldOutSizes`, `credits`, icon/variants; `EDITED_KINDS` includes `products`+`editions`; `shop/` routes render the front from the DB. The Sold part must keep all of those fields reachable — merging the kinds must not drop variant images, sizes or sold-out state. Admin consumes the same forms (`admin/src/...catalog`). |
| `P/spore_network.rs`, `R/card.rs`, `input.rs`, `weave.rs`, `view.rs`, `C/shell/spores-panel.svelte`, `creator/src/lib/spores/dispatch.ts` | `Gesture::Enter`, `Gesture::Follow`, `Gesture::Level` already exist; a `Stub` already carries a `far` address and border rows already draw labelled stub targets (`StubTarget::Address`/`Audio`, `weave.rs` `BorderRow`). Tests `editor_press_and_enter_follow_independent_card_actions`, `stub_cards_are_centred_outside_the_spores` pin existing behaviour. |
| OSCT reference `C:/Development/osct/osct/editor/src/lib/panels/LogicPanel.svelte`, `LogicFrame.svelte`, `LogicBox.svelte` | The owner's named model for P1b: one level at a time + `?logic=` query, breadcrumb + Backspace/Alt+Up, border stubs going to far ends, ports from specs, fold-in-place pill for user groups, per-level stage following. |

## Estimation calibration (agents tool, real history)

`GET /api/usage?project=scutoons` + `/api/issues/scutoons/<N>` (tool v1.1.0, 1281 rows): lap-3 build tickets of ~1h ran **sol $0.15–$3.33** and **astra $1.44–$8.75** list (#991–#1015, single sessions); Claude opus tickets of similar stated size ran $3–$40 with outliers to $70+ where a ticket dragged to 3–4 sessions; parent/orchestrator tickets ran $150–$680 because they were never scoped to an hour. **Ticket #1027** (10c cover tools, S-labelled) booked 20.5M tokens on `swe-2-medium` (Devin, subscription — $0 list). Rule for part 2: keep each ticket under ~60 min of real path; if a ticket's estimate exceeds ~$9 astra-equivalent it is split; lettered steps remain separate tickets. Sparse data caveat: most Stage B/C tickets are not booked yet — medians will sharpen as this lap books.

## Build order and acceptance tests

Same form as part 1: each row is one ticket of roughly 45–60 min; lettered steps are separate tickets; the first named host is proved first. **Sol** = `gpt-6.2-sol` high, **Astra** = `gpt-6.2-astra` high. Steps continue part 1's numbering (21+).

### Stage F · the path is the scope (P2b, settles T3 + P2)

| Step / model | Change and files | Done when | Stop / cut first |
|---|---|---|---|
| 21 · Astra | The path state: `creator/src/lib/shell/path.svelte.ts` (new) derives the open item's level list (universe/toon/season/chapter/…) from the front address; the toon tree's head draws it. `C/shell/toon-tree.svelte`, `toon-tree.svelte.ts`. | In a signed-in creator on the isolated stack, opening a chapter marks universe>toon>season>chapter in the tree head; switching the front item repaints the head without reload; fold/select still work. | Drift in which address owns "front"; leave the Library/Map reads for 22–23. |
| 22 · Sol | Library places take the path's levels: `C/library/library-places.svelte`, `E/library-list.ts` — the place chips become the path's levels (This item → the item level; This toon → the toon level; Everything → Universe). | Existing checks still pass with the new place set; a file query scoped to "chapter" returns only that chapter's files; no scope select is added to the bar. | If a place has no path equivalent (e.g. Unused), keep it and list the remainder in the ticket. |
| 23 · Sol | Map's toon chip goes: `C/map/map.svelte`, `E/map.svelte.ts` — remove `toonFilter`/`?toon=`, scope follows the path's toon level. | Map shows the current toon when the path has one and the whole show at Universe level; entries/roads unchanged; no `toon` query param written. | Map empty-state at Universe is a new picture only if it looks wrong — flag, don't design it. |
| 24 · Sol | Bar cleanup: remove any toon-scope control from the shell bar (`C/shell/main-menu.svelte` / wherever the toon select lives); Log pills already match path levels — verify only. | No toon select in the bar; the Log's pills read the same levels the path computes. | Verification ticket — stop if a toon select turns out to live in a shared kit file. |

### Stage G · Chapter, with Storyboard as the Blocked lens (S1)

| Step / model | Change and files | Done when | Stop / cut first |
|---|---|---|---|
| 25 · Astra | One `chapter` workspace with lenses: `creator/src/lib/shell/workspaces.ts`, `presets.ts` — the row drops `storyboard` as a workspace; `chapter` gains a lens control over the state list (Written · Blocked · Sketched · Made · Placed), each lens swapping the stage's section view and its panel set; `storyboard` address seeding folds into `chapter`. Today's storyboard preset panels (script/rhythm/generate/handheld/output/timeline) become the Blocked lens's panel set; the Written lens takes the script panels. | The row has one Chapter workspace; the lens control offers the state list; picking Blocked shows the storyboard panels and its section view; old `storyboard:` links still open the chapter. | A lens that needs a *new panel layout the owner hasn't seen* is out — only the answered Blocked picture is planned here; Written/Placed lenses get at most the existing panels. |
| 26 · Astra | `C/storyboard/` hosts under Chapter: the storyboard editor mounts as the Blocked lens inside the chapter workspace; its six-step studio (keys 1–6, `E/storyboard-steps.ts`, shot tabs, per-step remembered panels) keeps working while mounted under the lens. | All current storyboard flows — steps, shot inspector tabs, timeline, output — work inside the Chapter workspace under the Blocked lens; `storyboard:` media data unchanged; the strip shows each section in its furthest state where the data allows it. | Don't redesign the studio internals or build the full section-state model; the ticket is mounting, plus the furthest-state read where it falls out of existing shot/slice data. |
| 27 · Sol | Cleanup and rename: `storyboard` workspace name/string keys retired or renamed to Chapter lenses; `check:creator-*` and tests updated; workspace seeds/docs updated. | `npm run check` green; no `storyboard` workspace remains in the row or the seeds; help/docs strings name Chapter with the Storyboard lens. | Cut translation keys renames beyond en/de if the diff swells. |

### Stage H · Sold is a part of the item (C1b)

| Step / model | Change and files | Done when | Stop / cut first |
|---|---|---|---|
| 28 · Astra | The Sold part: `S/catalog/src/components/item-form.svelte` gains a Sold section (price, link, sizes, limited, remaining, sold-out, credits, variant images) fed from the item's `product`/`edition` data; `product-form`'s fields map into it. | On the isolated stack, a linked product's fields render inside the item form's Sold section and save back to the same DB rows — no new tables, no field loss (sizes, soldOutSizes, variant pictures, credits all present). | Field mapping gaps (e.g. `item_id`/`edition_id` linkage) go to the ticket, not a schema change. |
| 29 · Sol | Product link = DB product: `S/catalog/src/components/product-form.svelte` — the `link` field's meaning becomes the shop row's link (generated `shop.scutoons.com` path / shop route), not an external URL; physical items carry a Bandcamp link in the place Bandcamp links live today. | Editing a product's link stores the DB/shop link; the shop front (`shop/` routes) renders the product from the DB unchanged; `shop.scutoons.com` alias needs no code. | Any DNS/deploy work for the alias is ops, not this ticket. |
| 30 · Astra | Kinds merge: `S/catalog/src/kinds.ts`, `E/catalog.svelte.ts`, admin forms — `products` and `editions` leave `EDITED_KINDS` as standalone editors; their lists/detail fold into the item's Sold editing; existing product/edition documents remain readable via the item. | `EDITED_KINDS` no longer lists products/editions as own kinds; all previously editable product fields are still reachable on the item; admin catalog still compiles and opens items. | If admin uses product rows standalone in a way the item can't cover, keep the kind and report — don't drop a workflow. |

### Stage I · following a connection (P1b)

| Step / model | Change and files | Done when | Stop / cut first |
|---|---|---|---|
| 31 · Astra | Edge ports naming the far end: `R/weave.rs` (`BorderRow`), `R/view.rs`/`card.rs` paint — a border stub draws the far end's name (resolving `Stub.far` → the spore/port label, like OSCT's stub box naming the far end + "Go there"). | Headless unit test: a stub to `toon:deck/out` draws "out · deck" (far port · its home); existing stub tests still pass; audio/bus stubs unchanged. | Direction glyph vs. text label is a paint detail — pick the cheaper, capture it. |
| 32 · Astra | Right click → Unfold in place / Step in: `R/input.rs` gains the context gesture on stubs and nested cards → `Gesture::Unfold` (draw the target level inline at the stub, OSCT fold-in-place) and `Gesture::StepIn` (existing Enter/Follow path); `C/shell/spores-panel.svelte` + `creator/src/lib/spores/dispatch.ts` dispatch both in the web host. | Right-clicking a far stub in the creator's Spores panel offers both entries; Unfold draws the far level inline without leaving the view; Step in navigates to it; a second right-click or the fold control returns the level. | If inline rendering needs more than one hour of `R/view.rs` work, land Step in first and put Unfold as its own ticket. |
| 33 · Sol | Inspector's connection list: the spore's Inspector tab lists connections — each edge port's far end, its direction, and a Go-there link; `C/shell/spores-panel.svelte` inspector mount + `creator/src/lib/spores/` state. | Selecting a spore shows its in/out connections with named far ends; pressing a name steps to that level; empty spores show an empty list, not an error. | List only — no wiring edits from the Inspector in this lap. |
| 34 · Astra | Levels map: a map/panel view of the open network's level tree (root → nested levels → border stubs as far pointers); `R/state.rs` + a small web mount or native panel following the current level. | Opening the map for a fixture network shows its level tree; the current level is marked; clicking a level steps to it (reusing `Gesture::Level`). | This is the one new view — the owner has seen the P1b picture. If the picture needs a second panel layout beyond the shot, stop and put it under Open. |

## Parallel tickets and shared files

| Can run in parallel | Shared-file risk |
|---|---|
| Stage F (21–24) ∥ Stage H (28–30) ∥ Stage I native (31–32): disjoint trees (`shell/`+`map`+`library` vs `S/catalog` vs `deck/`). | `workspaces.ts`/`presets.ts` belong to Stage G — a Stage F ticket must not add a workspace row change. |
| 31 (stub naming, `R/weave.rs`/`card.rs`) ∥ 33 (Inspector list, creator-only). | 32 and 34 both touch `R/view.rs`/`input.rs` — run 31→32→34 in order in the Rust lane. |
| 28 ∥ 30 inside catalog forms is sequential in practice (same files); treat 28→29→30 as the order. | `E/library-list.ts` is shared with lap-3 Stage D Library work (#990s) — keep 22's diff tight around places. |
| 25→26→27 sequential (same files). | `creator/messages/{en,de}.json`: keys get the ticket's own prefix (`creator.path_*`, `creator.chapter_lens_*`, `creator.sold_*`, `creator.spores_conn_*`); log every shared-kit touch in LANES.md per the stack README. |

Devin-lane eligible (web-only): 22, 23, 24, 27, 29, 33. Rust/`deck/` and workspace-merging tickets stay in the Claude lane unless the orchestrator reassigns.

## Proof and pass criteria

- Each ticket: `npm run check` + `check:tools-css` + `shared/ui` tests + build of each touched app (creator; shop for Stage H; deck CI `npm run deck:ci -- --all --fresh` for Stage I Rust).
- Real-path proof: signed-in creator on the isolated stack, browser automation for navigation/focus/persisted values; a static kit-page shot proves nothing.
- Native gestures (32, 34): production input dispatch exercised headlessly plus one rendered capture, per part 1's convention.
- Reviewer runs the ticket's acceptance test on the candidate SHA; captures in day+night; regressions from the preserve table are automatic FIX findings.

## Open, the owner's

- **New Chapter lens layout beyond the Blocked picture** — only Storyboard (Blocked) has an owner-seen shot; Script/Frames/Chapter lens layouts are not planned past the shot. If 25–27 show a lens needs its own panel arrangement, that picture goes to the owner first.
- **Levels map placement** — the P1b shot shows the map; if 34 finds it must live in a new panel/dock layout the shot didn't draw, stop and get the picture approved.
- **Bandcamp link home** — physical-sale links exist today; where they live after the kinds merge (item field vs. Sold section) is a data decision to confirm on the first real item.

## Hand-off

`626.b` writes `PLAN-2 ready for review · feature/903-plan-2 <sha>` in LANES.md and on #903. `626` reviews; on PASS `626.b` files each step as a sub-issue of #903 (no board status) and writes `TICKETS for claude: #…`.
