-- Base story for npm run check:creator-reach on a freshly migrated, disposable database.
INSERT INTO entity_versions (entity_key, kind, toon, json, created_at, status) VALUES
    ('toon:sandbox', 'toon', 'sandbox', '{"id":"sandbox","title":{"en":"Reach check"},"sourceLanguage":"en","languages":["en"]}', UTC_TIMESTAMP(), 'published'),
    ('season:sandbox:1', 'season', 'sandbox', '{"number":1,"title":{"en":"Season one"},"status":"published","sequence":[]}', UTC_TIMESTAMP(), 'published'),
    ('season:sandbox:2', 'season', 'sandbox', '{"number":2,"title":{"en":"Reach check season"},"description":{"en":"Reach check fixture"},"status":"published","sequence":[{"number":8,"status":{"en":"published"}}]}', UTC_TIMESTAMP(), 'published'),
    ('chapter:sandbox:8', 'chapter', 'sandbox', '{"number":8,"title":{"en":"Reach check chapter"},"author":"Fixture","description":{"en":"Reach check fixture"},"release":{"en":"2026-01-01"},"thumbnail":"reach-check.webp","groups":[]}', UTC_TIMESTAMP(), 'published');
