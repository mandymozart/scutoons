<?php
declare(strict_types=1);

namespace Scutoons\Domain\Assets;

use Scutoons\Domain\Admin\ListQuery;
use Scutoons\Domain\ApiError;
use Scutoons\Infrastructure\AssetStorage\StoredFile;
use Scutoons\Infrastructure\Clock\Clock;
use Scutoons\Infrastructure\Database\Database;
use Scutoons\Support\Ids;
use Scutoons\Support\Time;
use Throwable;

/**
 * The media asset registry (agents/ASSETS.md "Data model"): tables assets, asset_versions, asset_renditions (+ reads
 * of asset_usages). An ASSET is the logical medium (the trailer loop), a VERSION one upload of it (replacing the file =
 * a new version, the old one archived), a RENDITION one file of a version (480p / 720p / 1080p, WebP, 2x …; the
 * version's own file is a rendition too). Paths are CDN-root keys – the same strings content references.
 */
final class AssetRegistry
{
    /** the list's `res` filter: a rendition label → the band of a file's short side in px (null = by label only) */
    public const RESOLUTIONS = ['480p' => [400, 599], '720p' => [600, 899], '1080p' => [900, 1439], '1440p' => [1440, 100000], '2x' => null, '3x' => null];

    public function __construct(private readonly Database $db, private readonly Clock $clock)
    {
    }

    /** Without the migration the asset manager answers 503 – everything else of the API keeps working */
    public function available(): bool
    {
        try {
            $this->db->value('SELECT COUNT(*) FROM assets WHERE 1 = 0');
            return true;
        } catch (Throwable) {
            return false;
        }
    }

    public function requireAvailable(): void
    {
        if (!$this->available()) throw new ApiError(503, 'not_available', 'The asset registry is not set up yet (migration 2026-10-02-assets).');
    }

    private ?bool $shapes = null;

    private ?bool $skeletons = null;

    /** The skeleton column (migration 2026-11-23-asset-skeletons) – until it runs, lists carry none */
    public function skeletonsAvailable(): bool
    {
        if ($this->skeletons === null) {
            try {
                $this->db->value('SELECT COUNT(skeleton) FROM asset_versions WHERE 1 = 0');
                $this->skeletons = true;
            } catch (\Throwable) {
                $this->skeletons = false;
            }
        }
        return $this->skeletons;
    }

    /** The shape table (migration 2026-10-17-asset-shapes) – until it runs, lists simply have no shapes */
    public function shapesAvailable(): bool
    {
        if ($this->shapes === null) {
            try {
                $this->db->value('SELECT COUNT(*) FROM asset_shapes WHERE 1 = 0');
                $this->shapes = true;
            } catch (Throwable) {
                $this->shapes = false;
            }
        }
        return $this->shapes;
    }

    private ?bool $edits = null;

    /** The edit list and time map columns (migration 2026-11-20-asset-edits) – until it runs, assets have no edits */
    public function editsAvailable(): bool
    {
        if ($this->edits === null) {
            try {
                $this->db->value('SELECT COUNT(edits) FROM assets WHERE 1 = 0');
                $this->edits = true;
            } catch (Throwable) {
                $this->edits = false;
            }
        }
        return $this->edits;
    }

    // ── Reads ─────────────────────────────────────────────────────────────────────────────────────────────

    /** @return array<string, mixed>|null */
    public function asset(string $id): ?array
    {
        return $this->db->one('SELECT * FROM assets WHERE id = ?', [$id]);
    }

    /** @return array<string, mixed>|null */
    public function bySlug(string $slug): ?array
    {
        return $this->db->one('SELECT * FROM assets WHERE slug = ?', [$slug]);
    }

    /** @return array<string, mixed>|null the current version */
    public function currentVersion(string $assetId): ?array
    {
        return $this->db->one("SELECT * FROM asset_versions WHERE asset_id = ? AND status = 'current' ORDER BY number DESC LIMIT 1", [$assetId]);
    }

    /** @return list<array<string, mixed>> */
    public function versions(string $assetId): array
    {
        return $this->db->all('SELECT * FROM asset_versions WHERE asset_id = ? ORDER BY number DESC', [$assetId]);
    }

    /** @return list<array<string, mixed>> */
    public function renditions(int $versionId): array
    {
        return $this->db->all('SELECT * FROM asset_renditions WHERE version_id = ? ORDER BY path', [$versionId]);
    }

    /**
     * The asset + current rendition a path belongs to (only current versions count)
     * @return array{asset: array<string, mixed>, rendition: array<string, mixed>}|null
     */
    public function byPath(string $path): ?array
    {
        $row = $this->db->one("SELECT r.id AS rid FROM asset_renditions r JOIN asset_versions v ON v.id = r.version_id
            WHERE r.path = ? AND v.status = 'current' ORDER BY r.id DESC LIMIT 1", [$path]);
        if (!$row) return null;
        $rendition = $this->db->one('SELECT * FROM asset_renditions WHERE id = ?', [(int) $row['rid']]);
        $asset = $rendition ? $this->asset((string) $rendition['asset_id']) : null;
        return $asset && $rendition ? ['asset' => $asset, 'rendition' => $rendition] : null;
    }

    /**
     * The Library kinds of exact immutable rendition paths, including previous versions.
     * @param list<string> $paths
     * @return array<string, string>
     */
    public function fileKinds(array $paths): array
    {
        $kinds = [];
        foreach (array_chunk($paths, 500) as $chunk) {
            $slots = implode(',', array_fill(0, count($chunk), '?'));
            foreach ($this->db->all("SELECT r.path, a.kind FROM asset_renditions r JOIN assets a ON a.id = r.asset_id
                WHERE r.path IN ($slots) ORDER BY r.id", $chunk) as $row) {
                $kinds[(string) $row['path']] = (string) $row['kind'];
            }
        }
        return array_intersect_key($kinds, array_fill_keys($paths, true));
    }

    /** @return list<string> every path of the current versions (the files content may reference) */
    public function currentPaths(?string $assetId = null): array
    {
        $sql = "SELECT r.path FROM asset_renditions r JOIN asset_versions v ON v.id = r.version_id WHERE v.status = 'current'";
        $rows = $assetId === null ? $this->db->all($sql) : $this->db->all($sql . ' AND r.asset_id = ?', [$assetId]);
        return array_values(array_unique(array_map(fn(array $r) => (string) $r['path'], $rows)));
    }

    // ── Writes ────────────────────────────────────────────────────────────────────────────────────────────

    /** @param list<string> $tags */
    public function create(string $slug, string $kind, string $title = '', array $tags = [], ?string $by = null): string
    {
        if (!in_array($kind, AssetPaths::KINDS, true)) $kind = 'other';
        $id = Ids::uuid7();
        $now = $this->clock->utc();
        $this->db->run('INSERT INTO assets (id, slug, kind, folder, title, tags, status, created_at, updated_at, created_by) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)',
            [$id, $slug, $kind, AssetPaths::folder($slug), $title !== '' ? $title : self::titleOf($slug), self::encodeTags($tags), 'active', $now, $now, $by]);
        return $id;
    }

    /** "catpope/videos/s1-trailer-loop" → "s1-trailer-loop" */
    public static function titleOf(string $slug): string
    {
        $pos = strrpos($slug, '/');
        return $pos === false ? $slug : substr($slug, $pos + 1);
    }

    /** @param list<string> $tags */
    public static function encodeTags(array $tags): string
    {
        $clean = [];
        foreach ($tags as $tag) {
            $tag = strtolower(trim((string) $tag));
            if ($tag !== '' && strlen($tag) <= 40 && preg_match('/^[a-z0-9 _.-]+$/', $tag)) $clean[$tag] = true;
        }
        return (string) json_encode(array_keys($clean));
    }

    /**
     * A new current version (the previous current one becomes `archived`)
     * @param array{width?: ?int, height?: ?int, duration?: ?float} $probe
     */
    public function addVersion(string $assetId, StoredFile $file, string $storage, array $probe = [], ?string $by = null, ?string $note = null, ?string $createdAt = null): int
    {
        $number = (int) $this->db->value('SELECT COALESCE(MAX(number), 0) FROM asset_versions WHERE asset_id = ?', [$assetId]) + 1;
        $this->db->run("UPDATE asset_versions SET status = 'archived' WHERE asset_id = ? AND status = 'current'", [$assetId]);
        $this->db->run('INSERT INTO asset_versions (asset_id, number, path, storage, size, sha256, mime, width, height, duration, status, note, created_at, created_by) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)', [
            $assetId, $number, $file->key, $storage, $file->size, $file->sha256, $file->mime, $probe['width'] ?? null, $probe['height'] ?? null, $probe['duration'] ?? null,
            'current', $note, $createdAt ?? $this->clock->utc(), $by,
        ]);
        // read the id before touch(): after an UPDATE, MariaDB reports 0
        $id = $this->db->lastInsertId();
        $this->touch($assetId);
        return $id;
    }

    /** @param array{width?: ?int, height?: ?int, duration?: ?float, bitrate?: ?int} $probe */
    public function addRendition(string $assetId, int $versionId, string $label, ?string $quality, StoredFile $file, array $probe = [], string $origin = 'imported'): int
    {
        $this->db->run('INSERT INTO asset_renditions (asset_id, version_id, label, quality, path, size, sha256, mime, width, height, duration, bitrate, origin, modified_at, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)', [
            $assetId, $versionId, $label, $quality, $file->key, $file->size, $file->sha256, $file->mime, $probe['width'] ?? null, $probe['height'] ?? null,
            $probe['duration'] ?? null, $probe['bitrate'] ?? null, $origin, $file->modified !== '' ? gmdate('Y-m-d H:i:s', (int) strtotime($file->modified)) : null, $this->clock->utc(),
        ]);
        return $this->db->lastInsertId();
    }

    /** @param array{width?: ?int, height?: ?int, duration?: ?float, bitrate?: ?int} $probe */
    public function updateRendition(int $id, StoredFile $file, array $probe = []): void
    {
        $this->db->run('UPDATE asset_renditions SET size = ?, sha256 = ?, mime = ?, width = COALESCE(?, width), height = COALESCE(?, height), duration = COALESCE(?, duration), bitrate = COALESCE(?, bitrate), modified_at = ? WHERE id = ?', [
            $file->size, $file->sha256, $file->mime, $probe['width'] ?? null, $probe['height'] ?? null, $probe['duration'] ?? null, $probe['bitrate'] ?? null,
            $file->modified !== '' ? gmdate('Y-m-d H:i:s', (int) strtotime($file->modified)) : null, $id,
        ]);
    }

    /** The measured time map of a rendition (agents/ASSETS.md "Time maps"); null, null = not measured */
    public function setTimeMap(int $id, ?float $offset, ?float $fps): void
    {
        $this->db->run('UPDATE asset_renditions SET time_offset = ?, frame_rate = ? WHERE id = ?', [$offset, $fps, $id]);
    }

    /**
     * Video renditions without a time map, by id after $after (the cursor of assets:timemaps)
     * @return list<array<string, mixed>> id, path, version_id, source (the version's source file)
     */
    public function withoutTimeMap(int $after, int $limit): array
    {
        return $this->db->all("SELECT r.id, r.path, r.version_id, v.path AS source FROM asset_renditions r
            JOIN asset_versions v ON v.id = r.version_id JOIN assets a ON a.id = r.asset_id
            WHERE r.id > ? AND r.time_offset IS NULL AND r.frame_rate IS NULL AND r.mime LIKE 'video/%' AND a.status <> 'deleted'
            ORDER BY r.id LIMIT " . max(1, $limit), [$after]);
    }

    public function countWithoutTimeMap(int $after = 0): int
    {
        return (int) $this->db->value("SELECT COUNT(*) FROM asset_renditions r JOIN assets a ON a.id = r.asset_id
            WHERE r.id > ? AND r.time_offset IS NULL AND r.frame_rate IS NULL AND r.mime LIKE 'video/%' AND a.status <> 'deleted'", [$after]);
    }

    public function removeRendition(int $id): void
    {
        $this->db->run('DELETE FROM asset_renditions WHERE id = ?', [$id]);
    }

    public function touch(string $assetId): void
    {
        $this->db->run('UPDATE assets SET updated_at = ? WHERE id = ?', [$this->clock->utc(), $assetId]);
    }

    /**
     * PATCH title / tags
     * @param array<string, mixed> $body
     * @return array<string, mixed>
     */
    public function updateMeta(string $id, array $body): array
    {
        $asset = $this->asset($id) ?? throw new ApiError(404, 'not_found', 'Unknown asset.');
        $title = array_key_exists('title', $body) ? trim((string) $body['title']) : (string) $asset['title'];
        if ($title === '' || mb_strlen($title) > 200) throw new ApiError(422, 'invalid_title', 'The title must be 1–200 characters.');
        $tags = self::tags($asset);
        if (array_key_exists('tags', $body)) {
            if (!is_array($body['tags'])) throw new ApiError(422, 'invalid_tags', 'tags must be a list.');
            $tags = [];
            foreach ($body['tags'] as $tag) if (is_scalar($tag)) $tags[] = (string) $tag;
        }
        $shape = array_key_exists('shape', $body) ? self::shapeInput($body['shape']) : false;
        $edits = array_key_exists('edits', $body) ? self::editsInput($body['edits']) : false;
        $times = array_key_exists('times', $body) ? self::timesInput($body['times']) : [];
        if (($edits !== false || $times) && !$this->editsAvailable()) throw new ApiError(503, 'not_available', 'Asset edits are not set up yet (migration 2026-11-20-asset-edits).');
        $this->db->run('UPDATE assets SET title = ?, tags = ?, updated_at = ? WHERE id = ?', [$title, self::encodeTags($tags), $this->clock->utc(), $id]);
        if ($shape !== false) $this->saveShape($id, $shape);
        if ($edits !== false) $this->db->run('UPDATE assets SET edits = ? WHERE id = ?', [$edits, $id]);
        foreach ($times as $path => [$offset, $fps]) {
            $this->db->run("UPDATE asset_renditions r JOIN asset_versions v ON v.id = r.version_id SET r.time_offset = ?, r.frame_rate = ?
                WHERE r.asset_id = ? AND r.path = ? AND v.status = 'current'", [$offset, $fps, $id, $path]);
        }
        return $this->asset($id) ?? [];
    }

    // ── Edits (#651: the deck's core reads, cleans and writes them; the server keeps what it was sent) ──────

    /**
     * The `edits` of a PUT /assets/{id} body: null = none, else an object of numbers (and `crop`, an object of numbers),
     * stored as sent – what the numbers mean is the deck's (deck-core asset_edit, deck-space asset_edits.rs)
     */
    public static function editsInput(mixed $edits): ?string
    {
        if ($edits === null || $edits === []) return null;
        $numbers = fn(array $o) => array_filter($o, fn($v, $k) => is_string($k) && (is_int($v) || is_float($v)), ARRAY_FILTER_USE_BOTH) === $o;
        if (!is_array($edits) || array_is_list($edits)) throw new ApiError(422, 'invalid_edits', 'edits must be an object or null.');
        $crop = $edits['crop'] ?? null;
        unset($edits['crop']);
        $cropOk = $crop === null || (is_array($crop) && $crop !== [] && !array_is_list($crop) && $numbers($crop));
        if (!$numbers($edits) || !$cropOk) throw new ApiError(422, 'invalid_edits', 'edits holds numbers (and crop, an object of numbers).');
        $json = (string) json_encode($crop !== null ? $edits + ['crop' => $crop] : $edits, JSON_UNESCAPED_SLASHES | JSON_PRESERVE_ZERO_FRACTION);
        if (strlen($json) > 2000) throw new ApiError(422, 'invalid_edits', 'edits is too long.');
        return $json;
    }

    /**
     * The `times` of a PUT /assets/{id} body: a current file's time map as the deck measured it, by path
     * @return array<string, array{0: float, 1: float}>
     */
    public static function timesInput(mixed $times): array
    {
        if (!is_array($times) || ($times !== [] && array_is_list($times))) throw new ApiError(422, 'invalid_times', 'times is an object: { path: { offset, fps } }.');
        $out = [];
        foreach ($times as $path => $t) {
            $ok = is_array($t) && is_numeric($t['offset'] ?? null) && is_numeric($t['fps'] ?? null) && is_finite((float) $t['offset']) && is_finite((float) $t['fps']);
            if (!$ok) throw new ApiError(422, 'invalid_times', "times.$path needs a finite offset and fps.");
            $out[(string) $path] = [(float) $t['offset'], (float) $t['fps']];
        }
        return $out;
    }

    /**
     * @param array<string, mixed> $row
     * @return array<string, mixed>|null
     */
    public static function edits(array $row): ?array
    {
        $edits = json_decode((string) ($row['edits'] ?? ''), true);
        return is_array($edits) && $edits !== [] ? $edits : null;
    }

    // ── Shapes (the vector library, agents/research/VECTORS.md) ───────────────────────────────────────────

    /**
     * The `shape` of a PUT /assets/{id} body: null = not a shape (the row goes), an object = the shape's facts
     * @return array{tile: ?string, mask: bool, colors: list<string>, source: ?array<mixed>, derived: ?array<mixed>}|null
     */
    public static function shapeInput(mixed $shape): ?array
    {
        if ($shape === null) return null;
        if (!is_array($shape)) throw new ApiError(422, 'invalid_shape', 'shape must be an object or null.');
        $tile = $shape['tile'] ?? null;
        if ($tile !== null && !in_array($tile, ['x', 'y'], true)) throw new ApiError(422, 'invalid_shape', 'shape.tile is x | y | null.');
        $colors = $shape['colors'] ?? [];
        if (!is_array($colors)) throw new ApiError(422, 'invalid_shape', 'shape.colors must be a list.');
        $clean = [];
        foreach ($colors as $c) {
            if (!is_string($c) || !preg_match('/^#[0-9a-fA-F]{6}([0-9a-fA-F]{2})?$/', $c)) throw new ApiError(422, 'invalid_shape', 'shape.colors are #RRGGBB.');
            $clean[strtoupper($c)] = true;
        }
        foreach (['source', 'derived'] as $k) {
            if (isset($shape[$k]) && !is_array($shape[$k])) throw new ApiError(422, 'invalid_shape', "shape.$k must be an object.");
        }
        return ['tile' => $tile, 'mask' => (bool) ($shape['mask'] ?? false), 'colors' => array_keys($clean), 'source' => $shape['source'] ?? null, 'derived' => $shape['derived'] ?? null];
    }

    /** @param array{tile: ?string, mask: bool, colors: list<string>, source: ?array<mixed>, derived: ?array<mixed>}|null $shape */
    public function saveShape(string $assetId, ?array $shape): void
    {
        if (!$this->shapesAvailable()) throw new ApiError(503, 'not_available', 'The shape table is not set up yet (migration 2026-10-17-asset-shapes).');
        if ($shape === null) {
            $this->db->run('DELETE FROM asset_shapes WHERE asset_id = ?', [$assetId]);
            return;
        }
        $json = fn(?array $v) => $v === null ? null : (string) json_encode($v, JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE);
        $now = $this->clock->utc();
        $this->db->run('INSERT INTO asset_shapes (asset_id, tile, mask, colors, source, derived, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?)
            ON DUPLICATE KEY UPDATE tile = VALUES(tile), mask = VALUES(mask), colors = VALUES(colors), source = VALUES(source), derived = VALUES(derived), updated_at = VALUES(updated_at)',
            [$assetId, $shape['tile'], $shape['mask'] ? 1 : 0, (string) json_encode($shape['colors']), $json($shape['source']), $json($shape['derived']), $now, $now]);
    }

    /**
     * The shape facts of a row that joined asset_shapes (null when the asset is no shape)
     * @param array<string, mixed> $row
     * @return array<string, mixed>|null
     */
    private static function shapeOf(array $row, bool $provenance = false): ?array
    {
        if (($row['shape_asset'] ?? null) === null) return null;
        $decode = fn(mixed $v) => is_string($v) && $v !== '' ? json_decode($v, true) : null;
        $out = ['tile' => $row['shape_tile'], 'mask' => (bool) $row['shape_mask'], 'colors' => $decode($row['shape_colors']) ?? []];
        if ($provenance) $out += ['source' => $decode($row['shape_source']), 'derived' => $decode($row['shape_derived'])];
        return $out;
    }

    /** @return array{string, string} the SELECT columns + JOIN for the shape facts (empty when the table isn't there yet) */
    private function shapeJoin(): array
    {
        return $this->shapesAvailable()
            ? [', s.asset_id AS shape_asset, s.tile AS shape_tile, s.mask AS shape_mask, s.colors AS shape_colors, s.source AS shape_source, s.derived AS shape_derived', ' LEFT JOIN asset_shapes s ON s.asset_id = a.id']
            : ['', ''];
    }

    /**
     * @param array<string, mixed> $asset
     * @return list<string>
     */
    public static function tags(array $asset): array
    {
        $tags = json_decode((string) ($asset['tags'] ?? '[]'), true);
        return is_array($tags) ? array_values(array_map('strval', $tags)) : [];
    }

    // ── Lists for the UI ──────────────────────────────────────────────────────────────────────────────────

    /**
     * GET /assets?q=&folder=&kind=&tag=&state=used|unused|missing&res=480p|720p|1080p|1440p|2x|3x&files=single|several&tiles=hide|only|all&page=&page_size=&sort=
     * One row per asset: its current version's main file (the preview), the renditions, sizes and usage counts.
     * Map tiles (AssetPaths::TILE – thousands, never picked one by one; owner 2026-10-16) are hidden unless
     * `tiles=only|all`; `tiles_hidden` = how many the other filters would have found.
     * `kind=shape` = the vector library (assets with an asset_shapes row); every shape row carries
     * `shape: { tile, mask, colors }` (agents/research/VECTORS.md "The API").
     * @param array<mixed> $query
     * @return array<string, mixed>
     */
    public function list(array $query): array
    {
        $list = ListQuery::from($query, ['slug', 'updated', 'size', 'usages', 'kind'], 'slug', ['folder', 'kind', 'tag', 'state', 'res', 'files', 'tiles'], 60, 500);
        $tiles = $list->filter('tiles') ?? 'hide';
        if (!in_array($tiles, ['hide', 'only', 'all'], true)) throw new ApiError(400, 'invalid_tiles', 'tiles is hide | only | all.');
        $where = ["a.status = 'active'"];
        $params = [];
        if ($list->q !== '') {
            $where[] = "(a.slug LIKE ? ESCAPE '!' OR a.title LIKE ? ESCAPE '!' OR a.tags LIKE ? ESCAPE '!')";
            $like = Database::likeContains($list->q);
            array_push($params, $like, $like, $like);
        }
        if (($folder = $list->filter('folder')) !== null) {
            if (str_contains($folder, '/')) {
                // a path prefix: `characters/catpope` = the character's folder and its persona folders
                // (characters/catpope/, characters/catpope-human/ …) – the top-level column can't tell them apart
                $where[] = "a.slug LIKE ? ESCAPE '!'";
                $params[] = substr(Database::likeContains($folder), 1);
            } else {
                $where[] = 'a.folder = ?';
                $params[] = $folder;
            }
        }
        if (($kind = $list->filter('kind')) === 'shape') {
            // the vector library: assets with a shape row (agents/research/VECTORS.md) – none before its migration
            $where[] = $this->shapesAvailable() ? 'EXISTS (SELECT 1 FROM asset_shapes s2 WHERE s2.asset_id = a.id)' : '1 = 0';
        } elseif ($kind !== null) {
            if (!in_array($kind, AssetPaths::KINDS, true)) throw new ApiError(400, 'invalid_kind', 'Unknown kind.', ['kinds' => [...AssetPaths::KINDS, 'shape']]);
            $where[] = 'a.kind = ?';
            $params[] = $kind;
        }
        if (($tag = $list->filter('tag')) !== null) {
            $where[] = "a.tags LIKE ? ESCAPE '!'";
            $params[] = Database::likeContains('"' . strtolower($tag) . '"');
        }
        if (($res = $list->filter('res')) !== null) {
            // a file at that resolution (owner 2026-10-16: "a better way to also filter for resolutions"): its label, or a
            // file without one whose short side is in the band (a portrait 480p is 480 wide); 2x / 3x by label only
            // array_key_exists: 2x / 3x have no band (null) – `??` would refuse them
            if (!array_key_exists($res, self::RESOLUTIONS)) throw new ApiError(400, 'invalid_res', 'Unknown resolution.', ['res' => array_keys(self::RESOLUTIONS)]);
            $band = self::RESOLUTIONS[$res];
            $has = "EXISTS (SELECT 1 FROM asset_renditions r3 WHERE r3.version_id = v.id AND (r3.label = ?";
            $params[] = $res;
            if ($band) {
                $has .= ' OR (r3.label NOT IN (' . implode(', ', array_fill(0, count(self::RESOLUTIONS), '?')) . ') AND LEAST(r3.width, r3.height) BETWEEN ? AND ?)';
                array_push($params, ...array_keys(self::RESOLUTIONS));
                array_push($params, $band[0], $band[1]);
            }
            $where[] = "$has))";
        }
        if (($files = $list->filter('files')) !== null) {
            // only the original (one file, nothing made from it yet) or with its versions (owner 2026-10-16)
            $count = '(SELECT COUNT(*) FROM asset_renditions r4 WHERE r4.version_id = v.id)';
            $where[] = match ($files) {
                'single' => "$count = 1",
                'several' => "$count > 1",
                default => throw new ApiError(400, 'invalid_files', 'files is single | several.'),
            };
        }
        $usageCount = "(SELECT COUNT(*) FROM asset_usages u WHERE u.path IN (SELECT r2.path FROM asset_renditions r2 WHERE r2.version_id = v.id))";
        $state = $list->filter('state');
        if ($state === 'used') $where[] = "$usageCount > 0";
        elseif ($state === 'unused') $where[] = "$usageCount = 0";
        elseif ($state !== null) throw new ApiError(400, 'invalid_state', 'state is used | unused (missing files: GET /assets/missing).');

        // one count for both: the matches and how many of them are map tiles
        $from = "FROM assets a JOIN asset_versions v ON v.asset_id = a.id AND v.status = 'current' WHERE " . implode(' AND ', $where);
        $counts = $this->db->one("SELECT COUNT(*) AS n, COALESCE(SUM(a.slug REGEXP ?), 0) AS tiles $from", [AssetPaths::TILE_SQL, ...$params]) ?? [];
        $tileCount = (int) ($counts['tiles'] ?? 0);
        $total = match ($tiles) { 'hide' => (int) ($counts['n'] ?? 0) - $tileCount, 'only' => $tileCount, default => (int) ($counts['n'] ?? 0) };
        if ($tiles !== 'all') {
            $where[] = $tiles === 'only' ? 'a.slug REGEXP ?' : 'a.slug NOT REGEXP ?';
            $params[] = AssetPaths::TILE_SQL;
        }
        $order = match ($list->sortField) {
            'updated' => $list->orderBy('a.updated_at', 'a.slug'),
            'size' => $list->orderBy('total_size', 'a.slug'),
            'usages' => $list->orderBy('usages', 'a.slug'),
            'kind' => $list->orderBy('a.kind', 'a.slug'),
            default => $list->orderBy('a.slug', 'a.id'),
        };
        [$shapeColumns, $shapeJoin] = $this->shapeJoin();
        $shapeColumns .= $this->skeletonsAvailable() ? ', v.skeleton' : '';
        $sql = "FROM assets a JOIN asset_versions v ON v.asset_id = a.id AND v.status = 'current'$shapeJoin WHERE " . implode(' AND ', $where);
        $rows = $this->db->all("SELECT a.*, v.id AS version_id, v.number AS version, v.path AS main_path, v.width, v.height, v.duration, v.size AS main_size,
                (SELECT COALESCE(SUM(r.size), 0) FROM asset_renditions r WHERE r.version_id = v.id) AS total_size,
                $usageCount AS usages$shapeColumns
            $sql $order LIMIT {$list->pageSize} OFFSET {$list->offset()}", $params);
        $renditions = $this->renditionsOf(array_map(fn(array $r) => (int) $r['version_id'], $rows));
        $items = array_map(fn(array $r) => $this->summary($r, $renditions[(int) $r['version_id']] ?? []), $rows);
        return ['status' => 'success'] + $list->result($items, $total) + ['folders' => $this->folders($tiles), 'tiles_hidden' => $tiles === 'hide' ? $tileCount : 0];
    }

    /**
     * Counts and bytes of the registry (current versions) per kind
     * @return array{assets: int, files: int, bytes: int, kinds: array<string, array{assets: int, files: int, bytes: int}>}
     */
    public function totals(): array
    {
        $kinds = [];
        $all = ['assets' => 0, 'files' => 0, 'bytes' => 0];
        foreach ($this->db->all("SELECT a.kind, COUNT(DISTINCT a.id) AS assets, COUNT(r.id) AS files, COALESCE(SUM(r.size), 0) AS bytes FROM assets a
                JOIN asset_versions v ON v.asset_id = a.id AND v.status = 'current' LEFT JOIN asset_renditions r ON r.version_id = v.id
                WHERE a.status = 'active' GROUP BY a.kind ORDER BY a.kind") as $r) {
            $row = ['assets' => (int) $r['assets'], 'files' => (int) $r['files'], 'bytes' => (int) $r['bytes']];
            $kinds[(string) $r['kind']] = $row;
            foreach ($row as $k => $v) $all[$k] += $v;
        }
        return $all + ['kinds' => $kinds];
    }

    /** @return list<array{folder: ?string, assets: int}> the folders' asset counts (map tiles as the list shows them: hide | only | all) */
    public function folders(string $tiles = 'all'): array
    {
        $where = match ($tiles) { 'hide' => ' AND slug NOT REGEXP ?', 'only' => ' AND slug REGEXP ?', default => '' };
        return array_map(fn(array $r) => ['folder' => $r['folder'], 'assets' => (int) $r['n']],
            $this->db->all("SELECT folder, COUNT(*) AS n FROM assets WHERE status = 'active'$where GROUP BY folder ORDER BY folder", $where !== '' ? [AssetPaths::TILE_SQL] : []));
    }

    /**
     * @param list<int> $versionIds
     * @return array<int, list<array<string, mixed>>>
     */
    private function renditionsOf(array $versionIds): array
    {
        if (!$versionIds) return [];
        $marks = implode(',', array_fill(0, count($versionIds), '?'));
        $out = [];
        // each file's own usage count: the optimisation tool judges the file content references (a used WebP twin of an
        // unused PNG master is fine – BACKLOG 10.64); the still (`thumb`) is not a file of the list – GET /api/thumbs
        foreach ($this->db->all("SELECT r.*, (SELECT COUNT(*) FROM asset_usages u WHERE u.path = r.path) AS usages
                FROM asset_renditions r WHERE r.version_id IN ($marks) AND r.label <> 'thumb' ORDER BY r.path", $versionIds) as $r) {
            $out[(int) $r['version_id']][] = $r;
        }
        return $out;
    }

    /**
     * @param array<string, mixed> $row
     * @param list<array<string, mixed>> $renditions
     * @return array<string, mixed>
     */
    private function summary(array $row, array $renditions): array
    {
        return [
            'id' => $row['id'],
            'slug' => $row['slug'],
            'kind' => $row['kind'],
            'folder' => $row['folder'],
            'title' => $row['title'],
            'tags' => self::tags($row),
            'version' => (int) $row['version'],
            'path' => $row['main_path'],
            'width' => $row['width'] !== null ? (int) $row['width'] : null,
            'height' => $row['height'] !== null ? (int) $row['height'] : null,
            'duration' => $row['duration'] !== null ? (float) $row['duration'] : null,
            'size' => (int) $row['total_size'],
            'usages' => (int) $row['usages'],
            'updated_at' => Time::iso($row['updated_at']),
            'renditions' => array_map(fn(array $r) => self::rendition($r) + ['usages' => (int) $r['usages']], $renditions),
        ] + (($shape = self::shapeOf($row)) !== null ? ['shape' => $shape] : []) + (($edits = self::edits($row)) !== null ? ['edits' => $edits] : [])
            + (($skeleton = AssetSkeletons::of($row)) !== null ? ['skeleton' => $skeleton] : []);
    }

    /**
     * @param array<string, mixed> $r
     * @return array<string, mixed>
     */
    public static function rendition(array $r): array
    {
        return [
            'id' => (int) $r['id'],
            'label' => $r['label'],
            'quality' => $r['quality'],
            'path' => $r['path'],
            'size' => (int) $r['size'],
            'mime' => $r['mime'],
            'width' => $r['width'] !== null ? (int) $r['width'] : null,
            'height' => $r['height'] !== null ? (int) $r['height'] : null,
            'duration' => $r['duration'] !== null ? (float) $r['duration'] : null,
            'origin' => $r['origin'],
        ] + (isset($r['time_offset']) ? ['time' => ['offset' => (float) $r['time_offset'], 'fps' => (float) ($r['frame_rate'] ?? 0)]] : []);
    }

    /**
     * GET /assets/{id}: the asset, every version with its renditions, the usages of the current files
     * @return array<string, mixed>
     */
    public function detail(string $id): array
    {
        $asset = $this->asset($id) ?? throw new ApiError(404, 'not_found', 'Unknown asset.');
        [$shapeColumns, $shapeJoin] = $this->shapeJoin();
        $shape = $shapeJoin !== '' ? self::shapeOf($this->db->one("SELECT a.id$shapeColumns FROM assets a$shapeJoin WHERE a.id = ?", [$id]) ?? [], true) : null;
        $versions = [];
        foreach ($this->versions($id) as $v) {
            $versions[] = [
                'id' => (int) $v['id'],
                'number' => (int) $v['number'],
                'status' => $v['status'],
                'path' => $v['path'],
                'storage' => $v['storage'],
                'size' => (int) $v['size'],
                'sha256' => $v['sha256'],
                'mime' => $v['mime'],
                'width' => $v['width'] !== null ? (int) $v['width'] : null,
                'height' => $v['height'] !== null ? (int) $v['height'] : null,
                'duration' => $v['duration'] !== null ? (float) $v['duration'] : null,
                'archive_path' => $v['archive_path'],
                'note' => $v['note'],
                'created_at' => Time::iso($v['created_at']),
                'created_by' => $v['created_by'],
                'renditions' => array_map([self::class, 'rendition'], $this->renditions((int) $v['id'])),
            ] + (($spots = AssetSpots::of($v)) !== null ? ['spots' => $spots] : []) + (($skeleton = AssetSkeletons::of($v)) !== null ? ['skeleton' => $skeleton] : []);
        }
        $paths = $this->currentPaths($id);
        $jobs = $this->db->all('SELECT id, kind, status, created_at, finished_at FROM asset_jobs WHERE asset_id = ? ORDER BY id DESC LIMIT 20', [$id]);
        return [
            'status' => 'success',
            'asset' => [
                'id' => $asset['id'], 'slug' => $asset['slug'], 'kind' => $asset['kind'], 'folder' => $asset['folder'], 'title' => $asset['title'],
                'tags' => self::tags($asset), 'status' => $asset['status'], 'created_at' => Time::iso($asset['created_at']), 'updated_at' => Time::iso($asset['updated_at']),
            ] + ($shape !== null ? ['shape' => $shape] : []) + (($edits = self::edits($asset)) !== null ? ['edits' => $edits] : []),
            'versions' => $versions,
            'usages' => $this->usagesOf($paths),
            'jobs' => array_map(fn(array $j) => ['id' => (int) $j['id'], 'kind' => $j['kind'], 'status' => $j['status'], 'created_at' => Time::iso($j['created_at']), 'finished_at' => Time::iso($j['finished_at'])], $jobs),
        ];
    }

    /**
     * The byte sizes of these paths' current renditions (a chapter's save-to-device list, ChapterFiles); paths the
     * registry doesn't know are missing from the answer
     * @param list<string> $paths
     * @return array<string, int>
     */
    public function sizesOf(array $paths): array
    {
        $out = [];
        foreach (array_chunk(array_values(array_unique($paths)), 500) as $chunk) {
            $marks = implode(',', array_fill(0, count($chunk), '?'));
            foreach ($this->db->all("SELECT r.path, r.size FROM asset_renditions r JOIN asset_versions v ON v.id = r.version_id
                    WHERE v.status = 'current' AND r.path IN ($marks)", $chunk) as $r) {
                $out[(string) $r['path']] = (int) $r['size'];
            }
        }
        return $out;
    }

    /**
     * Where these paths are referenced (the delete check, the detail page, the picker's "used by")
     * @param list<string> $paths
     * @return list<array<string, mixed>>
     */
    public function usagesOf(array $paths): array
    {
        if (!$paths) return [];
        $marks = implode(',', array_fill(0, count($paths), '?'));
        return array_map(fn(array $u) => [
            'path' => $u['path'], 'source' => $u['source'], 'ref' => $u['ref'], 'field' => $u['field'], 'state' => $u['state'],
            'toon' => $u['toon'], 'raw' => $u['raw'],
        ], $this->db->all("SELECT * FROM asset_usages WHERE path IN ($marks) ORDER BY source, ref, field, state", $paths));
    }
}
