<?php
declare(strict_types=1);

namespace Scutoons\Domain\Content;

use Scutoons\Domain\ApiError;
use Scutoons\Domain\Access\CanvasSourceAccess;
use Scutoons\Domain\Library\PlacementVersions;
use Scutoons\Domain\Modules\FactoryBundle;
use Scutoons\Domain\Modules\ModuleSource;
use Scutoons\Infrastructure\Clock\Clock;
use Scutoons\Infrastructure\Config\Settings;
use Scutoons\Infrastructure\Database\Database;
use Scutoons\Support\Time;
use stdClass;

/**
 * The content store (agents/DATA.md §2): every toon-related entity as JSON documents in `entity_versions`, keyed by
 * its entity key (EntityKey). Every save is a new version; per key at most one version is `published` (live), the
 * others are `draft` (the newest = the working copy). The document format is @scutoons/content's configuration format.
 *
 * The store itself checks only a valid key, JSON object or array, size limit (CONTENT_MAX_BYTES, default 2 MB); the
 * API's write path (EntitiesController PUT) first checks the document against its type (ContentSchemas, 422
 * invalid_content). `bin/console content:check` runs the same check over what is stored.
 */
final class EntityStore
{
    private const DEFAULT_MAX_BYTES = 2097152;
    private const JSON_FLAGS = JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_PRESERVE_ZERO_FRACTION;

    public function __construct(
        private readonly Database $db,
        private readonly Clock $clock,
        private readonly Settings $settings,
        private readonly PlacementVersions $placements,
        private readonly CanvasSourceAccess $canvasSources,
    ) {
    }

    public function maxBytes(): int
    {
        $value = $this->settings->int('CONTENT_MAX_BYTES');
        return $value > 0 ? $value : self::DEFAULT_MAX_BYTES;
    }

    /** Canonical JSON of a decoded (objects as stdClass) document, or an ApiError. Keeps `{}` as an object. */
    public function encode(mixed $content): string
    {
        if (!$content instanceof stdClass && !is_array($content)) {
            throw new ApiError(422, 'invalid_content', 'content must be a JSON object or array.');
        }
        $json = json_encode($content, self::JSON_FLAGS);
        if ($json === false) throw new ApiError(422, 'invalid_content', 'content could not be encoded.');
        if (strlen($json) > $this->maxBytes()) {
            throw new ApiError(413, 'content_too_large', 'The document is larger than ' . $this->maxBytes() . ' bytes.');
        }
        return $json;
    }

    // ── Queries ───────────────────────────────────────────────────────────────────────────────────────────

    /** @return array<string, mixed>|null */
    public function latest(string $key): ?array
    {
        return $this->withFrozenScene($this->db->one('SELECT * FROM entity_versions WHERE entity_key = ? ORDER BY id DESC LIMIT 1', [$key]));
    }

    /** the newest version's id alone (null: nothing stored) – the "is there a newer version" question */
    public function newestId(string $key): ?int
    {
        $id = $this->db->value('SELECT id FROM entity_versions WHERE entity_key = ? ORDER BY id DESC LIMIT 1', [$key]);
        return is_numeric($id) ? (int) $id : null;
    }

    public function guardFactoryItem(string $key): void
    {
        [$type, $id] = array_pad(explode(':', $key, 2), 2, '');
        if (!in_array(EntityKey::CATALOG_KINDS[$type] ?? null, FactoryBundle::KINDS, true)) return;
        $this->db->value('SELECT id FROM factory_platform WHERE id = 1 LOCK IN SHARE MODE');
        if ($this->db->value('SELECT 1 FROM factory_items WHERE entity_key = ? LIMIT 1 LOCK IN SHARE MODE', [$key]) !== null) {
            if ($type === 'module') throw ModuleSource::readOnly($id);
            throw new ApiError(403, 'factory_item', "$key belongs to the platform factory. Edit a copy.");
        }
    }

    /** @return array<string, mixed>|null */
    public function published(string $key): ?array
    {
        return $this->withFrozenScene($this->db->one("SELECT * FROM entity_versions WHERE entity_key = ? AND status = 'published' ORDER BY id DESC LIMIT 1", [$key]));
    }

    /** @return array<string, mixed>|null */
    public function byId(int $id): ?array
    {
        return $this->withFrozenScene($this->db->one('SELECT * FROM entity_versions WHERE id = ?', [$id]));
    }

    /** A publication may pin dependencies without changing the saved document or its stamp.
     * @param array<string, mixed>|null $row
     * @return array<string, mixed>|null
     */
    private function withFrozenScene(?array $row): ?array
    {
        if ($row === null || $row['kind'] !== 'scene') return $row;
        $json = $this->db->value('SELECT frozen_json FROM scene_placement_publications WHERE source_version = ? AND entity_version = ?', [$row['id'], $row['id']]);
        if (is_string($json)) $row['json'] = $json;
        return $row;
    }

    /** Stores a new version; returns its id */
    public function insert(EntityKey $key, string $json, ?string $author, string $status, ?string $message, ?string $createdAt = null): int
    {
        $this->db->run('INSERT INTO entity_versions (entity_key, kind, toon, locale, json, author, created_at, status, message) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)',
            [(string) $key, $key->kind, $key->toon, $key->locale, $json, $author, $createdAt ?? $this->clock->utc(), $status, $message]);
        return $this->db->lastInsertId();
    }

    /**
     * Makes one version the only published one of its entity. A chapter's or show's master versions are frozen with it: 422
     * invalid_placement_pin { problems } names a missing one by its path.
     * @param array<string, mixed> $row id, entity_key
     */
    public function setPublished(array $row): void
    {
        if (str_starts_with((string) $row['entity_key'], 'chapter:') || str_starts_with((string) $row['entity_key'], 'show:')) {
            $json = (string) $this->db->value('SELECT json FROM entity_versions WHERE id = ?', [$row['id']]);
            if (str_contains($json, '"pin"')) {
                $doc = json_decode($json);
                if (str_starts_with((string) $row['entity_key'], 'chapter:')) $this->placements->chapter($doc, true);
                else $this->placements->show($doc, true);
            }
        }
        $this->db->run("UPDATE entity_versions SET status = 'draft' WHERE entity_key = ? AND status = 'published' AND id <> ?", [$row['entity_key'], $row['id']]);
        $this->db->run("UPDATE entity_versions SET status = 'published' WHERE id = ?", [$row['id']]);
    }

    /** Stores and publishes a version (import) */
    public function insertPublished(EntityKey $key, string $json, ?string $message): int
    {
        return $this->db->transaction(function () use ($key, $json, $message) {
            $id = $this->insert($key, $json, null, 'draft', $message);
            $this->setPublished(['id' => $id, 'entity_key' => (string) $key]);
            return $id;
        });
    }

    /**
     * @param array<string, mixed> $row
     * @return array<string, mixed>
     */
    public static function meta(array $row, ?string $authorEmail = null): array
    {
        return [
            'id' => (int) $row['id'],
            'key' => $row['entity_key'],
            'kind' => $row['kind'],
            'toon' => $row['toon'],
            'locale' => $row['locale'],
            'status' => $row['status'],
            'created_at' => Time::iso($row['created_at']),
            'author' => $row['author'],
            'author_email' => $authorEmail,
            'message' => $row['message'],
            'size' => strlen((string) ($row['json'] ?? '')),
        ];
    }

    public function authorEmail(mixed $userId): ?string
    {
        if (!is_string($userId) || $userId === '') return null;
        $email = $this->db->value('SELECT email FROM users WHERE id = ?', [$userId]);
        return $email === null ? null : (string) $email;
    }

    // ── Use cases (creator write path, docs/API.md "Entities") ────────────────────────────────────────────

    /**
     * The version to read: published, newest (`draft`) or one by id
     * @return array<string, mixed>
     */
    public function read(string $key, bool $draft, int $versionId): array
    {
        if ($versionId > 0) {
            $row = $this->byId($versionId);
            if (!$row || $row['entity_key'] !== $key) throw new ApiError(404, 'not_found', 'Unknown version.');
        } else {
            $row = $draft ? $this->latest($key) : $this->published($key);
        }
        if (!$row) throw new ApiError(404, 'not_found', $draft || $versionId > 0 ? 'No version stored yet.' : 'Not published.');
        return $row;
    }

    /**
     * { status, version, published, content } – the editor's wrapped read
     * @param array<string, mixed> $row
     * @return array<string, mixed>
     */
    public function wrapped(array $row): array
    {
        $published = $this->published((string) $row['entity_key']);
        return [
            'status' => 'success',
            'version' => self::meta($row, $this->authorEmail($row['author'])),
            'published' => $published ? ['id' => (int) $published['id'], 'created_at' => Time::iso($published['created_at'])] : null,
            'content' => json_decode((string) $row['json']),
        ];
    }

    /**
     * PUT { content, message?, base? } → { status, unchanged, version } · 409 conflict when `base` is not the newest
     * @param array<string, mixed> $user
     * @return array<string, mixed>
     */
    public function save(array $user, EntityKey $key, stdClass $body): array
    {
        if (!property_exists($body, 'content')) throw new ApiError(400, 'missing_content', 'content is required.');
        $json = $this->encode($body->content);
        $this->canvasSources->guard((string) $user['id'], $key, $body->content);
        $message = self::message($body->message ?? null);

        [$row, $unchanged] = $this->db->transaction(function () use ($key, $json, $message, $user, $body) {
            $this->guardFactoryItem((string) $key);
            $latest = $this->withFrozenScene($this->db->one('SELECT * FROM entity_versions WHERE entity_key = ? ORDER BY id DESC LIMIT 1 FOR UPDATE', [(string) $key]));
            if (property_exists($body, 'base')) {
                $base = $body->base === null ? null : (int) $body->base;
                $latestId = $latest ? (int) $latest['id'] : null;
                if ($base !== $latestId) {
                    throw new ApiError(409, 'conflict', 'Someone saved a newer version.',
                        ['latest' => $latest ? self::meta($latest, $this->authorEmail($latest['author'])) : null]);
                }
            }
            if ($latest && $latest['json'] === $json) return [$latest, true];
            if ($key->kind === 'chapter') $this->placements->chapter($body->content, false);
            if ($key->kind === 'show') $this->placements->show($body->content, false);
            $id = $this->insert($key, $json, (string) $user['id'], 'draft', $message);
            return [$this->byId($id), false];
        });
        return ['status' => 'success', 'unchanged' => $unchanged, 'version' => self::meta((array) $row, isset($user['email']) ? (string) $user['email'] : null)];
    }

    /**
     * A new draft of a document that names itself and carries a number the server stamps (`show:<id>` #90, `scene:<id>`
     * #243): `content.id` must be the key's id; `content.version` = the newest version's number, +1 when the document
     * (without its number) changed – an unchanged one keeps it. That number is what a show's seat or a deck pins, kept with
     * the document (atStamp); `entity_versions.id` is the save, a pin never uses it.
     * @param array<string, mixed> $user
     * @return array<string, mixed>
     */
    public function saveStamped(array $user, EntityKey $key, stdClass $body, string $what): array
    {
        $content = $body->content ?? null;
        if (!$content instanceof stdClass) throw new ApiError(400, 'missing_content', "content must be a $what document.");
        if (($content->id ?? null) !== $key->id) throw new ApiError(422, 'invalid_content', "The document's id must be $key->id.", ['problems' => ['/id: the id of the key']]);
        $latest = $this->latest((string) $key);
        $version = 1;
        if ($latest !== null) {
            $before = json_decode((string) $latest['json']);
            $number = is_object($before) ? (int) ($before->version ?? 0) : 0;
            if (is_object($before)) unset($before->version);
            $next = clone $content;
            unset($next->version);
            $version = json_encode($before) === json_encode($next) ? $number : $number + 1;
        }
        $content->version = $version;
        return $this->save($user, $key, $body);
    }

    /** The newest stored document of $key whose stamped `version` (saveStamped) is $version, drafts included */
    public function atStamp(string $key, int $version): ?stdClass
    {
        $row = $this->withFrozenScene($this->db->one("SELECT * FROM entity_versions WHERE entity_key = ? AND JSON_VALUE(json, '$.version') = ? ORDER BY id DESC LIMIT 1", [$key, (string) $version]));
        $doc = $row === null ? null : json_decode((string) $row['json']);
        return $doc instanceof stdClass ? $doc : null;
    }

    /**
     * POST /entities/batch { saves: [{ key, content, base?, message? }], deletes?: [key], message? } → { status, saved:
     * [{ key, unchanged, version }], deleted: [key] } – several documents in ONE transaction (the world map's places / routes, agents/MAP-DOCUMENTS.md): all
     * are stored or none; a `base` that is not the newest → 409 conflict naming the key (`key`, `latest`). Each key at most
     * once. The documents are checked by the caller (EntitiesController) before.
     * @param array<string, mixed> $user
     * @param list<array{key: EntityKey, body: stdClass}> $saves
     * @param list<EntityKey> $deletes never-published keys to delete in the same transaction (deleteUnpublished)
     * @return array<string, mixed>
     */
    public function saveMany(array $user, array $saves, array $deletes = []): array
    {
        $seen = [];
        foreach ($saves as $save) {
            $k = (string) $save['key'];
            if (isset($seen[$k])) throw new ApiError(400, 'duplicate_key', "$k is in the batch twice.");
            $seen[$k] = true;
        }
        foreach ($deletes as $key) {
            if (isset($seen[(string) $key])) throw new ApiError(400, 'duplicate_key', "$key is in the batch twice.");
            $seen[(string) $key] = true;
        }
        $deleted = [];
        $saved = $this->db->transaction(function () use ($user, $saves, $deletes, &$deleted) {
            foreach ($deletes as $key) {
                $this->deleteUnpublished($key);
                $deleted[] = (string) $key;
            }
            $out = [];
            foreach ($saves as ['key' => $key, 'body' => $body]) {
                try {
                    $result = $this->save($user, $key, $body);
                } catch (ApiError $e) {
                    // which document: a conflict / an invalid one names its key (the transaction rolls everything back)
                    throw new ApiError($e->status, $e->errorCode, $e->getMessage(), ['key' => (string) $key] + $e->extra);
                }
                $out[] = ['key' => (string) $key, 'unchanged' => $result['unchanged'], 'version' => $result['version']];
            }
            return $out;
        });
        return ['status' => 'success', 'saved' => $saved, 'deleted' => $deleted];
    }

    /**
     * Deletes every version of a key that was never published (owner 2026-10-12, D3: "delete when never published" –
     * a place / route made and dropped again, or renamed before its first publish): nothing references it yet, so its id
     * is free again. Only the kinds with ids of their own (EntityKey::ID_KINDS, the catalog documents); a key with a published version → 409
     * published (remove it with a `removed: true` version instead – a tombstone). Pending reviews of it are annulled.
     * Inside saveMany's transaction when called from a batch.
     */
    public function deleteUnpublished(EntityKey $key): int
    {
        if (!in_array($key->kind, EntityKey::ID_KINDS, true) && !$key->isCatalog()) throw new ApiError(400, 'not_deletable', "$key->kind documents are never deleted.", ['key' => (string) $key]);
        return $this->db->transaction(function () use ($key) {
            $published = $this->db->value("SELECT id FROM entity_versions WHERE entity_key = ? AND status = 'published' LIMIT 1 FOR UPDATE", [(string) $key]);
            if ($published !== null) {
                throw new ApiError(409, 'published', "$key is published – remove it with a version that has \"removed\": true.", ['key' => (string) $key]);
            }
            $this->db->run("UPDATE content_reviews SET state = 'annulled' WHERE entity_key = ? AND state = 'pending'", [(string) $key]);
            return $this->db->run('DELETE FROM entity_versions WHERE entity_key = ?', [(string) $key])->rowCount();
        });
    }

    /**
     * POST /entities/publish { versions: [{ key, version? }] } → { status, published: [{ key, version }] } – several
     * documents live at once (one transaction: readers never see half of a change that spans documents). `$publish`
     * publishes a row itself when it returns true (the catalog documents write their table – CatalogDocs::publishIn).
     * @param list<array{key: string, version: ?int}> $versions
     * @param (callable(array<string, mixed>): bool)|null $publish
     * @return array<string, mixed>
     */
    public function publishMany(array $versions, ?callable $publish = null): array
    {
        $published = $this->db->transaction(function () use ($versions, $publish) {
            $out = [];
            foreach ($versions as ['key' => $key, 'version' => $version]) {
                $row = $version !== null ? $this->byId($version) : $this->latest($key);
                if (!$row || $row['entity_key'] !== $key) throw new ApiError(404, 'not_found', "Unknown version of $key.", ['key' => $key]);
                if (!$publish || !$publish($row)) $this->setPublished($row);
                $out[] = ['key' => $key, 'version' => self::meta((array) $this->byId((int) $row['id']), $this->authorEmail($row['author'] ?? null))];
            }
            return $out;
        });
        return ['status' => 'success', 'published' => $published];
    }

    /**
     * GET /entities?kinds=place,route,map&content=draft|published → every stored entity of these kinds with its document
     * (`content`: the newest / the published version, null when none is published) and `first` = the id of its first
     * version (creation order – the world map's order). One request for a page that edits many documents.
     * @param list<string> $kinds
     * @return list<array<string, mixed>>
     */
    public function withContent(array $kinds, bool $draft): array
    {
        foreach ($kinds as $kind) {
            if (!isset(EntityKey::KINDS[$kind])) throw new ApiError(400, 'invalid_kind', "Unknown kind $kind.");
        }
        if ($kinds === []) return [];
        $marks = implode(',', array_fill(0, count($kinds), '?'));
        $rows = $this->db->all("SELECT entity_key, MIN(kind) AS kind, MIN(id) AS first, MAX(id) AS latest, MAX(CASE WHEN status = 'published' THEN id END) AS published
            FROM entity_versions WHERE kind IN ($marks) GROUP BY entity_key ORDER BY first", $kinds);
        $ids = array_values(array_filter(array_map(fn(array $r) => $draft ? (int) $r['latest'] : ($r['published'] !== null ? (int) $r['published'] : null), $rows)));
        $json = [];
        foreach (array_chunk($ids, 500) as $chunk) {
            $marks = implode(',', array_fill(0, count($chunk), '?'));
            $select = in_array('scene', $kinds, true)
                ? 'SELECT e.id, COALESCE(p.frozen_json, e.json) AS json FROM entity_versions e
                   LEFT JOIN scene_placement_publications p ON p.source_version = e.id AND p.entity_version = e.id'
                : 'SELECT e.id, e.json FROM entity_versions e';
            foreach ($this->db->all("$select WHERE e.id IN ($marks)", $chunk) as $r) {
                $json[(int) $r['id']] = json_decode((string) $r['json']);
            }
        }
        $same = array_flip($this->sameAsPublished($rows));
        return array_map(function (array $r) use ($draft, $json, $same) {
            $id = $draft ? (int) $r['latest'] : ($r['published'] !== null ? (int) $r['published'] : null);
            return [
                'same_as_published' => isset($same[(int) $r['latest']]),
                'key' => $r['entity_key'],
                'kind' => $r['kind'],
                'first' => (int) $r['first'],
                'latest' => (int) $r['latest'],
                'published' => $r['published'] !== null ? (int) $r['published'] : null,
                'version' => $id,
                'content' => $id !== null ? ($json[$id] ?? null) : null,
            ];
        }, $rows);
    }

    /**
     * GET <key>/versions?limit= → { status, versions } (newest first, no bodies)
     * @return array<string, mixed>
     */
    public function versions(string $key, int $limit = 100): array
    {
        $limit = max(1, min(500, $limit));
        $rows = $this->db->all("SELECT v.id, v.author, v.created_at, v.status, v.message, LENGTH(v.json) AS size, u.email AS author_email
            FROM entity_versions v LEFT JOIN users u ON u.id = v.author WHERE v.entity_key = ? ORDER BY v.id DESC LIMIT $limit", [$key]);
        return ['status' => 'success', 'versions' => array_map(fn(array $r) => [
            'id' => (int) $r['id'],
            'status' => $r['status'],
            'created_at' => Time::iso($r['created_at']),
            'author' => $r['author'],
            'author_email' => $r['author_email'],
            'message' => $r['message'],
            'size' => (int) $r['size'],
        ], $rows)];
    }

    /**
     * GET /entities?toon= → every stored entity of a toon (`toon=` empty: the platform-wide ones; no toon: all)
     * @return array<string, mixed>
     */
    public function index(mixed $toon): array
    {
        if ($toon === null) {
            $where = '';
            $params = [];
        } elseif ($toon === '') {
            $where = 'WHERE toon IS NULL';
            $params = [];
        } elseif (is_string($toon) && preg_match(EntityKey::TOON_PATTERN, $toon)) {
            $where = 'WHERE toon = ?';
            $params = [$toon];
        } else {
            throw new ApiError(400, 'invalid_toon', 'Invalid toon id.');
        }
        return ['status' => 'success', 'entities' => $this->indexRows($where, $params)];
    }

    /**
     * The index rows (as GET /entities) of these keys – the ones stored
     * @param list<string> $keys
     * @return list<array<string, mixed>>
     */
    public function indexOf(array $keys): array
    {
        if ($keys === []) return [];
        return $this->indexRows('WHERE entity_key IN (' . implode(',', array_fill(0, count($keys), '?')) . ')', $keys);
    }

    /**
     * @param list<mixed> $params
     * @return list<array<string, mixed>>
     */
    private function indexRows(string $where, array $params): array
    {
        $rows = $this->db->all("SELECT entity_key, MIN(kind) AS kind, MIN(toon) AS toon, MIN(locale) AS locale, MAX(id) AS latest,
            MAX(CASE WHEN status = 'published' THEN id END) AS published, COUNT(*) AS versions
            FROM entity_versions $where GROUP BY entity_key ORDER BY entity_key", $params);
        // the newest version's when / note / who for the keys with an unpublished draft (the creator's "publish down the
        // tree" list, BACKLOG 10.60) – one query for all of them
        $open = array_values(array_filter(array_map(fn(array $r) => $r['published'] === null || (int) $r['latest'] > (int) $r['published'] ? (int) $r['latest'] : null, $rows)));
        $latest = [];
        if ($open) {
            $marks = implode(',', array_fill(0, count($open), '?'));
            foreach ($this->db->all("SELECT v.id, v.created_at, v.message, u.email FROM entity_versions v LEFT JOIN users u ON u.id = v.author WHERE v.id IN ($marks)", $open) as $l) {
                $latest[(int) $l['id']] = ['latest_at' => Time::iso($l['created_at']), 'latest_message' => $l['message'], 'latest_author' => $l['email']];
            }
            // a newer version that is the same document as the published one (a restore, an anchor after the collection
            // migration – owner D6): nothing new for readers, so no line in the publish checklist
            foreach ($this->sameAsPublished($rows) as $id) $latest[$id]['same_as_published'] = true;
        }
        return array_map(fn(array $r) => [
            'key' => $r['entity_key'],
            'kind' => $r['kind'],
            'toon' => $r['toon'],
            'locale' => $r['locale'],
            'latest' => (int) $r['latest'],
            'published' => $r['published'] !== null ? (int) $r['published'] : null,
            'versions' => (int) $r['versions'],
        ] + ($latest[(int) $r['latest']] ?? []), $rows);
    }

    /**
     * The newest version ids (of rows { latest, published }) whose document is byte for byte the published one – one query
     * @param list<array<string, mixed>> $rows
     * @return list<int>
     */
    private function sameAsPublished(array $rows): array
    {
        $pairs = [];
        foreach ($rows as $r) {
            if ($r['published'] !== null && (int) $r['latest'] > (int) $r['published']) $pairs[(int) $r['latest']] = (int) $r['published'];
        }
        if ($pairs === []) return [];
        $ids = [...array_keys($pairs), ...array_values($pairs)];
        $json = [];
        foreach (array_chunk($ids, 500) as $chunk) {
            foreach ($this->db->all('SELECT id, json FROM entity_versions WHERE id IN (' . implode(',', array_fill(0, count($chunk), '?')) . ')', $chunk) as $r) {
                $json[(int) $r['id']] = (string) $r['json'];
            }
        }
        return array_values(array_filter(array_keys($pairs), fn(int $latest) => isset($json[$latest], $json[$pairs[$latest]]) && $json[$latest] === $json[$pairs[$latest]]));
    }

    /**
     * POST <key>/publish { version? } → { status, version }
     * @return array<string, mixed>
     */
    public function publish(string $key, ?int $version): array
    {
        $row = $this->db->transaction(function () use ($key, $version) {
            $row = $version !== null ? $this->byId($version) : $this->latest($key);
            if (!$row || $row['entity_key'] !== $key) throw new ApiError(404, 'not_found', $version !== null ? 'Unknown version.' : 'No version stored yet.');
            $this->setPublished($row);
            return $this->byId((int) $row['id']);
        });
        return ['status' => 'success', 'version' => self::meta((array) $row, $this->authorEmail($row['author'] ?? null))];
    }

    /** The frozen edition recorded the first time this save was published.
     * @return array<string, mixed>|null
     */
    public function frozenScene(int $source): ?array
    {
        $id = $this->db->value('SELECT entity_version FROM scene_placement_publications WHERE source_version = ?', [$source]);
        return $id === null ? null : $this->byId((int) $id);
    }

    /** A scene stamp readers can play: a published copy or a previous frozen publication. */
    public function sceneAtPublishedStamp(string $key, int $stamp): ?stdClass
    {
        $live = $this->published($key);
        if ($live === null) return null;
        $data = json_decode((string) $live['json']);
        if ($data instanceof stdClass && ($data->version ?? null) === $stamp) return $data;
        $json = $this->db->value('SELECT COALESCE(p.frozen_json, e.json) FROM scene_placement_publications p JOIN entity_versions e ON e.id = p.entity_version
            WHERE p.entity_key = ? AND p.stamp = ? ORDER BY p.entity_version DESC LIMIT 1', [$key, $stamp]);
        $data = is_string($json) ? json_decode($json) : null;
        return $data instanceof stdClass ? $data : null;
    }

    /**
     * Publish the checked save at its authored stamp, keeping any placement pins in a separate immutable edition.
     * @param array<string, mixed> $checked
     * @return array<string, mixed>
     */
    public function publishStamped(EntityKey $key, array $checked, stdClass $document, bool $changed): array
    {
        $stamp = $document->version ?? null;
        if (!is_int($stamp) || $stamp < 1) {
            throw new ApiError(422, 'invalid_content', 'The scene has no saved version.', ['problems' => ['/version: the saved scene stamp is missing']]);
        }
        $row = $this->db->transaction(function () use ($key, $checked, $document, $changed, $stamp) {
            $row = $this->withFrozenScene($this->db->one('SELECT * FROM entity_versions WHERE id = ? FOR UPDATE', [(int) $checked['id']]));
            if ($row === null || $row['entity_key'] !== (string) $key || $row['json'] !== $checked['json']) {
                throw new ApiError(409, 'conflict', 'The version changed during publish.');
            }
            $this->setPublished($row);
            $this->db->run('INSERT INTO scene_placement_publications (source_version, entity_version, entity_key, stamp, frozen_json)
                VALUES (?, ?, ?, ?, ?) ON DUPLICATE KEY UPDATE source_version = source_version',
                [$row['id'], $row['id'], (string) $key, $stamp, $changed ? $this->encode($document) : null]);
            return $this->byId((int) $row['id']);
        });
        return ['status' => 'success', 'version' => self::meta((array) $row, $this->authorEmail($row['author'] ?? null))];
    }

    /**
     * POST <key>/unpublish → { status, unpublished: n }
     * @return array<string, mixed>
     */
    public function unpublish(string $key): array
    {
        $count = $this->db->transaction(function () use ($key) {
            $this->guardFactoryItem($key);
            return $this->db->run("UPDATE entity_versions SET status = 'draft' WHERE entity_key = ? AND status = 'published'", [$key])->rowCount();
        });
        return ['status' => 'success', 'unpublished' => $count];
    }

    /**
     * POST <key>/restore { id, message? } → { status, version } – the old content becomes the newest draft
     * @param array<string, mixed> $user
     * @return array<string, mixed>
     */
    public function restore(array $user, string $key, stdClass $body): array
    {
        $old = isset($body->id) ? $this->byId((int) $body->id) : null;
        if (!$old || $old['entity_key'] !== $key) throw new ApiError(404, 'not_found', 'Unknown version.');
        $message = self::message($body->message ?? null) ?? ('restore #' . $old['id']);
        $id = $this->db->transaction(function () use ($key, $old, $user, $message) {
            $this->guardFactoryItem($key);
            $entity = EntityKey::parse($key);
            $this->canvasSources->guard((string) $user['id'], $entity, json_decode((string) $old['json']));
            return $this->insert($entity, (string) $old['json'], (string) $user['id'], 'draft', $message);
        });
        return ['status' => 'success', 'version' => self::meta((array) $this->byId($id), isset($user['email']) ? (string) $user['email'] : null)];
    }

    /**
     * POST <key>/revert { version, content, base } → { status, unchanged, version } – one change undone (#687): `content`
     * is the core's revert of `version`'s step on the newest document, stored as a new draft "revert #<version>" (409
     * conflict when `base` is not the newest; 422 when `version` is the document's first – nothing before it); `$stamped`
     * names a document whose `version` the server stamps (saveStamped: a deck scene, a show)
     * @param array<string, mixed> $user
     * @return array<string, mixed>
     */
    public function revert(array $user, EntityKey $key, stdClass $body, string $stamped = ''): array
    {
        $changed = $this->changeOf((string) $key, $body);
        if (!property_exists($body, 'content')) throw new ApiError(400, 'missing_content', 'content is required.');
        $first = $this->db->one('SELECT MIN(id) AS id FROM entity_versions WHERE entity_key = ?', [(string) $key]);
        if ((int) ($first['id'] ?? 0) === (int) $changed['id']) throw new ApiError(422, 'nothing_before', 'The first version has nothing before it to go back to.');
        $save = new stdClass();
        $save->content = $body->content;
        $save->base = $body->base;
        $save->message = 'revert #' . $changed['id'];
        return $stamped === '' ? $this->save($user, $key, $save) : $this->saveStamped($user, $key, $save, $stamped);
    }

    /**
     * POST <key>/revert-to { version, base } → { status, unchanged, version } – back to a point (#687): that version's
     * document as a new draft "back to #<version>"; every later version stays (409 conflict when `base` is not the newest)
     * @param array<string, mixed> $user
     * @return array<string, mixed>
     */
    public function revertTo(array $user, EntityKey $key, stdClass $body, string $stamped = ''): array
    {
        $point = $this->changeOf((string) $key, $body);
        $save = new stdClass();
        $save->content = json_decode((string) $point['json']);
        $save->base = $body->base;
        $save->message = 'back to #' . $point['id'];
        return $stamped === '' ? $this->save($user, $key, $save) : $this->saveStamped($user, $key, $save, $stamped);
    }

    /**
     * the version a revert names – of this key – and a `base` it was planned on
     * @return array<string, mixed>
     */
    private function changeOf(string $key, stdClass $body): array
    {
        if (!property_exists($body, 'base')) throw new ApiError(400, 'missing_base', 'base (the newest version the revert was planned on) is required.');
        $row = isset($body->version) ? $this->byId((int) $body->version) : null;
        if (!$row || $row['entity_key'] !== $key) throw new ApiError(404, 'not_found', 'Unknown version.');
        return $row;
    }

    private static function message(mixed $value): ?string
    {
        if (!is_string($value)) return null;
        $value = trim(preg_replace('/\s+/u', ' ', $value) ?? '');
        return $value === '' ? null : mb_substr($value, 0, 255);
    }
}
