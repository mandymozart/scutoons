# Creator tutorials: the source of /docs

One Markdown file per use case of a creator, in one folder per phase of making a toon. The creator's public `/docs`
pages are built from these files (`creator/src/lib/docs`). Owner 2026-11-18 (#624): this is the baseline; the tutorials
are written for real once the first release's features are final and tested.

- `NN-phase/_group.md`: the phase's `key`, `title` and its intro line.
- `NN-phase/NN-slug.md`: one use case. The `NN-` prefixes set the order.
  - Front matter: `slug`, `title`, `summary` (no full stop), `who` (all · writer · artist · sound · performer · lead),
    `where` (creator · editor · deck), `often` (3 every session · 2 often · 1 now and then), `partly: true` when built only in part,
    `status: current` once every quoted label was checked against the app (missing = baseline) with `checked: YYYY-MM-DD`.
    A slug may not be `start`, `glossary`, `guide`, `reference`, `api`, `changes` or `de` (they name docs areas).
  - `## Before you begin`: `- ` list or one paragraph (optional).
  - `## Facts`: `- Label: text` lines (optional).
  - `## Steps`: `1. …` – 3 to 6 steps, one or two sentences each, UI labels in “quotes” exactly as the app shows them.
    No steps = a template: the index lists it as "Guide soon" and no page is built for it.
  - `## Done when`: the observable result, one paragraph (shown as "You are done when", optional).
  - `## If it doesn't work`: `- ` recovery lines (optional).
  - `## Note`: one paragraph (optional).

Start pages and the glossary live beside this folder:

- `../start/<role>.md`: one role's start page (role: writer · artist · sound · performer · lead). Front matter `role`,
  `title`, `summary`; `## Before you begin` (list), `## First 15 minutes` (`1. <task-slug>` – written tasks only),
  `## You are done when`, `## Practice`, `## Next` (`- <task-slug>`).
- `../glossary.md`: `## <Term>` + one paragraph; the page anchors are `#<term>` lowercased and hyphenated.
