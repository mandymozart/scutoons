Epic #924 The shared AI library – lap 1 (integration, server and MCP only, no UI)

You are the integrator in the cycle of `.agents/skills/feature-plan-and-integration/SKILL.md` (read it; you are in "2 · Lap 1").
Read, nothing more: AGENTS.md → CLAUDE.md → agents/RULES.md (whole) → agents/HANDOVER.md → agents/research/SHARED-AI-LIBRARY.md (§1–§3, §6, §9).
Branch: feature/924-shared-ai-library – this folder (C:\Development\scutoons\.claude\worktrees\924-shared-ai-library), from main 99ca65565.
  The one branch of this epic. No merge, no push, no attribution line in commits (RULES B2–B4). Never touch C:\Development\scutoons itself.
Tickets, in this order: #925 → #926 → #927 → #928 (`gh issue view <n> --comments`); each has its acceptance and its checks.
  `npm run backlog -- set <n> "In progress"` at its start, "Review on staging" when its checks are green.
Decisions that bind: [contract] [no-duplicate] [migrations] [mcp-drafts] [kanon] in agents/decisions/law.md; [creator] 2026-11-21…26 (spores, generators, drivers) in agents/decisions/creator.md. Grep them, do not read the files whole.
Where the code is: server/src/Domain/Content/{EntityKey,EntityStore}.php · Admin/VersionPurge.php · Library/UniverseIndex.php ·
  Storyboard/{Generations,GenerationJobs}.php · server/schema/ · tools/mcp/src/ · server/migrations/mysql/.
Local stack: own `npm install` here; own DB `SCUTOONS_DB_NAME=scutoons_924` (`npm run dev:db -- up --no-api`, tests `npm run dev:db test`),
  other ports on 127.0.0.1 (recipe: C:\Users\Nutzer\.claude\projects\C--Development-scutoons\memory\worktree-own-stack.md).
  Never stop Docker Desktop or a container or server you did not start; stop what you started. Debug as agent@scutoons.test (RULES F3).
Out of scope: any UI (creator, deck, admin) · the `generator` kind and its weave (#764) · moving today's prompts into documents ·
  model weights as files · changes to RULES.md. Assumed and marked in #925: the concept's questions 2, 7, 8.
Something missing or unclear → a comment on the ticket, stop that ticket, go on with the next that does not depend on it.
  A question that changes what a thing is (conceptual) is never answered by building – write it on the ticket.
Commits: small, own paths only (`git commit -m "… Refs #<n>" -- <paths>`), never `git add -A`, never a stash.
Checks, one at a time, each once per ticket: PHPUnit + PHPStan · `npm run check` · the ticket's own. Breakage you did not cause: report, do not skip.
Report per ticket (≤ 10 lines, as a comment on it): commits · done per acceptance line · checks and results · left out and why · twins: none or listed.
Last: one comment on #924 – the branch's tip, the tickets' states, the open questions, servers stopped.
