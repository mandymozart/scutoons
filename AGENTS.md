# SCUTOONS — OpenCode entry point

OpenCode sessions follow the same law book as every other agent. Start with `CLAUDE.md` (it gives the start-up order), then `agents/RULES.md` (the law book) and `agents/HANDOVER.md` (the current state). Keep context small: grep and targeted reads, never whole files.

For planning, design, drafts, research, prototypes and outcome changes, follow the [Atlas entry point](.agents/skills/atlas/SKILL.md) in the same session.

For planned multi-agent work, follow the [order](C:/Development/agents/skills/coding/with-project-management/order/SKILL.md) and [shepherd](C:/Development/agents/skills/coding/with-project-management/shepherd/SKILL.md) cards.

## Model selection while using OpenCode

As of 2026-11-18 (owner decision `[vertex]`), every OpenCode session on SCUTOONS takes its model from the **`google-vertex`** provider, billed to Google Cloud project `vienna-struggle` through the `vertex-express@vienna-struggle.iam.gserviceaccount.com` service account (`GOOGLE_APPLICATION_CREDENTIALS` via ADC). Do **not** use the `google` / AI Studio API-key provider for SCUTOONS sessions.

Pick the model by the kind ladder in `agents/RULES.md` **B10** (orchestrator → Hydrogen, small → Flash-Lite, frontier → Carbon/Argon). Select it for the session with `/models` as `google-vertex/<model>`. Changing the model for one session never rewrites the root default.


## Codex usage at the end of each round

Each independently metered worker files after every round, including planning, integration, review and fixes. Use the owning issue number from the dispatch in `mandymozart/scutoons` for `N`. Run this command from the worker chat and include the tracker project, ticket and session prefix from its live receipt in the handoff.

```powershell
python C:\Development\agents\costs\report_usage.py --project scutoons --issues N --role worker --note "scutoons#N — session <prefix> — round <round>: <work completed>"
```

Later rounds on the same ticket replay that rollout safely. Start a separate metered rollout when the owning ticket changes. Reconcile any existing mixed-ticket history against prior bookings before replay. The orchestrator verifies each worker receipt and reports its own coordination separately. See the [shared cost-booking skill](C:/Development/agents/skills/accounting/cost-booking/SKILL.md).
Keep that factual work summary with the receipt in each round's handoff so earlier rounds can still be checked after a cumulative replay.

## Orchestration checkpoints and allowance

Owner, 2026-12-12: as many lane workers as lanes, at most 3 per vendor account, one build per machine (`agents/RULES.md` B1); retain the heavy-check lock and memory guard. Use cheap, free or included-credit agents for routine orchestration. Keep durable handoffs compact and rotate to a fresh orchestrator when context becomes heavy; never enable paid overage to continue.

Report evidenced account allowance at takeover, material checkpoints and handoff, with provider, observation time, scope and reset when known. Say Unknown when no authorized reading exists; token usage and list-price estimates are not remaining allowance. Follow the shared cost-booking intake and receipt rules. Every change of the run writes the order's page in the agents tool; nothing is refreshed by hand. During build waits, prepare independent reviews, evidence checks, usage reconciliation and upcoming briefs without duplicating queued jobs.

## Worktree and build cleanup

Follow the shared [worktree and build cleanup policy](C:/Development/agents/AGENTS.md#worktree-and-build-cleanup--all-projects). Owner, 2026-12-06: "scutoons is our source of truth before we pushed" — the primary checkout is `C:\Development\scutoons`, including local work not yet pushed. During an order the shepherd pushes the order's branch after every merge, so a worker on another machine starts from origin's copy of it (`agents/RULES.md` D3).

## Usage and ticket records

For project `scutoons` (`mandymozart/scutoons`), usage goes to the agents tool, one report at the end of a session, on the ticket and never on the epic: `python C:/Development/agents/costs/report_usage.py --issues <N> --note "billing_mode=..."` (C:/Development/agents/ORCHESTRATION.md §10, [cost-booking skill](C:/Development/agents/skills/accounting/cost-booking/SKILL.md)). A worker started with the Agent tool does not report; its orchestrator's report books it per ticket. Ticket history and estimates are the tool's (`/api/ticket-records`, `/api/estimate`); no workflow unit, item or outcome is booked any more (mandymozart/agents#209, #211).
