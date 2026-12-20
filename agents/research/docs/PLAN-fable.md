Status: competing plan A for #1286 (Epic: Docs), claude-fable-5-2 (medium, the CLI default), 2026-12-20. Reviewed in REVIEW.md; not built.

# Docs plan for #1286 — planner: Fable 5.2

Read-only research at local `main` f935eaff4, 2026-12-20. Nothing was written, committed or filed.

**The plan in five lines**
1. Keep one docs home, `creator.scutoons.com/docs`. It is built, prerendered, public and already linked from both editors.
2. The UI is mid-refactor, so December ships only what survives change: a start page per role, a glossary, and the few tutorials on the cohort's path re-checked against today's build.
3. One Markdown source in the repo feeds the web pages, the launcher, the deck editor's links and the member's Claude through the MCP.
4. Reference pages are generated from code, and a test fails when a tutorial quotes a label the app no longer has.
5. Help is reached only where the member asks: the ☰ Help line, the Info view, F1 and search. Panels get no hint lines.

---

## 1. Audiences and entry points

### What exists today
- `/docs` is public and prerendered outside the app frame (`creator/src/routes/docs/+layout.ts:2-5`). Its header says "Creator docs" (`creator/src/routes/docs/+layout.svelte:15`) and it is English only (`+layout.svelte:2`).
- The brief's "36 of 64" is out of date. The tree now holds **56 use cases in 10 phases, 32 written** (`creator/test/docs.test.ts:101-106`). The Storyboard phase and the slice-editor cases left with their code (commits 2d3ff0f71, 04fa758e9, f0d94b955).
- Roles already exist as data: `all · writer · artist · sound · performer · lead` (`creator/src/lib/docs/catalog.ts:3`), and places as `creator · editor · deck` (`catalog.ts:5`).
- The owner scoped the docs to creators: "only for creators", creator and deck, not admin or embassy (`agents/decisions/creator.md:213`).
- The owner also made the tutorials a baseline, to be written "for real" once first-release features are final (`agents/decisions/creator.md:212`).

### Audiences
| Audience | First thing they open | First 15 minutes | Next |
|---|---|---|---|
| **Writer** | `/docs/start/writer/` from the welcome message | sign-in → find the toon → Kanon and screenplay → save a draft | translate, variables, choices, submit for review |
| **Artist** | `/docs/start/artist/` | sign-in → open a character → looks → where pictures go (Library) | lettering and pages (after the Story workspace settles) |
| **Lead** | `/docs/start/lead/` | sign-in → "Waiting for you" → review → publish | toon settings, seasons, cast and credits, history |
| **Sound designer** | `/docs/start/sound/` | install the deck editor → sign in → open a rig → hear it | wire, mixer, module parameters, own module |
| **Performer** | `/docs/start/performer/` | deck editor → Demos → show matrix → Flash on one deck | perform, panic, live session |
| **Member with their own Claude** (any role) | the `connect-claude` task | install the MCP → token → ask "what can I do here?" | the AI saves drafts, the member publishes (G2) |
| **Reader** | nothing new; `/app` exists (`viewer/src/routes/(about)/app/+page.svelte:2-7`) | – | out of scope |
| **Embassy helper** | one guide page, later | – | needs an owner decision (§6, O6) |
| **Developer / plugin author, admin** | generated reference, later | – | after the first release |

### December cohort: writers, artists and leads
I recommend onboarding the content roles in December and giving the two deck roles a start page only.

- The deck editor is being rebuilt right now. The unification plan makes it the one editor, shown in the creator through wasm (`agents/research/redesign/unification/PLAN.md:6`), and #1205/#1225 units merged on the day of this brief.
- A step tutorial for Story, Scene or Show written this week names labels that will change before the deck release on 2027-02-05.
- The content roles' path (sign-in, Kanon, screenplay, translate, review, publish, history) is older and has 14 written tutorials already.
- The performer and sound cohort fits better between the 02-05 code-complete date and the Top Toy workshop on 2027-02-17 (dates from `agents/HANDOVER.md`).

All five start pages still ship in December, because a start page is orientation and survives UI change.

---

## 2. Structural organisation

### Document types
| Type | What it answers | Source | How fast it goes stale |
|---|---|---|---|
| **Start** (per role) | "I am new, what do I open?" One screen. | hand-written, `start/<role>.md` | slow |
| **Guide** (per workspace or place) | "What is this place for, what are its panels?" | hand-written lead, panel list generated | medium |
| **Task** (the #624 use cases) | "How do I do X?" Facts · 3–6 steps · note · next. | hand-written, label-checked | fast |
| **Path** | "My first chapter", "my first show" | an ordered list of task slugs, no new prose | follows the tasks |
| **Reference** | every spore/node kind, MCP tool, shortcut, format rule | generated from code | never (CI check) |
| **Glossary** | the words of A11, A14, I4: deck, stage, stage environment, carrier bag, Kanon, spore, rig, origin | one hand-written file | slow |
| **Changes** | "What changed for me since last time?" | hand-written, a few lines per deploy | – |

Relations: a start page lists paths and guides; a guide lists its tasks (generated from front matter); a task links to its guide and to glossary terms. Nothing is written twice (A6).

### Tree and URLs
```
/docs/                       hub: pick your role, then the phases index (today's page, kept)
/docs/start/<role>/          writer · artist · sound · performer · lead
/docs/<slug>/                a task — unchanged, e.g. /docs/publish/
/docs/<slug>/#step-3         a step (anchors exist: [slug]/+page.svelte:41)
/docs/guide/<place>/         story · scene · rigging · show · toon · character · catalog · map · library
/docs/path/<name>/           first-chapter · first-show
/docs/reference/<set>/       spores · mcp · shortcuts · formats
/docs/glossary/#<term>
/docs/changes/
/docs/de/…                   the same tree in German
```
- Task URLs stay flat and unchanged. The deck editor ships with `https://creator.scutoons.com/docs` compiled in (`deck/editor/src/home.rs:6`), so that base must never move (I1).
- `start`, `guide`, `path`, `reference`, `glossary`, `changes` and `de` become reserved words. A test fails if a task slug equals one.
- A removed slug keeps a prerendered "moved" page that names where the task went. A `removed.md` list holds them.
- Guide slugs follow the workspace names the apps already use (`creator/src/lib/shell/workspace-names.ts:5-25`).

### Ids the apps link to
- The id is the URL path under `/docs/` without slashes at the ends: `publish`, `guide/show`, `reference/spores#render`.
- One generated file, `docs-index.json`, lists every id with its title per language, `who`, `where`, and anchors. The web launcher, the deck editor, the Info view and the MCP all read this file and nothing else.
- A test fails when code names an id the index lacks.

### How the #624 use cases fit
- They stay as the Task layer with their slugs and folders. Nothing is renumbered.
- Each gains three front-matter fields: `status` (`current · baseline · stale`), `checked` (a date) and `guide` (the place it belongs to).
- "Guide soon" cards stay as they are (`creator/src/routes/docs/+page.svelte:39-45`). A `baseline` task shows a chip, as "In part" does today (`creator/src/lib/docs/chips.svelte:13`).
- The 24 templates are not filled in December. This follows the owner's 2026-11-18 decision.

### OSCT and Nadeos: what to take and drop
| | Take | Drop |
|---|---|---|
| **OSCT** (`docs/docs-site.md`, `client/public/docs/`) | The guide · tutorials · api split. Generated reference pages with a `--check` in CI. One page list that feeds sidebar, pager and search. Screenshot rules: test accounts only, fixed size, retake under the same name. "One screen per topic." A link from the editor's account menu. | Hand-written HTML with no build step (we need i18n, tests and one source for the MCP). Its own `docs.css` (we use the kit's tokens). |
| **Nadeos** (`docs/Anleitung.de.md`) | Facts · steps · note · next. Sections per role (its parts A and B). Screenshots referenced by number ("Bild 07"), so the text stands without pictures. | One long file. German only. |

One correction to the brief: the Nadeos file addresses its readers with "du" and "ihr", not "Sie" ("Über den Link legst du dein Passwort fest"). The German form of address is an owner decision (O5).

---

## 3. Architecture

### Where the source lives
| Docs | Lives in | Why |
|---|---|---|
| Start, guide, task, path, glossary, changes | Markdown in the repo | They describe the code's UI and must change in the same commit; tests check them; E4 says fundamentals change with the code. |
| Reference | generated from code at build | A6: generated beats copied. |
| Hover texts | stay where they are: `title` in Svelte, `Help::new` in Rust | H14; they are the UI's own words, the docs only link from them. |
| A toon's own rules (its Kanon, its style) | the DB, as today | E3: content; edited in the creator. |
| Agent docs | `agents/` | K1/K2: separate and capped; user docs never go there. |

No docs in the DB. A doc in the DB could not be checked against labels in CI, and would need an editor nobody has asked for.

### One source for web, deck and MCP
- **December:** the source stays in `creator/docs/`. It works today (`creator/src/lib/docs/tutorials.ts:4` globs it at build).
- **January:** move it to a package `shared/docs` (content, parser, index builder; no Svelte, like `shared/content`). This is a move, not a copy (J2). The creator renders it, `tools/mcp` embeds it, and the deck editor embeds only `docs-index.json`.
- The MCP already embeds rule texts from app source files at build time (`agents/MCP.md:120-123`, `tools/mcp/src/resources.ts:1`), so the pattern exists.

### Build and host
- Keep the prerendered static pages on the creator host. A separate docs host would add a deploy target and a second look for no December gain.
- The creator sends `X-Robots-Tag: noindex` for everything (`creator/static/.htaccess:12`). That is fine for onboarding; indexing is a later choice.

### Generated reference
| Page | Read from | Verified? |
|---|---|---|
| Spores and node kinds | `GET /api/kinds`, the catalog the MCP's `read_kinds` reads (`agents/MCP.md:262`) | endpoint named in the doc, output shape not read |
| MCP tools | the registered tools in `tools/mcp/src/*.ts`, by running the register functions against a recorder (OSCT's method) | pattern from OSCT, not tried here |
| Shortcuts | the creator's `SHORTCUTS` list (`creator/src/lib/components/shell/main-menu.svelte:84`); the deck editor's keys | deck side not located |
| Formats | the existing `scutoons://rules/*` texts (`tools/mcp/src/resources.ts:86` onward) | yes |

Each generator has a `--check` mode run by `npm run check`, so a stale committed page fails the build.

### Checks that fail when the UI moves
1. **Label check.** Tutorials quote UI labels in “curly quotes” by rule (`creator/docs/tutorials/README.md`). A test collects them and requires each to exist:
   - for `where: creator`, as a value in `creator/messages/en.json`;
   - for `where: editor` or `deck`, as a string literal under `deck/editor/src` or `deck/kit/src`.
2. **Allowlist that only shrinks.** Labels that fail today go into a baseline file with the tutorial marked `baseline`. Growth needs the owner's word, as in A7.
3. **Link check.** Every internal link and every doc id used in code resolves in `docs-index.json`.
4. **Word check.** No doc says "inventory", "bible", "master" or "slave" (A11, I4).

The need is real. The `sign-in` tutorial says Ctrl+K opens search (`creator/docs/tutorials/01-start/01-sign-in.md`, step 5), while the menu shows Alt Space (`main-menu.svelte:108`). #624 itself found `help_script` stale (`creator/messages/en.json:979`).

### Versioning
- No versioned docs. There is one production and nothing is released.
- Each page shows "Checked 2026-12-22" from its front matter. `status: baseline` says honestly that a page predates the current UI.
- `/docs/changes/` carries what changed for members.

### Languages (I2)
- A German page is a sibling file: `03-publish.md` and `03-publish.de.md`. The Nadeos file is named the same way.
- `who`, `where`, `often`, `status` live only in the English file. The German file holds title, summary and body.
- A missing German page shows the English one with a chip. German pages quote German labels and are checked against `creator/messages/de.json`.
- The deck editor's hover texts are English literals (`deck/editor/src/main.rs:1730-1734`), so German deck tutorials quote English labels until the editor is translated.

### Search
- A small field in the docs layout reads `docs-index.json`. No search service.
- The same index becomes a source in the creator's launcher, beside the existing single "Docs" command (`creator/src/lib/shell/launch-sources.ts:92`).

### Screenshots (January, not December)
- Creator: a Playwright script (`playwright-core` is in the root `package.json:93`) signed in as `agent@scutoons.test` (F3) on the `sandbox` toon (`agents/SANDBOX.md`).
- Deck editor: its own flags, `--frames N --gesture … --screenshot FILE` (`deck/editor/src/main.rs:12`, `:301`, `:540-541`).
- A tutorial names its shots in front matter; the text never depends on them (the Nadeos lesson).
- Shots are retaken by one command, never by hand.

---

## 4. Integration into the apps

H14 is the constraint: nothing explanatory appears unless the member asks. So every entry is one of four "asks": open the menu, open the Info view, press F1, or search.

### Creator
| Entry | Today | Plan |
|---|---|---|
| ☰ menu | Two lines: "Docs ↗" (`main-menu.svelte:110`) and Help › Guide · Shortcuts (`:111`, `:82`). That is a duplicate under H1. | One **Help** line. Its side menu: Start here · This workspace's guide · Shortcuts · Style guide · What changed. |
| Launcher | one "Docs" command (`launch-sources.ts:92`) | every doc title is a result; Enter opens it in a new tab |
| Info view | shows name and hover text of what is under the pointer (`creator/src/lib/shell/info.svelte.ts:14-21`, `info-panel.svelte:12-20`) | adds one line, "Guide: Publish ↗", when the element or its panel carries `data-doc="publish"` |
| F1 | – | opens the doc of what is under the pointer, else the workspace's guide |
| Panels | each has an `about` text (`creator/src/lib/shell/panels.ts:41`) | each also gets a `doc` id, so a panel head resolves to its guide |
| Settings › AI | links to `/docs` (`settings-panel.svelte:83`) | links to `/docs/connect-claude/` |
| First run | – | the sign-in page gets one link, "New here? Start ↗". The switcher's empty state uses the one muted line H7 allows. Both need O4. |

The old page help is a second source of help text: `page-help.svelte` renders `help_*` messages (`creator/src/lib/components/page/page-help.svelte:14-16`, `creator/messages/en.json:770-787`). Only `meta-page.svelte` still uses it. Its texts move into guides and the component goes when that page does.

`/guide` in the creator is the style and script rules, not a user guide (`en.json:1700`). The docs call it "Style guide" to avoid two things named guide.

### Deck editor (Rust, deck-kit)
- The ☰ menu already has a Docs line (`deck/editor/src/main_menu.rs:34`) that opens the browser or copies the link (`deck/editor/src/home.rs:5-9`).
- Plan: the line opens `/docs/guide/<workspace>/` for the workspace in front.
- The Info view's `Help` holds a name and a text (`deck/kit/src/editor/info.rs:31-40`). It gains an optional doc id; the view then shows "Guide ↗ F1" as its last line.
- Hover help is resolved in one place (`deck/editor/src/main.rs:1639-1649`, `deck/editor/src/tools.rs:403`), so F1 has one place to hook.
- No Markdown is drawn in egui. That would be a second component set (H8) for text that reads better on a phone beside the deck.

### MCP (the member's own Claude, G2)
- Resources `scutoons://docs/index` and `scutoons://docs/<id>`, registered like the existing rules (`tools/mcp/src/server.ts:300`).
- One prompt, "Show me around as a <role>", beside the existing prompts (`tools/mcp/src/prompts.ts:150`).
- The member's Claude then answers "how do I publish?" from the same text the web page shows.

### Reader and embassy
- Reader: no docs. `/app`, about and contact exist.
- Embassy: out of scope by the owner's 2026-11-18 words, until O6 is answered.

---

## 5. Device design

### Desktop (beside the creator)
- Docs open in their own tab, as today. A member puts the tab beside the tool; no in-app doc panel.
- Layout from 60rem up: a sidebar (role, guides, phases), the text at 44rem, "On this page" at the right for long pages. Below that, one column.
- Colours come from the `--tool-*` tokens the layout already uses (`+layout.svelte:24-30`). Night is the default; a light system gets day.
- Two kit fixes: the header's "Open the creator" link draws its own bordered button (`+layout.svelte:63-71`), and the index draws its own cards (`+page.svelte:99-109`). Both should be `shared/ui` components (H12).

### Phone
- The creator is desktop-only (H9), but the docs are not part of the app frame and already pass at phone width (#624: "no sideways scroll").
- The phone case that matters is a tutorial read beside a deck or a laptop: one column, steps as large numbered blocks, "Next guide" at the bottom within thumb reach.
- No phone-only features. No step ticking, no progress state (A12 spirit: nothing saved).

### Deck editor (native)
- The Info view stays at its fixed five lines (`info.rs:7`), one of which may be the guide link.
- On a deck with no browser or no network, the Docs line shows the address as a QR and as text, so the phone opens it. The line already falls back to copying the link (`home.rs:5`).

### Print and QR (workshops)
- A print stylesheet for task and start pages: A4, black on white, the page's address and a QR in the foot.
- A printed QR must never break (I1). Recommended: print QR codes that go through the `qr` app, whose targets can be remapped server-side. Whether a link-type code exists there is not verified (O7).

### Offline
- January: the docs pages are static, so a service worker can precache them through `shared/pwa`. Not in December.

---

## 6. Plan

### December minimum (about 2½ working days of agent time; done by 2026-12-27)
| # | Ticket | Files | Done when | Size |
|---|---|---|---|---|
| **D1** | Start page per role, and the hub leads with the role picker | `creator/docs/start/{writer,artist,lead,sound,performer}.md`, `creator/src/routes/docs/start/[role]/`, `routes/docs/+page.svelte`, `lib/docs/markdown.ts` | `npm run build -w creator` writes `build/docs/start/writer/index.html`; a test asserts five start pages, each linking only to written tasks | M |
| **D2** | `status` and `checked` in front matter, with a "Baseline" chip | `lib/docs/catalog.ts`, `markdown.ts`, `chips.svelte`, `tutorials/README.md` | `docs.test.ts` parses both fields; a baseline page shows the chip in the built HTML | S |
| **D3** | Label check with a shrinking allowlist | `creator/test/docs.test.ts`, `creator/docs/labels-baseline.json` | `npm run check -w creator` fails when a quoted label is renamed in `en.json` (prove it once by hand) | M |
| **D4** | Re-check the content cohort's path against today's build as the test user: sign-in, kanon, screenplay, translate, save-preview, problems, publish, review, history | those nine `.md` files | each is `status: current` with a date and no allowlist entry | M |
| **D5** | One Help line in the creator's ☰ menu | `main-menu.svelte`, `creator/messages/{en,de}.json` | Playwright: the menu has no `menu-docs` item; Help › "Start here" opens `/docs/` | S |
| **D6** | Glossary page and the word check | `creator/docs/glossary.md`, `routes/docs/glossary/`, `docs.test.ts` | the page prerenders; the test fails on "inventory" in any doc | S |
| **D7** | Get it live (see O1) | deploy | `/docs/start/writer/` answers 200 on production | S–M |
| **D8** | Owner step: the welcome message per role with its one link | – (the owner's text; I draft it) | five drafts on #1286 | S |

### Cut first, in this order
1. D6's word check (keep the page).
2. D5 (the existing "Docs ↗" line already reaches the hub).
3. Two of the five start pages: `sound` and `performer` become "Coming with the deck release".
4. D3's deck half (check creator labels only).

Do not cut D2 and D4. A new member's first tutorial must not name a button that is gone.

### January to the deck release (2027-02-05), in order
| # | Ticket | Done when | Size |
|---|---|---|---|
| J1 | Move the source to `shared/docs`; reserved-word and removed-slug tests | creator build and `docs.test.ts` green from the new path | M |
| J2 | `docs-index.json`, the docs search field, the launcher source | typing "publish" in the launcher lists the task | M |
| J3 | Creator: `data-doc`, the Info view's guide line, F1 | Playwright: F1 over the Publish icon opens `/docs/publish/` | M |
| J4 | Deck editor: Docs opens the workspace's guide; `Help` carries a doc id; F1 | `npm run deck:ci`; a kit test for the extra line | M |
| J5 | Guides per place, one ticket each (story, scene, rigging, show, toon, character, catalog, map, library) | page prerenders; its task list is generated | S each |
| J6 | Generated reference: MCP tools, then spores/kinds, then shortcuts | `npm run docs:reference -- --check` in `npm run check` | M, M, S |
| J7 | MCP resources and the "show me around" prompt | `npm run check:mcp` reads `scutoons://docs/publish` | M |
| J8 | Screenshots: creator script, then deck script | one command retakes every shot on the sandbox toon | L, M |
| J9 | German: file pairing, `/docs/de/`, fallback chip; then pages | `build/docs/de/publish/index.html` exists | M + S each |
| J10 | Print stylesheet, QR in the foot, deck QR fallback | a printed task page fits one A4 sheet | S |
| J11 | Retire `page-help` and its `help_*` messages | no `help_` key left in `en.json`; check green | S |
| J12 | After code complete: rewrite the tasks "for real", fill the 24 templates, write the two paths | allowlist empty; 56 of 56 `current` | S each |
| J13 | Offline precache; `/docs/changes/` | docs open in airplane mode after one visit | M |

### Owner decisions needed
| # | Question | Options | Recommendation |
|---|---|---|---|
| **O1** | How do the December docs reach production? The handover of 2026-12-03 says no push until the refactor order is through. | (a) push `main` once the line is through · (b) a docs-only deploy job that uploads just the prerendered `/docs` folder and its hashed assets · (c) hand out the staging address | (a) if `main` is pushable by 12-27, else (b). (b) is an M ticket and untested. |
| **O2** | Who is the December cohort? | content roles · deck roles · everyone | Writers, artists, leads. Deck roles in February. |
| **O3** | Does the 2026-11-18 baseline decision still hold for December? | hold (start pages + re-check nine) · lift (write all 24 now) | Hold. Lifting it means writing against a UI that changes weekly. |
| **O4** | May the sign-in page and the switcher's empty state carry one "Start ↗" link? | yes · menu only | Yes. Neither is a panel, and H7 allows one line that says what to do. |
| **O5** | German: when, and "du" or "Sie"? | December · January; du · Sie | January; "du", as the Nadeos guide does. |
| **O6** | Do embassy helpers and readers get pages? | no · one embassy guide · a reader FAQ | No for December. One embassy guide in January if helpers are onboarded. |
| **O7** | What is printed on workshop material? | a `qr`-app code · `creator.scutoons.com/docs/start/` plain | A `qr`-app code, so the target can change. |
| **O8** | Rename the hub from "Creator docs" to "SCUTOONS docs"? | keep · rename | Keep until O6 widens the audience. |
| **O9** | Stay on the creator host or open `docs.scutoons.com`? | stay · new host | Stay. The address is compiled into the deck editor. |

---

## Risks
- **Production lags `main`.** Docs checked against `main` may describe a UI members do not have yet. D4 must be run against whatever O1 actually deploys.
- **The baseline is older than the creator overhaul.** The 32 tutorials were written around 2026-11-18; the workspace host and the removal of the slice editor came after. More than nine may be stale; the label check will show the number on its first run.
- **The label check is textual.** A label that still exists but moved to another place passes. It catches renames and removals, not relocations. Screenshots (J8) are the second net.
- **The deck half of the label check greps string literals.** A label built at runtime is missed, and a common word matches too easily.
- **Start pages can rot too** if they name panels. They should name roles, places and tasks, never buttons.
- **Two lines' worth of agents are busy on #1069.** Only D5 touches shared creator code (`main-menu.svelte`); D1–D4 and D6 stay inside docs files.
- **H14 drift.** The Info view's guide line and the first-run link are the only new on-screen words. Anything more needs the owner.

## What I did not verify
- Whether `creator.scutoons.com/docs` is live in production today, and at which commit. The network check was not permitted in this session.
- How many quoted labels fail today. The script for it was not permitted; only the Ctrl+K / Alt Space mismatch was confirmed by reading.
- Whether Ctrl+K still works beside Alt Space in the creator.
- The shape of `GET /api/kinds` and whether its descriptions are good enough to publish.
- Whether the `qr` app has a code type that can point at a docs page.
- Whether option (b) of O1 is safe with the deploy workflow; I did not read `.github/workflows/deploy.yml`.
- How the invite and sign-in mails are built, so D8 is a text draft, not a template change.
- The deck editor's shortcut list and whether it has any translation layer.
- The viewer's locale-prefix form, which `/docs/de/` should mirror.
- OSCT's `docs.js` and `TopBar.svelte` themselves; I read `docs/docs-site.md`, which describes them.
- The uncommitted diff in `agents/decisions/creator.md` and the file `agents/research/docs/REVIEW-BRIEF.md`; I left the reviewer's brief unread on purpose.
- The session rules' closing steps (issue comment, usage report) were not done, because the brief says to write nothing and file nothing.
