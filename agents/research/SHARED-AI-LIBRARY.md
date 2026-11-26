Status 2026-11-26: concept, round 1 (#924) – handed to Codex for lap 1 on the owner's word the same day: the server and MCP part only (#925–#928), with the recommendations of questions 2, 7, 8 assumed (the owner to confirm); question 3 answered; the UI rounds wait for the answers and designs; nothing built yet. §8 holds the questions. Run by the feature plan and integration cycle (`.agents/skills/feature-plan-and-integration/SKILL.md`): this is its plan phase.

# The shared AI library – skills, prompts, spore generators, models and decisions as versioned Library things

Owner 2026-11-25 (#924): a concept for *"skills, prompts and workflows"* for the Spores view and the generators – how to refine,
file and manage them – with stored decisions in the Library across decks and users, versioning (*"the documents come into play"*),
custom trained models handled the same way, collaboration at the core (*"all resources are shared"*; nothing one member makes is
hidden from another, only roles and permissions limit), and a skill format *"usable by any LLM"*.
An unfinished line, *"also how we can handle."*, is question 1.

**In one sentence:** a skill, a prompt, a spore generator, a model and a decision are each a document of its own kind – listed in the
Library, versioned like every document, pinned by number where they are used, shared by everyone – and a driver hands them to
whatever tool runs the spore.

## 1. What exists (read 2026-11-25/26; file:line in the issue's first comment)

| Thing | Today | Where |
|---|---|---|
| Documents | `entity_versions`: every changed save a new `draft` row with a note (≤ 255), one row per key `published`, restore / revert as new drafts | server `Content/EntityStore.php` |
| A version number that can be pinned | only `show:<id>` and `scene:<id>` (`content.version`, stamped by the server; a show's seat pins `{id, version}`) | `EntityStore::saveStamped`, `Shows.php` |
| The purge of old versions | keeps published rows, the newest per key and rows a review names – **not** a pinned stamp | `Admin/VersionPurge.php` |
| Roles | member · admin · creator · developer · live; creator and admin hold every content verb – no separate edit / publish right, no "retire" | `Roles/Roles.php` |
| Review | per toon and member (`needs_review` may save and submit, not publish); platform-wide kinds publish directly | `Content/Reviews.php` |
| Reads | no per-member or per-toon hiding among creators; creator-only kinds stay out of the reader's snapshot | `EntityKey::CREATOR_ONLY_KINDS` |
| The extended Library | things + files with `uses` / `usedBy` edges read from addresses (`kind:id`) in the documents | `Library/UniverseIndex.php` |
| A spore generator (the workflow) | decided as a document, found and versioned in the Library, picked by a slot (2026-11-21, 11-24); the creator's canvas is a stub, the real one comes with #764 | AI-HOOKS.md §0 |
| A skills spore | thought aloud 2026-11-22: a `skills.md` text as a Library document woven into a prompt port | AI-HOOKS.md §0 |
| Provider adapters ("generators" in code) | PHP classes, hardcoded list: luma-image, runway, gemini-image; models and prices in code; keys in server settings | `Storyboard/Generators/` |
| A run's record | `storyboard_generations`: generator, model, prompt, seed, params, parents, inputs, cost, mark / approved / `dataset` – tied to a shot; no version of anything it used | migration 2026-10-20 |
| Prompts and instructions | code and files: `shared/content/src/storyboard/luma.ts`, `workflows/**/*.md`, `tools/mcp/src/prompts.ts` + `resources.ts` – versioned by git only | – |
| Files | the asset registry with version rows and sha-256; upload limit 200 MiB, no chunked upload; only compiled modules are hash-named | ASSETS.md |
| A model | nothing – only provider model ids inside the adapters | – |

So the handover's two assumptions: **documents can carry every kind** (yes – a new kind is a line in `EntityKey` plus its validator),
**roles can express edit / publish / retire** (no – one role holds everything; see §5).

## 2. Five kinds, one mechanism

Each is an id-keyed, platform-wide, creator-only document (`<kind>:<id>`), as `character:<id>` and `scene:<id>` are.

| Kind | Its document holds | Files |
|---|---|---|
| `skill` | instructions for a tool or a person, in the open skill format (§6): name, description, the markdown text | reference pictures and texts as Library files it uses |
| `prompt` | what is sent to one tool: a text with named slots (the shot's action, a look's Kanon, a mood) filled where it is used | – |
| `generator` | the weave: spores, cables, the output spore, each spore's driver, and what it pins | its runs' takes (work storage) |
| `model` | the model card: what it is (LoRA, checkpoint, voice, 3D), its base family, trigger words, how it was trained and on what, sample runs, licence and rights, where the weights are and their hash | the weights – see §7 |
| `decision` | what was decided, why, what it replaces, and the addresses it is about | – |

- **A skill and a prompt differ in who reads them.** A skill tells *how to work* (style rules, how to draw a character, an agent's
  task instruction) and outlives one tool. A prompt is *one request* with slots. A skill is woven into a prompt port; a prompt is
  what leaves through it. Today's `lumaPrompt` and "Build from the shot" are the first prompt; `workflows/*.md` are the first skills.
- **The Kanon stays what it is** (a subject's canon). A skills spore may read a Kanon text; a skill never copies it.
- **"Generator" has two meanings today.** Proposed: the spore generator keeps the name (it is the Library's type); the provider
  adapters are **drivers**, the taxonomy's word for what runs a spore (question 4).
- **A decision is not the version note.** The note says what a save changed. A decision is a thing people look up: "Cat Pope's fur is
  never grey – replaces the 2026-10 look rule; about `character:catpope`, `skill:catpope-look`". What the owner means by stored
  decisions is question 2.

## 3. Versions and pins

1. **The stamped number for all five kinds** – the mechanism of shows and scenes (`saveStamped`): a number that goes up when the
   content changes. No second versioning.
2. **A use pins `{address, version}`** – a spore's skill, a generator's prompt, a slot's generator, a driver's model – as a show's seat
   pins its scene. Default: the published version at the moment of weaving; "follow the published one" is a tick on the pin.
   A newer published version shows as a quiet mark on the spore; taking it is one press, never silent.
3. **Publish means "the one others get by default".** Drafts are visible to everyone (collaboration), just not picked by default.
4. **The purge keeps what is pinned.** Gap: today it would delete a pinned older draft. Either a pin may only name a version that
   was published once, or the purge reads the pins. Recommended: both – pins name published versions, the purge keeps them.
5. **A run records what it used:** the generator, every skill, prompt and model with their versions, beside the prompt as sent, the
   seed and the params it has today. That is the reproducibility, and it is the refinement loop's memory (§4).
6. **Retired, never deleted:** a document a run or a pin names gets `retired` (greyed in the picker, with its successor); the
   tombstone `removed` stays for what nothing ever used.

## 4. Refining a skill

- **The evidence is the runs.** Runs stay on the generator's canvas (decided 2026-11-22) and carry mark, approved and `dataset`.
  A skill's page lists its runs per version: what it produced, what was accepted.
- **Try before publishing:** a draft version can be run on a generator's kept inputs beside the published one – two takes side by
  side. Paid runs pass the budget gate as today.
- **Copy, with its origin:** "Copy as new" makes a new document with `from: skill:<id>@<version>`, shown on both.
- **Propose a change:** a member under `needs_review` saves a draft and submits it; today reviews exist per toon only (gap, §5).
- **The decision travels with it:** publishing a version may link a decision; the page shows the chain of versions and decisions.

## 5. Shared by everyone – roles only limit what one may do

- All five kinds are platform-wide: one skill serves every toon, show and deck. Scope is a tag and "used in", never a wall.
- Nothing is hidden among members with a content role – as today. Readers never see these kinds.
- **Edit · publish · retire are not separate rights today.** Options: (a) keep it – every creator edits and publishes, as with moods
  and colourations (owner 2026-10-18: "made and published by every creator without review"); (b) widen the review rule from
  per-toon to per-kind, so a member can be set to "submits skills, a reviewer publishes"; (c) new rights. Recommended: (a) now,
  (b) when the first outside collaborator arrives – it reuses the review that exists. (Question 5.)
- **Across decks:** a deck receives what its show pins when it is flashed. Whether a deck runs LLM spores live, or skills are a
  creator-side matter only, is question 6 – it decides whether the core must read these kinds (RULES A1, A6).

## 6. One skill, any LLM – the open format

- A skill's document maps 1:1 onto the Agent Skills standard (agentskills.io): a folder with `SKILL.md` (frontmatter + markdown)
  and optional files. Only six frontmatter fields travel: `name`, `description`, `license`, `compatibility`, `metadata`,
  `allowed-tools`. The standard has no version field.
- **Ours go into `metadata`:** the address, the version, the output kinds it suits. The body stays plain markdown – no tool's own
  extensions.
- **Import / export is the folder** (a zip): a skill made elsewhere drops into the Library; ours leaves as a valid folder.
- **Every LLM and API gets a driver** (owner 2026-11-26), as the image and video tools have. **A driver renders a skill for its tool:** a text LLM gets name + description first and the text when used; an image or video tool gets
  it compiled into the prompt it sends; the "by hand" driver shows it as the instruction to follow (the manual node of 2026-11-20).
- **The member's own AI reads them through the MCP** (RULES G2): skills as MCP resources and prompts, served from the Library in place
  of the code in `tools/mcp/src/prompts.ts`. The MCP is an open protocol, so "any LLM" needs no second door – but the 2026-10-09
  decision offers the MCP for Claude only (question 3).
- **Limits to respect:** a description under 1,536 characters, a text under about 500 lines.

## 7. Custom trained models

- A `model` document is the card; a version is one training result. It names its **base family** so a driver can refuse a
  mismatch by name before a paid run, and its **trigger words** so a prompt can fill them.
- **The training set is a snapshot of addresses:** the generations flagged `dataset` (the flag exists) and the Library files, each
  with its version – so "which pictures taught this" is answerable.
- **Rights are noted, not blocking** (RULES G3): likeness, licensed art, the base model's licence – lines on the card.
- **The weights:** files of several GB do not fit the registry today (200 MiB, no chunked upload). Round 1: the card records where
  they are (the provider's id, a RunPod volume, a repository) and their sha-256; the registry takes them only if a later round
  needs it (gap).
- Retired, never deleted, since old runs name them.

## 8. Questions for the owner (each with a recommendation)

1. **"also how we can handle." – handle what?** The line was cut off.
2. **Stored decisions – whose, about what?** Creative decisions about the content (a look, a style, what a character never does),
   or also how a skill should be used? → Recommended: a `decision` kind as in §2, about content and skills alike.
3. **Answered 2026-11-26: LLMs and APIs get drivers** (owner: *"llm and apis get adapters to (or drivers) not sure what we called it"*) – the word is driver (2026-11-21: what runs a spore); a driver's code toward one API is its adapter. So "any LLM" is a driver per LLM or API beside the image and video ones, not only the member's AI through the MCP. And the old limit goes (owner, the same day: *"our original plan original intended a less deep integration so forget about that old rul e"*): the 2026-10-09 "Claude Code / Desktop only" no longer binds this work. And "no in-app AI" is dropped (owner: *"no in app ai is dropped. we got the perfect place now for them"*): the spores are AI's place in the app – RULES G2 rewritten the same day.
4. **Names:** spore generator = "generator", provider adapter = "driver"? → Yes.
5. **Answered 2026-11-26: every creator can publish skills** (owner: *"eveyr creator can publish skills"*) – §5 (a), no review step, no new right. Asked as: who publishes a skill?
6. **Answered 2026-11-26: no LLM runs in a show at this point, but it is very likely – so it is prepared on the deck side** (owner: *"decks, at this point no llms will run in shows, but it is very likely. so at least prepare it there. the spores are anyhow always rendered via the deck ...we use them widget there is no duplicate logic for the spores"*). So: the kinds' documents are readable by the core (their types generated for Rust from the one schema, RULES A6), a skill or a prompt can sit on a spore in the deck's canvas, and nothing about them lives only in PHP or TS; no LLM driver runs on a deck yet. Asked as: do decks run LLM or agent spores live in a show?
7. **A skill's language:** one text, or per language like the Kanon? → One text (it is read by a tool, not a reader); a `language` line in its metadata.
8. **Prompt as its own kind**, or a small skill? → Its own kind: it has slots and one target, a skill has neither.
9. **The first real case** to build the designs on? → Cat Pope's sheet → 3D (AI-HOOKS's example) with a look skill, and the storyboard's Luma prompt moved in.

## 9. Gaps to bridge (technical – each becomes a ticket once the plan is approved)

| Gap | Bridge proposed |
|---|---|
| Only shows and scenes carry a pinnable number | `saveStamped` for the five kinds |
| The purge deletes pinned drafts | pins name published versions; the purge keeps published-once rows |
| A run records no versions and belongs to a shot | a `uses` column; the run belongs to any document (AI-HOOKS §3) |
| Prompts and instructions live in code and files | moved into documents by a migration (RULES E2); the code copies leave |
| Drivers and their models are PHP constants | stays code for now; a model document names the driver that loads it |
| Reviews are per toon | the rule widened per kind – only if question 5 asks for it |
| Weights larger than the registry takes | external location + hash on the card |
| The canvas that weaves all this | #764 (the deck's canvas in the creator) – this concept's UI waits for it or starts with pages and pickers |
| "Used in" reads addresses without versions | the index reads `address@version` |
| Who says a generator's weave is valid (an output that fits its slot, a pin that exists) | the core, once, on save through `/validate` (RULES A6) – no PHP or TS check of its own; a skill's and a prompt's form is a schema shared by the contract mechanisms |

## 10. Rounds (a proposal for the tickets – none filed yet)

1. **Server:** the five kinds, stamps, pins, the purge guard, runs' `uses`.
2. **The Library:** five types, a page per kind (text, versions, runs, used in), the picker at a spore's port.
3. **The open format:** import / export of a skill folder; the MCP serving skills and prompts; the code prompts moved in.
4. **On the canvas** (with #764): the skills spore, pins on spores, "newer version", try a draft beside the published one.
5. **Models:** the card, the training-set snapshot, the driver check.

Designs before any build (the Library with the new types, a skill's page, a pin on a spore) – after the owner's answers.
