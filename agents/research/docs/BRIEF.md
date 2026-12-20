Status: brief for the competing docs plans of #1286 (Epic: Docs), 2026-12-20. Read-only research; nothing is built from it until the owner chooses.

# Brief: how SCUTOONS organises its docs and usage tutorials across the app

You are one of two planners working on the same brief in competition. A frontier model reviews both plans against each other, and the owner chooses. Write the plan you would defend. Be concrete. Cite files (`path:line`) for every claim about the code.

## The owner's ask (2026-12-20)
"research … about how to organize and plan a docs and usage tutorials across the app. i will start on boarding people in december and need entry points. osct and nadeos already have something comparable. device design, integration into the app, archtrecture and important structural organisation for these docs."
Today is 2026-12-20, so onboarding starts within days. The plan needs a **minimum slice that gives people entry points before the end of December**, and a path beyond it.

## Read first (small context: grep and targeted reads, never whole large files)
- `CLAUDE.md`, `agents/RULES.md` (the law book: read whole), `agents/README.md` (the map of the agent docs).
- Existing user docs (#624): `gh issue view 624 --comments`; `creator/docs/tutorials/` (README, `_group.md`, one `NN-slug.md` per use case, 36 of 64 written); `creator/src/routes/docs/`; `creator/src/lib/docs/` (`catalog.ts`, `markdown.ts`); `creator/test/docs.test.ts`. Owner decisions: `grep -n 'docs\|tutorial' agents/decisions/creator.md`.
- Apps (top-level folders): `viewer` (the reader, scutoons.com), `creator` (desktop-only editor, ≥744 CSS px, RULES H9), `admin`, `shop`, `embassy` (phone layout), `qr`, `deck` (native Rust; the editor UI is deck-kit on egui, `deck/kit`, RULES H8), `server` (PHP API + the SCUTOONS MCP, `agents/MCP.md` or wherever MCP docs live), `shared` (`shared/ui`, `shared/tokens`, `shared/content`).
- The Info view and hover text: RULES H14 (no hint lines in the UI; meaning lives in `title` and the Info view; deck-kit `info.rs`). Find both implementations.
- Current UI direction: `agents/research/redesign/unification/` (status line 1 of each file; ONE-CANVAS.md, MASTERS.md) – the UI is changing fast, so docs must survive change.
- References the owner named (use `gh api repos/mandymozart/<repo>/contents/<path>` to read; both are the owner's repos):
  - **OSCT** (`mandymozart/osct`, public): `client/public/docs/` – three layers: `guide/` (workspace, stage, inspector, library, logic, scenes, experiences, code, landing), `tutorials/` (admin, editor, import, plugins, demo, tools), `api/` (content, logic, mcp, plugins + reference + changes); `docs.css`, `docs.js`; find how they are generated and linked from the editor.
  - **Nadeos** (`mandymozart/NadeosSalesRep`, private): `docs/Anleitung.de.md` – the sales-rep tutorial format #624 copied (German, "Sie", facts · steps · note · next guide, phone + desktop screenshots).

## Constraints that bind the plan (RULES)
A6 one source (a doc fact lives once; generated beats copied) · H14 no info in panels unless the member asks · H9/H11–H13 the kit's look (`shared/tokens`, `shared/ui`; deck-kit editor tokens) · I1 printed/public URLs never change · I2 language-neutral (EN + DE; text as locale maps) · G2 AI = the member's own Claude through the MCP (docs could be served to it) · E3/E4 content lives in the DB vs files in the repo – say which docs belong where and why · J1 TypeScript + tests · K1/K2 agent docs (`agents/`) are separate from user docs and capped – do not mix them · A1/A2 the deck editor is Rust/egui, not the browser.

## What the plan must cover
1. **Audiences and entry points.** Who is onboarded (creators by role: writer, artist, sound designer, performer, lead; plus readers, members of the embassy, developers/plugin authors, admins?). For each: the first thing they open, the first 15 minutes, where they go next. Recommend the December cohort's audience and justify it.
2. **Structural organisation.** The document types (e.g. start here / guides per workspace / task tutorials / reference / API / changelog / glossary – the words of A11/A14/I4) and how they relate. The information architecture: tree, URLs (stable, I1), slugs, ids that the app can link to. How the 64 use cases of #624 fit or change. How OSCT's guide/tutorials/api split and Nadeos' format compare, and what you take or drop.
3. **Architecture.** Where the source lives (Markdown in the repo vs DB entities vs generated from code – e.g. hover texts, `Help::new` lines, the registry of spores/nodes, MCP tool list), the build (prerendered static on creator vs a separate docs host vs shared package), one source for web and deck, search, i18n, versioning against a fast-moving UI, screenshots (Playwright on seeded test data; the deck editor's `--screenshot`), checks that fail when a doc names a UI label that no longer exists.
4. **Integration into the apps.** How a member reaches the right page from where they are without breaking H14: the Info view, a ☰ Help line, `title` hover, Ctrl+K, deep links per workspace/panel/use case, first-run entry points (empty states per H7), the deck editor (deck-kit), the reader, the embassy, the MCP (the member's Claude reading the docs).
5. **Device design.** How docs look and work on desktop (creator is desktop-only), phone (reader, embassy, a tutorial read beside the deck), in the deck editor (egui, native), and printed/QR entry (posters, workshops). Layout, navigation, the kit's tokens, night/day, offline.
6. **Plan.** Ordered tickets (each ≈ one hour to half a day): what, files, done-when (a command or check that runs the real path), complexity S/M/L. Mark the **December minimum** explicitly. Name what to cut first. List the owner decisions you need, each with options and your recommendation.

## Output
Markdown, ≤ ~450 lines, sections 1–6 in this order, then "Risks" and "What I did not verify". Write nothing into the repo, no commits, no issues: print the plan as your final answer.
