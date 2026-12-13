# SCUTOONS lane brief: what is SCUTOONS's own (every lane, every vendor)

Your instructions come from `python C:/Development/agents/lanes/lane.py brief scutoons <marker>`: the lines you post (ACK, PROGRESS,
RETURN, BLOCKED), your workspace `C:/Development/scutoons-lanes/<lane>`, your branch `<lane>/<ticket>`, its base and its push. This file
adds what is SCUTOONS's own and wins where the two differ (rules: `agents/RULES.md`, `agents/ORCHESTRATION.md`).

1. **Model.** Devin works on SWE 2.1 only, DeepSeek on V4.1 Flash high only; both are free (owner 2026-12-08). If that model is not
   there, post BLOCKED "model not available" and stop; never fall back to a paid model. The model per tier is `agents/lanes.json`.
2. **Read** the dispatch, `gh issue view N --comments` (its newest inventory or unit comment), `agents/RULES.md` (section A at least)
   and grep `agents/decisions/` for the area before you choose a default. Then only the files the unit names.
3. **Never open or send:** `server/db/`, `.env` files, `logs/`, `media/`, tokens or keys, files outside `C:/Development/scutoons` and
   `C:/Development/scutoons-lanes`. Never the database `scutoons`, the container `scutoons-mariadb-1`, the API on :9000, the owner's
   phones or 8th Wall's binary. An own database is `scutoons_<lane with _>` through `SCUTOONS_DB_NAME`, dropped at the end.
   Migrations are written, never run on a shared database. In the main checkout only read-only git.
4. **Build exactly the unit.** A decision the inventory does not answer: BLOCKED with the question. A dispatch marked READ-ONLY needs no
   workspace, no build and no lock: one comment on the issue is the result (`gh issue comment N --body-file <file>`, read back once).
5. **One check script, under the heavy lock, at the end of the unit** (owner 2026-12-11: builds not per edit; the order's full build
   runs per epic, not in a lane). In the workspace run `npm run deck:target -- --ensure` once. Then one script with the ticket's
   Checks, scoped to the crates you touched, queued once:
   `node C:/Development/scutoons/scripts/heavy-lock.mjs run <lane>-<ticket> -- timeout 45m bash <script>`. Read its log before any
   rerun. Build output lives in `C:/Development/scutoons/.git/deck-target/<lane>`, logs in its `scratch/`; never set
   `CARGO_TARGET_DIR` or `TEMP`, nothing on D:. Every wasm32 step runs with an empty `RUSTC_WRAPPER=` (sccache fails on web-sys).
   Every curl, server wait and browser step has a time limit. Below 25 GB free on C:, BLOCKED with the number.
6. **Links:** `node_modules` may be a junction to the main checkout, removed as a link only (`cmd //c rmdir`) before RETURN.
   `server/vendor` is copied, never linked (a link makes PHP load main's sources).
7. **Rules that bind:** one mechanism (RULES A1, A6): the rule lives in the Rust core; the editor, the MCP and TS only show or pass it
   on. No grey grounds (H11), no hint lines in panels (H14). Review fixes and sensible defaults are yours, named in the RETURN. Stop
   only for data loss, a production move, a public API change outside the ticket or unbooked costs.
8. **Pictures:** for visible changes 1 to 3, night first, in `C:/Users/Nutzer/AppData/Local/Temp/scutoons-shots/<N>-<slug>/`; look at
   them before you return.
9. **Commits and push:** small, only your own paths, ending `Refs #N`, no attribution line of any kind. Push your lane branch as the
   printed instructions say (plain `git push -u origin <lane>/<ticket>`: the pre-push hook skips every branch but `main`). No merge,
   no board move, no closing of issues, no usage report (the shepherd books you). Merging the base into your branch is fine.
10. **End:** one comment with the result on the issue (plain words, no middle dots), the workspace clean, every process you started
    stopped, then RETURN: branch and sha, done per Checks item, checks with numbers, what is not proven, what is left, picture paths.
