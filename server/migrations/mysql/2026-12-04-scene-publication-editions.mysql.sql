-- Keep exact, case-sensitive placement keys and meet the database's utf8mb4 convention.
ALTER TABLE placement_versions CONVERT TO CHARACTER SET utf8mb4 COLLATE utf8mb4_bin;
ALTER TABLE scene_placement_publications CONVERT TO CHARACTER SET utf8mb4 COLLATE utf8mb4_bin;

-- Preserve the saved scene and its stamp when publishing freezes its dependencies.
-- Earlier receipts already point to an entity version containing the frozen document.
ALTER TABLE scene_placement_publications ADD COLUMN IF NOT EXISTS frozen_json LONGTEXT NULL CHECK (frozen_json IS NULL OR JSON_VALID(frozen_json));
