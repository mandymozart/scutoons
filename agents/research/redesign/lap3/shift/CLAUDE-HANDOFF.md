# SCUTOONS #626 Claude takeover

Codex development stopped on Saturday, 28 November 2026. The owner approved the Stage D Library work and asked Claude to take over the remaining queue. Codex is off until Thursday, 3 December. This handoff records the local work and review boundaries.

## Start here

Use `feature/929-creator-stage-tools` for independent Creator stage tools. Its product base is the accepted Catalog commit `3a546ae40c2aa381de602290936ea53c0903730a`. Read the shift README and applicable role file, then the scoped plan and the canonical shared handoff, multi-agent-efficiency and cost-booking skills. Verify branch, base and worktree cleanliness before editing. On the shared PC the Codex worktree was `C:/Development/scutoons-codex-929-stage-d`. Use an assigned checkout and leave the owner’s main checkout and stack alone. [#903 scoped plan](https://github.com/mandymozart/scutoons/issues/903#issuecomment-7220601718)

| Branch | Last product state | Use |
| --- | --- | --- |
| `feature/929-creator-stage-tools` | `3a546ae40c2aa381de602290936ea53c0903730a` | Accepted Creator line, ready for the next scoped Planner. The handoff commit is docs-only. |
| `feature/929-spores-lap1` | `cb15cf78d878c13595a00ede2b937b1e4656a5aa` | Spores, Stage A/B and the parked Stage C tree candidate. Accepted Stage B anchor is `38e17bf4703be1210592f1cc8716ee5e3045b7a0`. |
| `feature/929-library-stage-d` | `76b47111f7a444f36f98c96049b11d8735a5c074` | Parked native Scene slot #1009. Accepted Library and Slots are ancestors at `1a7869830` and `479c9099`. |
| `feature/929-catalog-text` | `6d9a7d51346489c89f058f4afa7f3f2043edc293` | Parked Stage E candidate. Branch name predates the visual work. Its accepted Catalog anchor is `3a546ae4`. |

## Owner decisions and prerequisites

- **#929 physical MIDI/DMX, finding 14.** The remaining acceptance check uses the owner’s Analog Four, RME and USB-DMX. Spores lap 2 software passed round 5 at `4952e058c`, including the finding 27 fix and mock USB-DMX frames. #929 integration into main is the owner’s gate. Keep #820–#830 open. [Spores review](https://github.com/mandymozart/scutoons/issues/960#issuecomment-7211495656)
- **#976 XR format.** R1 plan passed and #977–#979 were filed. It waits for #929 integration. R2 plan passed round 3 at `e31ff7822` and its implementation waits for verified R1. The existing Creator XR tree scope uses the current format. [R2 plan verdict](https://github.com/mandymozart/scutoons/issues/976#issuecomment-7220967820)
- **Design.** Park P2b and its T3/P2/M3 places effects, remaining V3 states, P1b, C1b, S1, wider Deck design, and the final 0.94/0.95 popover choice. Compare the mounted hosts before asking for the opacity decision. General panel persistence remains a design observation. [Panel transition record](https://github.com/mandymozart/scutoons/issues/903#issuecomment-7235637025)
- **App Horizon #995.** The separate Planner has the Tripo image-to-3D concept and research. It has its own proposal and review. [App Horizon research](https://github.com/mandymozart/scutoons/issues/995#issuecomment-7230321392)

## Accepted work

| Scope | Reviewed commit and decision |
| --- | --- |
| #975 Spores season entry and follow-ups | `7a7bb87ac`, software PASS round 2. The season card’s editor action opens metadata, chapters in authored order and the season-scoped Library together. The old checkout is owner-controlled. [Review](https://github.com/mandymozart/scutoons/issues/975#issuecomment-7209626288) |
| #903 Stage A, Library row menu #980 | `ef7cf008a`, PASS round 6 under the earlier workflow. [Review](https://github.com/mandymozart/scutoons/issues/980#issuecomment-7220245513) |
| Stage B, #981–#988 | `38e17bf47`, PASS on the single focused recheck after the standard review. Both full checks passed. Native finding 25 used saved same-tip traces and six unit tests after Windows invalidated the private replay. [Review](https://github.com/mandymozart/scutoons/issues/903#issuecomment-7229614124) |
| Stage D Library, #997–#1002 | `1a7869830`, independent PASS and owner approved. Both full checks passed. Season 2 hidden-Inspector Undo, Redo, Undo saved versions 98, 99 and 100 in the independent fixture. [Review](https://github.com/mandymozart/scutoons/issues/903#issuecomment-7235623143) |
| Stage D uploads and slots, #1003–#1008 | `479c9099`, standard PASS. All 31 mounted cases and both full gates passed. Built WASM bridge checks were 3/3 with zero skips. [Review](https://github.com/mandymozart/scutoons/issues/903#issuecomment-7238004796) |
| Creator Catalog text, #1012 | `3a546ae4`, scoped independent PASS and both full gates green. Creator preserved live route, DE/EN, read-only source, legacy and extra values. Admin compatibility used the real shared ItemForm in a fixture mount on the signed-in admin page. [Review](https://github.com/mandymozart/scutoons/issues/1012#issuecomment-7239267717) |

## Parked candidates

- **Stage C trees #989–#994, `cb15cf78`.** Standard and focused review are complete. Findings 29 and 30 passed independently. Required gates stopped on two Figma relay queue assertions and the Deck wall-clock assertion. The later Stage D passes were on different commits. Keep Stage C acceptance and dependent tree adoption open. Round 6 plan finding 23 holds 03b. Finding 24 holds Chapter Group 07a.4a–c. 07a.5 is conditional. [Final Stage C recheck](https://github.com/mandymozart/scutoons/issues/903#issuecomment-7232096176)
- **Native Scene slots #1009–#1011, `76b47111`.** The bounded baseline private Desktop test proved the Inspector hit. Candidate capture provenance failed before candidate gestures, so picture-only flow, saved values and stale refusals still need real native evidence. #1010 and #1011 depend on #1009. Use app-owned frames and positive live recipient checks on a private Windows desktop if this is later resumed. [Native hold](https://github.com/mandymozart/scutoons/issues/1009#issuecomment-7238410007)
- **Stage E #1013–#1015, `6d9a7d51`.** Creator checks passed. Finding 35 has three stale token-test failures covering the approved 0.92 panel and selected chip ground. Finding 36 still needs the full native menu matrix and Spores interaction. Both private launches are spent. The Orchestrator interrupted the Deck gate at 45m45s after the other blockers ruled out PASS. Finding 37 is an interrupted gate with no Rust failure established. Retain this branch separately and require owner direction before another native launch. [Stage E verdict](https://github.com/mandymozart/scutoons/issues/903#issuecomment-7240740327)

## Next three steps for Claude

1. Start a short, docs-only Planner run on the accepted Creator branch. Verify independence and readiness for 08, 09, 10a, 10b, 10c and 10f against the approved plan. These are candidate queue entries, with no tickets filed by Codex. The scope is the stage-cell drag handle, current Map toolbar, and existing Slice, Collage, Cover and Storyboard tools. Keep 10d for separate XR dependency verification and 10e for native proof.
2. For verified units, file or reuse native GitHub children under #903 and leave board status on the parent. Build one unit at a time. Preserve existing layouts, Map filter and actual saved edit routes. Use one fresh independent build review for the batch and at most one focused recheck. Reuse qualified evidence, then run `npm run check` and `npm run deck:ci -- --all --fresh` on the exact review candidate in order.
3. Keep the paused branches available for their blockers. Book a distinct decision for any owner action. Use private, disposable stacks and captioned real-host proof. For native work, verify desktop, client bounds, PID, HWND and fixture marker before input. Use an app-owned frame and bounded private launches. Keep main integration, production and equipment with the owner.

## Timing and accounting

Use `scutoons-review-workflow/redesign-build-stage@1`. Stage wall time runs from first Builder dispatch to published independent PASS. Worker round and gate runtimes are recorded separately. Keep the same stage identity across FIX and recheck. Stage B elapsed **8h 11m 05s**, Library **4h 44m 27s**, Slots **3h 30m 40s**, and Catalog **1h 15m 14s**. Stage C trees, native Scene slots and Stage E still have open clocks. Stage E started at **13:40:54 CET** with a **75 million inclusive-input forecast** and no hard token limit. [Timing record](https://github.com/mandymozart/scutoons/issues/903#issuecomment-7236942500)

The last Codex checkpoint measured **95% of the account-wide included weekly allowance used**, with zero paid credits available. The shift log identifies 100 delegated runs, 97 with a completed usage event. Those 97 report 11,949,622 uncached input, 797,334,912 cached input and 2,234,498 output tokens. This subtotal describes run records and excludes the parent desktop coordination thread. Tracker receipts are linked only where the original session and ticket match. [Shared cost-booking skill](https://github.com/mandymozart/agents/tree/main/skills/accounting/cost-booking)

| Role | Measured / dispatched | Uncached input | Cached input | Output |
| --- | ---: | ---: | ---: | ---: |
| Builder | 38 / 39 | 5,344,880 | 379,838,208 | 1,098,996 |
| Fixer | 11 / 13 | 1,203,005 | 88,235,008 | 242,984 |
| Planner | 17 / 17 | 1,636,361 | 39,293,312 | 228,074 |
| Reviewer | 30 / 30 | 3,678,129 | 283,108,096 | 646,824 |
| Delegated Orchestrator | 1 / 1 | 87,247 | 6,860,288 | 17,620 |

The runs used `gpt-6.2-sol` and `gpt-6.2-astra`. The shared rules are under `C:/Development/agents/skills/coding/with-project-management/` in `handoffs`, `lap-loop` and `multi-agent-efficiency`, and under `C:/Development/agents/skills/accounting/cost-booking/` for reporting.

Local run ledger and proof directories live under `C:/Development/scutoons-codex-929-logs/`. Stage D Catalog and its scoped proof also use `C:/Development/scutoons-codex-929-stage-d/logs/dev/`. GitHub review links carry committed candidate IDs, outcomes and evidence indexes for a checkout on another machine.

## Copy-ready start for Claude

> Take over the SCUTOONS #626 redesign queue from Codex. Start on `feature/929-creator-stage-tools` and read `agents/research/redesign/lap3/shift/CLAUDE-HANDOFF.md`. Plan and file only the independently ready Creator stage-tools units listed there. Verify their prerequisites against the accepted Catalog anchor. Record review, timing and usage evidence under #903 and its native children. Keep owner decisions and paused branches parked. No merge into main, deploy, production data, physical rigs or user-desktop automation without the owner’s direction.
