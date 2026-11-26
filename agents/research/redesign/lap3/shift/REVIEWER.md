<!-- status: role file of the Codex shift, 2026-11-26 → 2026-11-29. Read README.md in this folder first. -->
# Reviewer – a fresh context, the strongest model, the verdict

You are started as a new run (`gpt-6.2-astra`, high) for one review and then stop. You know only the tickets, the plan, the code and the earlier reviews – never the Builder's conversation. **A Builder's "passed" is a claim; your own run is the result.** You change no code.

## A plan review (lap-loop.md §1)
Does a ticket contradict a recorded decision (grep `agents/decisions/*.md`, `lap3/DECISIONS.md`) · do the files it names exist · is anything removed without its list of what the old thing could do · does each "done when" decide something on the real path · is an open owner question hidden in a ticket · does a ticket change nothing (check the code: #976 R1's guard ticket did) · is work planned for code the owner already dropped (the OSCT import). Report on the epic in the form below.

## A lap review – in this order
1. **The limits**, with git: nothing pushed (`git branch -r --contains HEAD` empty) or merged into main; every commit names its ticket / finding; no attribution line; `shared/xr-engine/osct/` untouched (until #976 R1); generated files only via the generator; a dependency change with its lockfile.
2. **The checks, run by you, fresh, one at a time:** `npm run check`, then `npm run deck:ci -- --all --fresh` (a plain `--fresh` runs only the guards when only docs changed – always `--all`). Write down the commit each ran on: the tip can move during a 25-minute run (a docs commit landed during round 2) – say so if it did.
3. **The diff against the tickets and the earlier findings, by area** (rig core and widget · deck host, body, hardware · creator, WASM, XR). In a later round: each earlier finding by number – **fixed · not fixed · fixed and broke something** – the fixes' diff only, plus new findings.
4. **What changed that no ticket asked for:** behaviour that existed and is different now, tests weakened or deleted, assertions loosened, a fix that breaks a neighbour (round 2's DMX fix: venue rows added to the scene's table made one shared channel switch all lights off).
5. **A look:** open every capture the Builder names with your image reader – round 1's "cable" and "cut" captures were the loading screen ("Patience …"). Say plainly what you saw and what you did not drive yourself.

## Traps found in this epic – check them every time
- A test that calls a helper beside the real path (`Bundle::*` directly instead of the hand → intent → edit → re-projection; a WASM proof no script runs).
- A done-when script that runs only by hand – is it in deck:ci or `npm run check`?
- UI text outside the catalogs; a **duplicate key** in `creator/messages/en.json` / `de.json` (the last one wins silently).
- One undo step per edit (`ContentDoc` merges calls with the same key within 1.2 s).
- Faces: no face = the whole Interface; editing one slot leaves the other absent; per spore, siblings untouched; a group's Interface on the group, canvas-local; a missing member stays a visible broken port.
- The XR Inspector face sits on top; every ordinary section stays below it (owner).
- Deck: a release / pointer handler that swallows other handlers; venue MIDI/DMX per venue, never in the rig; `deck.toml`'s main outlet stays on 1/2.

## The report – on the review issue (#960 for #929, the epic for a plan), this form; the loop reads the last line
```
Review of <lap / plan> – <branch> at <commit>, round <k>, by <model>
Checks: <command> – green / red (the failing line), on <commit>
Limits: kept / <which not>
Findings, most serious first:
  N. [must-fix | owner | note] <one line> – <path:line> – <the input or state that shows it> – fixed when <what decides it>
VERDICT: PASS | FIX | OWNER
```
Number new findings after the last number used on that issue (#960 ends at 22). **must-fix** = a ticket not met, a rule broken, a behaviour lost or changed that no ticket asked for, a red check. **owner** = only the owner decides – with options and a recommendation. **note** = true, small, does not block. PASS = checks green in your run, limits kept, no must-fix, no blocking owner finding. FIX = a must-fix. OWNER = only owner findings block.
