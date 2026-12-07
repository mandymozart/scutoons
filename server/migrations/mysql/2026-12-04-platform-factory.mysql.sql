-- Historical seeds remain readable for upgrades. The installer adopts matching originals
-- and records the catalog version of each item. New releases use the bundle alone.
CREATE TABLE IF NOT EXISTS factory_releases (
    version VARCHAR(100) PRIMARY KEY,
    sha256 CHAR(64) NOT NULL,
    installed_at DATETIME NOT NULL
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_bin;

CREATE TABLE IF NOT EXISTS factory_platform (
    id TINYINT PRIMARY KEY,
    version VARCHAR(100) NULL,
    FOREIGN KEY (version) REFERENCES factory_releases(version)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_bin;
INSERT IGNORE INTO factory_platform (id, version) VALUES (1, NULL);

CREATE TABLE IF NOT EXISTS factory_items (
    bundle_version VARCHAR(100) NOT NULL,
    entity_key VARCHAR(191) NOT NULL,
    revision INT UNSIGNED NOT NULL,
    sha256 CHAR(64) NOT NULL,
    wasm_sha256 CHAR(64) NULL,
    entity_version BIGINT NOT NULL,
    document_sha256 CHAR(64) NOT NULL,
    catalog_sha256 CHAR(64) NOT NULL,
    PRIMARY KEY (bundle_version, entity_key),
    INDEX (entity_key, revision),
    FOREIGN KEY (bundle_version) REFERENCES factory_releases(version),
    FOREIGN KEY (entity_version) REFERENCES entity_versions(id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_bin;
