# Atlas — designs, concepts, architectures and prototypes, and what became of each

The front door to what SCUTOONS has drawn, researched and tried. One file per proposal or variant, in a folder per
area: `atlas/<area>/<id>.md`. A record points at its evidence; it does not repeat it. Open work is not here: that is
GitHub issues and the board.

Areas so far: [creator](creator/) · [deck](deck/) · [xr](xr/) · [platform](platform/) · [reader](reader/) ·
[items](items/) · [characters](characters/) · [story](story/) · [map](map/).

Use the [shared Agents Atlas workflow](../.agents/skills/atlas/SKILL.md) with SCUTOONS rule K3.
Keep documents, pictures and HTML drafts in `agents/research/` and decision evidence in `agents/decisions/`.
Link every HTML draft under Material. For a draft without a screenshot, render at 1440 x 900 and save a
960-pixel-wide preview in `atlas/previews/<id>.jpg`. Commit the record, material and regenerated page
with the decision or implementation. Name the record in the issue's **Docs:** line.

## A record

```
---
id: creator.nav.d            # never changes, also when the title or a source file moves; the file is <id>.md
title: "Creator navigation, draft D"
kind: visual design          # visual design | concept | architecture | prototype | research | reference
area: creator                # the first part of the id
decision: superseded         # see below
built: not established       # see below
as_of: 2026-10-20            # the date of the evidence read
rank:                        # the owner's order among records, 1 = first; empty = not ranked
preview: agents/research/creator-nav/d-dash-1440.png   # the picture on the record's card, a path from the repository's root
work: "#92"                  # issues
next: creator.workspace-host # the record that replaced it
---

# Title

One or two sentences.

- Decision: where the owner's words are
- Built: the evidence
- Source: the document
- Material: drafts, pictures, the code of a prototype
- Pictures: links to more pictures; the page shows them under Details
- Now: where today's state is described, once integrated
```

`id`, `title`, `kind`, `area`, `decision`, `built` and `as_of` are always there; the rest only when it applies.

`rank` orders designs for people who browse them. It is not the order of work: that is the board's Backlog (RULES C2, C6).

## The two states

**decision** – what was decided about it. Only the owner chooses, parks or rejects; the session records it.

| State | Means |
|---|---|
| unreviewed | found, its decision not checked yet |
| candidate | a proposal waiting for the owner |
| chosen | the owner took this variant or direction |
| parked | put off on purpose |
| rejected | declined by the owner, in so many words – never inferred because another variant won |
| superseded | replaced by a newer design; `next` names it |

**built** – what exists. Any session may record it, with evidence.

| State | Means |
|---|---|
| not established | nobody has checked |
| not built | a proposal only |
| prototype | a mock-up, experiment or harness exists, not the product |
| partial | named parts are in the product |
| integrated | the defined scope is in the product on `main` |
| removed | was built, is gone |

A closed issue, a screenshot or a passing experiment is not proof of `integrated`.

## The page and the check

[index.html](index.html) shows every record as a card: its picture, its states, a button for each HTML draft it links
(the draft opens as a page) and the details. Filters for area, kind, decision and built, a search, three orders, and
two ticks: only records with a picture, only records that open as a page. It is written from the records and
committed: open it from a checkout, no server needed.

The public page is https://mandymozart.github.io/scutoons/. There the site serves `agents/research/`,
`atlas/previews/`, `deck/kit/assets/`, `deck/outlet/assets/` and `shared/tokens/` itself, so a draft runs and a picture shows; a document
(`.md`) and a folder lead to the repository.

The areas stand at the left, the cards come in pages (12, 24, 48, 96 or all at once), and an opened card takes the
full width. A schema drawn in a record's source document (a plain fenced block with lines or arrows) is read at build
time: the first one is the card's picture when the record has no `preview`, and all of them show under Details.

A record's picture is its `preview`. For an HTML draft without a screenshot, a rendering of the draft lies in
`atlas/previews/<id>.jpg` (headless browser, 1440 × 900, scaled to 960 wide). A record without a picture shows its kind.

`rank` is set by hand in the record's file; the page only reads it.

```
npm run atlas          write index.html again after a record changed
npm run check:atlas    the records keep their form, every link leads somewhere, the page is current
```

A record's sentences and bullet lines are Markdown; the page renders them with `marked` (bold, emphasis, code, links).
That is the generator's one package: a fresh checkout runs `npm ci --prefix scripts` once (`Cannot find package
'marked'` means it is missing).

The page is public: on a push to `main` that changes a record, `.github/workflows/atlas.yml` writes it again for GitHub
Pages (`scripts/atlas.ts --site`), with every link leading to the file in the repository. Every record is public, as the
repository is.

`check:atlas` is part of `npm run check`. It fails on a missing field, a state that is not in the tables above, an id
that does not match its file and folder, a `next` that names no record, a link that leads nowhere and a stale page.

## Finding a record

```
git grep -l -i 'typeahead' -- atlas/
git grep -l '^decision: candidate' -- atlas/
git grep -l '^built: prototype' -- atlas/deck/
git grep -h '^rank: [0-9]' -- atlas/ | sort
```

## State of this catalogue

Started 2026-12-20 (#1285). 141 records: every area's top-level research documents, the redesign laps, the draft
folders and the prototypes, read from each source's first line, the decision files and the issues' state on that
day. `as_of` is the date of the evidence, often the source's own status date: an old `as_of` means the state was not
checked since.

On 2026-12-21 the owner delegated one review to Astra (GPT-6.3): every record got a `rank` (1–141) and every
`unreviewed` and `not established` state was settled from the decision files, the issues and the code. A state set in
that review says so in the record's Decision line; it is Astra's judgement, not the owner's words.

Without a record: the papers below `redesign/lap2/` and `lap3/` that only carry a lap's notes, reviews and lane logs,
and the tools that are not prototypes (`tools/mcp`, `tools/figma-bridge`, `tools/vinyl3d`, `tools/clock-measure`,
`tools/storyboard-render`, `scripts/install-mockups`).

Not records, all in `agents/research/`: `LIVE-NIGHT-2026-10-29.md` is the morning report of a night run (#182), not a
design; its experiments are `deck.lab`. `FOLLOW-UP-2026-10-12.md`, `OWNER-QUESTIONS-2026-12-08.md`,
`NEXT-ORDER-DRAFT.md` and `NEXT-ORDER-NOTES.md` are planning notes. `redesign/unification/LINES.md` is an order of work. `GRANTS.md` points to the grants desk, which
lives outside the repository.
