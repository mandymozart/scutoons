# Atlas — designs, concepts, architectures and prototypes, and what became of each

The front door to what SCUTOONS has drawn, researched and tried. One record per proposal or variant, grouped by area.
A record points at its evidence; it does not repeat it. Open work is not here: that is GitHub issues and the board.

| Area | File |
|---|---|
| Creator | [creator.md](creator.md) |
| Deck | [deck.md](deck.md) |
| XR | [xr.md](xr.md) |
| Platform | [platform.md](platform.md) |
| Reader | [reader.md](reader.md) |
| Items and characters | [items.md](items.md) |

## A record

```
## <area>.<thing>.<variant> — Title
- Kind: visual design | concept | architecture | prototype | research | reference
- Decision: <state> (date, where the owner's words are)
- Built: <state> (the evidence)
- As of: the date of the evidence read
- Work: #issue
- Source: the document
- Material: drafts, pictures, code of a prototype
- Now: where today's state is described, once integrated
- Next: the record that replaced it
One or two sentences.
```

The id never changes, also when a title or a file moves. Kind, Decision, Built, As of and Source are always there; the
other lines only when they apply.

## The two states

**Decision** – what was decided about it. Only the owner chooses, parks or rejects; the session records it.

| State | Means |
|---|---|
| unreviewed | found, its decision not checked yet |
| candidate | a proposal waiting for the owner |
| chosen | the owner took this variant or direction |
| parked | put off on purpose |
| rejected | declined by the owner, in so many words – never inferred because another variant won |
| superseded | replaced by a newer design; `Next:` names it |

**Built** – what exists. Any session may record it, with evidence.

| State | Means |
|---|---|
| not established | nobody has checked |
| not built | a proposal only |
| prototype | a mock-up, experiment or harness exists, not the product |
| partial | named parts are in the product |
| integrated | the defined scope is in the product on `main` |
| removed | was built, is gone |

A closed issue, a screenshot or a passing experiment is not proof of `integrated`.

## Finding a record

```
git grep -n -i 'typeahead' -- atlas/
git grep -n '^## creator\.' -- atlas/
git grep -n -B2 -A9 'Decision: candidate' -- atlas/
```

## State of this catalogue

Started 2026-12-20 (#1285) with 22 records of the hard cases, read from each source's first line, the decision files
and the issues' state on that day. They are not yet confirmed by the owner. Most of `agents/research/` has no record yet.
