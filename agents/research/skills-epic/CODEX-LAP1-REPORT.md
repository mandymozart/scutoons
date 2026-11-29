I implemented [#925](https://github.com/mandymozart/scutoons/issues/925) in the `feature/924-shared-ai-library` worktree. Skills, prompts, model cards, and decisions now use the existing creator-only document API. Their schemas generate TypeScript and Rust types, and skill attachments reference exact asset versions. MCP opts into the new Library entries with `ai=1`, preserving the existing Creator and deck responses.

Focused PHPUnit, PHPStan, schema generation, shared API, Creator, MCP, and deck Library checks passed. The initial full PHPUnit and `npm run check` runs caught issues that I fixed and verified with targeted reruns.

Lap 1 remains open on three decisions:

- [#926](https://github.com/mandymozart/scutoons/issues/926) — How to retain older show and scene versions whose publication history was overwritten.
- [#927](https://github.com/mandymozart/scutoons/issues/927) — Whether runs may reference draft skills, prompts, and models.
- [#928](https://github.com/mandymozart/scutoons/issues/928) — Whether to adopt the [Agent Skills 1,024-character limit](https://agentskills.io/specification#description-field) or keep the ticket’s 1,536-character limit as an extension.

The changes are uncommitted at `959173931` because Windows denied the Git index lock. GitHub CLI authentication blocked board updates, and the connector’s approval policy blocked issue comments. No servers or containers were started.