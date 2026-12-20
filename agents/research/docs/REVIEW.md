Status: review of the two competing docs plans for #1286, by claude-opus-5-5 (medium: the CLI default, no effort was set; the transcript says so), 2026-12-20. Recommendation: merge on the Fable base.

# Review: the two docs plans for #1286 (Fable 5.2 vs Astra 6.3)

## 1. Verdict
- **Overall, Fable's plan is stronger.** It fits the rules better, has fewer tickets that would be thrown away, has the better checks for wording that goes out of date, and its claims are cited precisely. But its phone and QR design rests on one claim that is wrong.
- **Astra found the two real infrastructure faults.** Docs go blank on a phone once the page loads, and a change to only the Markdown files never deploys on its own. Astra also has the better December plan for testing with real people, but it spreads too wide (reader, embassy, admin, shop) and assumes a 23 December release that the push hold may not allow.
- **Recommendation: merge, on Fable's base.** Take Fable's structure, architecture, word check and menu clean-up. Add Astra's phone fix, the move of the Markdown into `creator/src/`, the pilot with fresh users, and the "you are done when / if it fails" parts of a tutorial.

## 2. Scorecard (1–5)

| Area | Fable | Astra |
|---|---|---|
| Audiences & entry points | **4**: a clear December cohort with reasons tied to the deck rebuild dates; a start page per role | **4**: same cohort; adds a practice assignment and success criteria (4 of 5 people finish unaided), which Fable lacks. Wider audiences go past the owner's scope |
| Structure | **5**: seven document types, a flat URL tree kept stable, reserved words, `removed.md`, one id = the URL path, fits #624 as-is | **4**: similar tree and dotted ids (`task.sign-in`), "superseded/retired" states, but a separate id layer to maintain and a 64-case bookkeeping ticket |
| Architecture | **4**: keeps the current parser; `shared/docs` in January; generated reference with `--check`; a label check with a list of known failures that may only shrink. Misses the deploy path for Markdown | **4**: finds the phone gate and the deploy filter; avoids scraping Rust strings with regular expressions; the `{{ui:key}}` syntax is cleaner but means rewriting every tutorial; heavier `Doc` schema |
| Integration | **5**: replaces the two menu lines (Docs and Help) with one Help line (H1); Info view link; F1; launcher; the deck's Docs line goes to the workspace's guide; MCP resources and a prompt | **3**: keeps both the Docs and Help lines (an H1 duplicate); a good context map and fallback order; but adds Help to reader, embassy, admin and shop against the owner's "not admin or embassy" |
| Device design | **3**: good desktop, print, QR via the `qr` app, deck QR fallback; but phone reading, which the QR and "beside the deck" cases need, is assumed to work and doesn't | **4**: phone treated as first-class with a test matrix (320–1280 px, 200% zoom); offline via print/PDF in December; deck QR handoff |
| Plan & tickets | **4**: eight December tickets (~2½ days), a cut order, every done-when is a command | **3**: realistic and pilot-driven, but D1 (account for all 64 historical cases) and D6 (write three journeys, L) are heavy for 21–23 December; release date ignores the push hold |
| Rule fit | **4**: one borderline H14/H7 item (a sign-in link, put to the owner as O4) | **3**: owner scope (creator.md:213), H1 duplicate kept, the push hold (B4/HANDOVER:27) unaddressed |
| Factual accuracy | **3**: ~20 of 22 checked claims right, but the wrong one is load-bearing (phone) | **4**: 16 of 18 checked claims right; one cited line range is off, and it overrates how severe the deploy fault is |

## 3. Claim checks

### Fable 5.2
| # | Claim | Result | Evidence |
|---|---|---|---|
| F1 | `/docs` is prerendered and has no sign-in or app frame | **Confirmed in part** | `creator/src/routes/docs/+layout.ts:1-5`; it is outside `(app)` but still inside the root layout that holds the phone gate (`creator/src/routes/+layout.svelte:4,37-43`) |
| F2 | "the docs … already pass at phone width (#624: no sideways scroll)" | **Wrong** | `creator/src/routes/+layout.svelte:20,37-43`: below 744 px the page is hidden and the desktop notice shows. The gate came in with 7fdd71410 on 2026-11-20, after #624's check on 11-18 |
| F3 | 10 phases, 56 cases, 32 written | Confirmed | `creator/test/docs.test.ts:101-106` |
| F4 | Roles and places already exist as data | Confirmed | `creator/src/lib/docs/catalog.ts:3,5` |
| F5 | Owner made the docs a baseline; scope is creator and deck | Confirmed | `agents/decisions/creator.md:212,213` |
| F6 | The docs address is compiled into the deck editor | Confirmed | `deck/editor/src/home.rs:6` |
| F7 | Step anchors exist | Confirmed | `creator/src/routes/docs/[slug]/+page.svelte:41` |
| F8 | The sign-in tutorial says Ctrl+K opens search; the menu says Alt Space | Confirmed | `creator/docs/tutorials/01-start/01-sign-in.md:20`; `main-menu.svelte:108` (Ctrl K is the switcher, `:52`) |
| F9 | "Docs ↗" and Help › Guide·Shortcuts are duplicate menu lines | Confirmed | `main-menu.svelte:110,111,82-84` |
| F10 | `SHORTCUTS` at `main-menu.svelte:84` | Imprecise | defined at `:50`, shown at `:84` |
| F11 | The MCP embeds rule texts at build time and registers them as resources | Confirmed | `tools/mcp/src/resources.ts:1-3`; `server.ts:300-304`; `agents/MCP.md:122-123` |
| F12 | `Help` is a name plus a text | Confirmed | `deck/kit/src/editor/info.rs:31-41` |
| F13 | The deck's Info view shows a fixed number of lines | Confirmed | `info.rs:7` (`LINES = 5`, under the name) |
| F14 | The deck editor has `--frames`, `--gesture` and `--screenshot` | Confirmed | `deck/editor/src/main.rs:12,301,540-541` |
| F15 | The creator sends noindex on every page | Confirmed | `creator/static/.htaccess:10-12` |
| F16 | `playwright-core` is a root dependency | Confirmed | `package.json:93` |
| F17 | `page-help` is used only by `meta-page` | Confirmed | grep: only `meta-page.svelte` |
| F18 | `help_script` text is stale (and says "master", against A11) | Confirmed | `creator/messages/en.json:979` |
| F19 | The launcher has one Docs command; the AI settings link to `/docs` | Confirmed | `launch-sources.ts:92`; `settings-panel.svelte:83` |
| F20 | Nadeos addresses readers with "du", not "Sie" | Confirmed | `NadeosSalesRep/docs/Anleitung.de.md:11-13` |
| F21 | OSCT's docs are hand-written HTML with no build step | Confirmed | `osct/docs/docs-site.md:3-8` |
| F22 | No push until the refactor order is through | Confirmed | `agents/HANDOVER.md:27`; `decisions/creator.md` 2026-12-08 line ("the push waits for it too") |

### Astra 6.3
| # | Claim | Result | Evidence |
|---|---|---|---|
| A1 | The root layout's phone gate hides `/docs` once the page loads | **Confirmed** | `creator/src/routes/+layout.svelte:18-25,37-43`. On a phone, `away` is true and `started` stays false, so the page content is removed and the notice shows |
| A2 | A change to only the Markdown files doesn't deploy | **Confirmed, severity overstated** | `.github/workflows/deploy.yml:15-16` (the plan cites 17–25); `deploy/targets.json:6-7`; `deploy/live.mjs:110-113`. But `deploy.yml:9` says the next run still deploys what is not live yet, and the workflow can be run by hand (`workflow_dispatch`). So it is a delay, not "critical" |
| A3 | Ctrl+K = switcher; Search = Alt Space / Ctrl O / `/` | Confirmed | `creator/src/lib/shell/launcher.ts:137-156`; `(app)/+layout.svelte:283-293` |
| A4 | 10/56/32 now, against 11/64/36 at approval | Confirmed | `docs.test.ts:101-106`; `decisions/creator.md:212-213` |
| A5 | `written()` only checks that steps exist; `nextCase()` crosses phases | Confirmed | `catalog.ts:75-85` |
| A6 | The Markdown is read by an eager Vite glob | Confirmed | `creator/src/lib/docs/tutorials.ts:4` |
| A7 | The first login's crafts question opens the switcher | Confirmed | `crafts-question.svelte:10-13` |
| A8 | `Help` = name and description; help text includes live values and "why not" texts | Confirmed | `info.rs:31-41`; `main.rs:1646-1648` (`menu_why_not`, `meters_words`) |
| A9 | The MCP registers Markdown resources and builds its tools by role | Confirmed | `server.ts:300-304`; `member.ts:1-3,29-30` |
| A10 | The boot overlay is fixed at the top of the stack | Confirmed (no-JS reading not verified) | `shared/boot/boot.css:7-14` |
| A11 | `save-preview` describes a manual Save; the creator autosaves | Confirmed | `11-publish/01-save-preview.md:12`; `creator/src/lib/editor/autosaver.ts:1-6` |
| A12 | The test user has creator and admin roles | Confirmed | `scripts/dev/test-user.mjs:13,28` |
| A13 | The deck editor has `--main-menu`, `--theme` and `--screenshot` | Confirmed | `main.rs:301,420,443` |
| A14 | Nadeos uses "du" | Confirmed | `Anleitung.de.md:11` |
| A15 | OSCT has a generated MCP and plugin reference | Confirmed | `osct/docs/docs-site.md` tree (`GENERATED` folders) |
| A16 | "I ran `watched()`" with three results | Unverifiable (not allowed to run here) | the static reading of `live.mjs:110-113` and `targets.json:6-7` agrees |
| A17 | Eight cases were removed since b28b3e97c, four of them written | Unverifiable (not checked) | the counts agree: 64−56 = 8, 36−32 = 4 |
| A18 | The old characters list redirects to the Library | Confirmed | `(app)/characters/+page.svelte:9-17` |

Checking at `origin/main` too: none of the files cited above differ from local `main` there, so both plans' evidence still holds at that commit.

## 4. Where each one is better

**Fable is better at:**
- **H1 and the menu:** it removes the duplicate Docs/Help lines. Astra keeps both.
- **Checks that catch out-of-date wording:** a label check with a list of known failures that may only shrink (the same idea as A7's shrinking baselines), a link check, a word check (A11/I4), and a `status`/`checked` chip. Astra delays its label check (D9) until after December.
- **Stable URLs (I1):** it notices that the deck has the docs address compiled in (`home.rs:6`), reserves the new section names, and keeps "moved" pages for removed tasks.
- **Scope:** it stays inside creator.md:213 (creator and deck) and asks O6 before touching embassy.
- **The push hold (O1):** it sees that "ship by the 27th" depends on whether a push is allowed at all.
- **No second renderer in the deck (H8):** no Markdown drawn in egui. Astra's "later: render steps in deck-kit, bundled offline set" adds a second docs renderer.
- **Spotting duplicate help text:** `page-help`/`help_*` and the name clash between "/guide" and "Guide".

**Astra is better at:**
- **The phone gate.** It hides the docs on a phone after loading. Fable claims the opposite. Without this fix, Fable's QR, print and "read beside the deck" designs fail on the device they target.
- **The deploy filter.** Fable never checked it.
- **Tutorial format:** "Before you begin / You are done when / If you cannot find it" is a real improvement on facts · steps · note · next.
- **Verification by people:** a pilot with five people and pass rules (4 of 5 find their first task unaided), and a practice toon with limited permissions so nobody publishes by accident.
- **Wrong labels can still pass the check:** a label that exists somewhere in `en.json` doesn't prove the right control is there. Fable admits the same weakness in its risks.
- **Rust strings:** it warns against scraping Rust strings with a regular expression. That is exactly Fable's plan for the deck half of the label check.
- **A second stale tutorial:** it found the autosave problem in `save-preview`.

**What both missed:** that `origin/main` already contains local `main` (see §7). Neither plan checked whether `/docs` is live in production today.

## 5. Recommended plan (merged)

**Structure (from Fable):**
- Document types: Start · Guide · Task (the #624 cases) · Path · Reference (generated) · Glossary · Changes.
- Flat task URLs stay unchanged. New sections under `/docs/`: `start/<role>/`, `guide/<place>/`, `path/`, `reference/`, `glossary/`, `changes/`, `de/`. These names are reserved by a test.
- The id is the URL path (no second id layer).
- Front matter adds `status` (`current · baseline · stale`), `checked` and `guide`.
- From Astra: the task body adds "You are done when" and "If it doesn't work".

**Architecture:**
- Markdown in the repo, moved once to **`creator/src/docs/`** in December, so changes deploy (Astra). It moves to `shared/docs` in January when the MCP needs it (Fable, J2).
- Prerendered pages on the creator host; nothing in the DB (E3/E4).
- Reference pages generated with `--check`.
- The label check works against `en.json`/`de.json` for the creator. For the deck, wait for typed descriptors instead of grepping Rust (Astra).
- `docs-index.json` is the one index read by the launcher, the deck, the Info view and the MCP.

**Integration:**
- One ☰ Help line in the creator (Fable).
- The Info view gets a "Guide ↗" line plus F1 (January).
- Launcher results come from the index.
- The deck's Docs line goes to the workspace's guide.
- MCP resources and a "show me around" prompt.
- Reader, embassy, admin and shop: none until the owner widens the scope.

**Device design:**
- The phone gate applies only to editing routes, so docs read on any width (Astra's D2). Desktop layout and print stylesheet from Fable.
- QR codes through the `qr` app.
- Night by default, with `--tool-*` tokens.
- The docs layout's own button and cards move into `shared/ui` (H12).

### Tickets (★ = December minimum, in order)
| # | Ticket | Done when | Size |
|---|---|---|---|
| ★1 | Phone gate only on editing routes (`routes/+layout.svelte` → `(app)`) | Playwright: built `/docs/sign-in/` is visible at 390 and 743 px after loading; `/` at 743 px still shows `desktop-notice` | S–M |
| ★2 | Move `creator/docs/` → `creator/src/docs/` (glob, tests, README) | `docs.test.ts` green; `node --test deploy/test/*.test.mjs` with a new case: a `creator/src/docs/**/*.md` change counts for the creator | S |
| ★3 | `status`/`checked` front matter and a Baseline chip | `docs.test.ts` parses both; built HTML shows the chip on a baseline page | S |
| ★4 | Start pages for writer, artist and lead (sound and performer: "with the deck release"); role picker on the hub | `npm run build -w creator` writes `build/docs/start/writer/index.html`; a test checks start pages link only to written tasks | M |
| ★5 | Label check against `en.json` for creator tasks, with a list of known failures that may only shrink | `npm run check -w creator` fails when a quoted label is renamed (shown once with a test fixture) | M |
| ★6 | Re-check the content roles' path as the test user (sign-in, kanon, screenplay, translate, save-preview, problems, publish, review, history), adding "done when / if not" | each is `status: current` and not on the known-failures list; Ctrl+K and Save fixed | M–L |
| ★7 | One Help line in ☰ (Start here · Shortcuts · Style guide); AI settings link to `/docs/connect-claude/` | Playwright: no `menu-docs` item; Help › Start here opens `/docs/` | S |
| ★8 | Pilot: two fresh users and the printed start page with a QR scanned on a phone | notes on #1286; the first failure fixed | S + owner |
| ★9 | Get it live (O1) | `/docs/start/writer/` answers 200 in production | S |
| 10 | Glossary and word check | page prerenders; the test fails on "inventory", "bible", "master" | S |
| 11 | `docs-index.json`, docs search, launcher source | "publish" in the launcher lists the task | M |
| 12 | Info view `data-doc` link and F1 (creator) | F1 over Publish opens `/docs/publish/` | M |
| 13 | `shared/docs` move; MCP `scutoons://docs/*` and the "show me around" prompt | `npm run check:mcp` reads `scutoons://docs/publish` | M+M |
| 14 | Deck: Docs opens the workspace's guide; `Help` gets an optional doc id and F1 | `npm run deck:ci`; a kit test for the extra line | M |
| 15 | Guides per place, one ticket each, after one-canvas settles | page prerenders with a generated task list | S each |
| 16 | Generated reference: MCP tools → kinds → shortcuts | `npm run docs:reference -- --check` in `npm run check` | M, M, S |
| 17 | German: `.de.md` sibling files, `/docs/de/`, fallback chip | `build/docs/de/publish/index.html` exists | M |
| 18 | Screenshots: creator Playwright, then deck `--screenshot` | one command retakes every shot | L, M |
| 19 | Sound and performer onboarding after code-complete (2027-02-05) | a supervised rehearsal passes | L |

**December total:** about 2½–3 agent-days plus owner time. Ticket 9 depends on O1.
**Cut first:** ★8's print/QR part → ★7 (the existing Docs ↗ line still reaches the hub) → the lead start page → ★5 (keep ★3's chips). **Do not cut ★1, ★2 or ★6.**

**Dropped:** Astra's D1 (account for all 64 historical cases; there were probably never public links to protect, see O1) and its reader, embassy, admin and shop tickets.

## 6. Owner decisions
| # | Decision | Options | Recommendation |
|---|---|---|---|
| **O1** | **Minimum to start:** how do the December docs reach production? | push `main` once the order is through · a docs-only deploy run by hand · give out the staging address | Push if that's possible by about 12-27. Otherwise run the deploy workflow by hand after ★1 and ★2. First check the live commit with `npm run deploy:status` |
| **O2** | **Minimum to start:** December cohort | content roles · plus deck roles · everyone | Writers, artists and leads; deck roles in February |
| O3 | Does the 2026-11-18 baseline decision still hold? | hold (re-check 9 tutorials) · write all 24 now | Hold, and approve the verified December subset |
| O4 | A "New here? Start ↗" link on the sign-in page | yes · menu only | Menu only for December (H14 says nothing unasked; the invite mail carries the link) |
| O5 | German voice and timing | du/Sie; December/January | "du"; January unless the cohort needs German now |
| O6 | Docs for reader, embassy, admin and shop | no · later · now | No: creator.md:213 stands |
| O7 | Practice material | a dedicated practice toon · existing drafts | A dedicated practice toon with limited invites (Astra) |
| O8 | Phone reading on the creator host (it's reading, not editing, so the H9 rule doesn't apply) | allow · keep the gate | Allow; needed for QR and reading beside the deck |

## 7. Risks and what I could not verify
- **Push state is unclear.** `HANDOVER.md:27` says local `main` is not pushed. But in this checkout, `origin/main` (as of the last fetch) contains all of local `main` plus 438 more commits (`git rev-list --count main..origin/main` = 438). Either the hold is stale or this Mac checkout is behind. Check production with `npm run deploy:status` before scheduling ★9.
- **Production may lag `main`:** ★6 has to be checked against what actually deploys.
- **The label check only matches text:** a control that moved but kept its label passes. The pilot (★8) is the second safety net.
- **The one-canvas work (#1201) may change the content path's labels** between ★6 and the cohort's first login.
- **Not verified:** whether `/docs` is live today; how many quoted labels fail today; the output shape of `GET /api/kinds`; whether the `qr` app can make a code that points at a docs page; Astra's `watched()` run and the eight removed cases at b28b3e97c (I wasn't allowed to run Node here); whether the docs read with JavaScript off under the boot overlay; and the full text of OSCT's `docs.js` and Nadeos beyond its opening lines.
