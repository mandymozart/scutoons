-- A shot's stored light becomes a light object of its scene (#1187, epic #1069 stage H; agents/research/redesign/
-- unification/MASTERS.md §4, owner 2026-12-07: a light is a scene object like any other, a light on a shot is "legacy
-- specialisation"). The stage read the storyboard's light from a story shot (`chapter.scenes[].shots[].light`, carried
-- by 2026-12-03-story-scenes) and from a camera shot (`scene.camera.shot[].light`, #1130); it now lights a scene by its
-- light items only (deck-space scene_parts.rs `PartContent::Light`, space/scene_look.rs `clay_light`).
-- 1. Light items: per version of every `scene:` row, per camera shot with a light – its own `light`, else the light of
--    the first story shot naming that camera (the story scenes in order, then their shots) in the newest version of a
--    chapter whose scene representation references the row – a key light `light-<shot>` and, where the light had a rim
--    (`rim`, a `back` key or `source: none`), a rim light `light-<shot>-rim`, both lighting that shot only (`shots`).
--    The light was drawn in the camera's horizontal frame (space/scene_look.rs before #1187): the key `azimuth`° around
--    the camera's yaw (else by `key`: back 180, right 90, front 0, left -90, else -45) and `elevation`° up (else top 90,
--    bottom -90, else by `height`: below -25, low 9, eye 22, high 50, overhead 84, else 30); here that direction becomes
--    the item's `turn` (XYZ Euler, its +Z toward the light), the camera's yaw added. The key: intensity 1 (0 for
--    `source: none`), `soft` when it was stored (0…1). The rim: behind the subject as the camera sees it, 0.3 up,
--    intensity √1.09. White, at the origin. The arithmetic is held to the old drawing by deck-space
--    space/scene_look.rs `a_stored_shot_light_carried_into_light_objects_lights_the_clay_as_before`.
--    Not made: a shot whose `light-<shot>` id is taken or would be no item id (lowercase letters, digits, '-', '_', at
--    most 64 with `-rim`); a camera shot only a base scene holds.
-- 2. The camera shots' `light` goes (every scene version).
-- 3. The story shots' `light` goes (every chapter version). What the lights said in words (`note`, `source`, `shadow`,
--    `accent`) stays readable in the storyboards (`entity_versions_legacy`, 2026-12-03-story-scenes).
-- Not touched: `scene_placement_publications.frozen_json` (frozen documents stay as published).
-- Idempotent: a second run finds no `light` on a shot and an item already there; nothing changes
-- (server/tests/Unit/Domain/ShotLightsMigrationTest.php).
-- Reaches production with the deck that reads light items (#1187); a deck before it ignores them and draws its own light.

SET SESSION group_concat_max_len = 1073741824;

UPDATE `entity_versions` e
JOIN (
    SELECT p.`eid`, JSON_ARRAYAGG(JSON_EXTRACT(p.`part`, '$') ORDER BY p.`cord`, p.`rim`) AS `parts`
    FROM (
        SELECT m.`eid`, m.`cord`, 0 AS `rim`, CAST(JSON_MERGE_PATCH(
                JSON_OBJECT('id', CONCAT('light-', m.`cam`), 'kind', 'light', 'label', CONCAT('light of shot ', m.`cam`),
                    'turn', JSON_ARRAY(ROUND(DEGREES(ATAN2(-SIN(RADIANS(m.`el`)), COS(RADIANS(m.`yaw` + m.`az`)) * COS(RADIANS(m.`el`)))), 4),
                        ROUND(DEGREES(ASIN(SIN(RADIANS(m.`yaw` + m.`az`)) * COS(RADIANS(m.`el`)))), 4), 0),
                    'colour', JSON_ARRAY(1, 1, 1), 'intensity', IF(m.`dark`, 0, 1)),
                IF(m.`soft` IS NULL, JSON_OBJECT(), JSON_OBJECT('soft', LEAST(GREATEST(m.`soft`, 0), 1))),
                JSON_OBJECT('shots', JSON_ARRAY(m.`cam`))) AS CHAR(16777215)) AS `part`
        FROM (
            SELECT l.*,
                COALESCE(l.`azn`, CASE l.`kw` WHEN 'back' THEN 180 WHEN 'right' THEN 90 WHEN 'top-right' THEN 90 WHEN 'bottom-right' THEN 90
                    WHEN 'front' THEN 0 WHEN 'left' THEN -90 WHEN 'top-left' THEN -90 WHEN 'bottom-left' THEN -90 ELSE -45 END) AS `az`,
                COALESCE(l.`eln`, CASE WHEN l.`kw` = 'top' THEN 90 WHEN l.`kw` = 'bottom' THEN -90 WHEN l.`hw` = 'below' THEN -25
                    WHEN l.`hw` = 'low' THEN 9 WHEN l.`hw` = 'eye' THEN 22 WHEN l.`hw` = 'high' THEN 50 WHEN l.`hw` = 'overhead' THEN 84 ELSE 30 END) AS `el`,
                COALESCE(l.`sw` = 'none', 0) AS `dark`
            FROM (
                SELECT k.`eid`, k.`cord`, k.`cam`, k.`yaw`,
                    IF(JSON_TYPE(JSON_EXTRACT(k.`light`, '$.key')) = 'STRING', JSON_VALUE(k.`light`, '$.key'), NULL) AS `kw`,
                    IF(JSON_TYPE(JSON_EXTRACT(k.`light`, '$.height')) = 'STRING', JSON_VALUE(k.`light`, '$.height'), NULL) AS `hw`,
                    IF(JSON_TYPE(JSON_EXTRACT(k.`light`, '$.source')) = 'STRING', JSON_VALUE(k.`light`, '$.source'), NULL) AS `sw`,
                    IF(JSON_TYPE(JSON_EXTRACT(k.`light`, '$.azimuth')) IN ('INTEGER', 'DOUBLE'), CAST(JSON_VALUE(k.`light`, '$.azimuth') AS DOUBLE), NULL) AS `azn`,
                    IF(JSON_TYPE(JSON_EXTRACT(k.`light`, '$.elevation')) IN ('INTEGER', 'DOUBLE'), CAST(JSON_VALUE(k.`light`, '$.elevation') AS DOUBLE), NULL) AS `eln`,
                    IF(JSON_TYPE(JSON_EXTRACT(k.`light`, '$.soft')) IN ('INTEGER', 'DOUBLE'), CAST(JSON_VALUE(k.`light`, '$.soft') AS DOUBLE), NULL) AS `soft`
                FROM (
                    SELECT s.`eid`, s.`cord`, s.`cam`, s.`yaw`, COALESCE(s.`own`, st.`light`) AS `light`
                    FROM (
                        SELECT e1.`id` AS `eid`, e1.`entity_key` AS `ekey`, e1.`json` AS `doc`, c.`cord`, c.`cam`, c.`yaw`, c.`own`
                        FROM `entity_versions` e1
                        CROSS JOIN JSON_TABLE(e1.`json`, '$.camera.shot[*]' COLUMNS (`cord` FOR ORDINALITY,
                            `cam` VARCHAR(191) PATH '$.id', `yaw` DOUBLE PATH '$.yaw', `own` JSON PATH '$.light')) c
                        WHERE e1.`kind` = 'scene'
                    ) s
                    LEFT JOIN (
                        SELECT r.`ref`, r.`cam`, r.`light`
                        FROM (
                            SELECT SUBSTRING_INDEX(x.`ref`, '@', 1) AS `ref`, x.`cam`, x.`light`,
                                ROW_NUMBER() OVER (PARTITION BY SUBSTRING_INDEX(x.`ref`, '@', 1), x.`cam` ORDER BY x.`cid`, x.`sord`, x.`hord`) AS `n`
                            FROM (
                                SELECT c1.`id` AS `cid`, t.`sord`, t.`hord`, t.`cam`, t.`light`, rp.`ref`
                                FROM `entity_versions` c1
                                CROSS JOIN JSON_TABLE(c1.`json`, '$.scenes[*]' COLUMNS (`sord` FOR ORDINALITY, `reps` JSON PATH '$.representations',
                                    NESTED PATH '$.shots[*]' COLUMNS (`hord` FOR ORDINALITY, `cam` VARCHAR(191) PATH '$.camera', `light` JSON PATH '$.light'))) t
                                CROSS JOIN JSON_TABLE(t.`reps`, '$[*]' COLUMNS (`rkind` VARCHAR(32) PATH '$.kind', `ref` VARCHAR(255) PATH '$.ref')) rp
                                WHERE c1.`kind` = 'chapter' AND t.`light` IS NOT NULL AND t.`cam` IS NOT NULL AND rp.`rkind` = 'scene'
                                    AND c1.`id` = (SELECT MAX(c2.`id`) FROM `entity_versions` c2 WHERE c2.`kind` = 'chapter' AND c2.`entity_key` = c1.`entity_key`)
                            ) x
                        ) r
                        WHERE r.`n` = 1
                    ) st ON st.`ref` = s.`ekey` AND st.`cam` = s.`cam`
                    WHERE COALESCE(s.`own`, st.`light`) IS NOT NULL AND JSON_TYPE(COALESCE(s.`own`, st.`light`)) <> 'NULL'
                        AND s.`yaw` IS NOT NULL AND CONCAT('light-', s.`cam`, '-rim') REGEXP BINARY '^[a-z0-9][a-z0-9_-]*$'
                        AND CHAR_LENGTH(CONCAT('light-', s.`cam`, '-rim')) <= 64
                        AND NOT JSON_CONTAINS(COALESCE(JSON_EXTRACT(s.`doc`, '$.item[*].id'), JSON_ARRAY()), JSON_QUOTE(CONCAT('light-', s.`cam`)))
                ) k
            ) l
        ) m
        UNION ALL
        SELECT m.`eid`, m.`cord`, 1 AS `rim`, CAST(JSON_OBJECT('id', CONCAT('light-', m.`cam`, '-rim'), 'kind', 'light', 'label', CONCAT('rim of shot ', m.`cam`),
                'turn', JSON_ARRAY(ROUND(DEGREES(ATAN2(-SIN(ATAN(0.3)), COS(RADIANS(m.`yaw` + 180)) * COS(ATAN(0.3)))), 4),
                    ROUND(DEGREES(ASIN(SIN(RADIANS(m.`yaw` + 180)) * COS(ATAN(0.3)))), 4), 0),
                'colour', JSON_ARRAY(1, 1, 1), 'intensity', 1.044, 'shots', JSON_ARRAY(m.`cam`)) AS CHAR(16777215)) AS `part`
        FROM (
            SELECT k.`eid`, k.`cord`, k.`cam`, k.`yaw`
            FROM (
                SELECT s.`eid`, s.`cord`, s.`cam`, s.`yaw`, s.`doc`, COALESCE(s.`own`, st.`light`) AS `light`
                FROM (
                    SELECT e1.`id` AS `eid`, e1.`entity_key` AS `ekey`, e1.`json` AS `doc`, c.`cord`, c.`cam`, c.`yaw`, c.`own`
                    FROM `entity_versions` e1
                    CROSS JOIN JSON_TABLE(e1.`json`, '$.camera.shot[*]' COLUMNS (`cord` FOR ORDINALITY,
                        `cam` VARCHAR(191) PATH '$.id', `yaw` DOUBLE PATH '$.yaw', `own` JSON PATH '$.light')) c
                    WHERE e1.`kind` = 'scene'
                ) s
                LEFT JOIN (
                    SELECT r.`ref`, r.`cam`, r.`light`
                    FROM (
                        SELECT SUBSTRING_INDEX(x.`ref`, '@', 1) AS `ref`, x.`cam`, x.`light`,
                            ROW_NUMBER() OVER (PARTITION BY SUBSTRING_INDEX(x.`ref`, '@', 1), x.`cam` ORDER BY x.`cid`, x.`sord`, x.`hord`) AS `n`
                        FROM (
                            SELECT c1.`id` AS `cid`, t.`sord`, t.`hord`, t.`cam`, t.`light`, rp.`ref`
                            FROM `entity_versions` c1
                            CROSS JOIN JSON_TABLE(c1.`json`, '$.scenes[*]' COLUMNS (`sord` FOR ORDINALITY, `reps` JSON PATH '$.representations',
                                NESTED PATH '$.shots[*]' COLUMNS (`hord` FOR ORDINALITY, `cam` VARCHAR(191) PATH '$.camera', `light` JSON PATH '$.light'))) t
                            CROSS JOIN JSON_TABLE(t.`reps`, '$[*]' COLUMNS (`rkind` VARCHAR(32) PATH '$.kind', `ref` VARCHAR(255) PATH '$.ref')) rp
                            WHERE c1.`kind` = 'chapter' AND t.`light` IS NOT NULL AND t.`cam` IS NOT NULL AND rp.`rkind` = 'scene'
                                AND c1.`id` = (SELECT MAX(c2.`id`) FROM `entity_versions` c2 WHERE c2.`kind` = 'chapter' AND c2.`entity_key` = c1.`entity_key`)
                        ) x
                    ) r
                    WHERE r.`n` = 1
                ) st ON st.`ref` = s.`ekey` AND st.`cam` = s.`cam`
                WHERE COALESCE(s.`own`, st.`light`) IS NOT NULL AND JSON_TYPE(COALESCE(s.`own`, st.`light`)) <> 'NULL'
                    AND s.`yaw` IS NOT NULL AND CONCAT('light-', s.`cam`, '-rim') REGEXP BINARY '^[a-z0-9][a-z0-9_-]*$'
                    AND CHAR_LENGTH(CONCAT('light-', s.`cam`, '-rim')) <= 64
                    AND NOT JSON_CONTAINS(COALESCE(JSON_EXTRACT(s.`doc`, '$.item[*].id'), JSON_ARRAY()), JSON_QUOTE(CONCAT('light-', s.`cam`)))
            ) k
            WHERE (JSON_TYPE(JSON_EXTRACT(k.`light`, '$.source')) = 'STRING' AND JSON_VALUE(k.`light`, '$.source') = 'none')
                OR (JSON_TYPE(JSON_EXTRACT(k.`light`, '$.key')) = 'STRING' AND JSON_VALUE(k.`light`, '$.key') = 'back')
                OR (JSON_TYPE(JSON_EXTRACT(k.`light`, '$.rim')) = 'BOOLEAN' AND JSON_CONTAINS(JSON_EXTRACT(k.`light`, '$.rim'), 'true'))
        ) m
    ) p
    GROUP BY p.`eid`
) n ON n.`eid` = e.`id`
SET e.`json` = JSON_COMPACT(IF(JSON_TYPE(JSON_EXTRACT(e.`json`, '$.item')) = 'ARRAY',
    JSON_SET(e.`json`, '$.item', JSON_MERGE_PRESERVE(JSON_EXTRACT(e.`json`, '$.item'), JSON_EXTRACT(n.`parts`, '$'))),
    JSON_SET(e.`json`, '$.item', JSON_EXTRACT(n.`parts`, '$'))));


UPDATE `entity_versions` e
JOIN (
    SELECT e1.`id`, JSON_ARRAYAGG(JSON_REMOVE(c.`shot`, '$.light') ORDER BY c.`cord`) AS `shots`
    FROM `entity_versions` e1
    CROSS JOIN JSON_TABLE(e1.`json`, '$.camera.shot[*]' COLUMNS (`cord` FOR ORDINALITY, `shot` JSON PATH '$')) c
    WHERE e1.`kind` = 'scene' AND JSON_CONTAINS_PATH(e1.`json`, 'one', '$.camera.shot[*].light')
    GROUP BY e1.`id`
) n ON n.`id` = e.`id`
SET e.`json` = JSON_COMPACT(JSON_SET(e.`json`, '$.camera.shot', JSON_EXTRACT(n.`shots`, '$')));


UPDATE `entity_versions` e
JOIN (
    SELECT q.`cid`, JSON_ARRAYAGG(JSON_EXTRACT(IF(q.`shots` IS NULL, q.`sc`, JSON_SET(q.`sc`, '$.shots', JSON_EXTRACT(q.`shots`, '$'))), '$') ORDER BY q.`sord`) AS `scenes`
    FROM (
        SELECT c1.`id` AS `cid`, s.`sord`, MIN(s.`sc`) AS `sc`,
            IF(MAX(s.`hord`) IS NULL, NULL, JSON_ARRAYAGG(JSON_REMOVE(s.`shot`, '$.light') ORDER BY s.`hord`)) AS `shots`
        FROM `entity_versions` c1
        CROSS JOIN JSON_TABLE(c1.`json`, '$.scenes[*]' COLUMNS (`sord` FOR ORDINALITY, `sc` JSON PATH '$',
            NESTED PATH '$.shots[*]' COLUMNS (`hord` FOR ORDINALITY, `shot` JSON PATH '$'))) s
        WHERE c1.`kind` = 'chapter' AND JSON_CONTAINS_PATH(c1.`json`, 'one', '$.scenes[*].shots[*].light')
        GROUP BY c1.`id`, s.`sord`
    ) q
    GROUP BY q.`cid`
) n ON n.`cid` = e.`id`
SET e.`json` = JSON_COMPACT(JSON_SET(e.`json`, '$.scenes', JSON_EXTRACT(n.`scenes`, '$')));
