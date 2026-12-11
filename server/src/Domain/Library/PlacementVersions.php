<?php
declare(strict_types=1);

namespace Scutoons\Domain\Library;

use Scutoons\Domain\ApiError;
use Scutoons\Domain\Catalog\CatalogStore;
use Scutoons\Domain\Catalog\CatalogValidator;
use Scutoons\Domain\Content\EntityKey;
use Scutoons\Infrastructure\AssetStorage\AssetStorages;
use Scutoons\Domain\Modules\ModuleSource;
use Scutoons\Infrastructure\Database\Database;
use stdClass;

/**
 * Immutable catalog content used by a placement. A rig's version covers its dependency closure. A master canvas
 * (`generator:<id>`, #1179) is one too: its versions are what a slot's instance pins.
 */
final class PlacementVersions
{
    private const KINDS = ['rig', 'instrument', 'preset', 'module', 'rig-preset', 'generator'];

    public function __construct(
        private readonly Database $db,
        private readonly CatalogStore $catalog,
        private readonly AssetStorages $storages,
    ) {
    }

    /** @return ?array{string, ?string} */
    public static function selector(string $selector): ?array
    {
        $parts = explode('@', $selector, 2);
        $key = $parts[0];
        $version = $parts[1] ?? null;
        if (!in_array(explode(':', $key, 2)[0], self::KINDS, true) || !EntityKey::isValid($key)
            || ($version !== null && preg_match('/^[a-f0-9]{16}$/D', $version) !== 1)) return null;
        return [$key, $version];
    }

    /** @return ?array<string, mixed> */
    public function get(string $key, ?string $version = null): ?array
    {
        if (self::selector($key) !== [$key, null]) return null;
        if ($version !== null) {
            $saved = $this->db->value('SELECT content FROM placement_versions WHERE entity_key = ? AND version = ?', [$key, $version]);
            if (is_string($saved)) return (array) json_decode($saved, false, flags: JSON_THROW_ON_ERROR);
        }

        try {
            $latest = $this->capture($key, '', []);
        } catch (ApiError $e) {
            if ($version === null) throw $e;
            $latest = null;
        }
        if ($version === null || ($latest['version'] ?? null) === $version) return $latest;

        // Format 2 scenes already allowed a holder to carry the old scene-content hash.
        // Match the exact catalog bytes from the published catalog's history.
        $entity = EntityKey::parse($key);
        $own = $entity->kind === 'rig' ? $this->rigPresets((string) $entity->id) : [];
        $ownJson = $own === [] ? '' : CatalogStore::encode(array_column($own, 'data'));
        $history = $this->db->run('SELECT before_json, after_json FROM catalog_history WHERE kind = ? AND entry_id = ? ORDER BY id DESC',
            [$entity->catalogKind(), $entity->id]);
        $current = $this->catalog->row((string) $entity->catalogKind(), (string) $entity->id)['data'] ?? null;
        if ($entity->kind === 'rig' && is_string($current) && SceneContent::version($current . $ownJson) === $version) {
            return $this->legacy($key, $version, $current);
        }
        foreach ($history as $row) {
            foreach ([$row['after_json'], $row['before_json']] as $json) {
                if (!is_string($json)) continue;
                if ($entity->kind === 'rig' && (SceneContent::version($json) === $version || SceneContent::version($json . $ownJson) === $version)) {
                    return $this->legacy($key, $version, $json);
                }
                try {
                    $candidate = $this->capture($key, '', [], $json);
                    if (($candidate['version'] ?? null) === $version) return $candidate;
                } catch (ApiError) {
                    // This historical catalog entry has a missing dependency. Continue looking for the requested version.
                }
            }
        }
        return null;
    }

    /** @return ?array<string, mixed> */
    private function legacy(string $key, string $version, string $json): ?array
    {
        $entry = $this->capture($key, '', [], $json);
        if ($entry !== null) $entry['version'] = $version;
        return $entry;
    }

    /** Build the proposed catalog entry with the same dependencies as playback, before it is published. */
    public function forValidation(string $kind, string $id, stdClass $document): ?stdClass
    {
        $pinnedNodes = static fn(stdClass $instrument): bool => (bool) array_filter(
            is_array($instrument->node ?? null) ? $instrument->node : [],
            static fn(mixed $node): bool => isset($node->module_pin)
        );
        $needs = match ($kind) {
            'instrument' => $pinnedNodes($document),
            'rig' => (bool) array_filter(is_array($document->track ?? null) ? $document->track : [], function (mixed $track) use ($pinnedNodes): bool {
                if (isset($track->instrument_pin) || isset($track->preset_pin)) return true;
                $instrument = $track->instrument ?? null;
                if (!is_string($instrument)) return false;
                $raw = $this->catalog->row('instruments', $instrument)['data'] ?? null;
                $data = is_string($raw) ? CatalogStore::reader($raw, false) : null;
                return $data instanceof stdClass && $pinnedNodes($data);
            }),
            default => false,
        };
        if (!$needs) return null;
        $entry = $this->capture("$kind:$id", '', [], CatalogStore::encode($document));
        return $entry === null ? null : (object) ['placement' => $entry];
    }

    /** Retain the exact version the editor confirmed, before it applies the edit to its draft. */
    public function retain(string $selector): void
    {
        [$key, $version] = self::selector($selector) ?? throw new ApiError(400, 'invalid_pin', 'Invalid placement selector.');
        if ($version === null) throw new ApiError(400, 'invalid_pin', 'Choose an exact version.');
        $this->db->transaction(function () use ($key, $version) {
            $entry = $this->get($key, $version);
            if ($entry === null) throw new ApiError(409, 'placement_changed', 'This version is no longer available. Review the newest version again.');
            $this->remember($key, $entry);
        });
    }

    /** @param array<string, mixed> $entry */
    public function remember(string $key, array $entry): void
    {
        $this->db->run('INSERT INTO placement_versions (entity_key, version, content) VALUES (?, ?, ?) ON DUPLICATE KEY UPDATE content = content',
            [$key, $entry['version'], CatalogStore::encode($entry)]);
        foreach ((array) ($entry['content'] ?? []) as $group => $entries) {
            $kind = match ($group) {
                'instruments' => 'instrument',
                'presets' => 'preset',
                'modules' => 'module',
                default => throw new \LogicException("Unknown placement dependency group: $group"),
            };
            foreach ((array) $entries as $child) {
                $child = (array) $child;
                $this->remember("$kind:{$child['id']}", $child);
            }
        }
        if (isset($entry['parent'])) {
            $parent = (array) $entry['parent'];
            $this->remember("preset:{$parent['id']}", $parent);
        }
        foreach ((array) ($entry['modules'] ?? []) as $child) {
            if (is_string($child)) continue; // a rig uses a list of policies; an instrument uses a map of builds
            $child = (array) $child;
            $this->remember("module:{$child['id']}", $child);
        }
    }

    /** @param array<string, mixed> $entry
     *  @return array<string, string>
     */
    public static function pin(array $entry): array
    {
        return array_intersect_key($entry, array_flip(['id', 'version', 'bundle_version']));
    }

    /** @param list<string> $stack
     *  @return ?array<string, mixed>
     */
    private function capture(string $key, string $path, array $stack, ?string $raw = null): ?array
    {
        if (in_array($key, $stack, true)) self::missing($path, $key, 'a dependency cycle');
        if (self::selector($key) !== [$key, null]) self::missing($path, $key, 'invalid reference');
        $entity = EntityKey::parse($key);
        $kind = $entity->kind;
        $id = (string) $entity->id;
        $raw ??= $this->catalog->row((string) $entity->catalogKind(), $id)['data'] ?? null;
        $data = $raw === null ? null : CatalogStore::reader($raw, false);
        if (!$data instanceof stdClass || ($data->removed ?? false) === true) return null;

        $entry = ['id' => $id, 'data' => $data];
        $receipt = $this->db->value(
            'SELECT i.bundle_version FROM factory_items i JOIN factory_releases r ON r.version = i.bundle_version
             JOIN factory_platform p ON p.id = 1 WHERE i.entity_key = ? AND i.catalog_sha256 = ?
             ORDER BY (i.bundle_version = p.version) DESC, r.installed_at DESC, i.bundle_version DESC LIMIT 1',
            [$key, hash('sha256', $raw)]
        );
        if (is_string($receipt)) $entry['bundle_version'] = $receipt;
        $dependency = function (string $type, string $id, string $at, mixed $pin = null) use ($key, $path, $stack): array {
            $ref = "$type:$id";
            $where = "$path/$at";
            $found = $pin === null
                ? $this->capture($ref, $where, [...$stack, $key])
                : $this->checkPin($ref, $pin, $where, $stack);
            if ($found === null) self::missing($where, $ref);
            return $found;
        };
        switch ($kind) {
            case 'rig':
                $content = ['instruments' => [], 'presets' => [], 'modules' => []];
                $exact = static fn(array $found): string => "{$found['id']}@{$found['version']}";
                $preset = static function (array $found) use (&$content): void {
                    for ($p = $found; $p !== null; $p = ((array) $p)['parent'] ?? null) {
                        $item = (array) $p;
                        $content['presets'][$item['id']] = $item;
                    }
                };
                foreach ($data->track ?? [] as $i => $track) {
                    if (!$track instanceof stdClass || !is_string($track->instrument ?? null)) continue;
                    $inst = $dependency('instrument', $track->instrument, "track/$i/instrument", $track->instrument_pin ?? null);
                    $content['instruments'][$exact($inst)] = $inst;
                    $track->instrument_pin = self::pin($inst);
                    if (is_string($track->preset ?? null)) {
                        $found = $dependency('preset', $track->preset, "track/$i/preset", $track->preset_pin ?? null);
                        $content['presets'][$exact($found)] = $found;
                        $track->preset_pin = self::pin($found);
                    } elseif (isset($track->preset_pin)) {
                        self::missing("$path/track/$i/preset", $key, 'the track has no preset id');
                    }
                }
                // A variant's unversioned preset and a track's exact default are separate selections.
                $variants = clone $data;
                unset($variants->track);
                foreach (CatalogValidator::rigPresets(json_decode(CatalogStore::encode($variants), true)) as $name) {
                    if (!isset($content['presets'][$name])) $preset($dependency('preset', $name, "presets/$name"));
                }
                if (is_string($data->policy->module ?? null)) {
                    $policy = $dependency('module', $data->policy->module, 'policy/module');
                    $content['modules'][$policy['id']] = $policy;
                    foreach (CatalogValidator::policyPresets($policy['data']) as $name) {
                        if (!isset($content['presets'][$name])) $preset($dependency('preset', $name, "policy/presets/$name"));
                    }
                }
                $entry['rig_presets'] = array_values(array_column($this->rigPresets($id), 'data'));
                foreach ($content as $type => $entries) {
                    ksort($entries);
                    $entry[$type] = array_keys($entries);
                    $entry['content'][$type] = (object) $entries;
                }
                break;
            case 'preset':
                if (is_string($data->parent ?? null)) $entry['parent'] = $dependency('preset', $data->parent, 'parent');
                break;
            case 'instrument':
                $entry['modules'] = new stdClass();
                foreach ($data->node ?? [] as $i => $node) {
                    $name = self::moduleId($node);
                    if ($name === null) {
                        if (isset($node->module_pin)) self::missing("$path/node/$i/module_pin", "$key", 'the node has no module kind');
                        continue;
                    }
                    $module = $dependency('module', $name, "node/$i/module_pin", $node->module_pin ?? null);
                    $node->module_pin = self::pin($module);
                    $entry['modules']->{"$name@{$module['version']}"} = $module;
                }
                break;
            case 'module':
                $hash = $data->wasm->hash ?? null;
                if (($data->descriptor->name ?? null) !== $id || !is_string($hash) || preg_match('/^[a-f0-9]{64}$/D', $hash) !== 1) return null;
                $entry['data'] = $data->descriptor;
                $entry['wasm'] = ['hash' => $hash, 'url' => $this->storages->primary()->publicUrl(ModuleSource::wasmPath($hash))];
                break;
        }
        // The CDN URL is deployment configuration. The wasm hash identifies the build.
        $entry['version'] = SceneContent::version(CatalogStore::encode(self::identity($entry)));
        return $entry;
    }

    private static function identity(mixed $value, string $field = ''): mixed
    {
        if (!is_array($value) && !$value instanceof stdClass) return $value;
        $fields = (array) $value;
        if ($field === 'wasm' && isset($fields['hash'])) unset($fields['url']);
        foreach ($fields as $key => $child) $fields[$key] = self::identity($child, (string) $key);
        return $value instanceof stdClass ? (object) $fields : $fields;
    }

    /** @return list<array{data: stdClass}> */
    private function rigPresets(string $subject): array
    {
        $out = [];
        foreach ($this->catalog->rows('rig-presets') as $row) {
            $data = CatalogStore::reader($row['data'], false);
            if ($data instanceof stdClass && ($data->rig ?? null) === $subject) $out[$row['id']] = ['data' => $data];
        }
        ksort($out);
        return array_values($out);
    }

    private static function moduleId(mixed $node): ?string
    {
        $kind = $node instanceof stdClass ? ($node->kind ?? null) : null;
        return is_string($kind) && str_starts_with($kind, 'module:') ? substr($kind, 7) : null;
    }

    /** @param list<string> $ancestors
     *  @return array<string, mixed>
     */
    private function checkPin(string $key, mixed $pin, string $path, array $ancestors = []): array
    {
        if (in_array($key, $ancestors, true)) self::missing($path, $key, 'a dependency cycle');
        $version = $pin instanceof stdClass ? ($pin->version ?? null) : null;
        $id = explode(':', $key, 2)[1];
        if (!is_string($version) || self::selector("$key@$version") === null || ($pin->id ?? $id) !== $id) {
            self::missing($path, $key, 'invalid version pin');
        }
        try {
            $entry = $this->get($key, $version);
        } catch (ApiError $e) {
            $problem = "$path" . (str_starts_with($e->getMessage(), '/') ? '' : ': ') . $e->getMessage();
            throw new ApiError(422, 'invalid_placement_pin', $problem, ['problems' => [$problem]]);
        }
        if ($entry === null || ($pin->bundle_version ?? $entry['bundle_version'] ?? null) !== ($entry['bundle_version'] ?? null)) {
            self::missing($path, "$key@$version");
        }
        return $entry;
    }

    private static function missing(string $path, string $key, string $why = 'version is missing'): never
    {
        $problem = "$path: $key ($why)";
        throw new ApiError(422, 'invalid_placement_pin', $problem, ['problems' => [$problem]]);
    }

    /**
     * Keep the master versions a chapter's slots are pinned to (#1179): a representation's `pin` beside `ref`, a slice's
     * beside `image`, a shot's beside `asset`. On publish (`$freeze`) a missing one is refused by its path. A slot
     * without a pin stands on what the chapter holds and gets none here; a pin left beside a file says nothing.
     */
    public function chapter(mixed $doc, bool $freeze): void
    {
        $list = static fn(mixed $of, string $field): array => $of instanceof stdClass && is_array($of->$field ?? null) ? $of->$field : [];
        $slot = function (mixed $at, string $field, string $path) use ($freeze): void {
            if (!$at instanceof stdClass || !isset($at->pin)) return;
            $key = $at->$field ?? null;
            if (!is_string($key) || !str_starts_with($key, 'generator:')) return;
            if ($freeze && !isset($at->pin->version)) self::missing("$path/pin", $key, 'invalid version pin');
            $this->pick($key, $at->pin, "$path/pin", $freeze, true);
        };
        foreach ($list($doc, 'scenes') as $s => $scene) {
            foreach ($list($scene, 'representations') as $r => $rep) {
                $slot($rep, 'ref', "/scenes/$s/representations/$r");
                foreach ($list($rep, 'slices') as $i => $slice) $slot($slice, 'image', "/scenes/$s/representations/$r/slices/$i");
            }
            foreach ($list($scene, 'shots') as $i => $shot) $slot($shot, 'asset', "/scenes/$s/shots/$i");
        }
    }

    /**
     * Keep the master versions a show's cell slots are pinned to: a play cell whose piece is `generator:<id>`
     * carries its use in `canvas`, with `pin` beside it. On publish (`$freeze`) a missing or broken exact one is refused
     * by its cell path; a draft may hold one its later publish will refuse, as a chapter may.
     */
    public function show(mixed $doc, bool $freeze): void
    {
        $list = static fn(mixed $of, string $field): array => $of instanceof stdClass && is_array($of->$field ?? null) ? $of->$field : [];
        foreach ($list($doc, 'rows') as $i => $row) {
            $cells = $row instanceof stdClass && ($row->cells ?? null) instanceof stdClass ? get_object_vars($row->cells) : [];
            foreach ($cells as $column => $cell) {
                if (!$cell instanceof stdClass || !isset($cell->canvas->pin)) continue;
                $key = $cell->piece ?? null;
                if (!is_string($key) || !str_starts_with($key, 'generator:')) continue;
                $path = "/rows/$i/cells/$column/canvas/pin";
                if ($freeze && !isset($cell->canvas->pin->version)) self::missing($path, $key, 'invalid version pin');
                $this->pick($key, $cell->canvas->pin, $path, $freeze, true);
            }
        }
    }

    /**
     * One use's version: its pin's, or – on publish – the newest. Null: nothing to pin.
     * @return ?array<string, mixed>
     */
    private function pick(string $key, mixed $pin, string $path, bool $freeze, bool $remember): ?array
    {
        $version = $pin instanceof stdClass ? ($pin->version ?? null) : null;
        if ($version === null && !$freeze) return null;
        try {
            $entry = $version !== null ? $this->checkPin($key, $pin, $path) : $this->get($key);
        } catch (ApiError $e) {
            if ($remember && !$freeze) return null; // a draft may hold a pin its publish will refuse
            $why = $e->getMessage();
            if (str_starts_with($why, "$path:") || str_starts_with($why, "$path/")) throw $e;
            $problem = $path . (str_starts_with($why, '/') ? '' : ': ') . $why;
            throw new ApiError(422, 'invalid_placement_pin', $problem, ['problems' => [$problem]]);
        }
        if ($entry !== null && $remember) $this->remember($key, $entry);
        return $entry;
    }

    /**
     * Resolve the pins on a scene. On publish, capture legacy references with a catalog entry as explicit pins.
     * A built-in rig or a placeholder with no fixed filler has no catalog item to pin.
     * @return array<string, array<string, mixed>>
     */
    public function scene(stdClass $doc, bool $freeze, bool $remember = false, ?stdClass $legacy = null): array
    {
        $entries = [];
        $pick = function (string $key, mixed $pin, string $path) use (&$entries, $freeze, $remember): ?array {
            $entry = $this->pick($key, $pin, $path, $freeze, $remember);
            if ($entry !== null) $entries["$key@{$entry['version']}"] = $entry;
            return $entry;
        };
        foreach ($doc->holder ?? [] as $i => $holder) {
            if (!$holder instanceof stdClass) continue;
            $pin = $holder->rig ?? null;
            $key = $pin->ref ?? null;
            $filler = $holder->ref ?? null;
            if ($key === null && is_string($filler) && preg_match('/^(character|item):(.+)$/D', $filler, $match) === 1) {
                $key = "rig:{$match[1]}.{$match[2]}";
                if ($match[1] === 'character' && $freeze) {
                    $asked = preg_replace('/\./', '-', $match[2], 1);
                    $served = $legacy->characters->{$asked}->rig->id ?? null;
                    if (is_string($served)) $key = "rig:$served";
                    elseif (str_contains($match[2], '.') && $this->get($key) === null) {
                        $key = 'rig:character.' . explode('.', $match[2], 2)[0];
                    }
                }
            }
            if (!is_string($key) || !str_starts_with($key, 'rig:')) continue;
            $entry = $pick($key, $pin, "/holder/$i/rig");
            if ($freeze && $entry !== null) $holder->rig = (object) (['ref' => $key] + self::pin($entry));
        }
        foreach ($doc->node ?? [] as $i => $node) {
            $id = self::moduleId($node);
            if ($id === null) {
                if ($freeze && isset($node->module_pin)) self::missing("/node/$i/module_pin", 'module', 'the node has no module kind');
                continue;
            }
            $entry = $pick("module:$id", $node->module_pin ?? null, "/node/$i/module_pin");
            if ($freeze && $entry !== null) $node->module_pin = (object) self::pin($entry);
        }
        return $entries;
    }
}
