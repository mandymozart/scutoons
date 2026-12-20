Status: competing plan B for #1286 (Epic: Docs), gpt-6.3-astra (high), 2026-12-20. Reviewed in REVIEW.md; not built.

# SCUTOONS · Documentation and onboarding plan

**Epic [#1286](https://github.com/mandymozart/scutoons/issues/1286) · Astra 6.3 · 20 December 2026**  
Status — proposal for comparative review and owner selection. Read-only research against local `f935eaff4`.

**Recommendation** — Make `creator.scutoons.com/docs/` the permanent home of SCUTOONS learning material. Give people two ways in. A newcomer starts with what they want to accomplish. Someone already working opens help for the thing in front of them. Both arrive at the same documents.

**December minimum** — One public, phone-readable starting page, three tested journeys for invited creators, working links from the creator and deck, and a reliable way to publish corrections. Aim for a first usable release on **23 December**, with time for corrections before 31 December.

The most important discovery is that SCUTOONS already has much of the infrastructure. Its immediate problem is whether the instructions still match the product and whether newcomers can reach them.

## 1. Audiences and entry points

### 1.1 Start with invited creators

I recommend onboarding **writers, artists and the leads who invite them** first.

They can share one introduction, one sign-in procedure and one sample toon. They can succeed without preparing performance hardware, installing a development environment or publishing to readers. They also exercise the interfaces that bring new contributors into the project.

Sound designers and performers should receive a distinct entry point into the deck documentation in December. Their complete practical tutorials follow a successful rehearsal on the equipment they will actually use.

The original scope of #624 is creator and deck. The owner also explicitly deferred finishing the baseline until the first-release features were tested. December changes the urgency of entry points. I would preserve that distinction when choosing what to release.

Evidence — `agents/decisions/creator.md:7,212–213`, [#624](https://github.com/mandymozart/scutoons/issues/624), [#1286](https://github.com/mandymozart/scutoons/issues/1286).

### 1.2 The first fifteen minutes

Each journey has an observable outcome. Invitees receive the relevant link before their first login.

| Audience | First thing opened | First 15 minutes | Where next |
|---|---|---|---|
| Writer | `/docs/start/writer/` | Sign in, find the assigned toon, open the relevant story material and identify the correct chapter. Make one permitted draft edit on the practice material. | Kanon, screenplay, translation, review |
| Artist | `/docs/start/artist/` | Find a character through Search or the Library, inspect its existing appearances and identify where an assigned image belongs. | Character appearances, media, credits |
| Sound designer | `/docs/start/sound/` | Establish whether the deck editor is installed and paired. Open an existing practice rig and hear it at a safe level. | Connections, modules, mixer |
| Performer | `/docs/start/performer/` | Open a prepared rehearsal show, identify the active stage and practise stopping and resuming in isolation. | Scenes, cues, rehearsal, Flash |
| Lead | `/docs/start/lead/` | Check contributor access, locate a draft and identify what would be sent out. Leave it unpublished. | Review, history, publishing |
| Reader | Reader menu → Help | Open a chapter, change reading settings and find the carrier bag. | Account, codes, accessibility |
| Embassy member | Embassy navigation → Help | Locate an assigned organisation, inspect its latest contact and prepare a draft follow-up. | Contacts, leads, mail, Claude |
| Developer or plugin author | `/docs/api/` | Identify the supported integration surface and complete a read-only example. | Generated reference, examples, changes |
| Admin | Admin navigation → Help | Find an account and inspect its permissions without changing them. | Roles, catalog, operational procedures |
| Shop visitor or QR visitor | Help at the point of difficulty | Locate a product or understand the result of a scan and the next available action. | Account, redemption, support |

These are proposed learning outcomes. Each journey needs a real-path check before it is advertised as available.

The existing catalog already distinguishes all five creator roles and the creator, editor and deck environments (`creator/src/lib/docs/catalog.ts:3–7,42–57`). Preserve those identities.

### 1.3 One practice assignment

Give the December cohort a short assignment that the inviter can explain in one sentence.

> Find the character and chapter you have been assigned, open the material you need, and return to it after closing the workspace.

A lead prepares an approved practice toon or identifies safe existing draft material. The learning page describes the task. The content, access rights and actual assignment stay in SCUTOONS.

Use a separate practice account or permission-limited invitation. Never ask a newcomer to experiment with publishing, contacting real people or controlling a live stage.

The creator already asks new members about their crafts and opens the switcher with their workspaces. Reuse that sequence (`creator/src/lib/components/shell/crafts-question.svelte:10–16,33–48`, `creator/src/lib/components/shell/dashboard.svelte:21–30,103–110`).

### 1.4 What counts as a successful onboarding

Before expanding the catalog, observe five people with no prior knowledge of the current UI.

- At least four find their first task without the owner explaining the interface.
- At least four reach the role-specific outcome in fifteen minutes.
- All five can find help again after closing the original guide.
- Nobody unintentionally publishes, sends mail, changes permissions or affects a performance.
- Record the first point of confusion and the words each person searched for.

Use moderated observation initially. No analytics infrastructure or personal tracking is required.

## 2. Structural organisation

### 2.1 Organise by intent

The homepage should answer three questions, in this order.

1. **Where do I start?** Choose a role or an activity.
2. **How do I do this?** Search or browse tasks.
3. **What does this mean?** Look up a workspace, control, term or integration.

The existing phase index remains available under Tutorials. Someone joining as a writer should not have to understand the entire production sequence before finding their first task.

### 2.2 The document tree

```text
/docs/
    Start here
        Writer · Artist · Sound · Performer · Lead
        Reader · Embassy · Administration              later

    Guides
        Working in SCUTOONS
        Creator workspaces
        Library and media
        Story and characters
        Canvases and connections
        Deck editor
        Performing and rehearsing

    Tutorials
        Existing production phases
        Individual task pages
        Related tasks and alternative routes

    Reference
        Controls and shortcuts
        Spores, nodes and connections
        Devices and supported capabilities
        Glossary

    API
        Getting connected
        MCP
        Supported integrations
        Generated reference
        Changes

    What's changed
        Changes affecting existing instructions
```

| Type | Question answered | Authoring rule |
|---|---|---|
| Start | What should I open first? | A short ordered sequence of existing tasks, with prerequisites and an outcome |
| Guide | How does this part of SCUTOONS work? | Explain concepts, relationships and where to look |
| Tutorial | How do I achieve one result? | Three to six actions, one result, recovery and a next step |
| Reference | What exactly does this do? | Generate factual details from their authoritative source |
| Glossary | What does this word mean here? | One definition and translated names, linked wherever used |
| API | How can software interact with SCUTOONS? | Verified examples beside generated contracts |
| Changes | What changed for me? | Affected tasks, previous terminology and the build introducing the change |

The types form a graph. A guide links to its tasks. A task links to its prerequisites and the relevant reference entries. A start page selects a path through these documents.

### 2.3 Permanent URLs and identifiers

Keep existing tutorial URLs intact. A new hierarchy in the navigation does not require migrating existing public addresses.

| Example ID | Public address |
|---|---|
| `start.writer` | `/docs/start/writer/` |
| `guide.library` | `/docs/guide/library/` |
| `task.sign-in` | `/docs/sign-in/` |
| `task.open-rig` | `/docs/open-rig/` |
| `ref.spore.<id>` | `/docs/reference/spores/<id>/` |
| `term.kanon` | `/docs/glossary/#kanon` |
| `api.mcp.<tool>` | `/docs/api/mcp/reference/#<tool>` |

Rules for the resolver:

- Assign an immutable, language-neutral ID. Titles and navigation placement may change.
- Preserve the existing slug for every historical task. Never recycle a retired slug.
- Give important steps stable anchors such as `#find-character`. Step numbers may change.
- Generate links from IDs. Fail the build on duplicate IDs, missing anchors, ambiguous routes and broken destinations.
- Reserve the new section names before accepting new tutorial slugs.
- Keep `/docs/` and `/docs/<slug>/` in English. Add `/docs/de/` and `/docs/de/<slug>/` for German, with equivalent nested routes.
- Preserve old and printed addresses through static compatibility pages or tested server mappings with a rollback.

The current route prerenders folder indexes and rejects unwritten tasks (`creator/src/routes/docs/+layout.ts:1–5`, `creator/src/routes/docs/[slug]/+page.ts:6–14`). Public URL permanence is required by `agents/RULES.md:130`.

### 2.4 Reconcile #624 before adding material

**The catalog in this checkout differs from the brief.**

| Baseline | Phases | Cases | Written | Templates |
|---|---:|---:|---:|---:|
| Approved #624 | 11 | 64 | 36 | 28 |
| Local checkout | 10 | 56 | 32 | 24 |

The current five docs tests passed, including the explicit count assertions (`creator/test/docs.test.ts:19–48,101–107`). The historical baseline is documented in [#624's Markdown conversion](https://github.com/mandymozart/scutoons/issues/624#issuecomment-6985589116).

A comparison against `b28b3e97c` identifies the eight removed cases.

| Original cases | Proposed disposition |
|---|---|
| `install-app` | Retire the obsolete installation instructions. Link to current setup information if applicable. |
| `import-slices`, `slice-media`, `lettering`, `choices-events` | Preserve their historical public links. Explain the current Story workflow, linking to verified replacements when available. |
| `storyboard`, `generate-variants`, `handheld-camera` | Re-evaluate the underlying tasks against the native Story and camera tools. Discard obsolete interface instructions. |

Historical evidence — `b28b3e97c:creator/docs/tutorials/04-pages/01-import-slices.md:2,16`, `02-slice-media.md:2,12`, `03-lettering.md:2,12`, `05-choices-events.md:2,12`, and deletions in `04fa758e9`, `f0d94b955`, `d069aa11e`. The current Story address is described in `creator/src/lib/shell/address.ts:129–130`.

Keep a machine-readable disposition for all 64 approved cases. Distinguish **template**, **baseline**, **verified**, **superseded** and **retired**.

The public starting page and search should favour verified material. Hide empty templates from newcomer navigation. Existing baseline pages remain addressable, with their verification status visible in the document.

The current `written()` check establishes only that steps exist. `nextCase()` advances to the next written item across phase boundaries (`creator/src/lib/docs/catalog.ts:75–85`). Add a separate readiness check and role-aware next links.

### 2.5 A tutorial people can follow

Keep the compact tutorial format already established by #624. Add two things that help people finish independently — an expected result and recovery when the expected thing does not happen.

**Example — Find your assigned character**

*For artists · Creator · About three minutes*

**Before you begin**  
You need access to the assigned toon and the character's name.

**Steps**

1. Open the creator and choose Search from the menu.
2. Enter the character's name and choose the matching character.
3. Check that the opened character belongs to your assignment.

**You are done when**  
The correct character is open and you can identify its existing appearance.

**If you cannot find it**  
Check the spelling and your account with the person who invited you.

**Next**  
Inspect a character's appearances.

This is an illustrative draft. The production version must pass the assignment against the current build. Search and item opening are implemented in `creator/src/lib/shell/launch-sources.ts:35–37,109–121`. The former character list already redirects through the Library (`creator/src/routes/(app)/characters/+page.svelte:9–17`).

### 2.6 What to learn from the two references

| Reference | Adopt | Leave behind |
|---|---|---|
| OSCT | Guides, task walkthroughs and API as distinct reading modes. A common navigation source. Generated technical reference. A direct link in the editor. | Manually synchronising a second page list with the catalog. Fetching every document on first search. |
| Nadeos | Organising around the person's job, short concrete instructions, recognisable screen examples and explicit consequences before irreversible actions. | Image numbers tied to a separate screenshot package. A long document as the only navigation mechanism. |
| SCUTOONS #624 | Markdown per task, phase ordering, facts, steps, note and next guide. | Treating a completed Markdown template as evidence that its instructions are current. |

OSCT ships static documents with its reader. Its navigation and search come from `PAGES`, and its editor opens `/docs/` in a new tab. Plugin and MCP reference pages are generated from their underlying contracts.

Sources — [OSCT docs-site.md:3–25,41–65](https://github.com/mandymozart/osct/blob/main/docs/docs-site.md#L3-L65), [docs.js:2–44](https://github.com/mandymozart/osct/blob/main/client/public/docs/docs.js#L2-L44), [TopBar.svelte:75–76](https://github.com/mandymozart/osct/blob/main/editor/src/lib/TopBar.svelte#L75-L76), [plugin generator:8–19](https://github.com/mandymozart/osct/blob/main/editor/tools/docs-reference/plugin-api.mjs#L8-L19), [MCP generator:2–16](https://github.com/mandymozart/osct/blob/main/mcp/scripts/docs-reference.mjs#L2-L16).

One correction to the brief matters for editorial decisions. The current German Nadeos source uses **du** and separates representatives from managers. Its ordering instructions use numbered actions and screenshot references. The consistent Facts · Steps · Note · Next structure is already SCUTOONS' adaptation.

Sources — private `NadeosSalesRep/docs/Anleitung.de.md:3–12,33–37,62–67,107–113`, `creator/docs/tutorials/README.md:7–14`.

### 2.7 Vocabulary

Use the application's actual terminology throughout. Start the glossary with deck, stage, stage environment, workspace, view, toon, chapter, Kanon, carrier bag / Tragetasche, rig, spore, scene, show, draft, Publish and Flash.

Search should recognise previous names and common newcomer expressions. Display the current name in the result. Document addresses as identifiers and labels as readable names.

Follow `agents/RULES.md:39–40,126–127,130–135`. Keep glossary entries linked to the respective language and UI sources.

## 3. Architecture

### 3.1 Keep the existing public host

Build on the creator's current SvelteKit prerendering and static deployment.

```text
Author-written Markdown          Rust descriptors and help
Task relationships               MCP registrations and schemas
EN / DE locale maps              UI message keys
         │                                │
         └───────────┬────────────────────┘
                     ↓
           Typed catalog compiler
            validation and links
                     ↓
       ┌─────────────┼─────────────────┐
       ↓             ↓                 ↓
  Static pages   Search index    Versioned help manifest
  and print      per locale      and public Markdown
       ↑             ↑                 ↑
  Any browser    Creator search    Deck · MCP · other apps
```

The existing site already compiles Markdown with an eager Vite glob, parses grouped cases and prerenders individual pages (`creator/src/lib/docs/tutorials.ts:1–6`, `markdown.ts:34–81`, `creator/src/routes/docs/+layout.ts:1–5`).

Keep this host through the first release. A separate documentation domain would introduce another build and deployment surface before there is evidence that it is needed.

### 3.2 Fix two infrastructure problems first

**A. The phone gate currently surrounds the documentation.**

The root creator layout computes a width below 744 CSS px, hides its children and displays `DesktopNotice`. This includes the docs route at the layout level, even though the docs are outside the authenticated app group.

Evidence — `creator/src/routes/+layout.svelte:18–25,37–51`, `creator/src/lib/components/shell/desktop-notice.svelte:4–9`.

Scope the width restriction and editor-specific providers to the editing routes. Preserve the existing behaviour when an editing window is narrowed. Confirm that docs remain visible after hydration, including when a phone is rotated.

Also inspect the shared boot overlay. It is fixed near the top of the stacking order and its removal depends on a script (`shared/boot/boot.css:7–14`, `creator/src/app.html:317–331,411–412`). Ensure the public docs can be read with scripting disabled.

**B. A tutorial-only correction currently misses automatic deployment.**

The workflow excludes Markdown outside `src/`. The deployment watcher applies the equivalent rule.

Evidence — `.github/workflows/deploy.yml:17–25`, `deploy/targets.json:5–7,250–277`, `deploy/live.mjs:108–112`.

I ran the actual `watched()` function against the creator target.

| Changed file | Recognised as deployable |
|---|---|
| `creator/docs/tutorials/01-start/01-sign-in.md` | No |
| `creator/src/docs/tutorials/01-start/01-sign-in.md` | Yes |
| `agents/RULES.md` | No |

**Proposed fix** — Move the user-facing source once into `creator/src/docs/`, update the glob and tests, and preserve the generated URLs. This uses the existing imported-Markdown exception while keeping agent documents out of deployments.

### 3.3 Define who owns each fact

| Information | Authoritative source |
|---|---|
| Lessons, explanations, role journeys | Version-controlled Markdown in `creator/src/docs/` |
| Navigation, task relationships, previous URLs | Typed metadata beside the documents |
| Control names, translated labels, hover descriptions | Existing application message sources and control definitions |
| Spore types, available ports, addresses, validity | Rust core and its exported descriptors |
| MCP commands and parameters | Actual MCP registration and schemas |
| Real toons, characters, rigs, media, assignments | Production DB and API |
| Workshop exercises needing editable content | Authorised DB content, prepared through the creator |
| Development screenshots and automated exercises | Isolated test data |
| Agent rules, technical decisions, internal research | `agents/` and existing developer documentation |

This respects the single-source rule and the DB ownership rules (`agents/RULES.md:20–28,89–94,143–145`). A lesson travels with the software version it explains. It does not become a second catalog of SCUTOONS content.

Keep the tutorial source outside `agents/`. Never publish the agent decision log as user reference material.

### 3.4 Document model

Extend the existing TypeScript catalog. Preserve the existing parser while migrating documents incrementally.

```ts
interface Doc {
  id: string;
  kind: 'start' | 'guide' | 'task' | 'reference' | 'term' | 'change';
  slug: string;
  audience: string[];
  environment: string[];
  state: 'template' | 'baseline' | 'verified' | 'superseded' | 'retired';
  contexts: string[];
  prerequisites: string[];
  next: string[];
  text: Record<string, LocalisedDocument>;
  checked?: {
    revision: string;
    date: string;
    scenario: string;
  };
}
```

The final schema should reuse existing role and environment types. Keep phase order, frequency and partial availability from #624. Represent the existing numbered Markdown steps as structured steps with optional IDs, image references and expected results.

Example of a future authoring convention:

```md
---
id: task.find-character
slug: find-character
who: artist
where: creator
context: workspace.character
---

## Steps

1. Open {{ui:shell.search_menu}}.
2. Enter the assigned character's name.
3. Open the matching character.

## Result

The assigned character is open.
```

Control references resolve through the application catalog. An unresolved reference fails compilation.

The current parser is small and deliberately constrained (`creator/src/lib/docs/markdown.ts:6–16,34–58`). Extend its grammar with tests. Avoid introducing a general executable Markdown environment.

When a second consumer needs the compiler, move its pure TypeScript types and parsing logic into `shared/docs/`. Keep Svelte rendering in creator and Rust rendering in deck-kit. Maintain the dependency direction in `agents/RULES.md:138–140`.

### 3.5 Generated reference without duplicate rules

**Web controls.** Use existing message IDs and stable semantic control identifiers. Start with the controls used by the December journeys.

**Deck controls.** Reuse the name and description provided to `Help::new`. Extract static descriptions into typed Rust descriptors where a reference page needs them. Keep dynamic status and the current reason an action is unavailable in the running editor.

The native Info model already consists of a name and description (`deck/kit/src/editor/info.rs:31–52`). Current help construction includes contextual menu descriptions and live values (`deck/editor/src/main.rs:1639–1664`). Avoid extracting strings with a regular expression across the Rust source.

**Spores and nodes.** Export stable public descriptors from the shared registry. Its available candidates depend on context and loaded sources (`deck/spores/src/registry.rs:1–19,32–47,75–86`, `deck/protocol/src/spore_checks.rs:107–109`).

Generate descriptions of capabilities and conditions. Leave actual availability and connection validity to the core. Never enumerate a member's private content into public reference pages.

**MCP.** Generate the public tool reference by starting the registered member server with controlled role fixtures and listing its public tools. Preserve parameter schemas and visibility conditions. Exclude developer-only registrations and private data.

The member server assembles services according to role (`tools/mcp/src/member.ts:1–4,29–34,73–74`). The content service already registers Markdown resources (`tools/mcp/src/server.ts:300–309`).

### 3.6 Search

Implement search in two stages.

**December** — Local filtering of verified titles, summaries, roles, application names and common synonyms. Keep the complete set of published links available without JavaScript.

**After December** — Generate one compact search index per locale at build time. Include headings, tasks and individually addressable reference entries.

Rank results using:

1. Exact task or term.
2. Current workspace and application.
3. Matching title and synonyms.
4. Related instructions and descriptions.

A request for “put a picture on a character” should surface the artist's task before a technical media reference. A request for an address or exact module name should favour reference entries.

Use the same generated index in the website and creator launcher. Load it on demand. Set an initial compressed budget of 100 KB per locale and split technical references if necessary.

### 3.7 Languages

The existing docs layout is English-only (`creator/src/routes/docs/+layout.svelte:2–3`). The owner requires language-independent content (`agents/RULES.md:131`).

- Keep IDs, dependencies, screen identities and step structure shared.
- Maintain EN and DE as locale maps within the compiled document.
- Allow translators to work on separate files keyed to the same document and step IDs.
- Resolve translated UI labels from their real sources.
- Mark translations stale when the source step changes.
- Show a clear English fallback for an untranslated page.
- Link equivalent translations at the same step.
- Publish German terms as searchable synonyms even when the complete German tutorial is pending.

Recommend German **du**, subject to the owner's choice of voice.

### 3.8 Surviving interface changes

The accepted One Canvas direction and the canvas-instance work will change how tasks are performed. The plans themselves describe their status and intended changes (`agents/research/redesign/unification/ONE-CANVAS.md:1,7–12`, `MASTERS.md:1–10`).

Write instructions around stable user goals. Keep volatile details in references and tested steps.

Every verified guide records:

- The revision and application it was checked against.
- Its UI and feature dependencies.
- Its executable test or documented manual walk.
- The date and result of its last review.

A changed dependency puts the affected document back into review. A failed check removes its verified recommendation until corrected. Its permanent URL survives.

**Concrete example of existing drift**

`creator/docs/tutorials/01-start/01-sign-in.md:19–20` tells the reader to use Ctrl+K for Search. The application currently assigns Ctrl+K to the switcher and Alt+Space, Ctrl+O or `/` to Search (`creator/src/lib/shell/launcher.ts:137–156`, `creator/src/routes/(app)/+layout.svelte:283–293`).

A second example is the old manual Save workflow in `creator/docs/tutorials/11-publish/01-save-preview.md:11–14`. Compare the current autosave implementation in `creator/src/lib/editor/autosaver.ts:1–6` before writing or recommending a replacement.

### 3.9 Screenshots and checks

Use screenshots where identifying a place or gesture is difficult in words. Avoid capturing every control by default.

**Web**

- Use Playwright with the repository's isolated dev data and test user.
- Capture the real application at the relevant step.
- Stabilise the locale, theme, viewport and sample content.
- Exclude personal information, real mail, secret codes and production drafts.
- Provide accessible captions and textual alternatives.

The test-user script grants creator and admin roles, so add a limited creator fixture to catch access assumptions (`scripts/dev/test-user.mjs:11–13,28`).

**Deck**

Use deterministic native input fixtures and the existing screenshot path.

```sh
cd deck
cargo run -p deck-editor -- \
  --main-menu --frames 12 --theme night \
  --screenshot /tmp/scutoons-docs-menu.png
```

The existing flags and image-writing path are in `deck/editor/src/main.rs:6–12,237–238,300,420,443–446,4837,5345`.

Attach screenshots to stable step IDs. Record the build and capture recipe. Compare changed screenshots for human review. Keep explanations as selectable text.

**Build checks**

- Existing catalog structure and step tests.
- Permanent URL and anchor inventory.
- Typed and translated UI-reference resolution.
- Browser checks for actual accessible control names and successful actions.
- Generated-reference freshness.
- Cross-locale step consistency.
- Static output and deployment inclusion.
- No authenticated API dependency on public reading pages.
- A negative fixture proving that removal of a referenced label breaks the check.

A string existing somewhere in a translation file cannot prove that the correct control is reachable. The browser or native interaction must confirm it.

## 4. Integration into the apps

### 4.1 Creator

The primary entry points already exist.

| Existing surface | Current implementation | Proposed change |
|---|---|---|
| ☰ Docs ↗ | `creator/src/lib/components/shell/main-menu.svelte:110` | Open the appropriate starting or workspace page |
| ☰ Help | `main-menu.svelte:65,82–83,111` | Keep Guide and Shortcuts. Add contextual tasks when requested. |
| Search | `creator/src/lib/shell/launch-sources.ts:89–92` | Include verified task results |
| AI settings | `creator/src/lib/components/shell/settings-panel.svelte:83` | Link to the verified Claude setup task |
| Views → Info | `creator/src/lib/shell/panels.ts:41`, `components/shell/views-menu.svelte:52–70` | Resolve the current control or panel to its reference |
| First login | `creator/src/lib/components/shell/crafts-question.svelte:10–16` | Use selected crafts to order learning paths |
| Switcher | `creator/src/lib/components/shell/dashboard.svelte:21–30` | Allow typing a help query to continue into Search |

Do not add another permanent Help button, bar item, explanatory line or onboarding overlay. Preserve H14 and H16 (`agents/RULES.md:122–124`).

Keep the existing `/guide` style and writing material available. It currently serves material including writing rules and the UI kit (`creator/src/routes/(app)/guide/+page.svelte:1–10`). The public documentation should link to the relevant material without confusing the two purposes.

### 4.2 Contextual help

Introduce one small, typed context map.

| Context | Destination |
|---|---|
| `workspace.character` | Character guide |
| `view.library` | Library guide |
| `view.info` | Understanding the Info view |
| `action.search` | Finding an item |
| `action.publish` | Review and publishing |
| `deck.rig` | Opening and working with a rig |
| `spore.<id>` | Exact reference entry |

Resolution order:

```text
Control → view → workspace → application → Start here
```

Pass public identifiers only. Never put document contents, member addresses, private object names or session parameters in help URLs.

The web Info view reads `title`, `aria-label` or visible text and remembers what the pointer last encountered (`creator/src/lib/shell/info.svelte.ts:13–28`, `creator/src/lib/components/shell/info-panel.svelte:5–19`).

Extend that existing mechanism with an optional context ID. When the member has explicitly opened Info, display a discreet **Read more** link where a relevant page exists.

Support keyboard focus as well as pointer movement. Preserve the selected context while the user moves from the original control to the Info link.

The hover text itself remains short and useful.

### 4.3 Keyboard and first-run behaviour

Keep Ctrl+K / Cmd+K assigned to the switcher. Search continues to use its existing shortcuts. Support queries such as `help characters`, `docs publish`, `Hilfe` and `rig`.

A first-time member can enter through:

- The invitation link.
- The existing Docs menu action.
- Search.
- A quiet action in an otherwise empty workspace, only where H7 permits it.

Do not force a tour or open Info automatically. A returning professional sees the familiar workspace.

### 4.4 Deck editor

The deck editor already has a Docs item. Its existing implementation attempts to open the browser, then copies the URL to the clipboard or displays it when those options fail.

Evidence — `deck/editor/src/home.rs:5–9`, `main_menu.rs:19–34`, `resume.rs:272`, `tab_view.rs:798–801`.

**December** — Retain this mechanism and ensure its destination offers an unmistakable deck entry.

**Next** — Resolve the current workspace to a guide or task URL through the shared manifest. Include a short URL and optional QR in the explicitly opened help surface for users reading beside the deck.

**Later** — Bundle a small version-matched offline help set for pairing, rehearsal and recovery. Render selected structured steps through Rust and deck-kit's existing primitives. The native Info renderer is already reusable (`deck/kit/src/editor/info.rs:31–52`, `deck/editor/src/main.rs:4535`).

No embedded browser, JavaScript runtime or second implementation of deck behaviour. Opening documentation must never block audio, input or rendering.

### 4.5 Reader, embassy, admin, shop and QR

| Surface | Integration |
|---|---|
| Reader | Add Help to the existing main menu. Resolve reading, account and code questions according to context. |
| Embassy | Add Help to its existing navigation and command palette. Make contact and draft-mail tasks readily available on a phone. |
| Admin | Link from the existing shell navigation to permission-aware documentation after the relevant role checks. |
| Shop | Put product and account help beside existing customer navigation and recovery pages. |
| QR | Provide relevant help on unresolved or expired-code result pages. Preserve the immediate success path. |

Integration locations — `viewer/src/lib/components/header.svelte:3–8`, `viewer/src/lib/components/main-menu.svelte:30–49`, `embassy/src/routes/+layout.svelte:129–147`, `admin/src/routes/+layout.svelte:129–166`, `shop/src/routes/+page.ts:6–13`, `qr/README.md:3–15`.

Public learning material may describe how these applications work. Private procedures, customer information and operational details require the existing application authorisation.

### 4.6 The member's Claude

Expose the same verified documents through read-only MCP resources.

```text
scutoons://docs/index
scutoons://docs/en/task.sign-in
scutoons://docs/de/guide.library
scutoons://docs/en/ref.spore.<id>
```

Each response carries the document ID, locale, verification revision, canonical public URL and content.

Begin with public documents and a searchable index. Add a read-only search tool if resource discovery proves inconvenient in actual clients.

The member can ask Claude how to accomplish something and receive instructions with a link back to the exact guide. Publishing, sending and applying still follow the existing member-controlled workflow.

The MCP currently registers Markdown resources in `tools/mcp/src/server.ts:300–309`. Its member-specific composition lives in `tools/mcp/src/member.ts:29–34,73–74`. The PHP API distributes the MCP build (`server/src/Http/Controllers/McpController.php:13–24`). Preserve those responsibilities and G2 (`agents/RULES.md:105`).

## 5. Device design

### 5.1 Desktop

Use a reading layout with three potential regions.

```text
SCUTOONS   Docs                     Search       EN / DE    Open creator ↗
───────────────────────────────────────────────────────────────────────────
Start here          Characters / Artist                      On this page
Guides
Tutorials           Find your assigned character             Before starting
Reference                                                    Steps
API                 Short purpose and prerequisites          Result
                    1. …
                    2. …                                     Related
                    3. …

                    Previous                       Next task
```

- Main reading column around 65–75 characters wide.
- Persistent navigation when space permits.
- Optional right-hand contents only on long pages.
- Collapse secondary navigation before reducing the reading column.
- Let users open a guide in a separate tab and place it beside the creator.
- Provide an explicit copy-link action for a section or task.

Use existing kit components for controls and ordinary semantic HTML for reading content.

### 5.2 Phone and tablet

A phone is a first-class device for reading instructions beside a deck or desktop editor.

```text
SCUTOONS Docs                  Search   ☰
─────────────────────────────────────────
Artist / Characters

Find your assigned character

Before you begin
…

1   Open Search.
2   Enter the character's name.
3   Open the matching character.

You are done when
…

                         Next task →
```

- One reading column, compact header, navigation in a kit Sheet.
- Stable anchors and browser history.
- Touch-friendly controls, selectable text and zoomable screenshots.
- No action that depends entirely on hover.
- Keep the article readable below 744 CSS px.
- For desktop-only tasks, offer a copyable link or QR handoff instead of encouraging unsupported phone editing.
- Test at 320, 390, 743, 744 and 1280 CSS px, portrait and landscape, plus 200% zoom.

The creator's editing restriction remains intact. Embassy retains its phone layout as required by `agents/RULES.md:117`.

### 5.3 Visual language

Use the editor's visual vocabulary.

- Stage and transparent panel surfaces.
- Semantic text and control colours.
- Night and day schemes.
- Existing pills, icons, menus, list rows, inputs, chips and sheet components.
- Clear typography, restrained weight and spacing in rem.
- Hairline separation and visible keyboard focus.
- Colour reserved for meaningful statuses and the content itself.
- Reduced-motion behaviour and accessible heading order.

The tokens already originate from `kit/tokens.toml` through the generated editor CSS (`shared/tokens/editor.css:1–5`). Follow `agents/RULES.md:110–123`.

The current docs layout already uses several tool variables (`creator/src/routes/docs/+layout.svelte:22–37`). Consolidate its local presentation with the kit as it is touched. Prepare desktop and phone drafts using the actual tokens before implementing the larger redesign.

### 5.4 Native, offline and print

**Native** — A compact, explicitly opened help view with a title, short instructions, previous/next actions, and a way to continue on a phone. Keep performance controls unobstructed.

**Offline in December** — Readable printed guides and browser Save as PDF. Provide an offline workshop handout prepared from the verified pages.

**Offline later** — Allow a user to explicitly save a language-specific documentation set. Cache immutable assets with a revision manifest. Display the installed version and indicate when a newer guide exists. Exclude account pages and private data.

**Printed entry points** — Give every workshop or poster a durable public learning URL and a human-readable short address beside its QR code. Make the landing page useful without sign-in.

Keep documentation addresses separate from membership, verification and redemption codes. Existing `?c=`, `?code=`, `/verify.html` and locale-prefixed URLs must remain unchanged (`agents/RULES.md:130`, `qr/README.md:8–15`).

## 6. Implementation plan

The following are proposed tickets under #1286 after owner selection. No tickets have been filed.

Estimates assume a working development environment. S is about one hour, M two to three hours and L approximately half a day.

### 6.1 December minimum — 21–23 December

**Release gate — D1 through D8. Estimated 16–22 engineering and editorial hours.**

| Order | Ticket | Size | Scope and files | Done when |
|---|---|---|---|---|
| D1 | Reconcile the approved catalog | S | `creator/test/docs.test.ts`, historical Markdown, proposed disposition manifest | A test accounts for all 64 historical IDs, including the eight removed cases. No previous written URL is silently discarded. |
| D2 | Make public reading work on phones | M | `creator/src/routes/+layout.svelte`, `(app)/+layout.svelte`, `docs/+layout.svelte`, boot handling if necessary | Playwright opens the built docs at 390 and 743 px after hydration. The creator still shows its desktop notice. Reading works without JavaScript. |
| D3 | Make Markdown corrections deployable | S | Move `creator/docs/tutorials/` to `creator/src/docs/tutorials/`, update `tutorials.ts`, `docs.test.ts`, deployment coverage | `node --test deploy/test/changed.test.mjs` and the creator docs test pass. A tutorial-only edit is recognised by the creator watcher. |
| D4 | Add a verified start page | M | `creator/src/routes/docs/+page.svelte`, new `docs/start/[role]/` routes, `lib/docs/catalog.ts` | A signed-out visitor reaches writer, artist and lead introductions in one selection. Existing published links remain reachable. |
| D5 | Repair the common introduction | M | `01-start/01-sign-in.md`, new find-an-item task, `creator/test/docs.test.ts` | A limited test member completes login, craft selection, Search, opening an item and reopening it. Keyboard instructions match the running app. |
| D6 | Write the three first assignments | L | Role journey metadata and the selected Markdown tasks | Each journey has prerequisites, an observable result, recovery and a verified next step. A test account completes each without publishing. |
| D7 | Connect the existing entry points | S | `main-menu.svelte`, `launch-sources.ts`, relevant settings links, docs homepage | Menu Docs and Search reach the new page. The current deck Docs address also reaches its deck section. Ctrl+K still opens the switcher. |
| D8 | Check, print and pilot | M | Proposed `creator/test/docs-browser.ts`, print styles, generated route inventory | Build and browser checks pass. Two fresh users try the assignment. The lead opens the printed version and scans its QR on a phone. |

**Suggested sequence**

- **21 December** — D1–D3. Prepare the practice assignment and the verified controls.
- **22 December** — D4–D6. Walk the first three journeys against the current application.
- **23 December** — D7–D8. Release through the owner's normal deployment process.
- **24–31 December** — Observe the cohort, repair the first failures, verify the German entry page if approved and test deck onboarding.

For December, the deck landing section may explicitly describe prerequisites and point to a supervised introduction. Do not promise that an old performance tutorial is ready for independent live use.

### 6.2 First improvements after the minimum

| Order | Ticket | Size | Scope and files | Done when |
|---|---|---|---|---|
| D9 | Resolve UI labels in tutorials | M | `lib/docs/markdown.ts`, new `ui-references.ts`, creator message sources | A missing or renamed message fails a fixture and the real December tasks render their current labels. |
| D10 | Add English and German document structure | M | `src/docs/`, locale compiler, `routes/docs/de/` | Switching language preserves the task and anchor. A changed source marks its translation stale. |
| D11 | Translate the first journeys | L | Shared introduction and role-specific step text | A German-speaking tester completes one journey with the German application UI. |
| D12 | Context links from Info | M | `shell/info.svelte.ts`, `info-panel.svelte`, context resolver | Pointer and keyboard focus produce the correct link, which remains usable when clicked. No new hint appears in other panels. |
| D13 | Search the verified catalog | M | `shell/launch-sources.ts`, `shell/launcher.ts`, generated search index | Search finds tasks from ordinary language, former labels and exact names. Existing command shortcuts and item ranking still pass. |
| D14 | Verify sound and performance onboarding | L | `07-sound/`, `09-show/`, `10-live/`, native fixture instructions | A supervised rehearsal on the chosen build confirms the rig, stop and recovery procedures. |
| D15 | Restore historical task destinations | M | Compatibility manifest, static route generation, approved server mappings if needed | All four deleted written tutorials resolve to an accurate current explanation or successor. No obsolete action is recommended. |

D1 should protect the old addresses immediately through minimal compatibility pages. D15 provides the richer replacement journeys.

### 6.3 Build the shared reference

| Order | Ticket | Size | Scope and files | Done when |
|---|---|---|---|---|
| D16 | Extract reusable document contracts | M | Proposed `shared/docs/`, creator compiler and tests | Creator and a second consumer read the same manifest. A clean rebuild produces identical IDs and routes. |
| D17 | Introduce native help contexts | L | `deck/kit/src/editor/info.rs`, `deck/editor/src/main_menu.rs`, `home.rs`, `tab_view.rs` | The native editor opens the correct context or uses the existing copy/display fallback. A unit test covers missing context. |
| D18 | Export the first spore reference | L | `deck/spores/src/registry.rs`, Rust export tool, generated reference route | The first public family displays names and ports from the registry. A changed public descriptor breaks the freshness check. |
| D19 | Generate the MCP reference | M | `tools/mcp/src/member.ts`, proposed typed generator, API routes | Fixture server registrations agree with the resulting reference. Restricted tools are excluded from public output. |
| D20 | Serve docs to Claude | M | `tools/mcp/src/resources.ts`, `server.ts`, MCP tests | A test MCP client lists and reads a verified guide with its locale, revision and canonical link. |
| D21 | Automate web screenshots | M | Creator Playwright walks, capture metadata and image checks | Replaying a seeded assignment produces the expected images without private data. |
| D22 | Automate deck screenshots | M | `deck/editor` fixture invocations, documentation capture manifest | Night and day screenshots are regenerated from a fixed native fixture and reviewed against the guide. |
| D23 | Track guide dependencies and changes | M | Compiler, freshness checks, generated changes page | A renamed control identifies the affected tutorial and prevents stale verified instructions from passing. |

Expand generated reference families one at a time when real tutorials need them.

### 6.4 Extend to the other applications

| Order | Ticket | Size | Scope and files | Done when |
|---|---|---|---|---|
| D24 | Reader introduction | M | `viewer/src/lib/components/main-menu.svelte`, reader guide | A phone user finds reading settings and returns to the same chapter. |
| D25 | Embassy introduction | M | `embassy/src/routes/+layout.svelte`, palette and guide | A member finds an organisation and prepares a draft without sending anything. |
| D26 | Admin permission guide | M | `admin/src/routes/+layout.svelte`, permission-aware guide | An authorised user completes a read-only role check. A regular visitor cannot access internal procedures. |
| D27 | Shop and scan help | M | `shop/src/routes/`, `qr/templates/`, public recovery guides | Existing success, unknown, expired and unavailable scan cases retain their URL and status behaviour. |
| D28 | Workshop offline set | L | Generated help manifest, print styles and explicit offline download | The selected guides remain readable in airplane mode, with their revision and language visible. |

### 6.5 Acceptance commands

Reuse the existing checks. Add the documentation-specific commands as part of the corresponding tickets.

Existing checks:

```sh
node --experimental-transform-types --no-warnings \
  --test creator/test/docs.test.ts

node --test deploy/test/changed.test.mjs

npm run check -w creator
npm run build -w creator
npm run check:tools-css
npm run check:core-only
npm run check
```

Proposed checks:

```sh
npm run docs:check
npm run docs:links
npm run docs:browser
npm run docs:reference -- --check
npm run docs:capture -- --check
```

The browser check must open the built static result as well as the development route. An in-memory parser test cannot establish that the deployed page is visible.

For native work, use the repository's FIFO heavy-check lock and memory guard. Run the relevant Rust tests, screenshot walks and `npm run deck:ci` before integration. Keep the existing core-only and dependency protections intact (`agents/RULES.md:25–28,39,95–100`, `agents/HANDOVER.md:29`).

Run the touched applications' builds, MCP tests and server checks where applicable. Existing creator commands are defined in `creator/package.json:9–13`, root checks in `package.json:52,64,71–72`, and MCP checks in `tools/mcp/package.json:12–13`.

### 6.6 What to cut first

If the schedule contracts, cut in this order:

1. Automated screenshots and decorative illustrations.
2. Full-text search, generated reference and change history.
3. Individually contextualised menu destinations.
4. Complete German translation beyond the invitation and first assignment.
5. The third role journey, retaining the shared introduction and one practical writer and artist assignment.

Protect the public phone-readable page, accurate sign-in instructions, real task verification, permanent links and the deployment fix.

### 6.7 Owner decisions

| Decision | Options | Recommendation |
|---|---|---|
| December cohort | All audiences, creator and deck users, or invited creative contributors | Writers, artists and inviting leads first. Give deck users a supervised entry point. |
| #624 deferral | Wait for complete feature finalisation or approve an early verified subset | Approve the December subset and keep the remaining catalog under the existing deferral. |
| Public home | Existing creator address, reader address or new docs host | Preserve `creator.scutoons.com/docs/` as canonical. |
| Practice material | Existing approved draft, dedicated practice toon or no editable exercise | Dedicated practice material with a named lead and limited permissions. |
| German voice and timing | Du or Sie, immediate bilingual release or staged translation | Du. Translate the invitation and first journey first if the December group needs German. |
| Old instructions | Remove, retain unchanged or explain the replacement | Preserve addresses and explain current replacements. |
| Native offline support | Browser only, small bundled set or entire offline manual | Browser and copy fallback now. Small bundled rehearsal and recovery set later. |
| Wider application audience | Public documentation for everything or separated public and restricted material | Public learning material with restricted operational instructions behind existing authorisation. |

After selection, file the approved implementation units as native sub-issues of #1286, reconcile the remaining tutorial work with #624, and avoid duplicate ownership. The board tracks the epic under `agents/RULES.md:82`.

## Risks

| Risk | Severity | Mitigation |
|---|---|---|
| Public documentation disappears on a phone after hydration | Critical | D2 before distributing links |
| Corrections remain in Git without reaching the public site | Critical | D3 and deployment-path regression test |
| A newcomer follows an obsolete instruction | High | Verified journeys, actual browser walks, dependency checks |
| A historical link becomes a dead end | High | Inventory and permanent compatibility destinations |
| A performer relies on untested recovery instructions | High | Supervised rehearsal and revision-matched procedures |
| Screenshots reveal real accounts or private material | High | Isolated fixtures, limited accounts and review before publication |
| UI redesign makes the complete manual obsolete | High | Short tasks, stable concepts and generated reference |
| Maintaining three representations of the same guide becomes expensive | Medium | One source with generated static, native and MCP outputs |
| A large catalog overwhelms newcomers | Medium | Role journeys first and verified tasks ahead of the complete index |
| Existing documentation expands into a second product | Medium | Keep December within the current host, parser and navigation |

The greatest long-term risk is spending weeks documenting controls that will move during unification. The best protection is to verify a small number of complete tasks and let those tasks determine which reference material is worth generating.

## What I did not verify

- I did not run the public production site or a hydrated browser session. The phone-width problem is evidenced by the root layout and requires the device test described in D2.
- I ran all five existing creator documentation tests successfully and exercised the actual deployment watcher. I did not run a full creator build, native build, screenshot capture or deck rehearsal.
- I did not verify which historical tutorial URLs have already been distributed publicly. The plan conservatively preserves all previously written destinations.
- I examined the owner-named OSCT and Nadeos sources through the GitHub connector after direct `gh` network approval failed. I did not run those applications.
- I did not establish the availability of safe practice content, the actual December invitees' language preferences or their performance hardware.
- The implementation estimates are planning estimates, with no measured build or editorial throughput.
- No repository files, commits or GitHub issues were created or modified.

**Planning handoff** — `scutoons` · `mandymozart/scutoons#1286` · session `01a293fa` · round 1. Researched cross-application onboarding, compared OSCT and Nadeos, reconciled #624, checked the deployment filters and proposed the December release sequence.

The usage reporter's dry run confirmed the ticket, session and Astra 6.3 model. The live report remains outstanding because network access failed and automatic approval rejected the escalated attempts. No live receipt was obtained. OpenAI Codex account allowance and reset remain **Unknown** at handoff, 20 December 2026, approximately 15:07 UTC.