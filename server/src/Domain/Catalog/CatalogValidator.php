<?php
declare(strict_types=1);

namespace Scutoons\Domain\Catalog;

use Scutoons\Domain\Avatar\AvatarSlots;
use Scutoons\Domain\ApiError;
use Scutoons\Domain\Library\PlacementVersions;
use Scutoons\Domain\Library\UniverseIndex;
use Scutoons\Domain\Storyboard\Generators\GeneratorRegistry;
use Scutoons\Domain\Content\EntityKey;
use Scutoons\Domain\Modules\ModuleSource;
use Scutoons\Domain\Reader\ReaderStats;
use Scutoons\Domain\Rigs\CoreValidator;
use Scutoons\Infrastructure\Database\Database;
use stdClass;
use Throwable;

/**
 * The checks of a catalog write (agents/CATALOG.md) – the essentials of @scutoons/content `validateCatalog` /
 * `validateAlbums` (wardrobe.ts, albums.ts) on the server, per entry against the rest of the catalog:
 *   ids (pattern, `data.id` = the entry id), required fields and their types, slots / stats (code), item ↔ product ↔
 *   edition references, recipe items, scan_object grants, respawn rules, album ↔ format, featured products / variants,
 *   code type grants ↔ permissions, toons (id = a content toon id, name, redirectUrl), instrument items (`category:
 *   "instrument"` + `instrument`). Instruments / presets / rigs: only their catalog ids here (and a rig's subject = its
 *   id) – what makes them valid is the Rust core's (CoreValidator → the build service's `POST /validate`, #313), asked on
 *   every catalog write, not on a draft.
 * The client-side extras (wear overlays against the character registry, "no player plays …" warnings) stay in the
 * creator / admin (validateCatalog), they need the content registry.
 * `uses()` lists what still refers to an entry (a delete is refused while there is any).
 */
final class CatalogValidator
{
    public const ID_PATTERN = '#^[A-Za-z0-9][A-Za-z0-9_-]{0,63}$#';
    public const EDITION_ID_PATTERN = '#^[A-Za-z0-9][A-Za-z0-9_-]{0,99}$#';
    public const PERMISSION_ID_PATTERN = '#^[A-Za-z0-9][A-Za-z0-9_:.-]{0,99}$#';
    public const ALBUM_ID_PATTERN = '#^[a-z0-9][a-z0-9_]{0,63}$#';
    public const MEDIA_FORMATS = ['vinyl', 'tape', 'cd'];
    /** furniture.size bounds – % of the room's front width (@scutoons/content homes.ts FURNITURE_SIZE_MIN / _MAX) */
    public const FURNITURE_SIZE = [5, 60];
    /** the reader effects an item can start (@scutoons/content substances.ts READER_EFFECTS – CatalogTest keeps them equal) */
    public const READER_EFFECTS = ['psychedelic', 'haze'];
    /** the reader's effect sounds (@scutoons/content fx.ts FX_SOUNDS – CatalogTest keeps them equal): an item's pickup sound */
    public const FX_SOUNDS = ['pling', 'whoosh', 'thunk', 'tick', 'pop', 'thud', 'soft', 'key', 'zap', 'boom', 'hum'];
    /** a collage piece's blend (@scutoons/content collage.ts BLEND_MODES – CatalogTest keeps them equal) */
    public const BLEND_MODES = ['normal', 'multiply', 'screen', 'overlay', 'darken', 'lighten', 'color-dodge', 'color-burn',
        'hard-light', 'soft-light', 'difference', 'exclusion', 'hue', 'saturation', 'color', 'luminosity'];
    /** the files a collage piece can draw (@scutoons/content collage.ts PIECE_FILE) */
    private const PIECE_FILE = '/\.(svg|webp|png|jpe?g|gif|avif)$/i';
    /** a collage colour, #rgb | #rrggbb – mirrors @scutoons/content collage.ts COLOR (readers' CSS takes it as written; D: `$` = the end, as in JS) */
    private const HEX = '/^#(?:[0-9a-f]{3}|[0-9a-f]{6})$/iD';
    public const MEDIA_ACCESS = ['public', 'members', 'owners'];
    public const GRANT_SOURCES = ['story', 'scan'];
    public const MAX_FEATURED = 12;
    /** an instrument's id */
    public const INSTRUMENT_ID = '#^[a-z0-9][a-z0-9_-]{0,63}$#';
    /** a factory preset: dot-separated slugs (`cathedral_voice.bright`), ≤ 100 characters */
    /** a device preset's or a rig preset's id (deck-space device_preset.rs `valid_id`) */
    public const DEVICE_PRESET_ID = '#^[a-z0-9][a-z0-9_.-]{0,63}$#';
    public const PRESET_ID = '#^(?=.{1,100}$)[a-z0-9][a-z0-9_-]*(?:\.[a-z0-9][a-z0-9_-]*){0,3}$#';
    /** a rig's id = its subject (KANON's form): `character.<id>[.<persona>]` or `item.<id>` */
    public const SUBJECT = '#^(?:character\.[a-z0-9][a-z0-9_-]{0,63}(?:\.[a-z0-9][a-z0-9_-]{0,63})?|item\.[A-Za-z0-9][A-Za-z0-9_-]{0,63})$#';
    /** a master canvas's id (its address without `generator:`) and a bundle's: deck-story masters.rs `valid_id` */
    public const MASTER_ID = '#^[a-z0-9][a-z0-9_.-]{0,63}$#';
    /** an XR experience's id = the reader's `/xr/<id>` */
    public const EXPERIENCE_ID = '#^[a-z][a-z0-9-]{1,63}$#';
    public const XR_PLUGIN_ID = '#^[a-z][a-z0-9-]{0,39}$#';
    /** the CDN-root folder an experience's files lie below (its configuration's `/assets/content/…` paths) */
    public const XR_ASSETS_FOLDER = '#^[A-Za-z0-9_-]+(?:/(?!\.+(?:/|$))[A-Za-z0-9_.-]+)*$#';
    /** a plugin's compiled module, in bytes */
    public const XR_PLUGIN_MAX_BYTES = 262144;
    /** @var list<string>|null */
    private static ?array $experienceTypes = null;

    public function __construct(private readonly CatalogStore $store, private readonly Database $db, private readonly CoreValidator $core, private readonly PlacementVersions $placements,
        private readonly GeneratorRegistry $generators)
    {
    }

    /**
     * A master canvas (#1179): an id none of the Library's shipped `generator:` things (canvases, providers) has; on a
     * catalog write its fields and its weave by the core (`/validate` kind `canvases`, deck-story masters.rs).
     * @return list<string>
     */
    private function master(string $id, mixed $raw, bool $core): array
    {
        $p = [];
        if (in_array($id, [...array_keys(UniverseIndex::CANVASES), ...array_keys($this->generators->all())], true)) {
            $p[] = "generator:$id is shipped with the platform: give the master another id";
        }
        return $core ? [...$p, ...$this->core->problems('canvases', $id, $raw, [], [])] : $p;
    }

    /**
     * A bundle of masters (#1179): the core's check (`/validate` kind `canvas-bundles`) against the universe's other
     * bundles, the masters there are (stored and shipped) and the stored bundle it replaces.
     * @return list<string>
     */
    private function bundle(string $id, mixed $raw): array
    {
        $bundles = [];
        foreach ($this->store->rows('canvas-bundles') as $row) {
            if ($row['id'] !== $id) $bundles[] = CatalogStore::reader($row['data'], false);
        }
        $masters = array_map(fn(string $m) => "generator:$m", [...array_column($this->store->rows('canvases'), 'id'), ...array_keys(UniverseIndex::CANVASES)]);
        $context = (object) ['bundles' => $bundles, 'masters' => $masters];
        $before = $this->store->row('canvas-bundles', $id)['data'] ?? null;
        if (is_string($before)) $context->before = CatalogStore::reader($before, false);
        return $this->core->problems('canvas-bundles', $id, $raw, [], [], [], $context);
    }

    /**
     * The bundles a level uses (#1179, MASTERS.md decision 5) – a toon's `bundles`, the universe's in the meta entry
     * `canvases`: `{ add?, leave? }` of bundle ids, checked by the core (`/validate` kind `canvas-uses`) on a catalog write.
     * @param array<string, mixed> $data
     * @return list<string>
     */
    private function bundlesUsed(string $level, array $data, bool $core): array
    {
        if (!array_key_exists('bundles', $data)) return [];
        if (!self::isObject($data['bundles'])) return ['bundles must be { add?, leave? } (bundle ids)'];
        return $core ? $this->core->problems('canvas-uses', $level, json_decode((string) json_encode($data['bundles'])), [], []) : [];
    }

    /**
     * Problems of writing $data as entry $id of $kind (none = valid). $raw = the same data decoded with objects
     * (stdClass – `{}` and `[]` stay apart, which deck-space's serde forms need: instruments, presets, rigs); left out,
     * it is rebuilt from $data. $core: instruments / presets / rigs are also checked by the core (a catalog write – 503
     * without the build service); false for a draft, which the creator's wasm hints at instead.
     * @return list<string>
     */
    public function problems(string $kind, string $id, mixed $data, mixed $raw = null, bool $core = true): array
    {
        $p = [];
        $pattern = match ($kind) {
            'toons' => EntityKey::TOON_PATTERN,
            'editions' => self::EDITION_ID_PATTERN,
            'permissions' => self::PERMISSION_ID_PATTERN,
            'albums' => self::ALBUM_ID_PATTERN,
            'featured' => '#^[A-Za-z0-9][A-Za-z0-9_:-]{0,190}$#',
            'instruments' => self::INSTRUMENT_ID,
            'modules' => ModuleSource::ID_PATTERN,
            'presets' => self::PRESET_ID,
            'rigs' => self::SUBJECT,
            'device-presets', 'rig-presets' => self::DEVICE_PRESET_ID,
            'experiences' => self::EXPERIENCE_ID,
            'canvases', 'canvas-bundles' => self::MASTER_ID,
            default => self::ID_PATTERN,
        };
        if (!preg_match($pattern, $id)) $p[] = "id \"$id\" is not a valid $kind id";
        if ($kind === 'permissions') {
            if (!is_string($data) || trim($data) === '') $p[] = 'a permission is its description (a non-empty string)';
            return $p;
        }
        if (!self::isObject($data)) return [...$p, 'data must be a JSON object'];
        /** @var array<string, mixed> $data */
        if (CatalogStore::KINDS[$kind]['data_id'] && ($data['id'] ?? null) !== $id) $p[] = "data.id must be \"$id\"";
        if (array_key_exists(CatalogStore::ACCEPTED_WARNINGS, $data)) {
            $accepted = $data[CatalogStore::ACCEPTED_WARNINGS];
            if (!is_array($accepted) || !array_is_list($accepted) || $accepted === [] || array_filter($accepted, fn($k) => !is_string($k) || $k === '' || strlen($k) > 500) !== []) {
                $p[] = 'accepted_warnings must be a list of warning keys (left out when empty)';
            }
        }
        $add = match ($kind) {
            'items' => $this->item($id, $data),
            'recipes' => $this->recipe($data),
            'albums' => self::album($data),
            'home-scenes' => self::homeScene($data),
            'airlift-carriers' => self::airliftCarrier($data),
            'products' => $this->product($data),
            'editions' => self::edition($data),
            'featured' => $this->featured($id, $data),
            'code-types' => $this->codeType($data),
            'toons' => [...self::toon($data), ...$this->bundlesUsed("toon:$id", $data, $core)],
            'meta' => [...self::meta($id, $data), ...($id === 'canvases' ? $this->bundlesUsed('universe', $data, $core) : [])],
            'modules' => self::module($data),
            'device-presets' => $this->devicePreset($id, $data, self::rigData($raw ?? json_decode((string) json_encode($data))), $core),
            'rig-presets' => $core ? $this->core->problems('rig-presets', $id, self::rigData($raw ?? json_decode((string) json_encode($data))), [], []) : [],
            'instruments', 'presets', 'rigs' => $this->rigKind($kind, $id, self::rigData($raw ?? json_decode((string) json_encode($data))), $core),
            'experiences' => $this->experience($id, $data, $raw, $core),
            'canvases' => $this->master($id, $raw ?? json_decode((string) json_encode($data)), $core),
            'canvas-bundles' => $core ? $this->bundle($id, $raw ?? json_decode((string) json_encode($data))) : [],
            default => [],
        };
        return [...$p, ...$add];
    }

    /**
     * An XR experience. Of scenes (#1139, `scenes` listed – deck-space experience.rs, made in the deck editor): its type
     * here (the schema's list), on a catalog write its form by the core (`/validate` kind `experiences`) and every scene
     * it lists published. Else OSCT's imported shape the reader plays (@scutoons/content xr.ts XrExperience): its fields
     * and their types; whether the configuration plays is the reader's @scutoons/xr-engine contract.
     * @param array<string, mixed> $experience
     * @return list<string>
     */
    private function experience(string $id, array $experience, mixed $raw, bool $core): array
    {
        if (array_key_exists('scenes', $experience) && !array_key_exists('configuration', $experience)) {
            $p = in_array($experience['type'] ?? null, self::experienceTypes(), true) ? [] : ['type must be one of ' . implode(', ', self::experienceTypes())];
            if (!$core) return $p;
            $p = [...$p, ...$this->core->problems('experiences', $id, $raw ?? json_decode((string) json_encode($experience)), [], [])];
            foreach (is_array($experience['scenes']) ? $experience['scenes'] : [] as $scene) {
                if (!is_string($scene) || !str_starts_with($scene, 'scene:')) continue;
                $published = $this->db->value("SELECT json FROM entity_versions WHERE entity_key = ? AND status = 'published' ORDER BY id DESC LIMIT 1", [$scene]);
                if ($published === null || CatalogDocs::isTombstone(json_decode((string) $published, true))) $p[] = "$scene is not published: publish it with the experience";
            }
            return $p;
        }
        $p = [];
        $extra = array_diff(array_keys($experience), ['id', 'type', 'title', 'toons', 'source', 'assets', 'configuration', 'plugins', 'sporeFaces', CatalogStore::ACCEPTED_WARNINGS]);
        if ($extra) $p[] = 'an experience has no field ' . implode(', ', $extra);
        if (!in_array($experience['type'] ?? null, self::experienceTypes(), true)) $p[] = 'type must be one of ' . implode(', ', self::experienceTypes());
        $title = $experience['title'] ?? null;
        $texts = is_array($title) && $title !== [] && !array_is_list($title)
            && array_filter($title, fn($t, $l) => !is_string($l) || !preg_match(EntityKey::LOCALE_PATTERN, $l) || !is_string($t) || trim($t) === '', ARRAY_FILTER_USE_BOTH) === [];
        if (!$texts) $p[] = 'title must be { <locale>: text }';
        $toons = $experience['toons'] ?? null;
        if (!is_array($toons) || !array_is_list($toons) || array_filter($toons, fn($t) => !is_string($t) || !preg_match(EntityKey::TOON_PATTERN, $t)) !== []) $p[] = 'toons must be a list of toon ids';
        if (array_key_exists('source', $experience)) {
            $osct = is_array($experience['source']) ? ($experience['source']['osct'] ?? null) : null;
            $named = fn(string $f) => is_array($osct) && is_string($osct[$f] ?? null) && $osct[$f] !== '';
            if (!is_array($osct) || !($named('experience') && $named('build') && $named('schema') && $named('app') && (!array_key_exists('scene', $osct) || $named('scene')))) {
                $p[] = 'source must be { osct: { experience, scene?, build, schema, app } } (texts)';
            }
        }
        $assets = $experience['assets'] ?? null;
        if (!is_string($assets) || !preg_match(self::XR_ASSETS_FOLDER, $assets)) $p[] = 'assets must be the CDN folder of its files (`xr/<id>/<build>`, no slash at either end)';
        if (array_key_exists('sporeFaces', $experience) && !self::isObject($experience['sporeFaces'])) {
            $p[] = 'sporeFaces must be an object keyed by XR node address';
        }
        $config = $experience['configuration'] ?? null;
        if (!self::isObject($config)) {
            $p[] = 'configuration must be OSCT\'s game configuration (an object)';
        } else {
            /** @var array<string, mixed> $config */
            $schema = is_array($config['version'] ?? null) ? ($config['version']['schema'] ?? null) : null;
            if (!is_string($schema) || !preg_match('#^[0-9]{1,3}\.[0-9]{1,3}$#', $schema)) $p[] = 'configuration.version.schema must be a schema version like "5.0"';
            $scenes = $config['scenes'] ?? null;
            if (!is_array($scenes) || $scenes === [] || !array_is_list($scenes)) $p[] = 'configuration.scenes must be a list of at least one scene';
            $entries = $config['entries'] ?? null;
            if (!is_array($entries) || !array_is_list($entries)) $p[] = 'configuration.entries must be a list';
        }
        $plugins = $experience['plugins'] ?? null;
        if (!is_array($plugins) || !array_is_list($plugins)) return [...$p, 'plugins must be a list'];
        $seen = [];
        foreach ($plugins as $i => $plugin) {
            $id = is_array($plugin) ? ($plugin['id'] ?? null) : null;
            $at = is_string($id) ? "plugin $id" : "plugins[$i]";
            if (!is_string($id) || !preg_match(self::XR_PLUGIN_ID, $id)) $p[] = "$at: id must match " . trim(self::XR_PLUGIN_ID, '#');
            elseif (isset($seen[$id])) $p[] = "$at: the id is used twice";
            else $seen[$id] = true;
            $api = is_array($plugin) ? ($plugin['api'] ?? null) : null;
            if (!is_string($api) || !preg_match('#^[0-9]{1,3}\.[0-9]{1,3}$#', $api)) $p[] = "$at: api must be a plugin API version like \"3.1\"";
            $code = is_array($plugin) ? ($plugin['code'] ?? null) : null;
            if (!is_string($code) || trim($code) === '') $p[] = "$at: code must be the compiled module (a text)";
            elseif (strlen($code) > self::XR_PLUGIN_MAX_BYTES) $p[] = "$at: code is larger than " . self::XR_PLUGIN_MAX_BYTES . ' bytes';
        }
        return $p;
    }

    /**
     * The experience types: @scutoons/content xr.ts XR_EXPERIENCE_TYPES, read from the schema generated from it
     * @return list<string>
     */
    public static function experienceTypes(): array
    {
        if (self::$experienceTypes === null) {
            $schema = json_decode((string) file_get_contents(dirname(__DIR__, 3) . '/schema/content/catalog.schema.json'), true);
            $enum = is_array($schema) ? ($schema['definitions']['XrExperienceType']['enum'] ?? null) : null;
            self::$experienceTypes = is_array($enum) ? array_values(array_filter($enum, 'is_string')) : [];
        }
        return self::$experienceTypes;
    }

    /**
     * A rig module (#281, ModuleSource): { id, name?, factory?, origin?, files, descriptor?, wasm? } – the sources, and what
     * a compile wrote; `factory: true` marks one of the platform's read-only modules (#350, only a migration sets it),
     * `origin` the module a derivative was copied from
     * @param array<string, mixed> $module
     * @return list<string>
     */
    private static function module(array $module): array
    {
        $p = [];
        $extra = array_diff(array_keys($module), ['id', 'name', 'factory', 'origin', 'files', 'descriptor', 'wasm', CatalogStore::ACCEPTED_WARNINGS]);
        if ($extra) $p[] = 'a module has no field ' . implode(', ', $extra);
        if (array_key_exists('name', $module) && !self::text($module['name'])) $p[] = 'name must be a text or { <locale>: text }';
        if (array_key_exists('factory', $module) && $module['factory'] !== true) $p[] = 'factory is true or absent';
        if (array_key_exists('origin', $module) && !(is_string($module['origin']) && preg_match(ModuleSource::ID_PATTERN, $module['origin']))) $p[] = 'origin must be a module id';
        return [...$p, ...ModuleSource::filesProblems($module['files'] ?? null), ...ModuleSource::resultProblems($module)];
    }

    /**
     * A device preset: the core's problems (deck-space `DevicePreset::problems`). Factory presets ship in the deck
     * image and are never catalog entries: `factory` is refused here, so no write makes one.
     * @param array<string, mixed> $data
     * @return list<string>
     */
    private function devicePreset(string $id, array $data, mixed $raw, bool $core): array
    {
        $p = array_key_exists('factory', $data) ? ['factory presets ship with the deck; a preset in the catalog is a member\'s own (derive one: origin)'] : [];
        return $core ? [...$p, ...$this->core->problems('device-presets', $id, $raw, [], [])] : $p;
    }

    /**
     * An instrument / preset / rig: the core's problems (#313) – the document goes with what it names from the catalog, by
     * value: a preset's instrument and its ancestors, a rig's instruments and presets with theirs (this entry counts with
     * its new data, so it is never a lookup of itself). A rig's subject is its catalog id (the catalog's rule).
     * @param 'instruments'|'presets'|'rigs' $kind
     * @return list<string>
     */
    private function rigKind(string $kind, string $id, mixed $data, bool $core): array
    {
        $p = [];
        if ($kind === 'rigs' && (!$data instanceof stdClass || ($data->subject ?? null) !== $id)) $p[] = "rig $id: subject must be \"$id\"";
        if (!$core) {
            // #412: a draft may name a module that is only a draft or not compiled yet (the publish asks again), not one that does not exist
            $none = [];
            return $kind === 'rigs' && $data instanceof stdClass ? [...$p, ...array_filter($this->policyModule($id, $data, $none), fn(string $m) => str_contains($m, 'is not in the catalog'))] : $p;
        }
        $placement = null;
        if ($data instanceof stdClass) {
            try {
                $placement = $this->placements->forValidation(match ($kind) {
                    'rigs' => 'rig', 'instruments' => 'instrument', default => 'preset',
                }, $id, $data);
            } catch (ApiError $e) {
                if ($e->errorCode !== 'invalid_placement_pin') throw $e;
                return [...$p, $e->getMessage()];
            }
        }
        $instrumentIds = [];
        $presetIds = [];
        if ($data instanceof stdClass && $kind === 'presets') {
            $instrumentIds[] = $data->instrument ?? null;
            $presetIds[] = $data->parent ?? null;
        } elseif ($data instanceof stdClass && $kind === 'rigs') {
            $decoded = json_decode((string) json_encode($data), true);
            $instrumentIds = array_column(self::tracks($decoded), 'instrument');
            $presetIds = self::rigPresets($decoded);
        }
        $instruments = [];
        foreach (array_unique(array_filter($instrumentIds, 'is_string')) as $i) {
            if (($entry = $this->rigEntry('instruments', $i)) !== null) $instruments[] = $entry;
        }
        $modules = [];
        if ($kind === 'rigs' && $data instanceof stdClass) {
            $policy = self::policyModule($id, $data, $modules);
            if ($policy !== []) return [...$p, ...$policy];
            foreach ($modules as $descriptor) $presetIds = [...$presetIds, ...self::policyPresets($descriptor)];
        }
        $presets = [];
        $queue = array_values(array_filter($presetIds, 'is_string'));
        $seen = $kind === 'presets' ? [$id => true] : [];
        while ($queue !== []) {
            $pid = (string) array_shift($queue);
            if (isset($seen[$pid])) continue;
            $seen[$pid] = true;
            $entry = $this->rigEntry('presets', $pid);
            if ($entry === null) continue;
            $presets[] = $entry;
            if (is_string($entry->parent ?? null)) $queue[] = $entry->parent;
        }
        // #803: the modules the instrument's nodes name (an instrument's own, a preset's or a rig's instruments') – the core
        // knows a `module:<id>` kind only from the descriptors it is sent
        $named = array_map(fn(stdClass $d) => $d->name ?? null, $modules);
        foreach ($this->moduleDescriptors(self::moduleKinds($kind === 'instruments' ? [$data, ...$instruments] : $instruments)) as $descriptor) {
            if (!in_array($descriptor->name ?? null, $named, true)) $modules[] = $descriptor;
        }
        return [...$p, ...$this->core->problems($kind, $id, $data, $instruments, $presets, $modules, $placement)];
    }

    /**
     * #803: the module ids (`module:<id>` node kinds) of these instruments' nodes
     * @param list<mixed> $instruments
     * @return list<string>
     */
    public static function moduleKinds(array $instruments): array
    {
        $ids = [];
        foreach ($instruments as $instrument) {
            $nodes = $instrument instanceof stdClass ? ($instrument->node ?? null) : null;
            foreach (is_array($nodes) ? $nodes : [] as $node) {
                $k = $node instanceof stdClass ? ($node->kind ?? null) : null;
                if (is_string($k) && str_starts_with($k, 'module:')) $ids[] = substr($k, 7);
            }
        }
        return array_values(array_unique($ids));
    }

    /**
     * The presets a policy module may choose from – the `choices` of its `<track>:@preset` outputs: the rig's presets
     * with them are what the core is sent and the decks are served (deck-space `policy::preset_choices` is the rule)
     * @return list<string>
     */
    public static function policyPresets(stdClass $descriptor): array
    {
        $ids = [];
        foreach (is_array($descriptor->ports ?? null) ? $descriptor->ports : [] as $port) {
            if (!$port instanceof stdClass || ($port->dir ?? null) !== 'out' || !is_string($port->path ?? null) || !str_ends_with($port->path, ':@preset')) continue;
            foreach (is_array($port->choices ?? null) ? $port->choices : [] as $choice) {
                if (is_string($choice)) $ids[] = $choice;
            }
        }
        return array_values(array_unique($ids));
    }

    /**
     * A code rig's policy module (#414, research/RIG-MODULE-GROUPS.md decision 5): the descriptor of the `module:<id>` document
     * its `policy.module` names, which the compile service wrote into it – the core checks the policy against it. Added to
     * $modules (none for a declarative rig); the problems say what keeps it from being checked: no such module, not compiled
     * yet, or a descriptor under another name (the core looks the policy up by its descriptor's name).
     * @param list<mixed> $modules
     * @return list<string>
     */
    private function policyModule(string $id, stdClass $rig, array &$modules): array
    {
        $policy = $rig->policy ?? null;
        $module = $policy instanceof stdClass ? ($policy->module ?? null) : null;
        if (!is_string($module)) return []; // no policy, or a malformed one: the core says what is wrong with it
        $entry = $this->rigEntry('modules', $module);
        if ($entry === null) return ["rig $id: the policy module \"$module\" is not in the catalog"];
        $descriptor = $entry->descriptor ?? null;
        if (!$descriptor instanceof stdClass) return ["rig $id: the policy module \"$module\" has no descriptor yet – compile it first"];
        if (($descriptor->name ?? null) !== $module) return ["rig $id: the module document \"$module\" carries the descriptor of \"" . (is_string($descriptor->name ?? null) ? $descriptor->name : '?') . '"'];
        $modules[] = $descriptor;
        return [];
    }

    /**
     * The descriptors of these catalog modules, decoded with objects – the ones the catalog has, compiled, under their own
     * name; for the rest the core names what is missing (a scene's module nodes)
     * @param list<string> $ids
     * @return list<stdClass>
     */
    public function moduleDescriptors(array $ids): array
    {
        $descriptors = [];
        foreach (array_unique($ids) as $id) {
            $descriptor = $this->rigEntry('modules', $id)->descriptor ?? null;
            if ($descriptor instanceof stdClass && ($descriptor->name ?? null) === $id) $descriptors[] = $descriptor;
        }
        return $descriptors;
    }

    /** an instrument / preset of the catalog decoded with objects (as deck-space reads it), null when there is none */
    public function rigEntry(string $kind, string $id): ?stdClass
    {
        $row = $this->store->row($kind, $id);
        $data = $row !== null ? CatalogStore::reader($row['data'], false) : null;
        return $data instanceof stdClass ? $data : null;
    }

    /** the data without the admin's accepted warnings (never served; the core would refuse the unknown field) */
    private static function rigData(mixed $raw): mixed
    {
        if ($raw instanceof stdClass) {
            $raw = clone $raw;
            unset($raw->{CatalogStore::ACCEPTED_WARNINGS});
        }
        return $raw;
    }

    /**
     * What refers to entry $id of $kind (descriptions; empty = it may be deleted)
     * @return list<string>
     */
    public function uses(string $kind, string $id): array
    {
        $uses = [];
        switch ($kind) {
            case 'items':
                foreach ($this->store->map('recipes') as $rid => $recipe) {
                    if (in_array($id, self::recipeItems($recipe), true)) $uses[] = "recipe $rid";
                }
                foreach ($this->store->map('products') as $pid => $product) {
                    if (is_array($product) && ($product['item_id'] ?? null) === $id) $uses[] = "product $pid";
                }
                foreach ($this->store->map('items') as $iid => $item) {
                    if ($iid !== $id && in_array($id, self::scanGrants($item), true)) $uses[] = "item $iid (scan_object grants it)";
                }
                $uses = [...$uses, ...$this->count('SELECT COUNT(*) FROM inventory WHERE item_id = ?', [$id], 'inventory entries'),
                    ...$this->count('SELECT COUNT(*) FROM code_items WHERE item_id = ?', [$id], 'codes contain it')];
                break;
            case 'editions':
                foreach (['items', 'products'] as $other) {
                    foreach ($this->store->map($other) as $oid => $entry) {
                        if (is_array($entry) && ($entry['edition_id'] ?? null) === $id) $uses[] = rtrim($other, 's') . " $oid";
                    }
                }
                $uses = [...$uses, ...$this->count('SELECT COUNT(*) FROM qr WHERE edition_id = ?', [$id], 'codes of the edition')];
                break;
            case 'products':
                foreach ($this->store->map('featured') as $fid => $f) {
                    if (is_array($f) && ($f['product'] ?? null) === $id) $uses[] = "featured $fid";
                }
                foreach ($this->store->map('items') as $iid => $item) {
                    if (is_array($item) && ($item['product'] ?? null) === $id) $uses[] = "item $iid";
                }
                break;
            case 'albums':
                foreach ($this->store->map('items') as $iid => $item) {
                    if (is_array($item) && ($item['album'] ?? null) === $id) $uses[] = "item $iid";
                }
                break;
            case 'permissions':
                foreach ($this->store->map('code-types') as $tid => $type) {
                    if (is_array($type) && in_array($id, (array) ($type['grants'] ?? []), true)) $uses[] = "code type $tid";
                }
                break;
            case 'code-types':
                if ($id === CatalogStore::DEFAULT_CODE_TYPE) $uses[] = 'the default of every type that is not listed';
                else $uses = $this->count('SELECT COUNT(*) FROM qr WHERE type = ?', [$id], 'codes of this type');
                break;
            case 'toons':
                foreach (['items', 'albums', 'products', 'editions'] as $other) {
                    foreach ($this->store->map($other) as $oid => $entry) {
                        if (is_array($entry) && ($entry['toon'] ?? null) === $id) $uses[] = rtrim($other, 's') . " $oid";
                    }
                }
                $uses = [...$uses, ...$this->count('SELECT COUNT(DISTINCT entity_key) FROM entity_versions WHERE toon = ?', [$id], 'content entities')];
                break;
            case 'meta':
                $uses[] = 'the meta entries cannot be deleted';
                break;
            case 'instruments':
                foreach ($this->store->map('presets') as $pid => $preset) {
                    if (is_array($preset) && ($preset['instrument'] ?? null) === $id) $uses[] = "preset $pid";
                }
                foreach ($this->store->map('rigs') as $rid => $rig) {
                    if (in_array($id, array_column(self::tracks($rig), 'instrument'), true)) $uses[] = "rig $rid";
                }
                foreach ($this->store->map('items') as $iid => $item) {
                    if (is_array($item) && ($item['instrument'] ?? null) === $id) $uses[] = "item $iid";
                }
                break;
            case 'presets':
                foreach ($this->store->map('presets') as $pid => $preset) {
                    if (is_array($preset) && ($preset['parent'] ?? null) === $id) $uses[] = "preset $pid (derives from it)";
                }
                foreach ($this->store->map('rigs') as $rid => $rig) {
                    if (in_array($id, self::rigPresets($rig), true)) $uses[] = "rig $rid";
                }
                break;
            case 'canvases':
                // #1179: a master stays while a bundle holds it (moved out first)
                foreach ($this->store->map('canvas-bundles') as $bid => $bundle) {
                    if (is_array($bundle) && in_array("generator:$id", (array) ($bundle['masters'] ?? []), true)) $uses[] = "canvas bundle $bid";
                }
                break;
        }
        return $uses;
    }

    // ── Kinds ─────────────────────────────────────────────────────────────────────────────────────────────

    /**
     * @param array<string, mixed> $item
     * @return list<string>
     */
    private function item(string $id, array $item): array
    {
        $p = [];
        if (!self::text($item['name'] ?? null)) $p[] = "$id: name must be a text or { <locale>: text }";
        if (!in_array($item['kind'] ?? null, ['physical', 'virtual'], true)) $p[] = "$id: kind must be physical or virtual";
        if (!is_string($item['category'] ?? null) || $item['category'] === '') $p[] = "$id: category is required";
        if (array_key_exists('toon', $item) && $item['toon'] !== null && !(is_string($item['toon']) && preg_match(EntityKey::TOON_PATTERN, $item['toon']))) $p[] = "$id: toon must be a toon id or null";
        if (($item['slot'] ?? null) !== null && !AvatarSlots::isSlot($item['slot'])) $p[] = "$id: unknown slot \"" . self::show($item['slot']) . '" (' . implode(', ', AvatarSlots::ALL) . ')';
        // a story may take it (VN takeItem) – never a physical item (claims move those; owner 2026-10-07, BACKLOG 10.38)
        if (($item['takeable'] ?? null) === true && ($item['kind'] ?? null) === 'physical') $p[] = "$id: a physical item can't be takeable (only claims move it)";
        foreach (['stackable', 'starter', 'default_worn', 'giftable', 'takeable'] as $flag) {
            if (array_key_exists($flag, $item) && $item[$flag] !== null && !is_bool($item[$flag])) $p[] = "$id: $flag must be true or false";
        }
        if (array_key_exists('icon', $item) && $item['icon'] !== null && !is_string($item['icon'])) $p[] = "$id: icon must be a path";
        // a 3D model (FEATURES 10.102): one self-contained .glb (ASSETS.md "3D models")
        if (($item['model'] ?? null) !== null && !self::isGlb($item['model'])) $p[] = "$id: model must be a .glb path";
        if (($item['vinyl'] ?? null) !== null) $p = [...$p, ...self::vinyl($id, $item['vinyl'])];
        if (array_key_exists('grantable', $item) && !(is_array($item['grantable']) && array_is_list($item['grantable'])
                && array_diff($item['grantable'], self::GRANT_SOURCES) === [])) $p[] = "$id: grantable must be a list of " . implode(', ', self::GRANT_SOURCES);
        if (array_key_exists('skills', $item) && $item['skills'] !== null && !(is_array($item['skills']) && array_is_list($item['skills'])
                && array_filter($item['skills'], fn($s) => !self::isObject($s) || !is_string($s['type'] ?? null)) === [])) $p[] = "$id: skills must be a list of { type, … }";
        if (array_key_exists('variants', $item) && $item['variants'] !== null) $p = [...$p, ...self::variants($id, $item['variants'])];
        // substances (ITEMS.md "Substances"): stat changes of known stats, a timed effect, the `apply` skill
        $skills = is_array($item['skills'] ?? null) ? $item['skills'] : [];
        $applies = array_filter($skills, fn($s) => is_array($s) && ($s['type'] ?? null) === 'apply') !== [];
        $substance = (is_array($item['effects'] ?? null) && $item['effects'] !== []) || ($item['effect'] ?? null) !== null || ($item['sober'] ?? null) !== null;
        // sobering up (owner 2026-10-08): each piece takes this share off every running effect's remaining time
        if (($item['sober'] ?? null) !== null && !((is_float($item['sober']) || is_int($item['sober'])) && $item['sober'] > 0 && $item['sober'] < 1)) $p[] = "$id: sober must be a share between 0 and 1 (0.5 halves a running effect)";
        // a wearable's tint while worn (owner 2026-10-08: sunglasses make everything orange)
        if (($item['worn_tint'] ?? null) !== null && !(is_string($item['worn_tint']) && preg_match('/^#[0-9a-fA-F]{6}$/', $item['worn_tint']))) $p[] = "$id: worn_tint must be a colour #rrggbb";
        if (($item['effects'] ?? null) !== null) {
            if (!is_array($item['effects']) || !array_is_list($item['effects'])) $p[] = "$id: effects must be a list of { stat, delta }";
            else foreach ($item['effects'] as $e) {
                if (!is_array($e) || !ReaderStats::isStat($e['stat'] ?? null)) $p[] = "$id: unknown stat \"" . self::show(is_array($e) ? ($e['stat'] ?? null) : null) . '" (' . implode(', ', array_keys(ReaderStats::DEFINITIONS)) . ')';
                elseif (!is_int($e['delta'] ?? null) && !is_float($e['delta'] ?? null) || ($e['delta'] ?? 0) == 0) $p[] = "$id: delta must be a number ≠ 0";
            }
        }
        if (($item['effect'] ?? null) !== null) {
            $effect = $item['effect'];
            if (!is_array($effect) || !in_array($effect['kind'] ?? null, self::READER_EFFECTS, true)
                || !(is_int($effect['duration_min'] ?? null) || is_float($effect['duration_min'] ?? null)) || $effect['duration_min'] <= 0) $p[] = "$id: effect must be { kind: " . implode(' | ', self::READER_EFFECTS) . ', duration_min > 0 }';
        }
        if ($substance !== $applies) $p[] = $substance ? "$id: a substance needs the \"apply\" skill" : "$id: the \"apply\" skill needs effects, an effect or sober";
        // scan_object grants an item that is grantable by "scan" (this entry counts with its new data)
        $items = $this->store->map('items');
        $items[$id] = $item;
        foreach (self::scanGrants($item) as $grant) {
            $target = $items[$grant] ?? null;
            if (!is_array($target)) $p[] = "$id: scan_object grants an unknown item \"$grant\"";
            elseif (!in_array('scan', (array) ($target['grantable'] ?? []), true)) $p[] = "$id: \"$grant\" must be grantable by \"scan\"";
        }
        foreach ($skills as $skill) {
            if (is_array($skill) && ($skill['type'] ?? null) === 'scan_object' && is_array($skill['map'] ?? null)
                && array_filter($skill['map'], fn($m) => !is_array($m) || !is_array($m['labels'] ?? null) || $m['labels'] === []) !== []) $p[] = "$id: every scan_object map entry needs labels";
        }
        if (!in_array('scan', (array) ($item['grantable'] ?? []), true)) {
            foreach ($items as $other => $o) {
                if ($other !== $id && in_array($id, self::scanGrants($o), true)) $p[] = "$id: item $other grants it by scan – keep \"scan\" in grantable";
            }
        }
        if (($item['default_worn'] ?? null) === true && (($item['starter'] ?? null) !== true || !is_string($item['slot'] ?? null))) $p[] = "$id: default_worn: true is only for starter items with a slot";
        if (($item['edition_id'] ?? null) !== null && !is_array($this->store->get('editions', (string) self::show($item['edition_id'])))) $p[] = "$id: unknown edition \"" . self::show($item['edition_id']) . '"';
        if (($item['product'] ?? null) !== null && !is_array($this->store->get('products', (string) self::show($item['product'])))) $p[] = "$id: unknown product \"" . self::show($item['product']) . '"';
        // item limits (BACKLOG 10.39, ITEMS.md "Item limits"): placements on slices in every toon / owners in the world
        foreach (['placements', 'max_world', 'max'] as $limit) {
            if (($item[$limit] ?? null) !== null && !(is_int($item[$limit]) && $item[$limit] >= 1)) $p[] = "$id: $limit must be a whole number ≥ 1 (or none)";
        }
        if (array_key_exists('respawn', $item)) foreach (ItemRespawn::problems($item['respawn']) as $problem) $p[] = "$id: $problem";
        // agents/FX.md: the sound when a picked-up placement lands in the bag (none = pling, "none" = silent)
        if (($item['sound'] ?? null) !== null && !in_array($item['sound'], [...self::FX_SOUNDS, 'none'], true)) $p[] = "$id: sound must be none or one of " . implode(', ', self::FX_SOUNDS);
        // albums.ts: a record plays only with a player for its format
        if (($item['plays'] ?? null) !== null && !(is_array($item['plays']) && $item['plays'] !== [] && array_diff($item['plays'], self::MEDIA_FORMATS) === [])) $p[] = "$id: plays must be a list of " . implode(', ', self::MEDIA_FORMATS);
        $hasAlbum = ($item['album'] ?? null) !== null;
        $hasFormat = ($item['format'] ?? null) !== null;
        if ($hasFormat && !in_array($item['format'], self::MEDIA_FORMATS, true)) $p[] = "$id: format must be one of " . implode(', ', self::MEDIA_FORMATS);
        if ($hasAlbum && !is_array($this->store->get('albums', (string) self::show($item['album'])))) $p[] = "$id: unknown album \"" . self::show($item['album']) . '"';
        if ($hasAlbum !== $hasFormat) $p[] = "$id: a media item needs both album and format";
        return [...$p, ...self::container($id, $item, $items), ...self::furniture($id, $item), ...$this->instrumentItem($id, $item)];
    }

    /**
     * An instrument as an item (owner 2026-11-01, research/INSTRUMENTS.md §5): `category: "instrument"` with
     * `instrument: "<catalog_instruments id>"` – the item brings the picture, the name, grants, editions; the instrument
     * row brings the graph. Several items may grant one instrument.
     *
     * @param array<string, mixed> $item
     * @return list<string>
     */
    private function instrumentItem(string $id, array $item): array
    {
        $instrument = $item['instrument'] ?? null;
        if ($instrument === null) return ($item['category'] ?? null) === 'instrument' ? ["$id: the category \"instrument\" needs instrument: \"<instrument id>\""] : [];
        $p = [];
        if (!is_string($instrument) || $this->store->row('instruments', $instrument) === null) $p[] = "$id: unknown instrument \"" . self::show($instrument) . '"';
        if (($item['category'] ?? null) !== 'instrument') $p[] = "$id: instrument is only for the category \"instrument\"";
        return $p;
    }

    /**
     * a rig's tracks (decoded as arrays)
     * @return list<array<string, mixed>>
     */
    private static function tracks(mixed $rig): array
    {
        $tracks = is_array($rig) ? ($rig['track'] ?? []) : [];
        return is_array($tracks) ? array_values(array_filter($tracks, 'is_array')) : [];
    }

    /**
     * every preset a rig names: its tracks' and its personas' / moods' (decoded as arrays)
     * @return list<string>
     */
    public static function rigPresets(mixed $rig): array
    {
        $ids = array_column(self::tracks($rig), 'preset');
        foreach (['personas', 'moods'] as $field) {
            foreach (is_array($rig) && is_array($rig[$field] ?? null) ? $rig[$field] : [] as $variant) {
                foreach (is_array($variant) && is_array($variant['presets'] ?? null) ? $variant['presets'] : [] as $preset) $ids[] = $preset;
            }
        }
        return array_values(array_unique(array_filter($ids, 'is_string')));
    }

    /**
     * Furniture (@scutoons/content homes.ts `validateHomes`, research/CAVE.md D4): `furniture: { size 5–60 (% of the
     * room's front width), image, workshop? }` with the category `furniture`, never stackable.
     *
     * @param array<string, mixed> $item
     * @return list<string>
     */
    private static function furniture(string $id, array $item): array
    {
        $p = [];
        $f = $item['furniture'] ?? null;
        if ($f !== null) {
            $size = is_array($f) ? ($f['size'] ?? null) : null;
            if (!is_array($f) || array_is_list($f) || !(is_int($size) || is_float($size)) || $size < self::FURNITURE_SIZE[0] || $size > self::FURNITURE_SIZE[1]) {
                $p[] = "$id: furniture must be { size: " . implode('–', self::FURNITURE_SIZE) . " (% of the room's width), image, workshop? }";
            } else {
                if (($f['image'] ?? null) !== null && !is_string($f['image'])) $p[] = "$id: furniture.image must be a path";
                if (array_key_exists('workshop', $f) && !is_bool($f['workshop'])) $p[] = "$id: furniture.workshop must be true or false";
            }
            if (($item['stackable'] ?? false) === true) $p[] = "$id: furniture can't be stackable (each piece stands on its own)";
        } elseif (($item['category'] ?? null) === 'furniture') {
            $p[] = "$id: the category \"furniture\" needs furniture { size, image }";
        }
        return $p;
    }

    /**
     * An airlift carrier (homes.ts AirliftCarrier, research/CAVE.md D8): { id, name, image }
     *
     * @param array<string, mixed> $carrier
     * @return list<string>
     */
    private static function airliftCarrier(array $carrier): array
    {
        $p = [];
        $id = (string) self::show($carrier['id'] ?? '');
        if (!self::text($carrier['name'] ?? null)) $p[] = "$id: name must be a text or { <locale>: text }";
        if (!is_string($carrier['image'] ?? null)) $p[] = "$id: image must be a path (empty until the picture is there)";
        return $p;
    }

    /**
     * A home scene (homes.ts HomeScene): { id, name, image: { src, variants? }, video?: { src: .mp4 / .webm, variants? },
     * model?: { src: .glb, variants?: { low?, high? } } } – the model = the set's 3D room per quality (#193, #195)
     *
     * @param array<string, mixed> $scene
     * @return list<string>
     */
    private static function homeScene(array $scene): array
    {
        $p = [];
        $id = (string) self::show($scene['id'] ?? '');
        if (!self::text($scene['name'] ?? null)) $p[] = "$id: name must be a text or { <locale>: text }";
        $media = fn(mixed $m) => is_array($m) && is_string($m['src'] ?? null) && (($m['variants'] ?? null) === null || is_array($m['variants']));
        if (!$media($scene['image'] ?? null)) $p[] = "$id: image must be { src, variants? } (src may be empty until the picture is there)";
        $video = $scene['video'] ?? null;
        if ($video !== null && !($media($video) && preg_match('/\.(mp4|webm)$/i', $video['src']))) $p[] = "$id: video must be { src: an .mp4 / .webm path, variants? }";
        $model = $scene['model'] ?? null;
        $glb = fn(mixed $f) => is_string($f) && preg_match('/\.glb$/i', $f) === 1;
        if ($model !== null && !($media($model) && $glb($model['src']) && array_filter((array) ($model['variants'] ?? []), fn($f) => !$glb($f)) === [])) {
            $p[] = "$id: model must be { src: a .glb path, variants?: { <level>: a .glb path } }";
        }
        return $p;
    }

    /**
     * Containers, ageing, score files (@scutoons/content containers.ts `validateContainers`; research/SCORES.md §2b):
     * `holds` = categories, item ids or sound-carrier formats + a capacity, an overfill that breaks it; never a container
     * in a container.
     *
     * @param array<string, mixed> $item
     * @param array<string, mixed> $items the catalog's items with this entry's new data
     * @return list<string>
     */
    private static function container(string $id, array $item, array $items): array
    {
        $p = [];
        $whole = fn(mixed $v, int $min) => is_int($v) && $v >= $min;
        $holds = $item['holds'] ?? null;
        if ($holds !== null) {
            if (!is_array($holds) || array_is_list($holds) && $holds !== []) {
                $p[] = "$id: holds must be { categories?, items?, formats?, max?, overfill? }";
            } else {
                $listed = (array) ($holds['items'] ?? []);
                $formats = $holds['formats'] ?? null;
                if ((array) ($holds['categories'] ?? []) === [] && $listed === [] && ($formats ?? []) === []) $p[] = "$id: holds needs categories, items or formats";
                if ($formats !== null && (!is_array($formats) || !array_is_list($formats) || array_diff($formats, self::MEDIA_FORMATS) !== [])) {
                    $p[] = "$id: holds.formats must be a list of " . implode(', ', self::MEDIA_FORMATS);
                }
                foreach ($listed as $other) {
                    if (is_array($items[$other] ?? null) && ($items[$other]['holds'] ?? null) !== null) $p[] = "$id: a container can't hold a container (\"" . self::show($other) . '")';
                }
                foreach ($items as $other => $o) {
                    if ($other !== $id && is_array($o) && in_array($id, (array) ($o['holds']['items'] ?? []), true)) $p[] = "$id: $other holds it – a container can't hold a container";
                }
                if (($holds['max'] ?? null) !== null && !$whole($holds['max'], 1)) $p[] = "$id: holds.max must be a whole number ≥ 1";
                $over = $holds['overfill'] ?? null;
                if ($over !== null) {
                    if (!is_array($over) || !$whole($over['days'] ?? null, 1) || !$whole($over['max'] ?? null, 1) || !is_string($over['breaks_into'] ?? null)) {
                        $p[] = "$id: overfill must be { days ≥ 1, max, breaks_into }";
                    } else {
                        if (!is_int($holds['max'] ?? null) || $over['max'] <= $holds['max']) $p[] = "$id: overfill.max must be above holds.max";
                        if (!is_array($items[$over['breaks_into']] ?? null)) $p[] = "$id: breaks into an unknown item \"{$over['breaks_into']}\"";
                    }
                }
            }
        }
        $ages = $item['ages'] ?? null;
        if ($ages !== null && !(is_array($ages) && $whole($ages['tint_days'] ?? null, 0) && $whole($ages['spots_days'] ?? null, 0) && $whole($ages['full_days'] ?? null, 1)
                && $ages['tint_days'] < $ages['full_days'] && $ages['spots_days'] < $ages['full_days'])) $p[] = "$id: ages must be { tint_days, spots_days, full_days } with both starts before full_days";
        $score = $item['score'] ?? null;
        if ($score !== null) {
            if (!is_array($score) || !is_string($score['language'] ?? null) || $score['language'] === '' || !is_string($score['musicxml'] ?? null) || !preg_match('/\.(musicxml|xml|mxl)$/i', $score['musicxml'])) {
                $p[] = "$id: score must be { language, musicxml: a .musicxml / .mxl path, pdf? }";
            } elseif (($score['pdf'] ?? null) !== null && !(is_string($score['pdf']) && preg_match('/\.pdf$/i', $score['pdf']))) $p[] = "$id: score.pdf must be a .pdf path";
            // named parts of the same score (the choir arrangement …) – one item, several parts (owner 2026-10-14)
            if (is_array($score) && ($score['parts'] ?? null) !== null) {
                if (!is_array($score['parts']) || array_is_list($score['parts'])) $p[] = "$id: score.parts must be { <part>: { musicxml, pdf? } }";
                else foreach ($score['parts'] as $name => $part) {
                    if (!preg_match('/^[a-z0-9_]{1,40}$/', (string) $name)) $p[] = "$id: part name \"$name\" – lower-case letters, digits, _";
                    if (!is_array($part) || !is_string($part['musicxml'] ?? null) || !preg_match('/\.(musicxml|xml|mxl)$/i', $part['musicxml'])) $p[] = "$id: part $name needs a .musicxml / .mxl path";
                    elseif (($part['pdf'] ?? null) !== null && !(is_string($part['pdf']) && preg_match('/\.pdf$/i', $part['pdf']))) $p[] = "$id: part $name: pdf must be a .pdf path";
                }
            }
            // the pieces placed on the score / a part (agents/research/COLLAGE.md §4.1)
            if (is_array($score)) {
                $p = [...$p, ...self::collage("$id: score", $score['collage'] ?? null)];
                foreach ((array) ($score['parts'] ?? []) as $name => $part) if (is_array($part)) $p = [...$p, ...self::collage("$id: part $name", $part['collage'] ?? null)];
            }
        }
        return $p;
    }

    /**
     * A score's / part's collage, structurally – what readers' drawing relies on (@scutoons/content collage.ts
     * `collageProblems` adds the rest in the creator: looks, effects, limits): `file` = the vault's .musicxml the pieces
     * were placed on, `pieces` = a list with unique ids, a picture file, a ratio, a rect, the bar each sticks to, a
     * known blend, and every colour the renderer writes into readers' CSS a hex one (`HEX`: the fill, each gradient
     * stop, the outline's and the shadow's – a url() or a `;` never reaches a style attribute).
     * @return list<string>
     */
    private static function collage(string $who, mixed $collage): array
    {
        if ($collage === null) return [];
        if (!is_array($collage) || array_is_list($collage)) return ["$who: collage must be { file, pieces }"];
        $p = [];
        $file = $collage['file'] ?? null;
        if (!is_string($file) || !str_starts_with($file, 'scores/') || !preg_match('/\.(musicxml|xml|mxl)$/i', $file)) $p[] = "$who: collage.file must be the scores/ .musicxml path the pieces were placed on";
        $pieces = $collage['pieces'] ?? null;
        if (!is_array($pieces) || !array_is_list($pieces)) return [...$p, "$who: collage.pieces must be a list"];
        $num = fn(mixed $v): bool => is_int($v) || is_float($v);
        $ids = [];
        foreach ($pieces as $i => $piece) {
            $at = "$who: piece " . ($i + 1);
            if (!is_array($piece) || array_is_list($piece)) {
                $p[] = "$at must be an object";
                continue;
            }
            $pid = $piece['id'] ?? null;
            if (!is_string($pid) || $pid === '') $p[] = "$at has no id";
            elseif (isset($ids[$pid])) $p[] = "$at: id \"$pid\" is used twice";
            else $ids[$pid] = true;
            $src = $piece['src'] ?? null;
            if (!is_string($src) || !preg_match(self::PIECE_FILE, trim($src))) $p[] = "$at: src must be a picture file (.svg, .webp, .png, .jpg, .gif, .avif)";
            $ratio = $piece['ratio'] ?? null;
            if (!$num($ratio) || $ratio <= 0) $p[] = "$at: ratio must be the file's width ÷ height (> 0)";
            $rect = is_array($piece['rect'] ?? null) ? $piece['rect'] : [];
            $width = $rect['width'] ?? null;
            if (!$num($rect['x'] ?? null) || !$num($rect['y'] ?? null) || !$num($width) || $width <= 0) $p[] = "$at: rect must be { x, y, width > 0 } (numbers)";
            $bar = is_array($piece['at'] ?? null) ? ($piece['at']['bar'] ?? null) : null;
            if (!is_string($bar) || trim($bar) === '') $p[] = "$at: at.bar must name the bar it sticks to (\"12\", \"6a\")";
            $style = $piece['style'] ?? null;
            if ($style !== null && !is_array($style)) $p[] = "$at: style must be an object";
            elseif (is_array($style)) $p = [...$p, ...self::pieceStyle($at, $style)];
        }
        return $p;
    }

    /**
     * A score piece's own style: the blend and the colours (collage.ts styleProblems words them alike)
     * @param array<mixed> $style
     * @return list<string>
     */
    private static function pieceStyle(string $at, array $style): array
    {
        $p = [];
        if (($style['blend'] ?? null) !== null && !in_array($style['blend'], self::BLEND_MODES, true)) $p[] = "$at: blend must be one of " . implode(', ', self::BLEND_MODES);
        $hex = fn(mixed $v): bool => is_string($v) && preg_match(self::HEX, $v) === 1;
        $object = fn(mixed $v): bool => is_array($v) && ($v === [] || !array_is_list($v));
        $fill = $style['fill'] ?? null;
        if (is_string($fill)) {
            if (!$hex($fill)) $p[] = "$at: a colour is #rgb or #rrggbb";
        } elseif (is_array($fill)) {
            $stops = $fill['stops'] ?? null;
            if (!is_array($stops) || !array_is_list($stops)) $p[] = "$at: a gradient needs its stops (a list)";
            else foreach ($stops as $stop) {
                if (!$object($stop)) $p[] = "$at: a gradient stop is { at, color, opacity? }";
                elseif (!$hex($stop['color'] ?? null)) $p[] = "$at: a colour is #rgb or #rrggbb";
            }
        } elseif ($fill !== null) $p[] = "$at: fill must be a colour, a gradient { angle?, stops } or null";
        foreach (['outline', 'shadow'] as $key) {
            $effect = $style[$key] ?? null;
            if ($effect === null) continue;
            if (!$object($effect)) $p[] = "$at: $key must be an object or null";
            elseif (!$hex($effect['color'] ?? null)) $p[] = "$at: a colour is #rgb or #rrggbb";
        }
        return $p;
    }

    /**
     * @param array<string, mixed> $recipe
     * @return list<string>
     */
    private function recipe(array $recipe): array
    {
        $p = [];
        $items = $this->store->map('items');
        $inputs = $recipe['inputs'] ?? null;
        if (!is_array($inputs) || !array_is_list($inputs) || $inputs === []) $p[] = 'inputs must be a non-empty list of { item, qty }';
        foreach ([...(is_array($inputs) ? $inputs : []), $recipe['output'] ?? null] as $i => $part) {
            $what = $i === count(is_array($inputs) ? $inputs : []) ? 'output' : 'input ' . ($i + 1);
            if (!is_array($part) || !is_string($part['item'] ?? null)) {
                $p[] = "$what must be { item, qty }";
                continue;
            }
            if (!isset($items[$part['item']])) $p[] = "$what: unknown item \"{$part['item']}\"";
            if (!is_int($part['qty'] ?? null) || $part['qty'] < 1) $p[] = "$what: qty must be a whole number ≥ 1";
            if (array_key_exists('keep', $part) && !is_bool($part['keep'])) $p[] = "$what: keep must be true or false";
        }
        // research/SCORES.md §2a: a kept input (a tool like the drill), the output's variant from an input
        if (is_array($inputs) && $inputs !== [] && array_filter($inputs, fn($i) => !is_array($i) || ($i['keep'] ?? false) !== true) === []) $p[] = 'a recipe must use up at least one input';
        $from = is_array($recipe['output'] ?? null) ? ($recipe['output']['variant_from'] ?? null) : null;
        if ($from !== null && !in_array($from, array_map(fn($i) => is_array($i) ? ($i['item'] ?? null) : null, is_array($inputs) ? $inputs : []), true)) $p[] = 'output: variant_from must name one of the inputs';
        // the recipe's own picture (owner 2026-10-04), optional – without it readers see the output item's picture
        if (($recipe['image'] ?? null) !== null && !(is_string($recipe['image']) && preg_match('/\.(png|webp|avif|svg)$/i', $recipe['image']))) $p[] = 'image must be an image path (.webp / .png / .avif / .svg)';
        // research/CAVE.md D4: made only at a workbench in a home (the broken song book's repair)
        if (($recipe['at'] ?? null) !== null && $recipe['at'] !== 'workshop') $p[] = 'at can only be "workshop"';
        return $p;
    }

    /**
     * @param array<string, mixed> $album
     * @return list<string>
     */
    private static function album(array $album): array
    {
        $p = [];
        $id = (string) self::show($album['id'] ?? '');
        if (!is_array($album['title'] ?? null) || !array_filter($album['title'], fn($t) => is_string($t) && trim($t) !== '')) $p[] = "$id: title must be { <locale>: text }";
        $tracks = $album['tracks'] ?? null;
        if (!is_array($tracks) || !array_is_list($tracks)) $p[] = "$id: tracks must be a list of { id, title, src }";
        else {
            $ids = [];
            foreach ($tracks as $j => $t) {
                if (!is_array($t) || !is_string($t['id'] ?? null) || $t['id'] === '') {
                    $p[] = "$id: track " . ($j + 1) . ' needs an id';
                    continue;
                }
                if (isset($ids[$t['id']])) $p[] = "$id: track id \"{$t['id']}\" is used twice";
                $ids[$t['id']] = true;
                if (!is_string($t['title'] ?? null)) $p[] = "$id/{$t['id']}: title must be a string";
                if (!is_string($t['src'] ?? null) || !preg_match('/\.(mp3|m4a|aac|ogg|opus|wav|flac)$/i', $t['src'])) $p[] = "$id/{$t['id']}: src must be an audio path (.mp3 …)";
                if (array_key_exists('duration', $t) && !((is_int($t['duration']) || is_float($t['duration'])) && $t['duration'] > 0)) $p[] = "$id/{$t['id']}: duration must be seconds > 0";
                // the record side (owner 2026-10-16); none = A
                if (array_key_exists('side', $t) && !in_array($t['side'], ['A', 'B'], true)) $p[] = "$id/{$t['id']}: side must be A or B";
                // one file per media quality level (owner 2026-10-16), like chapter audio: low 96k / medium 128k / high 320k
                if (array_key_exists('variants', $t)) {
                    if (!is_array($t['variants']) || array_is_list($t['variants']) && $t['variants'] !== []) $p[] = "$id/{$t['id']}: variants must be { low?, medium?, high? } (96k / 128k / 320k files)";
                    else foreach ($t['variants'] as $level => $file) {
                        if (!in_array($level, ProtectedFiles::QUALITIES, true)) $p[] = "$id/{$t['id']}: unknown quality level \"$level\" (low, medium, high)";
                        elseif (!is_string($file) || !preg_match('/\.(mp3|m4a|aac|ogg|opus|wav|flac)$/i', $file)) $p[] = "$id/{$t['id']}: variants.$level must be an audio path (.mp3 …)";
                    }
                }
            }
        }
        if (($album['download'] ?? null) !== null && !(is_string($album['download']) && preg_match('/\.zip$/i', $album['download']))) $p[] = "$id: download must be a .zip path";
        if (($album['cover'] ?? null) !== null && !(is_string($album['cover']) && preg_match('/\.(jpe?g|png|webp)$/i', $album['cover']))) $p[] = "$id: cover must be an image path";
        if (array_key_exists('access', $album)) {
            if (!is_array($album['access'])) $p[] = "$id: access must be { download?, listen? }";
            else foreach ($album['access'] as $key => $value) {
                if (!in_array($key, ['download', 'listen'], true)) $p[] = "$id: unknown access \"$key\" (download, listen)";
                elseif (!in_array($value, self::MEDIA_ACCESS, true)) $p[] = "$id: access.$key must be one of " . implode(', ', self::MEDIA_ACCESS);
            }
        }
        return $p;
    }

    /**
     * @param array<string, mixed> $product
     * @return list<string>
     */
    private function product(array $product): array
    {
        $p = [];
        $id = (string) self::show($product['id'] ?? '');
        if (!is_string($product['name'] ?? null) && !self::text($product['name'] ?? null)) $p[] = "$id: name is required";
        if (!is_string($product['toon'] ?? null) || !preg_match(EntityKey::TOON_PATTERN, $product['toon'])) $p[] = "$id: toon must be a toon id";
        if (($product['item_id'] ?? null) !== null && !is_array($this->store->get('items', (string) self::show($product['item_id'])))) $p[] = "$id: unknown item \"" . self::show($product['item_id']) . '"';
        if (($product['edition_id'] ?? null) !== null && !is_array($this->store->get('editions', (string) self::show($product['edition_id'])))) $p[] = "$id: unknown edition \"" . self::show($product['edition_id']) . '"';
        if (array_key_exists('price', $product) && $product['price'] !== null && !is_int($product['price']) && !is_float($product['price'])) $p[] = "$id: price must be a number";
        $variants = $product['variants'] ?? null;
        if ($variants !== null) $p = [...$p, ...self::variants($id, $variants)];
        $ids = is_array($variants) ? array_map(fn($v) => is_array($v) ? ($v['id'] ?? null) : null, $variants) : [];
        if (($product['defaultVariant'] ?? null) !== null && !in_array($product['defaultVariant'], $ids, true)) $p[] = "$id: defaultVariant \"" . self::show($product['defaultVariant']) . '" is not one of its variants';
        // a featured variant must stay
        foreach ($this->store->map('featured') as $fid => $f) {
            if (is_array($f) && ($f['product'] ?? null) === $id && ($f['variant'] ?? null) !== null && !in_array($f['variant'], $ids, true)) $p[] = "$id: variant \"" . self::show($f['variant']) . "\" is featured ($fid)";
        }
        return $p;
    }

    /**
     * @param array<string, mixed> $edition
     * @return list<string>
     */
    private static function edition(array $edition): array
    {
        $p = [];
        $id = (string) self::show($edition['id'] ?? '');
        if (!is_string($edition['name'] ?? null) || trim($edition['name']) === '') $p[] = "$id: name is required";
        if (!is_string($edition['toon'] ?? null) || !preg_match(EntityKey::TOON_PATTERN, $edition['toon'])) $p[] = "$id: toon must be a toon id";
        foreach (['edition_number', 'edition_count', 'excluded_number'] as $n) {
            if (array_key_exists($n, $edition) && $edition[$n] !== null && !(is_int($edition[$n]) && $edition[$n] >= 0)) $p[] = "$id: $n must be a whole number ≥ 0";
        }
        if (array_key_exists('variants', $edition)) $p = [...$p, ...self::variants($id, $edition['variants'])];
        return $p;
    }

    /**
     * @param array<string, mixed> $f
     * @return list<string>
     */
    private function featured(string $id, array $f): array
    {
        $p = [];
        $product = $f['product'] ?? null;
        $variant = $f['variant'] ?? null;
        if (array_diff(array_keys($f), ['product', 'variant']) !== []) $p[] = 'a featured entry is { product, variant? }';
        if (!is_string($product)) return [...$p, 'product is required'];
        if ($variant !== null && (!is_string($variant) || $variant === '')) return [...$p, 'variant must be a variant id (or left out)'];
        if ($id !== CatalogStore::featuredId($product, $variant)) $p[] = 'the id of a featured entry is "' . CatalogStore::featuredId($product, $variant) . '"';
        $entry = $this->store->get('products', $product);
        if (!is_array($entry)) return [...$p, "unknown product $product"];
        $variants = array_map(fn($v) => is_array($v) ? ($v['id'] ?? null) : null, (array) ($entry['variants'] ?? []));
        if ($variant !== null && !in_array($variant, $variants, true)) $p[] = "unknown variant $variant of $product";
        if ($this->store->row('featured', $id) === null && count($this->store->rows('featured')) >= self::MAX_FEATURED) $p[] = 'at most ' . self::MAX_FEATURED . ' featured products';
        return $p;
    }

    /**
     * @param array<string, mixed> $type
     * @return list<string>
     */
    private function codeType(array $type): array
    {
        $p = [];
        foreach (['claimable', 'signup'] as $flag) {
            if (!is_bool($type[$flag] ?? null)) $p[] = "$flag must be true or false";
        }
        $grants = $type['grants'] ?? null;
        if (!is_array($grants) || !array_is_list($grants)) $p[] = 'grants must be a list of permission ids';
        else {
            $known = $this->store->map('permissions');
            foreach ($grants as $g) {
                if (!is_string($g) || !array_key_exists($g, $known)) $p[] = 'unknown permission "' . self::show($g) . '" (' . implode(', ', array_keys($known)) . ')';
            }
        }
        foreach (array_keys($type) as $key) {
            if (!in_array($key, ['claimable', 'signup', 'grants'], true)) $p[] = "unknown field $key (claimable, signup, grants)";
        }
        return $p;
    }

    /**
     * @param array<string, mixed> $toon
     * @return list<string>
     */
    private static function toon(array $toon): array
    {
        $p = [];
        if (!is_string($toon['name'] ?? null) || trim($toon['name']) === '') $p[] = 'name is required';
        $url = $toon['redirectUrl'] ?? null;
        if (!is_string($url) || !preg_match('#^https?://[^\s/]+(/\S*)?$#', $url)) $p[] = 'redirectUrl must be an http(s) URL';
        foreach (array_keys($toon) as $key) {
            if (!in_array($key, ['id', 'name', 'redirectUrl', 'bundles'], true)) $p[] = "unknown field $key (id, name, redirectUrl, bundles)";
        }
        return $p;
    }

    /**
     * @param array<string, mixed> $meta
     * @return list<string>
     */
    private static function meta(string $id, array $meta): array
    {
        if (!in_array($id, CatalogStore::META_IDS, true)) return ['the meta entries are ' . implode(', ', CatalogStore::META_IDS)];
        $p = [];
        if (!is_int($meta['version'] ?? null)) $p[] = 'version must be a whole number';
        if ($id === 'products') {
            if (!is_string($meta['currency'] ?? null) || !preg_match('/^[A-Z]{3}$/', $meta['currency'])) $p[] = 'currency must be an ISO code (EUR)';
            foreach (['checked_at', 'source'] as $field) {
                if (array_key_exists($field, $meta) && $meta[$field] !== null && !is_string($meta[$field])) $p[] = "$field must be a text";
            }
        }
        return $p;
    }

    // ── Helpers ───────────────────────────────────────────────────────────────────────────────────────────

    /** @return list<string> */
    private static function variants(string $id, mixed $variants): array
    {
        if (!is_array($variants) || !array_is_list($variants)) return ["$id: variants must be a list of { id, … }"];
        $p = [];
        $seen = [];
        foreach ($variants as $j => $v) {
            if (!is_array($v) || !is_string($v['id'] ?? null) || $v['id'] === '') {
                $p[] = "$id: variant " . ($j + 1) . ' needs an id';
                continue;
            }
            if (isset($seen[$v['id']])) $p[] = "$id: variant id \"{$v['id']}\" is used twice";
            $seen[$v['id']] = true;
            // a variant's own tint / overlays (owner 2026-10-08: the sunglasses' colours)
            if (($v['worn_tint'] ?? null) !== null && !(is_string($v['worn_tint']) && preg_match('/^#[0-9a-fA-F]{6}$/', $v['worn_tint']))) $p[] = "$id/{$v['id']}: worn_tint must be a colour #rrggbb";
            if (($v['model'] ?? null) !== null && !self::isGlb($v['model'])) $p[] = "$id/{$v['id']}: model must be a .glb path";
            if (($v['wear'] ?? null) !== null && !(is_array($v['wear']) && !array_is_list($v['wear']) && array_filter($v['wear'], fn($x) => !is_string($x) || trim($x) === '') === [])) $p[] = "$id/{$v['id']}: wear must be { \"<character>[/<slot instance>]\": \"<path>\" }";
        }
        return $p;
    }

    /** @return list<string> the item ids a scan_object skill grants */
    public static function scanGrants(mixed $item): array
    {
        $out = [];
        foreach (is_array($item) ? (array) ($item['skills'] ?? []) : [] as $skill) {
            if (!is_array($skill) || ($skill['type'] ?? null) !== 'scan_object') continue;
            foreach ([$skill['grants'] ?? null, ...array_map(fn($m) => is_array($m) ? ($m['grants'] ?? null) : null, is_array($skill['map'] ?? null) ? $skill['map'] : [])] as $g) {
                if (is_string($g)) $out[] = $g;
            }
        }
        return array_values(array_unique($out));
    }

    /** @return list<string> the item ids of a recipe (inputs + output) */
    public static function recipeItems(mixed $recipe): array
    {
        if (!is_array($recipe)) return [];
        $parts = [...(is_array($recipe['inputs'] ?? null) ? $recipe['inputs'] : []), $recipe['output'] ?? null];
        return array_values(array_filter(array_map(fn($x) => is_array($x) && is_string($x['item'] ?? null) ? $x['item'] : null, $parts), 'is_string'));
    }

    /**
     * @param list<mixed> $params
     * @return list<string>
     */
    private function count(string $sql, array $params, string $what): array
    {
        try {
            $n = (int) $this->db->value($sql, $params);
        } catch (Throwable) {
            return []; // the table is not there (older database)
        }
        return $n > 0 ? ["$n $what"] : [];
    }

    private static function isObject(mixed $value): bool
    {
        return is_array($value) && ($value === [] || !array_is_list($value));
    }

    /** a text or { <locale>: text } with at least one non-empty text */
    /** the shared base models a vinyl look may name (shared/content VINYL_FORMATS) */
    public const VINYL_FORMATS = ['lp12'];
    private const VINYL_PICTURES = ['sleeveFront', 'sleeveBack', 'sleeveSpine', 'labelA', 'labelB'];

    /**
     * An item's vinyl look: the record and sleeve as the shared base model built in code, only the pictures (image paths)
     * and the colour per item (ITEMS.md "3D item models"; the same checks as shared/content wardrobe.ts)
     * @return list<string>
     */
    private static function vinyl(string $id, mixed $v): array
    {
        if (!is_array($v) || array_is_list($v) || !in_array($v['format'] ?? null, self::VINYL_FORMATS, true)) return ["$id: vinyl must be { format: " . implode(' | ', self::VINYL_FORMATS) . ', … }'];
        $p = [];
        foreach (self::VINYL_PICTURES as $k) {
            if (($v[$k] ?? null) !== null && !(is_string($v[$k]) && preg_match('/^[^?#]+\.(webp|png|jpe?g)$/i', trim($v[$k])) === 1)) $p[] = "$id: vinyl $k must be an image path (.webp)";
        }
        if (($v['color'] ?? null) !== null && !(is_string($v['color']) && preg_match('/^#[0-9a-fA-F]{6}$/', $v['color']) === 1)) $p[] = "$id: vinyl color must be a colour #rrggbb";
        foreach (array_keys($v) as $k) {
            if ($k !== 'format' && $k !== 'color' && !in_array($k, self::VINYL_PICTURES, true)) $p[] = "$id: vinyl has no \"$k\"";
        }
        return $p;
    }

    /** an item's 3D model: a .glb path (ASSETS.md "3D models": binary glTF only) */
    private static function isGlb(mixed $value): bool
    {
        return is_string($value) && preg_match('/^[^?#]+\.glb$/i', trim($value)) === 1;
    }

    private static function text(mixed $value): bool
    {
        if (is_string($value)) return trim($value) !== '';
        return is_array($value) && !array_is_list($value) && array_filter($value, fn($t) => is_string($t) && trim($t) !== '') !== [];
    }

    private static function show(mixed $value): string
    {
        return is_scalar($value) ? (string) $value : (string) json_encode($value);
    }
}
