---
name: atlas
description: Store a design, concept, architecture, research report or prototype in the SCUTOONS Atlas, or update what became of one. Use when planning, drafting or researching produces something that should be found later, when the owner chooses, parks or rejects a proposal, and when a build finishes or removes a design.
---

# Atlas

The Atlas is the register of what SCUTOONS has drawn, researched and tried, and what became of each. It lives in
`atlas/` on `main` and is public at https://mandymozart.github.io/scutoons/. The form and the states are defined in
[README.md](README.md); this card says when and how to write a record.

## When a record is due

- A planning or design session produces a proposal, a draft, a variant, an architecture or a research report.
- A prototype, experiment or harness is built, also one that stays on a branch.
- The owner chooses, parks or rejects something.
- A build puts a design into the product, a part of it, or takes it out again.

One record per proposal or variant. Two drafts of the same screen are two records when the owner picks between them.
Open work is not a record: it stays in GitHub issues.

## Before you write

1. Look for an existing record: `git grep -l -i '<word>' -- atlas/`. Update it; do not add a second one.
2. If `atlas/` is missing in your checkout, your branch is behind: `git fetch origin` and merge or rebase `origin/main`.

## Write the record

1. Put the material where it belongs first: documents, HTML drafts and pictures in `agents/research/`, a prototype's
   code beside the system it exercises. The record only points at them.
2. Create `atlas/<area>/<id>.md`. The id is `<area>.<thing>[.<variant>]`, lower case, and never changes. Areas so far
   are the folders in `atlas/`.
3. Fill the front matter as in [README.md](README.md): `id`, `title`, `kind`, `area`, `decision`, `built`, `as_of`,
   and `work`, `next`, `preview` where they apply. Leave `rank` empty: only the owner sets it.
4. Below it: the title, one or two sentences, then the lines `Decision`, `Built`, `Source`, `Material`, `Pictures`,
   `Now`, each with links relative to the record.

## The states

- `decision` is the owner's. A new proposal is `candidate`. Write `chosen`, `parked` or `rejected` only with the
  owner's words and where they are recorded (`agents/decisions/`). Never infer `rejected` because another variant won.
  Material you find without a known decision is `unreviewed`.
- `built` is a fact you can record yourself, with evidence: a commit, a merged issue, a path. A closed issue or a
  screenshot alone does not make it `integrated`. If you did not check, write `not established`.
- `as_of` is the date of the evidence you read.
- A replaced design becomes `superseded` and names its successor in `next`.

## Make it visible

- Link every HTML draft in `Material`: the page gives it an Open button and the public site runs it.
- Set `preview` to a picture of the design, a path from the repository's root. A draft without a screenshot gets one
  in `atlas/previews/<id>.jpg`: a 1440 × 900 rendering scaled to 960 wide.
- Link further screenshots in a `Pictures` line.
- A schema drawn in the source document as a plain fenced block shows by itself.

## Finish

1. `npm run atlas` writes `atlas/index.html` again. In a fresh checkout run `npm ci --prefix scripts` once before it.
2. `npm run check:atlas` must pass: the form, every link, the page.
3. Commit the record, the material and the page together, in the same commit as the decision line or the build it
   records (RULES K3). Name the record in the issue's **Docs:** line.
4. The public page follows the next push to `main`, which is the owner's.
