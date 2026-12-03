# SCUTOONS — OpenCode entry point

OpenCode sessions follow the same law book as every other agent. Start with `CLAUDE.md` (it gives the start-up order), then `agents/RULES.md` (the law book) and `agents/HANDOVER.md` (the current state). Keep context small: grep and targeted reads, never whole files.

For planned multi-agent work, read the shared [multi-agent-efficiency skill](C:/Development/agents/skills/coding/with-project-management/multi-agent-efficiency/SKILL.md). SCUTOONS' role briefs and rules define its local permissions, review gates and model overrides.

## Model selection while using OpenCode

As of 2026-11-18 (owner decision `[vertex]`), every OpenCode session on SCUTOONS takes its model from the **`google-vertex`** provider, billed to Google Cloud project `vienna-struggle` through the `vertex-express@vienna-struggle.iam.gserviceaccount.com` service account (`GOOGLE_APPLICATION_CREDENTIALS` via ADC). Do **not** use the `google` / AI Studio API-key provider for SCUTOONS sessions.

Pick the model by the kind ladder in `agents/RULES.md` **B10** (orchestrator → Hydrogen, small → Flash-Lite, frontier → Carbon/Argon). Select it for the session with `/models` as `google-vertex/<model>`. Changing the model for one session never rewrites the root default.

For planned multi-agent work, follow the shared [multi-agent-efficiency policy](C:/Development/agents/skills/coding/with-project-management/multi-agent-efficiency/SKILL.md).

## Codex usage at the end of each round

Each independently metered worker files after every round, including planning, integration, review and fixes. Use the owning issue number from the dispatch in `mandymozart/scutoons` for `N`. Run this command from the worker chat and include the tracker project, ticket and session prefix from its live receipt in the handoff.

```powershell
python C:\Development\agents\costs\report_usage.py --project scutoons --issues N --role worker --note "scutoons#N — session <prefix> — round <round>: <work completed>"
```

Later rounds on the same ticket replay that rollout safely. Start a separate metered rollout when the owning ticket changes. Reconcile any existing mixed-ticket history against prior bookings before replay. The orchestrator verifies each worker receipt and reports its own coordination separately. See the [shared cost-booking skill](C:/Development/agents/skills/accounting/cost-booking/SKILL.md).
Keep that factual work summary with the receipt in each round's handoff so earlier rounds can still be checked after a cumulative replay.

## Workflow outcomes

For project `scutoons` (`mandymozart/scutoons`), use the shared [workflow booking procedure](C:/Development/agents/skills/accounting/cost-booking/references/workflow-booking.md) when dispatching or reviewing a plan, implementation, creative unit or other gated work. Carry the versioned unit and item through each handoff, record evidenced clock boundaries, and verify the gate and usage readback.
