<?php
declare(strict_types=1);

namespace Scutoons\Domain\Modules;

use Scutoons\Domain\ApiError;
use Scutoons\Domain\Catalog\CatalogAdmin;
use Scutoons\Domain\Catalog\CatalogStore;
use Scutoons\Domain\Catalog\CatalogValidator;
use Scutoons\Domain\Content\EntityKey;
use Scutoons\Domain\Content\EntityStore;
use Scutoons\Infrastructure\Database\Database;
use stdClass;

final class FactoryInstaller
{
    public function __construct(
        private readonly Database $db,
        private readonly CatalogStore $catalog,
        private readonly CatalogValidator $validator,
        private readonly CatalogAdmin $admin,
        private readonly EntityStore $entities,
        private readonly ModuleCompiler $compiler,
    ) {
    }

    /** @return array<string, mixed> */
    public function install(FactoryBundle $bundle, bool $apply): array
    {
        $plan = $this->db->transaction(fn() => $this->plan($bundle, false));
        if (!$apply || $plan['installed']) return $plan;
        $built = [];
        foreach ($bundle->items as $key => $item) {
            if ($plan['items'][$key] !== 'keep' && isset($item->wasmSha256)) {
                $built[$key] = $this->compiler->bundleBuild($item->document, $item->wasmSha256);
            }
        }
        try {
            return $this->db->transaction(function () use ($bundle, $built) {
                $plan = $this->plan($bundle, true);
                if ($plan['installed']) return $plan;
                $this->db->run('INSERT INTO factory_releases (version, sha256, installed_at) VALUES (?, ?, UTC_TIMESTAMP())', [$bundle->version, $bundle->hash]);
                foreach ($bundle->items as $key => $item) {
                    $entity = EntityKey::parse($key);
                    if ($plan['items'][$key] !== 'keep') {
                        $document = $built[$key] ?? $item->document;
                        if ($entity->kind === 'module' && !isset($built[$key])) throw new ApiError(409, 'factory_changed', 'The installed release changed during compilation. Retry the install.');
                        $this->publish($entity, $document, $bundle->version);
                    }
                    $published = $this->entities->published($key);
                    $stored = $this->catalog->row((string) $entity->catalogKind(), (string) $entity->id);
                    if ($published === null || $stored === null) throw new \LogicException("No published catalog item for $key.");
                    $this->db->run('INSERT INTO factory_items (bundle_version, entity_key, revision, sha256, wasm_sha256, entity_version, document_sha256, catalog_sha256) VALUES (?, ?, ?, ?, ?, ?, ?, ?)',
                        [$bundle->version, $key, $item->revision, $item->sha256, $item->wasmSha256 ?? null, $published['id'], hash('sha256', (string) $published['json']), hash('sha256', $stored['data'])]);
                }
                $retired = [];
                foreach ($plan['items'] as $key => $action) {
                    if ($action !== 'retire') continue;
                    $entity = EntityKey::parse($key);
                    $kind = (string) $entity->catalogKind();
                    $id = (string) $entity->id;
                    $published = $this->entities->published($key) ?? throw new \LogicException("No published original for $key.");
                    $last = json_decode((string) $published['json']);
                    $last->removed = true;
                    $this->entities->insertPublished($entity, CatalogStore::encode($last), "factory $bundle->version retired");
                    $this->catalog->remove($kind, $id);
                    $retired[$key] = $entity;
                }
                foreach ($retired as $key => $entity) {
                    $uses = $this->validator->uses((string) $entity->catalogKind(), (string) $entity->id);
                    if ($uses) throw new ApiError(409, 'in_use', "$key is still used.", ['uses' => $uses]);
                }
                // Validate against the complete proposed catalog, including forward references.
                foreach ($bundle->items as $key => $item) {
                    $entity = EntityKey::parse($key);
                    $stored = $this->catalog->row((string) $entity->catalogKind(), (string) $entity->id) ?? throw new \LogicException("No catalog row for $key.");
                    $json = $stored['data'];
                    $problems = $this->validator->problems((string) $entity->catalogKind(), (string) $entity->id, json_decode($json, true), json_decode($json));
                    if ($problems) throw new ApiError(422, 'invalid_catalog', "$key: " . implode('; ', $problems));
                }
                $this->db->run('UPDATE factory_platform SET version = ? WHERE id = 1', [$bundle->version]);
                $this->admin->reindexUsages();
                return array_merge($plan, ['installed' => true]);
            });
        } finally {
            $this->catalog->forget();
        }
    }

    /** @return array{bundle: string, version: string, sha256: string, installed: bool, counts: array<string, int>, items: array<string, string>} */
    private function plan(FactoryBundle $bundle, bool $lock): array
    {
        $this->catalog->forget();
        $suffix = $lock ? ' FOR UPDATE' : '';
        $head = $this->db->one('SELECT version FROM factory_platform WHERE id = 1' . $suffix);
        if ($head === null) throw new ApiError(503, 'factory_schema', 'Apply the factory migration first.');
        $current = $head['version'];
        $known = $this->db->value('SELECT sha256 FROM factory_releases WHERE version = ?', [$bundle->version]);
        if ($known !== null && $bundle->hash !== $known) throw new ApiError(409, 'factory_version_conflict', "Factory $bundle->version has different contents.");
        if ($current !== null && $current !== $bundle->version && FactoryBundle::compare($bundle->version, (string) $current) <= 0) {
            throw new ApiError(409, 'factory_version_conflict', "A release must be newer than $current.");
        }
        $old = array_column($this->db->all('SELECT * FROM factory_items WHERE bundle_version = ?', [$current]), null, 'entity_key');
        $actions = [];
        $affected = [];
        foreach (array_keys($bundle->items + $old) as $key) {
            $entity = EntityKey::parse($key);
            $item = $bundle->items[$key] ?? null;
            $prior = $old[$key] ?? null;
            $kind = (string) $entity->catalogKind();
            $id = (string) $entity->id;
            $table = CatalogStore::table($kind);
            $row = $this->db->one("SELECT data, updated_by FROM $table WHERE id = ?" . $suffix, [$id]);
            $published = $this->entities->published($key);
            $latest = $this->entities->latest($key);
            if ($prior !== null) {
                if ($row === null || $published === null || (int) $published['id'] !== (int) $prior['entity_version']
                    || hash('sha256', (string) $published['json']) !== $prior['document_sha256']
                    || hash('sha256', (string) $row['data']) !== $prior['catalog_sha256']) {
                    throw new ApiError(409, 'factory_original_changed', "$key differs from its install receipt.");
                }
                $same = $item !== null && $prior['sha256'] === $item->sha256 && $prior['wasm_sha256'] === ($item->wasmSha256 ?? null);
                if ($item !== null && ($item->revision < (int) $prior['revision'] || (!$same && $item->revision === (int) $prior['revision']))) {
                    throw new ApiError(409, 'factory_revision_conflict', "A change to $key needs a new revision.");
                }
                $action = $item === null ? 'retire' : ($same && $item->revision === (int) $prior['revision'] ? 'keep' : 'update');
            } elseif ($row === null && $latest === null) {
                $action = 'create';
            } elseif ($row === null && ($published['id'] ?? null) === ($latest['id'] ?? null)
                && ($published['message'] ?? '') !== '' && preg_match('/^factory \S+ retired$/D', (string) $published['message'])) {
                $previous = $this->db->one('SELECT revision, sha256, wasm_sha256 FROM factory_items WHERE entity_key = ? ORDER BY revision DESC LIMIT 1', [$key]);
                if (!$previous || $item === null || $item->revision <= (int) $previous['revision']) {
                    throw new ApiError(409, 'factory_revision_conflict', "Restoring $key needs a new revision.");
                }
                $action = 'create';
            } elseif ($item !== null && $row !== null && self::legacyOriginal($kind, $row, $item->document)
                && ($published === null || self::sameDocument(json_decode((string) $row['data']), json_decode((string) $published['json'])))) {
                $action = 'adopt';
            } else {
                throw new ApiError(409, 'factory_id_conflict', "$key already has local content.");
            }
            if ($action !== 'keep' && ($latest['id'] ?? null) !== ($published['id'] ?? null)) {
                throw new ApiError(409, 'factory_id_conflict', "$key has an unpublished edit.");
            }
            $actions[$key] = $action;
            if (in_array($action, ['retire', 'update'], true) || ($action === 'adopt' && $kind === 'modules'
                && (json_decode((string) $row['data'])->wasm->hash ?? null) !== $item->wasmSha256)) $affected[$key] = true;
            if ($kind === 'rig-presets' && !in_array($action, ['keep', 'adopt'], true)) {
                foreach ([$item->document->rig ?? null, json_decode((string) ($row['data'] ?? 'null'))->rig ?? null] as $subject) {
                    if (is_string($subject)) $affected["rig:$subject"] = true;
                }
            }
        }
        if ($affected) $this->checkPins($affected, $suffix);
        return ['bundle' => 'scutoons', 'version' => $bundle->version, 'sha256' => $bundle->hash,
            'installed' => $current === $bundle->version, 'counts' => array_count_values($actions), 'items' => $actions];
    }

    /** @param array<string, mixed> $row */
    private static function legacyOriginal(string $kind, array $row, stdClass $target): bool
    {
        $doc = json_decode((string) $row['data']);
        if (!$doc instanceof stdClass) return false;
        if ($kind === 'modules' && ($doc->factory ?? null) === true) {
            unset($doc->wasm, $doc->descriptor);
        } elseif (!str_starts_with((string) $row['updated_by'], 'migration:')) {
            return false;
        }
        return self::sameDocument($doc, $target);
    }

    private static function sameDocument(mixed $a, mixed $b): bool
    {
        // MariaDB JSON updates can change spacing and number spelling. Keep object/array and scalar types distinct.
        $normalize = static function (mixed $v) use (&$normalize): mixed {
            if ($v instanceof stdClass) {
                $fields = get_object_vars($v);
                ksort($fields);
                return (object) array_map($normalize, $fields);
            }
            return is_array($v) ? array_map($normalize, $v) : $v;
        };
        return json_encode($normalize($a), JSON_THROW_ON_ERROR) === json_encode($normalize($b), JSON_THROW_ON_ERROR);
    }

    private function publish(EntityKey $entity, stdClass $document, string $release): void
    {
        $kind = (string) $entity->catalogKind();
        $id = (string) $entity->id;
        $row = $this->catalog->row($kind, $id);
        if ($row === null || !self::sameDocument(json_decode($row['data']), $document)) {
            $this->catalog->save($kind, $id, $document, "factory $release");
            $json = CatalogStore::encode($document);
        } else {
            // Scene-content versions hash the stored bytes. Keep them on adoption.
            $json = $row['data'];
        }
        $published = $this->entities->published((string) $entity);
        if ($published === null || !self::sameDocument(json_decode((string) $published['json']), $document)) {
            $this->entities->insertPublished($entity, $json, "factory $release");
        }
    }

    /** @param array<string, bool> $affected */
    private function checkPins(array $affected, string $suffix): void
    {
        $rows = $this->db->run("SELECT e.entity_key, COALESCE(p.frozen_json, e.json) AS json FROM entity_versions e
            LEFT JOIN scene_placement_publications p ON p.source_version = e.id AND p.entity_version = e.id
            WHERE e.status = 'published' AND COALESCE(p.frozen_json, e.json) LIKE '%\"version\"%'" . $suffix);
        foreach ($rows as $row) {
            $document = json_decode((string) $row['json']);
            $key = self::pinned($document, $affected);
            if ($key === null && str_starts_with((string) $row['entity_key'], 'scene:')) {
                foreach ($document->holder ?? [] as $holder) {
                    $ref = $holder->rig->ref ?? null;
                    $version = $holder->rig->version ?? null;
                    if (!is_string($ref) || !is_string($version)) continue;
                    $json = $this->db->value('SELECT content FROM placement_versions WHERE entity_key = ? AND version = ?', [$ref, $version]);
                    $key = self::pinned(json_decode((string) $json), $affected);
                    if ($key !== null) break;
                }
            }
            if ($key !== null) throw new ApiError(409, 'factory_item_pinned', "{$row['entity_key']} pins $key.", ['document' => $row['entity_key'], 'item' => $key]);
        }
    }

    /** @param array<string, bool> $affected */
    private static function pinned(mixed $node, array $affected, string $field = ''): ?string
    {
        if (!is_array($node) && !$node instanceof stdClass) return null;
        if ($node instanceof stdClass && (is_string($node->version ?? null) || is_int($node->version ?? null))) {
            $ref = $node->ref ?? $node->id ?? null;
            if (is_string($ref)) {
                if (isset($affected[$ref])) return $ref;
                $kind = match ($field) {
                    'instruments', 'instrument_pin' => 'instrument',
                    'presets', 'preset_pin', 'parent' => 'preset',
                    'modules', 'module_pin' => 'module',
                    default => $field,
                };
                if (isset($affected["$kind:$ref"])) return "$kind:$ref";
            }
        }
        $children = $node instanceof stdClass ? get_object_vars($node) : $node;
        foreach ($children as $name => $child) {
            $next = is_string($name) && !in_array($field, ['instruments', 'presets', 'modules'], true) ? $name : $field;
            if (($key = self::pinned($child, $affected, $next)) !== null) return $key;
        }
        return null;
    }
}
