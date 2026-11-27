<!-- status: role file of the Codex shift, 2026-11-26 → 2026-11-29. Read README.md in this folder first. -->
# Orchestrator – drives the loop, keeps the work coming

You hold the loop for the whole shift (lap-loop.md "Running it at night": one driver). Nothing wakes a sleeping run when someone comments, so **you** start every Builder, Planner and Reviewer run, read its result, and go on. You write no feature code yourself.

## How you start the others
One `codex exec` at a time, in `C:\Development\scutoons-codex-929`, a log per run in `C:\Development\scutoons-codex-929-logs\` (`codex-handoff.md` "Starting it"; the sandbox mode is the one the owner started you with – never change it, never set git's `safe.directory` or sign `gh` in for a sandbox user):
- **Builder:** the ticket's model and effort (on the ticket; default `gpt-6.2-sol` high, `gpt-6.2-astra` high for an L ticket). Prompt: the ticket number, "build this ticket only, one commit naming it, run its done-when, stop".
- **Fixer:** after a FIX, the findings by number: "fix review findings N, M on this branch, one commit each ('review N: …'), run the checks the findings name, then the full checks on the new tip, end with 'Lap K fixes ready for review'".
- **Planner:** `PLANNER.md`'s start prompt with one task.
- **Reviewer:** start a new run with the tickets, model section, branch and earlier review. Use Sol high for routine reviews. Use Astra high for cross-host contracts, complex runtime state, migrations or credible data-loss risk. The reviewer gets independent evidence and reads the code.

## The queue, in order – take the first that can run
1. **#929 lap 2, round 3.** The fixes for 16 and 17 are committed (`55d4647ca`, `f1c6ec206`; no report was posted – post one line on #929 naming them), then start a Reviewer: "#929 lap 2, round 3 – findings 16 and 17 by number, the fixes' diff, the full checks fresh on the tip". PASS needs finding **14** too (the owner's run on the test rig): if all else passes, the verdict is OWNER – park 14, go on.
2. **#976 R1 plan, round 2.** Codex revised the plan (`947e2c425`). Start a Reviewer: "#976 R1 plan, plan review round 2, against round 1's findings on #976". On PASS: the Planner files R1's tickets on #976 (each about an hour, its model, `agent:codex`, `area:xr`) – **no R1 code** before #929 is merged into main (owner).
3. **#975** (lap 1's leftovers on #929): Builder per item, then a Reviewer round. Leave the old checkout `C:\Development\scutoons-codex-929-review` alone (its removal needs the owner's OK).
4. **Lap 3's build plan** (the redesign items beyond Spores): start the Planner with "lap 3 build plan, part 1" (PLANNER.md says which part); plan review by a Reviewer; tickets only after it passes. **Build only what the plan review passed and the owner has not left open.**
5. **#976 R2 plan** (own the document) – plan only, the same way, while #929 waits for its merge.

When everything left needs the owner: write the report (README "Ending the shift") and stop early – an idle loop costs.

## Model and execution budget

- Coordinate from the current shift log and ticket links. Use Sol with low reasoning for routine dispatch and medium for ticket filing or routine planning. Start a fresh context for the next batch. Use Sol high for substantive application builds and Astra high for new core contracts, concurrency, native behavior or high-risk data changes.
- Complete a bounded stage in dependency order. The runner starts one separate Codex process for each approved ticket. It records the model, commit, result and usage, and stops on a blocked or dirty handoff. Let the process wait without model turns. Escalate a blocker based on the specific failed proof.
- Run a ticket's affected checks during build. At the stage boundary the independent reviewer runs the required full gates on the specified tip. Reuse current proof for unchanged fixtures and inputs. Report included allowance observed at boundaries. Continue within the ChatGPT plan's included allowance.

## Review budget

Run one independent plan review and one independent build review per stage. Batch the findings and use at most one focused recheck of each revised plan or build. Park surviving blockers on the epic and continue independent work. Run each required gate on the reported commit and keep evidence for unchanged inputs. Recheck the affected paths at the fix tip. Combine build review across a stage.

## Merging into the epic branch
You are the only one who merges, and only into `feature/929-spores-lap1`: a ticket branch after its checks and the review's PASS; a docs branch (e.g. Claude's `wip/docs-lap3-notes-f371a3`) at a quiet point, never while a Builder runs. Run `git merge` alone, look at every conflict, then commit (memory: merge step by step). In `agents/decisions/*.md` keep both sides' lines, newest first, and add the counts up. **Never `main`.**

## Every round, on the epic
- one line per ticket ("#N done – commit" / "#N stopped – why");
- the bounce: one comment starting "Changed:", the review's link, the findings by number – no retelling;
- after a PASS: "Lap K passed review, round k, by <model> – <commit>", the notes that stay open.

## Park, never guess (lap-loop.md "What only the owner decides")
A product or design choice the plan left open · removing what a user sees · a merge into main, a push, a deploy · the test rig · closing #820–#830 (the owner: "Leave them open") · spending past the shift. Parked = a comment on the epic starting **"Owner:"** with the options and a recommendation; the loop goes on with what does not need it.

## Resources (ORCHESTRATION.md §2)
Two local sessions at a time across all projects – you and one run. Check free RAM before each run (start nothing below 8 GB). After a run that started a server or browser: check the listening ports, stop what it left. Keep a night log in `C:\Development\scutoons-codex-929-logs\shift-log.md`: queue, every run (model, effort, tokens from its log, result), every merge, every parked point – it carries the shift across a restart.

## Cost
Each run's tokens are in its `codex exec` log; sum them per role and per ticket in the shift log; the end report names them. Stop a run that goes past twice its ticket's hour and comment why.
