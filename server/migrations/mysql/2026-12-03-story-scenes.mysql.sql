-- One model (#1085, epic #1069 stage C; agents/research/redesign/unification/MODEL.md §3, §4, §8; owner 2026-12-02 "One model !"):
-- a chapter's `groups` become story scenes, `scenes`, each holding its representations; the storyboard document becomes
-- the blocking (a `scene:` row per storyboard scene), the script piece and the story scene's shots. Every stored chapter
-- version moves (drafts, published, history), so a restore keeps what it showed. The shape: deck/space/src/story.rs.
-- 1. Story scenes from groups: neighbouring groups of one script scene form one story scene – the newest storyboard's
--    scene where its group labels name the group, else the number of a `scene-<n>` id (`scene-10`, `scene-10-b`); any
--    other group stands alone. Only neighbours are gathered, so the reading order cannot change.
--    Ids: `story-<n>` (n the script scene); a group alone without a number, or a later run of a number already used,
--    `story-<its first group's id>` (`story-keyvisual`). Ids stay unique per chapter.
-- 2. Webtoon scenes: each group becomes `{ kind: webtoon, ... }` inside its story scene, its fields as they are, its id
--    (its address `chapter:<n>.<id>`) kept; the webtoon picks every one, in today's order.
-- 3. The blocking: per scene of a chapter's newest storyboard, one row `scene:<toon>-<chapter>-<n>-blocking` (format 2,
--    version 1, the storyboard row's status, a `space` node to stage it): the cast becomes holders (a registry character by
--    `character:<id>.<persona>.<look>`; a further persona of a character already on the stage – a character stands on a
--    stage once – and a figure without one a placeholder carrying its persona or its words), the first location the
--    scene's location (a placeholder carrying the place; `location:` rows don't exist yet), each shot a camera shot of
--    the same id – from its stored camera (eye and aim) or else from its size and angle as the storyboard's 3D view drew
--    it (creator storyboard/render/scene.ts `shotCamera`: distance by size, eye height and tilt by angle, the tilt of a
--    vertical move, top-down, the field of view by the frame's shape) – and each recorded handheld take a `take` move
--    ending on its shot, id `<shot>-<take>`: the samples between the take's in and out, the eye scaled, the look's yaw and
--    pitch from the phone's rotation as space/dop/take.rs reads it, seconds from the first. The story scene lists the
--    row as `story-<n>-blocking`.
-- 4. The script: a piece `story-<n>-script`, `season-script:<toon>:<season>` (the season whose sequence lists the
--    chapter) and the scene number. The storyboard names `script:<toon>:de`, which doesn't exist.
-- 5. Shots: the storyboard's shots, in order, become the story scene's `shots`, their fields as they are; `camera` names
--    the camera shot, the takes moved into the blocking. The scene's heading becomes its title (`de`); the locations after
--    the first and the storyboard's notes become the story scene's `notes` for a person to place (owner 2026-12-03, Q7).
-- 6. The canon: the blocking where there is one, else the first webtoon scene.
-- 7. Based on: every webtoon scene of a story scene with a blocking is based on it, `seen` 1, every kind on ask (the
--    default, so not written; owner 2026-12-03, Q6).
-- 8. The storyboard rows move to `entity_versions_legacy` (readable, no longer loaded; as 2026-10-19-inline-scenes).
--    Undo of the move: INSERT INTO entity_versions SELECT * FROM entity_versions_legacy WHERE kind = 'storyboard';
-- Nothing else is touched. Not carried (readable in the legacy rows): a storyboard scene's default light, a storyboard
-- group's own renderer and events (the chapter's groups are the webtoon).
-- Readers: the API and the reader read `scenes` with #1086; this file reaches production only with it (C7, #1087).
-- Dry run: plan_migrations counts each statement's rows (a data-only file). On the 2026-11-23 seed (MODEL.md §4): 14
-- blocking rows; 174 chapter versions (838 groups into 732 story scenes; slices unchanged; a local DB adds the sandbox toon's
-- 2); 7 storyboard versions to legacy and out of entity_versions.
-- Test (after): SELECT COUNT(*) FROM entity_versions WHERE kind = 'chapter' AND JSON_EXTRACT(json, '$.groups') IS NOT NULL;
--   → 0; kind = 'storyboard' → 0. Idempotent: a chapter with `scenes` is skipped, an existing blocking row is not made
--   again, a storyboard already in legacy is not copied twice (server/tests/Unit/Domain/StoryScenesMigrationTest.php).
-- The core reads the result back: deck-space story.rs `migrated_story_rows_read_back` (ignored; over an export of the rows).

SET @story_scenes = 1, SESSION group_concat_max_len = 1073741824;

INSERT INTO `entity_versions` (`entity_key`, `kind`, `toon`, `locale`, `json`, `author`, `created_at`, `status`, `message`)
SELECT CONCAT('scene:', b.`bid`), 'scene', b.`toon`, NULL, JSON_COMPACT(
        IF(cs.`shots` IS NULL, b.`doc2`, JSON_SET(b.`doc2`, '$.camera', IF(mv.`moves` IS NULL,
            JSON_OBJECT('shot', JSON_EXTRACT(cs.`shots`, '$')),
            JSON_OBJECT('shot', JSON_EXTRACT(cs.`shots`, '$'), 'move', JSON_EXTRACT(mv.`moves`, '$')))))),
    NULL, UTC_TIMESTAMP(), b.`status`, 'The storyboard scene as a blocking (migration 2026-12-03-story-scenes)'
FROM (
    SELECT d.`sbid`, d.`sidx`, d.`bid`, d.`toon`, d.`status`,
        CAST(IF(h.`holders` IS NULL, d.`doc1`, JSON_SET(d.`doc1`, '$.holder', JSON_EXTRACT(h.`holders`, '$'))) AS CHAR(16777215)) AS `doc2`
    FROM (
        SELECT c.`sbid`, c.`sidx`, c.`bid`, c.`toon`, c.`status`,
            CAST(IF(c.`lref` IS NULL, JSON_OBJECT('format', 2, 'id', c.`bid`, 'version', 1, 'toons', JSON_ARRAY(c.`toon`), 'node', JSON_ARRAY(JSON_OBJECT('id', 'space', 'kind', 'space'))),
                JSON_OBJECT('format', 2, 'id', c.`bid`, 'version', 1, 'toons', JSON_ARRAY(c.`toon`), 'node', JSON_ARRAY(JSON_OBJECT('id', 'space', 'kind', 'space')),
                    'location', JSON_OBJECT('id', c.`lref`, 'fill', JSON_OBJECT('kind', JSON_ARRAY('location')),
                        'label', JSON_OBJECT('de', COALESCE(CONCAT('place:', c.`lplace`, IF(c.`ltime` IS NULL, '', CONCAT(' (', c.`ltime`, ')'))), c.`lnew`, c.`lref`))))) AS CHAR(16777215)) AS `doc1`
        FROM (
            SELECT s.`id` AS `sbid`, x.`sidx`, s.`status`,
                SUBSTRING_INDEX(SUBSTRING_INDEX(s.`entity_key`, ':', 2), ':', -1) AS `toon`,
                CONCAT(SUBSTRING_INDEX(SUBSTRING_INDEX(s.`entity_key`, ':', 2), ':', -1), '-', SUBSTRING_INDEX(s.`entity_key`, ':', -1), '-', x.`sc`, '-blocking') AS `bid`,
                x.`lref`, x.`lplace`, x.`ltime`, x.`lnew`
            FROM `entity_versions` s,
                JSON_TABLE(s.`json`, '$.scenes[*]' COLUMNS (`sidx` FOR ORDINALITY, `sc` INT PATH '$.source.scene',
                    `lref` VARCHAR(191) PATH '$.locations[0].ref', `lplace` VARCHAR(191) PATH '$.locations[0].place',
                    `ltime` VARCHAR(191) PATH '$.locations[0].time', `lnew` VARCHAR(500) PATH '$.locations[0].new')) x
            WHERE s.`kind` = 'storyboard' AND x.`sc` IS NOT NULL
              AND s.`id` = (SELECT MAX(n.`id`) FROM `entity_versions` n WHERE n.`kind` = 'storyboard' AND n.`entity_key` = s.`entity_key`)
        ) c
    ) d
    LEFT JOIN (
        SELECT x.`sbid`, x.`sidx`, JSON_ARRAYAGG(CASE
                WHEN x.`ch` IS NULL THEN JSON_OBJECT('id', x.`ref`, 'fill', JSON_OBJECT('kind', JSON_ARRAY('character')), 'label', JSON_OBJECT('de', COALESCE(x.`nw`, x.`ref`)))
                WHEN x.`nth` = 1 THEN JSON_OBJECT('id', x.`ref`, 'ref', x.`filler`)
                ELSE JSON_OBJECT('id', x.`ref`, 'fill', JSON_OBJECT('kind', JSON_ARRAY(IF(x.`persona` IS NULL, 'character', IF(x.`look` IS NULL, 'persona', 'look'))),
                    'ref', JSON_ARRAY(x.`filler`)), 'label', JSON_OBJECT('de', x.`ref`)) END
            ORDER BY x.`cord`) AS `holders`
        FROM (
            SELECT s.`id` AS `sbid`, y.*,
                CONCAT('character:', y.`ch`, IF(y.`persona` IS NULL, '', CONCAT('.', y.`persona`, IF(y.`look` IS NULL, '', CONCAT('.', y.`look`))))) AS `filler`,
                ROW_NUMBER() OVER (PARTITION BY s.`id`, y.`sidx`, y.`ch` ORDER BY y.`cord`) AS `nth`
            FROM `entity_versions` s,
                JSON_TABLE(s.`json`, '$.scenes[*]' COLUMNS (`sidx` FOR ORDINALITY, NESTED PATH '$.cast[*]' COLUMNS (`cord` FOR ORDINALITY,
                    `ref` VARCHAR(191) PATH '$.ref', `ch` VARCHAR(191) PATH '$.character', `persona` VARCHAR(191) PATH '$.persona',
                    `look` VARCHAR(191) PATH '$.look', `nw` VARCHAR(500) PATH '$.new'))) y
            WHERE s.`kind` = 'storyboard' AND y.`ref` IS NOT NULL
              AND s.`id` = (SELECT MAX(n.`id`) FROM `entity_versions` n WHERE n.`kind` = 'storyboard' AND n.`entity_key` = s.`entity_key`)
        ) x
        GROUP BY x.`sbid`, x.`sidx`
    ) h ON h.`sbid` = d.`sbid` AND h.`sidx` = d.`sidx`
) b
LEFT JOIN (
    SELECT k.`sbid`, k.`sidx`, JSON_ARRAYAGG(JSON_OBJECT('id', k.`sid`,
            'target', JSON_ARRAY(ROUND(k.`ax`, 4), ROUND(k.`ay`, 4), ROUND(k.`az`, 4)),
            'yaw', ROUND(k.`yaw`, 3), 'pitch', ROUND(k.`pitch`, 3), 'distance', ROUND(k.`dist`, 4),
            'lens', JSON_OBJECT('focal', ROUND(12 / TAN(RADIANS(k.`vfov`) / 2), 2)))
        ORDER BY k.`gord`, k.`sord`) AS `shots`
    FROM (
        SELECT p.`sbid`, p.`sidx`, p.`gord`, p.`sord`, p.`sid`, p.`vfov`,
            IF(p.`free`, p.`tx`, p.`ex` - SIN(RADIANS(p.`yw`)) * COS(RADIANS(p.`pt`)) * p.`d`) AS `ax`,
            IF(p.`free`, p.`ty`, p.`ey` + SIN(RADIANS(p.`pt`)) * p.`d`) AS `ay`,
            IF(p.`free`, p.`tz`, p.`ez` - COS(RADIANS(p.`yw`)) * COS(RADIANS(p.`pt`)) * p.`d`) AS `az`,
            IF(p.`free`, DEGREES(ATAN2(p.`px` - p.`tx`, p.`pz` - p.`tz`)), p.`yw`) AS `yaw`,
            IF(p.`free`, DEGREES(ASIN(LEAST(1, GREATEST(-1, (p.`py` - p.`ty`) / p.`fd`)))), -p.`pt`) AS `pitch`,
            IF(p.`free`, p.`fd`, p.`d`) AS `dist`
        FROM (
            SELECT q.*, SIN(RADIANS(q.`yw`)) * q.`d` AS `ex`, q.`camy` AS `ey`, COS(RADIANS(q.`yw`)) * q.`d` AS `ez`
            FROM (
                SELECT r.*,
                    r.`px` IS NOT NULL AND r.`py` IS NOT NULL AND r.`pz` IS NOT NULL AND r.`tx` IS NOT NULL AND r.`ty` IS NOT NULL AND r.`tz` IS NOT NULL
                        AND (r.`px` - r.`tx`) * (r.`px` - r.`tx`) + (r.`py` - r.`ty`) * (r.`py` - r.`ty`) + (r.`pz` - r.`tz`) * (r.`pz` - r.`tz`) > 0.0025 AS `free`,
                    SQRT((r.`px` - r.`tx`) * (r.`px` - r.`tx`) + (r.`py` - r.`ty`) * (r.`py` - r.`ty`) + (r.`pz` - r.`tz`) * (r.`pz` - r.`tz`)) AS `fd`,
                    COALESCE(r.`cyaw`, 0) AS `yw`,
                    COALESCE(r.`cdist`, CASE r.`size` WHEN 'ecu' THEN 0.9 WHEN 'cu' THEN 1.6 WHEN 'mcu' THEN 2.4 WHEN 'medium' THEN 3.5
                        WHEN 'full' THEN 6 WHEN 'wide' THEN 11 WHEN 'ews' THEN 24 ELSE 7 END) AS `d`,
                    COALESCE(r.`cheight`, IF(r.`proj` = 'top-down', 24, CASE r.`angle` WHEN 'high' THEN 5 WHEN 'low' THEN 0.45 WHEN 'bird' THEN 22
                        WHEN 'worm' THEN 0.12 ELSE 1.55 END)) AS `camy`,
                    LEAST(89.9, GREATEST(-89.9, COALESCE(r.`cpitch`, IF(r.`proj` = 'top-down', -89.9, CASE r.`angle` WHEN 'high' THEN -24
                        WHEN 'low' THEN 12 WHEN 'bird' THEN -78 WHEN 'worm' THEN 30 ELSE 0 END)
                        + IF(r.`fmt` = 'vertical' AND r.`mv` IN ('tilt-down', 'fall', 'descend', 'reveal') AND COALESCE(r.`angle`, '') <> 'bird', -8, 0)
                        + IF(r.`fmt` = 'vertical' AND r.`mv` IN ('tilt-up', 'climb'), 10, 0)))) AS `pt`,
                    COALESCE(r.`fov`, LEAST(150, DEGREES(2 * ATAN(TAN(RADIANS(25)) * IF(r.`fmt` = 'loop360' OR r.`proj` = 'polar' OR r.`aw` IS NULL OR r.`aw` <= 0,
                        1, GREATEST(1, (r.`ah` / r.`aw`) / (16 / 9))))))) AS `vfov`
                FROM (
                    SELECT s.`id` AS `sbid`, x.`sidx`, x.`gord`, x.`sord`, x.`sid`, x.`size`, x.`angle`, x.`mv`, x.`proj`, x.`fmt`,
                        IF(x.`aspect` REGEXP '^[0-9.]+:[0-9.]+$', SUBSTRING_INDEX(x.`aspect`, ':', 1) + 0, NULL) AS `aw`,
                        IF(x.`aspect` REGEXP '^[0-9.]+:[0-9.]+$', SUBSTRING_INDEX(x.`aspect`, ':', -1) + 0, NULL) AS `ah`,
                        x.`px`, x.`py`, x.`pz`, x.`tx`, x.`ty`, x.`tz`, x.`fov`, x.`cdist`, x.`cheight`, x.`cpitch`, x.`cyaw`
                    FROM `entity_versions` s,
                        JSON_TABLE(s.`json`, '$.scenes[*]' COLUMNS (`sidx` FOR ORDINALITY,
                            NESTED PATH '$.groups[*]' COLUMNS (`gord` FOR ORDINALITY,
                                NESTED PATH '$.shots[*]' COLUMNS (`sord` FOR ORDINALITY, `sid` VARCHAR(191) PATH '$.id',
                                    `size` VARCHAR(32) PATH '$.shot.size', `angle` VARCHAR(32) PATH '$.shot.angle', `mv` VARCHAR(32) PATH '$.move',
                                    `proj` VARCHAR(32) PATH '$.projection', `fmt` VARCHAR(32) PATH '$.format', `aspect` VARCHAR(32) PATH '$.aspect',
                                    `px` DOUBLE PATH '$.camera.pos[0]', `py` DOUBLE PATH '$.camera.pos[1]', `pz` DOUBLE PATH '$.camera.pos[2]',
                                    `tx` DOUBLE PATH '$.camera.target[0]', `ty` DOUBLE PATH '$.camera.target[1]', `tz` DOUBLE PATH '$.camera.target[2]',
                                    `fov` DOUBLE PATH '$.camera.fov', `cdist` DOUBLE PATH '$.camera.dist', `cheight` DOUBLE PATH '$.camera.height',
                                    `cpitch` DOUBLE PATH '$.camera.pitch', `cyaw` DOUBLE PATH '$.camera.yaw')))) x
                    WHERE s.`kind` = 'storyboard' AND x.`sid` IS NOT NULL
                      AND s.`id` = (SELECT MAX(n.`id`) FROM `entity_versions` n WHERE n.`kind` = 'storyboard' AND n.`entity_key` = s.`entity_key`)
                ) r
            ) q
        ) p
    ) k
    GROUP BY k.`sbid`, k.`sidx`
) cs ON cs.`sbid` = b.`sbid` AND cs.`sidx` = b.`sidx`
LEFT JOIN (
    SELECT t.`sbid`, t.`sidx`, JSON_ARRAYAGG(JSON_EXTRACT(t.`move`, '$') ORDER BY t.`gord`, t.`sord`, t.`tord`) AS `moves`
    FROM (
        SELECT y.`sbid`, y.`sidx`, y.`gord`, y.`sord`, y.`tord`,
            JSON_OBJECT('id', CONCAT(y.`sid`, '-', y.`tid`), 'to', y.`sid`, 'kind', 'take',
                'length', JSON_OBJECT('seconds', ROUND(MAX(y.`t` - y.`t0`), 4)), 'ease', 'linear',
                'take', JSON_OBJECT('key', JSON_ARRAYAGG(JSON_OBJECT(
                    'at', JSON_ARRAY(ROUND(y.`px` * y.`sc`, 4), ROUND(y.`py` * y.`sc`, 4), ROUND(y.`pz` * y.`sc`, 4)),
                    'yaw', ROUND(DEGREES(ATAN2(y.`bx`, y.`bz`)), 3),
                    'pitch', ROUND(DEGREES(ASIN(LEAST(1, GREATEST(-1, y.`by` / SQRT(y.`bx` * y.`bx` + y.`by` * y.`by` + y.`bz` * y.`bz`))))), 3),
                    'time', JSON_OBJECT('seconds', ROUND(y.`t` - y.`t0`, 4))) ORDER BY y.`mord`))) AS `move`
        FROM (
            SELECT w.*,
                2 * (w.`qx` * w.`qz` + w.`qw` * w.`qy`) / w.`qn` AS `bx`,
                2 * (w.`qy` * w.`qz` - w.`qw` * w.`qx`) / w.`qn` AS `by`,
                1 - 2 * (w.`qx` * w.`qx` + w.`qy` * w.`qy`) / w.`qn` AS `bz`
            FROM (
                SELECT v.*, v.`qx` * v.`qx` + v.`qy` * v.`qy` + v.`qz` * v.`qz` + v.`qw` * v.`qw` AS `qn`,
                    COALESCE(NULLIF(v.`scale`, 0), 1) AS `sc`,
                    MIN(v.`t`) OVER (PARTITION BY v.`sbid`, v.`sidx`, v.`gord`, v.`sord`, v.`tord`) AS `t0`,
                    MAX(v.`t`) OVER (PARTITION BY v.`sbid`, v.`sidx`, v.`gord`, v.`sord`, v.`tord` ORDER BY v.`mord` ROWS BETWEEN UNBOUNDED PRECEDING AND 1 PRECEDING) AS `before`
                FROM (
                    SELECT s.`id` AS `sbid`, x.*
                    FROM `entity_versions` s,
                        JSON_TABLE(s.`json`, '$.scenes[*]' COLUMNS (`sidx` FOR ORDINALITY,
                            NESTED PATH '$.groups[*]' COLUMNS (`gord` FOR ORDINALITY,
                                NESTED PATH '$.shots[*]' COLUMNS (`sord` FOR ORDINALITY, `sid` VARCHAR(191) PATH '$.id',
                                    NESTED PATH '$.takes.takes[*]' COLUMNS (`tord` FOR ORDINALITY, `tid` VARCHAR(191) PATH '$.id',
                                        `tin` DOUBLE PATH '$.in', `tout` DOUBLE PATH '$.out', `scale` DOUBLE PATH '$.scale',
                                        NESTED PATH '$.samples[*]' COLUMNS (`mord` FOR ORDINALITY, `t` DOUBLE PATH '$.t',
                                            `px` DOUBLE PATH '$.position[0]', `py` DOUBLE PATH '$.position[1]', `pz` DOUBLE PATH '$.position[2]',
                                            `qx` DOUBLE PATH '$.quaternion[0]', `qy` DOUBLE PATH '$.quaternion[1]',
                                            `qz` DOUBLE PATH '$.quaternion[2]', `qw` DOUBLE PATH '$.quaternion[3]')))))) x
                    WHERE s.`kind` = 'storyboard' AND x.`t` IS NOT NULL AND x.`tid` IS NOT NULL
                      AND x.`px` IS NOT NULL AND x.`py` IS NOT NULL AND x.`pz` IS NOT NULL
                      AND x.`qx` IS NOT NULL AND x.`qy` IS NOT NULL AND x.`qz` IS NOT NULL AND x.`qw` IS NOT NULL
                      AND x.`t` >= COALESCE(x.`tin`, x.`t`) AND x.`t` <= COALESCE(x.`tout`, x.`t`)
                      AND s.`id` = (SELECT MAX(n.`id`) FROM `entity_versions` n WHERE n.`kind` = 'storyboard' AND n.`entity_key` = s.`entity_key`)
                ) v
            ) w
            WHERE w.`qn` > 0 AND (w.`before` IS NULL OR w.`t` > w.`before`)
        ) y
        GROUP BY y.`sbid`, y.`sidx`, y.`gord`, y.`sord`, y.`tord`, y.`sid`, y.`tid`
        HAVING COUNT(*) >= 2
    ) t
    GROUP BY t.`sbid`, t.`sidx`
) mv ON mv.`sbid` = b.`sbid` AND mv.`sidx` = b.`sidx`
WHERE NOT EXISTS (SELECT 1 FROM `entity_versions` e WHERE e.`kind` = 'scene' AND e.`entity_key` = CONCAT('scene:', b.`bid`));


UPDATE `entity_versions` c
SET c.`json` = JSON_COMPACT(JSON_SET(JSON_REMOVE(c.`json`, '$.groups'), '$.scenes', COALESCE(JSON_EXTRACT((
    SELECT JSON_ARRAYAGG(JSON_EXTRACT(st.`obj`, '$') ORDER BY st.`run`)
    FROM (
        SELECT r.`cid`, r.`run`, CAST(IF(r.`notes` IS NULL, r.`o2`, JSON_SET(r.`o2`, '$.notes', r.`notes`)) AS CHAR(16777215)) AS `obj`
        FROM (
            SELECT q.`cid`, q.`run`, q.`notes`,
                CAST(IF(q.`shots` IS NULL, q.`o1`, JSON_SET(q.`o1`, '$.shots', JSON_EXTRACT(q.`shots`, '$'))) AS CHAR(16777215)) AS `o2`
            FROM (
                SELECT s.`cid`, s.`run`, t.`notes`, t.`shots`,
                    CAST(JSON_SET(
                        IF(t.`heading` IS NULL, JSON_OBJECT('id', s.`sid`), JSON_OBJECT('id', s.`sid`, 'title', JSON_OBJECT('de', t.`heading`))),
                        '$.canon', IF(t.`sc` IS NULL, s.`fgid`, CONCAT(s.`sid`, '-blocking')),
                        '$.representations', IF(t.`sc` IS NULL, JSON_EXTRACT(s.`reps`, '$'), JSON_MERGE_PRESERVE(
                            IF(t.`script` IS NULL,
                                JSON_ARRAY(JSON_OBJECT('kind', 'scene', 'id', CONCAT(s.`sid`, '-blocking'), 'ref', t.`bref`)),
                                JSON_ARRAY(JSON_OBJECT('kind', 'script', 'id', CONCAT(s.`sid`, '-script'), 'ref', t.`script`, 'scene', t.`sc`),
                                    JSON_OBJECT('kind', 'scene', 'id', CONCAT(s.`sid`, '-blocking'), 'ref', t.`bref`))),
                            JSON_EXTRACT(s.`reps`, '$'))),
                        '$.picks', JSON_EXTRACT(s.`picks`, '$')) AS CHAR(16777215)) AS `o1`
                FROM (
                    SELECT g.`cid`, g.`ck`, g.`run`, MIN(g.`sid`) AS `sid`, MIN(g.`fgid`) AS `fgid`, MAX(g.`rsc`) AS `rsc`,
                        JSON_ARRAYAGG(JSON_MERGE_PRESERVE(
                            IF(g.`rsc` IS NULL, JSON_OBJECT('kind', 'webtoon', 'id', g.`gid`),
                                JSON_OBJECT('kind', 'webtoon', 'id', g.`gid`, 'based', JSON_OBJECT('on', CONCAT(g.`sid`, '-blocking'), 'seen', 1))),
                            JSON_REMOVE(g.`grp`, '$.id')) ORDER BY g.`ord`) AS `reps`,
                        JSON_ARRAYAGG(JSON_OBJECT('by', 'webtoon', 'rep', g.`gid`) ORDER BY g.`ord`) AS `picks`
                    FROM (
                        SELECT g3.*, IF(g3.`k` IS NOT NULL AND g3.`run` = g3.`krun`, CONCAT('story-', g3.`k`), CONCAT('story-', g3.`fgid`)) AS `sid`
                        FROM (
                            SELECT g2.*, MIN(g2.`run`) OVER (PARTITION BY g2.`cid`, g2.`k`) AS `krun`,
                                FIRST_VALUE(g2.`gid`) OVER (PARTITION BY g2.`cid`, g2.`run` ORDER BY g2.`ord`) AS `fgid`,
                                MAX(g2.`lsc`) OVER (PARTITION BY g2.`cid`, g2.`run`) AS `rsc`
                            FROM (
                                SELECT g1.*, SUM(IF(g1.`k` IS NULL OR g1.`pk` IS NULL OR g1.`k` <> g1.`pk`, 1, 0))
                                    OVER (PARTITION BY g1.`cid` ORDER BY g1.`ord` ROWS UNBOUNDED PRECEDING) AS `run`
                                FROM (
                                    SELECT g0.*, LAG(g0.`k`) OVER (PARTITION BY g0.`cid` ORDER BY g0.`ord`) AS `pk`
                                    FROM (
                                        SELECT c2.`id` AS `cid`, c2.`entity_key` AS `ck`, g.`ord`, g.`gid`, g.`grp`, l.`sc` AS `lsc`,
                                            COALESCE(l.`sc`, IF(g.`gid` REGEXP '^scene-[0-9]+(-|$)', CAST(REGEXP_SUBSTR(g.`gid`, '[0-9]+') AS UNSIGNED), NULL)) AS `k`
                                        FROM `entity_versions` c2
                                        CROSS JOIN JSON_TABLE(c2.`json`, '$.groups[*]' COLUMNS (`ord` FOR ORDINALITY, `gid` VARCHAR(191) PATH '$.id', `grp` JSON PATH '$')) g
                                        LEFT JOIN (
                                            SELECT CONCAT('chapter:', SUBSTRING(s.`entity_key`, 12)) AS `ck`, x.`label`, MIN(x.`sc`) AS `sc`
                                            FROM `entity_versions` s,
                                                JSON_TABLE(s.`json`, '$.scenes[*]' COLUMNS (`sc` INT PATH '$.source.scene',
                                                    NESTED PATH '$.groups[*]' COLUMNS (`label` VARCHAR(191) PATH '$.label'))) x
                                            WHERE s.`kind` = 'storyboard' AND x.`sc` IS NOT NULL AND x.`label` IS NOT NULL
                                              AND s.`id` = (SELECT MAX(n.`id`) FROM `entity_versions` n WHERE n.`kind` = 'storyboard' AND n.`entity_key` = s.`entity_key`)
                                            GROUP BY `ck`, x.`label`
                                        ) l ON l.`ck` = c2.`entity_key` AND l.`label` = g.`gid`
                                        WHERE c2.`kind` = 'chapter' AND JSON_VALID(c2.`json`) AND JSON_TYPE(JSON_EXTRACT(c2.`json`, '$.groups')) = 'ARRAY'
                                          AND JSON_EXTRACT(c2.`json`, '$.scenes') IS NULL
                                    ) g0
                                ) g1
                            ) g2
                        ) g3
                    ) g
                    GROUP BY g.`cid`, g.`ck`, g.`run`
                ) s
                LEFT JOIN (
                    SELECT CONCAT('chapter:', SUBSTRING(s.`entity_key`, 12)) AS `ck`, x.`sc`, x.`heading`,
                        CONCAT('scene:', SUBSTRING_INDEX(SUBSTRING_INDEX(s.`entity_key`, ':', 2), ':', -1), '-', SUBSTRING_INDEX(s.`entity_key`, ':', -1), '-', x.`sc`, '-blocking') AS `bref`,
                        (SELECT CONCAT('season-script:', SUBSTRING(se.`entity_key`, 8)) FROM `entity_versions` se
                            WHERE se.`kind` = 'season' AND se.`entity_key` LIKE CONCAT('season:', SUBSTRING_INDEX(SUBSTRING_INDEX(s.`entity_key`, ':', 2), ':', -1), ':%')
                              AND se.`id` = (SELECT MAX(m.`id`) FROM `entity_versions` m WHERE m.`entity_key` = se.`entity_key`)
                              AND JSON_CONTAINS(JSON_EXTRACT(se.`json`, '$.sequence[*].number'), SUBSTRING_INDEX(s.`entity_key`, ':', -1))
                            ORDER BY se.`entity_key` LIMIT 1) AS `script`,
                        st.`shots`,
                        NULLIF(CONCAT_WS('\n', IF(nt.`locs` IS NULL, NULL, CONCAT('Locations to place: ', nt.`locs`)), nt.`notes`), '') AS `notes`
                    FROM `entity_versions` s
                    CROSS JOIN JSON_TABLE(s.`json`, '$.scenes[*]' COLUMNS (`sidx` FOR ORDINALITY, `sc` INT PATH '$.source.scene', `heading` VARCHAR(500) PATH '$.source.heading')) x
                    LEFT JOIN (
                        SELECT s2.`id` AS `sbid`, y.`sidx`,
                            JSON_ARRAYAGG(JSON_SET(JSON_REMOVE(y.`shot`, '$.camera', '$.takes'), '$.camera', y.`sid`) ORDER BY y.`gord`, y.`sord`) AS `shots`
                        FROM `entity_versions` s2,
                            JSON_TABLE(s2.`json`, '$.scenes[*]' COLUMNS (`sidx` FOR ORDINALITY,
                                NESTED PATH '$.groups[*]' COLUMNS (`gord` FOR ORDINALITY,
                                    NESTED PATH '$.shots[*]' COLUMNS (`sord` FOR ORDINALITY, `sid` VARCHAR(191) PATH '$.id', `shot` JSON PATH '$')))) y
                        WHERE s2.`kind` = 'storyboard' AND y.`sid` IS NOT NULL
                        GROUP BY s2.`id`, y.`sidx`
                    ) st ON st.`sbid` = s.`id` AND st.`sidx` = x.`sidx`
                    LEFT JOIN (
                        SELECT s3.`id` AS `sbid`, z.`sidx`,
                            GROUP_CONCAT(IF(z.`lord` > 1, CONCAT(z.`lref`, ' = ', COALESCE(CONCAT('place:', z.`lplace`), z.`lnew`, '?'),
                                IF(z.`ltime` IS NULL, '', CONCAT(' (', z.`ltime`, ')'))), NULL) ORDER BY z.`lord` SEPARATOR ', ') AS `locs`,
                            GROUP_CONCAT(z.`note` ORDER BY z.`nord` SEPARATOR '\n') AS `notes`
                        FROM `entity_versions` s3,
                            JSON_TABLE(s3.`json`, '$.scenes[*]' COLUMNS (`sidx` FOR ORDINALITY,
                                NESTED PATH '$.locations[*]' COLUMNS (`lord` FOR ORDINALITY, `lref` VARCHAR(191) PATH '$.ref',
                                    `lplace` VARCHAR(191) PATH '$.place', `ltime` VARCHAR(191) PATH '$.time', `lnew` VARCHAR(500) PATH '$.new'),
                                NESTED PATH '$.notes[*]' COLUMNS (`nord` FOR ORDINALITY, `note` TEXT PATH '$'))) z
                        WHERE s3.`kind` = 'storyboard'
                        GROUP BY s3.`id`, z.`sidx`
                    ) nt ON nt.`sbid` = s.`id` AND nt.`sidx` = x.`sidx`
                    WHERE s.`kind` = 'storyboard' AND x.`sc` IS NOT NULL
                      AND s.`id` = (SELECT MAX(n.`id`) FROM `entity_versions` n WHERE n.`kind` = 'storyboard' AND n.`entity_key` = s.`entity_key`)
                ) t ON t.`ck` = s.`ck` AND t.`sc` = s.`rsc`
            ) q
        ) r
    ) st
    WHERE st.`cid` = c.`id`), '$'), JSON_ARRAY())))
WHERE c.`kind` = 'chapter' AND JSON_VALID(c.`json`) AND JSON_TYPE(JSON_EXTRACT(c.`json`, '$.groups')) = 'ARRAY'
  AND JSON_EXTRACT(c.`json`, '$.scenes') IS NULL;

INSERT INTO `entity_versions_legacy`
SELECT v.* FROM `entity_versions` v
WHERE v.`kind` = 'storyboard' AND NOT EXISTS (SELECT 1 FROM `entity_versions_legacy` l WHERE l.`id` = v.`id`);

DELETE FROM `entity_versions`
WHERE `kind` = 'storyboard' AND `id` IN (SELECT l.`id` FROM `entity_versions_legacy` l WHERE l.`kind` = 'storyboard');
