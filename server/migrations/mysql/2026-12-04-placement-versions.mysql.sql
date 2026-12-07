-- Immutable scene placement versions, including the dependencies selected for a rig.
CREATE TABLE IF NOT EXISTS placement_versions (
  entity_key VARCHAR(191) CHARACTER SET ascii COLLATE ascii_bin NOT NULL,
  version CHAR(16) CHARACTER SET ascii COLLATE ascii_bin NOT NULL,
  content LONGTEXT NOT NULL CHECK (JSON_VALID(content)),
  PRIMARY KEY (entity_key, version)
) ENGINE=InnoDB;

-- The frozen edition of each scene save that was published, indexed by its public stamp.
CREATE TABLE IF NOT EXISTS scene_placement_publications (
  source_version BIGINT UNSIGNED NOT NULL,
  entity_version BIGINT UNSIGNED NOT NULL,
  entity_key VARCHAR(191) CHARACTER SET ascii COLLATE ascii_bin NOT NULL,
  stamp INT UNSIGNED NOT NULL,
  PRIMARY KEY (source_version),
  KEY scene_placement_stamp (entity_key, stamp)
) ENGINE=InnoDB;
