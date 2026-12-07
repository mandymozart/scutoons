-- Master canvases and their bundles (#1179, agents/research/redesign/unification/MASTERS.md rules 3 and 4, decision 5):
-- two new catalog kinds, documents like the other catalog kinds (drafts, versions, publish).
--   `canvases`: a master spore canvas, the document `generator:<id>` (deck-spores' canvas document with its `home` the
--   Library); the entry id is its address without `generator:`. A master's versions are `placement_versions` rows
--   (`entity_key` = `generator:<id>`), written as it is published and as an instance pins one.
--   `canvas-bundles`: a named set of masters, the document `canvas-bundle:<id>` (deck-story masters.rs `Bundle`).
-- Which bundles a level uses lives in the documents themselves: the universe's in the catalog meta entry `canvases`,
-- a toon's in its `bundles` field, a chapter's in its document's `bundles` – no table of their own.
-- What it touches: two new tables, empty. No existing row changes.
-- Dry run: SHOW TABLES LIKE 'catalog_canvas%'; → none before, two after.
-- MariaDB 10.11, idempotent.
CREATE TABLE IF NOT EXISTS `catalog_canvases` (
  `id` VARCHAR(100) NOT NULL,
  `position` INT NOT NULL DEFAULT 0,
  `data` LONGTEXT NOT NULL COMMENT 'a master canvas { canvas, id: generator:<id>, name, home: library, version, spores, threads, stubs?, layout? }' CHECK (JSON_VALID(`data`)),
  `updated_at` DATETIME NOT NULL COMMENT 'UTC',
  `updated_by` VARCHAR(255) NULL DEFAULT NULL,
  PRIMARY KEY (`id`),
  KEY `catalog_canvases_position` (`position`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_bin;

CREATE TABLE IF NOT EXISTS `catalog_canvas_bundles` (
  `id` VARCHAR(100) NOT NULL,
  `position` INT NOT NULL DEFAULT 0,
  `data` LONGTEXT NOT NULL COMMENT 'a bundle of masters { id, name, factory?, masters?, starts? }' CHECK (JSON_VALID(`data`)),
  `updated_at` DATETIME NOT NULL COMMENT 'UTC',
  `updated_by` VARCHAR(255) NULL DEFAULT NULL,
  PRIMARY KEY (`id`),
  KEY `catalog_canvas_bundles_position` (`position`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_bin;
