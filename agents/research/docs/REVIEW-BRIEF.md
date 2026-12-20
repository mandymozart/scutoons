Status: review brief for #1286, 2026-12-20. Reviewer: claude-opus-5-5 (ran at medium, the CLI default). Read-only.

# Review: two competing docs plans

Two planners answered the same brief, `agents/research/docs/BRIEF.md`: `PLAN-fable.md` (claude-fable-5-2) and `PLAN-astra.md` (gpt-6.3-astra). Review them against each other and against the repository. The owner reads your review to choose.

## How to review
1. Read the brief, `agents/RULES.md` (whole), then both plans.
2. **Verify, don't trust.** For each plan, spot-check at least 8 of its load-bearing claims about the code or the references (files, routes, components, the Info view, `Help::new`, `--screenshot`, the MCP, OSCT's docs build, Nadeos' format). Mark each one confirmed, wrong or unverifiable, with `path:line`. A plan that builds on a wrong claim loses that part.
3. Check each plan against the rules the brief lists (A6, H14, H9/H11–H13, I1, I2, G2, E3/E4, J1, K1/K2, A1/A2). Name every violation.
4. Judge the **December minimum**: can it actually be shipped in the days left this month, does it give onboarded people real entry points, and does it avoid work that will be thrown away when the UI changes (unification / one canvas)?

## Output (≤ ~300 lines, Markdown)
1. **Verdict in three lines:** which plan is stronger overall, and whether the recommendation is plan A, plan B, or a merge.
2. **Scorecard** per plan on the six brief areas (audiences & entry points · structure · architecture · integration · device design · plan & tickets) plus rule fit and factual accuracy: 1–5 with one line of reason each.
3. **Claim checks:** the table from step 2.
4. **Where each one is better**, and what the other missed.
5. **Recommended plan:** the merged structure, architecture, integration and device design in brief, then the ordered tickets with the December minimum marked, each with done-when and complexity.
6. **Owner decisions:** each with options and your recommendation, the minimum to start.
7. **Risks** and what you could not verify.
Write nothing into the repo; print the review as your final answer.
