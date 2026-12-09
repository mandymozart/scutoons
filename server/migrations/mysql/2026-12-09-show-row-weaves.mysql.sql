-- A show row stored as a weave (#1207, ONE-CANVAS unit 8; the plan: agents/research/redesign/unification/ONE-CANVAS.md):
-- the wires a row's cells' ports were joined by and the node view's canvas (groups, notes, folds, placed) move from the
-- row's own fields into its weave – `$.rows[*].wires` → `$.rows[*].weave.threads`, `$.rows[*].nodes` →
-- `$.rows[*].weave.canvas`, one pure JSON key move per row; the element shapes are untouched (the contract's Thread /
-- Canvas since #1206 u4; a stored thread carries no `home`). `fire`, `cells`, `addresses` and `where` stay fields of
-- the row (owner 2026-12-08: a cell is a slot; the weave is what was authored beside it). `spores` stays absent – empty
-- today, #1208 writes them. A row without `wires` and without `nodes` keeps its document; an all-empty weave is not
-- stored (deck/show/src/weave.rs), so a row whose wires and nodes are both empty arrays is left alone as well.
-- `Row` denies unknown fields (deck/show/src/document.rs), so the new code refuses an old document and an old deck
-- refuses the weave: this runs WITH the deploy (RULES E1/E2), nowhere shared before the push; plan_migrations counts
-- first, apply_migrations applies. No `SET SESSION` (an `other` statement would make this file "mixed" and
-- plan_migrations could not count it): JSON_ARRAYAGG stays within MariaDB's default group_concat_max_len (1 MB) –
-- a show version over 900 kB is left alone, so a cut-off aggregate can never be written.
-- Undo (see 2026-10-11-purge-legacy-copies): the touched versions are first COPIED into `entity_versions_legacy`
-- (same columns; the table exists since 2026-10-11 ran) – INSERT IGNORE copies no id twice, so a row already sitting
-- there from an earlier legacy migration keeps its older content (the undo would restore that one older version).
-- Undo of the move, on the legacy copies:
--   REPLACE INTO `entity_versions` SELECT l.* FROM `entity_versions_legacy` l
--   WHERE l.`kind` = 'show' AND EXISTS (SELECT 1 FROM JSON_TABLE(l.`json`, '$.rows[*]' COLUMNS (`rw` JSON PATH '$')) r
--       WHERE JSON_CONTAINS_PATH(r.`rw`, 'one', '$.wires') OR JSON_CONTAINS_PATH(r.`rw`, 'one', '$.nodes'));
-- Idempotent: after the move no row keeps `wires` or `nodes`, so the EXISTS guard is false and a second run changes 0
-- rows (the legacy INSERT IGNORE adds nothing either); the two statements are data-only, so plan_migrations dry-runs
-- them in a rolled-back transaction and names the rows.
-- One pass per show version (JSON_TABLE → JSON_ARRAYAGG in row order, as 2026-10-19-inline-scenes); JSON_EXTRACT(…, '$')
-- keeps each row JSON; writes are JSON_COMPACT.
-- Counted 2026-12-09, read-only, on the lane's own database scutoons_mistral_c built from server/db/prod-seed.sql
-- (never the database scutoons): 12 stored show versions of 6 shows, 37 row objects, 0 rows with `wires`, 0 with
-- `nodes` (the four demos in deck/demos/*.show.json hold 11 more rows, also 0/0) – the migration rewrites 0 seed rows;
-- its work is the format guarantee, not data rescue. The lane's dry run (rolled back) and apply on that database, plus
-- a fixture show it added (3 old-format rows: wires+nodes, wires only, plain), moved 2 rows to weave.threads and 1 to
-- weave.canvas byte-exactly – the plain row untouched, row order kept, the written document JSON_COMPACT and valid –
-- and a second run changed 0 rows; the undo (REPLACE from the legacy copy) restored the pre-move document. All in #1207.
-- Production (ONE-CANVAS' record): six shows, no wires, no groups – 0 rows expected; a non-zero count is reported in
-- the ticket, never silently migrated.

INSERT IGNORE INTO `entity_versions_legacy`
SELECT v.* FROM `entity_versions` v
WHERE v.`kind` = 'show' AND EXISTS (SELECT 1 FROM JSON_TABLE(v.`json`, '$.rows[*]' COLUMNS (`rw` JSON PATH '$')) r
    WHERE JSON_CONTAINS_PATH(r.`rw`, 'one', '$.wires') OR JSON_CONTAINS_PATH(r.`rw`, 'one', '$.nodes'));

UPDATE `entity_versions` c SET c.`json` = JSON_COMPACT(JSON_SET(c.`json`, '$.rows', JSON_EXTRACT((
    SELECT JSON_ARRAYAGG(JSON_EXTRACT(
        CASE WHEN JSON_CONTAINS_PATH(j.`rw`, 'one', '$.wires') OR JSON_CONTAINS_PATH(j.`rw`, 'one', '$.nodes')
            THEN JSON_SET(JSON_REMOVE(j.`rw`, '$.wires', '$.nodes'), '$.weave',
                CASE WHEN JSON_CONTAINS_PATH(j.`rw`, 'one', '$.wires') AND JSON_CONTAINS_PATH(j.`rw`, 'one', '$.nodes')
                    THEN JSON_OBJECT('threads', JSON_EXTRACT(j.`rw`, '$.wires'), 'canvas', JSON_EXTRACT(j.`rw`, '$.nodes'))
                    WHEN JSON_CONTAINS_PATH(j.`rw`, 'one', '$.wires')
                    THEN JSON_OBJECT('threads', JSON_EXTRACT(j.`rw`, '$.wires'))
                    ELSE JSON_OBJECT('canvas', JSON_EXTRACT(j.`rw`, '$.nodes')) END)
            ELSE j.`rw` END, '$') ORDER BY j.`ord`)
    FROM JSON_TABLE(c.`json`, '$.rows[*]' COLUMNS (`ord` FOR ORDINALITY, `rw` JSON PATH '$')) j), '$')))
WHERE c.`kind` = 'show' AND LENGTH(c.`json`) < 900000 AND EXISTS (SELECT 1 FROM JSON_TABLE(c.`json`, '$.rows[*]' COLUMNS (`rw` JSON PATH '$')) r
    WHERE JSON_CONTAINS_PATH(r.`rw`, 'one', '$.wires') OR JSON_CONTAINS_PATH(r.`rw`, 'one', '$.nodes'));
