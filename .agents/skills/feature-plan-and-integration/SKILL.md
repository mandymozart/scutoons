---
name: feature-plan-and-integration
description: Runs a feature or epic from the owner's idea to main in a fixed cycle - Claude plans, drafts and reviews its own draft with the owner; once the plan is made, the designs approved and the tickets filed, Codex integrates on the one epic branch; Claude reviews, Codex refactors; the branch goes into main and Claude reviews it against the original goal. Use when the owner asks for a concept, a plan, an epic or a research ticket that will be built, when work is handed to Codex or comes back from it, or when a review turns up a question that may be a technical gap or a conceptual one.
compatibility: Written for SCUTOONS (C:\Development\scutoons). Needs git, the gh CLI and the project's agents/ docs. Read by any agent - Claude Code, Codex, OpenCode.
metadata:
  owner-decision: "2026-11-26 [plan-integrate] in agents/decisions/law.md"
  first-use: "#924 the shared AI library"
  version: "1"
---

# Feature plan and integration

The project's rules win over this text: `CLAUDE.md` → `agents/RULES.md` → `agents/HANDOVER.md`. This skill only says who does
what, in which order, and when the cycle turns back.

## Who

| Role | Who | Does |
|---|---|---|
| Owner | Tilman | the goal, the answers, approving designs, the word "merge", every push |
| Planner and reviewer | Claude (Fable for design and drafts; for a review Claude picks the model – the cheapest that passes, RULES B5) | concept, designs, tickets, the hand-over, the reviews |
| Integrator | Codex, on the local instance | builds the tickets on the epic branch, refactors after the review |

## The cycle

```
0 intake → 1 plan (Claude ⇄ owner) → gate → 2 lap 1: Codex integrates → 3 lap 2: Claude reviews, Codex refactors
→ 4 lap 3: into main, Claude reviews against the goal → done
            ↑ a conceptual question at any point: back to 1          a technical gap: a bridge ticket, stay in the lap
```

### 0 · Intake
- One issue for the epic (RULES C3, C7; label `epic`), the owner's words quoted in it. Search first.
- Grep the area's `agents/decisions/<topic>.md` and `agents/research/` (line 1 = status). What the owner already decided is a fact,
  not a question.
- One branch for the whole epic: `feature/<epic>-<short-title>`, in its own worktree. No branch per ticket.

### 1 · Plan (Claude, with the owner)
1. **Find what exists** in the code and the docs. Every assumption is marked until it is checked.
2. **Draft the concept** in `agents/research/<NAME>.md`: the owner's words · what exists (with where) · the model · the gaps ·
   questions, each with a recommendation · rounds.
3. **Review your own draft** before the owner sees it, as a reader who did not write it: against RULES (the core, no twins, the
   kit), against the decisions, against the facts found. Fix it or list it as a question.
4. **Feedback with the owner**, one step at a time. Record every statement the same day (RULES B6). Spoken thoughts are "thought
   aloud" until the owner says the concept is clear.
5. **Designs** for anything a person will see: drawn with the kit, night first, sent as pictures in the chat – then wait.
6. **Tickets** only now: one per buildable piece (RULES C7), each with its acceptance and its checks, linked from the epic.

**The gate – all three, or nothing is handed over:** the plan is made · the designs are approved · the tickets are filed.

### 2 · Lap 1 – Codex integrates
- Claude writes the hand-over (below). Codex works through the tickets on the epic branch, on a local stack of its own
  (own database and ports), commits `Refs #N`, runs each ticket's checks, comments the result on each ticket.
- No merge, no push, no attribution line (RULES B2–B4). A question stops the ticket, not the lap: it goes on the ticket.

### 3 · Lap 2 – Claude reviews, Codex refactors
- Claude reads the branch's diff against the plan and the rules, and runs what a person would use.
- Each finding is one of three, written on its ticket:
  - **defect** – the plan is right, the code is not → Codex fixes it;
  - **technical gap** – the plan is right, something beneath it is missing → a bridge (see below);
  - **conceptual** – the plan is wrong or silent → back to step 1.
- Codex refactors on the same branch. Repeat until a review finds nothing of the first two kinds.

### 4 · Lap 3 – into main
- On the owner's word "merge": main merged into the branch first, the checks green, then the branch into local main, step by step
  (RULES B3, F4). Never a push.
- Claude reviews main once more **against the original goal** – the owner's words in the epic issue and the concept's sentence –
  not against the tickets. What does not match is a finding as in lap 2.
- Close: one comment on the epic (built · open · checks), HANDOVER's state, the concept's line 1, the usage report (RULES B9).

## A follow-up question – which kind is it?

Debate it first, on the ticket or with the owner. Then:

| It is … | Sign | What happens |
|---|---|---|
| a **technical gap** | the goal and the design stand; a mechanism is missing or cannot do it | find the bridge: the smallest mechanism that closes it, as a ticket in the epic, built in the running lap. No second copy and no "for now" twin (RULES A6) – if no clean bridge exists, it is the owner's decision (`decide`). |
| **conceptual** | the answer changes what is built, for whom, or what a thing is | back to the drawing table: the lap stops for the tickets it touches, the concept is redrafted and reviewed (step 1), designs and tickets follow again, and the cycle repeats from the gate. |

In doubt it is conceptual. A gap bridged on a wrong concept is paid for twice.

## The hand-over to Codex (≤ 25 lines, by pointer – never pasted rules)

```
Epic #N <title> – lap <1 | 2 refactor>
Read: AGENTS.md → CLAUDE.md → agents/RULES.md (whole) → agents/HANDOVER.md → agents/research/<NAME>.md §<x>.
Branch: feature/N-<title> (worktree <path>), from main <sha>. The one branch of this epic. No merge, no push, no attribution line.
Tickets, in this order: #a → #b → #c (`gh issue view <n> --comments`); each has its acceptance and its checks.
Decisions that bind: keys [x] [y] in agents/decisions/<topic>.md.
Local stack: own DB `scutoons_<N>`, own ports; servers only by `npm run dev`; stop what you started.
Out of scope: <list>. Something missing → a comment on the ticket and stop that ticket.
Lap 2 only: the review's findings are on the tickets, marked defect / gap.
Report per ticket (≤ 10 lines, as a comment): commits · done · checks and results · left out · twins: none.
```

## What this changes in the project's rules
- One branch per epic replaces "one issue, one branch" (RULES B2) for work run by this skill.
- Codex is the integrator; which Codex model, and how its usage is booked, is not in `C:\Development\agents\models.json` yet (#169).
