<?php
declare(strict_types=1);

namespace Scutoons\Domain\Modules;

use Scutoons\Domain\ApiError;
use Scutoons\Domain\Catalog\CatalogStore;
use Scutoons\Domain\Content\EntityKey;
use stdClass;

final class FactoryBundle
{
    public const KINDS = ['modules', 'instruments', 'presets', 'rigs', 'rig-presets', 'canvas-bundles'];

    /** @param array<string, stdClass> $items keyed by catalog entity key */
    private function __construct(
        public readonly string $version,
        public readonly string $hash,
        public readonly array $items,
    ) {
    }

    public static function read(string $path, bool $sealed = true): self
    {
        $manifest = json_decode((string) file_get_contents($path));
        if (!$manifest instanceof stdClass) throw new ApiError(422, 'invalid_bundle', 'Invalid factory manifest.');
        return self::parse($manifest, $sealed);
    }

    public static function parse(stdClass $manifest, bool $sealed = true): self
    {
        $version = $manifest->version ?? null;
        $number = '(?:0|[1-9][0-9]*)';
        $pre = "(?:$number|[0-9]*[A-Za-z-][A-Za-z0-9-]*)";
        if (($manifest->id ?? null) !== 'scutoons' || !is_string($manifest->author ?? null) || trim($manifest->author) === ''
            || !is_string($version) || strlen($version) > 100
            || !preg_match("~^$number\\.$number\\.$number(?:-$pre(?:\\.$pre)*)?(?:\\+[A-Za-z0-9-]+(?:\\.[A-Za-z0-9-]+)*)?$~D", $version)
            || !(($manifest->items ?? null) instanceof stdClass)) {
            throw new ApiError(422, 'invalid_bundle', 'Expected the platform bundle, its author, a semantic version and its items.');
        }

        $items = get_object_vars($manifest->items);
        foreach ($items as $key => $item) {
            $entity = EntityKey::parse($key);
            if (!in_array($entity->catalogKind(), self::KINDS, true) || !$item instanceof stdClass
                || !is_int($item->revision ?? null) || $item->revision < 1 || !(($item->document ?? null) instanceof stdClass)
                || ($item->sha256 ?? null) !== hash('sha256', CatalogStore::encode($item->document))) {
                throw new ApiError(422, 'invalid_bundle', "Invalid revision, document or SHA-256 for $key.");
            }
            $doc = $item->document;
            if (($doc->id ?? $doc->subject ?? null) !== $entity->id) throw new ApiError(422, 'invalid_bundle', "Wrong document id for $key.");
            if ($entity->kind === 'module') {
                $problems = ModuleSource::filesProblems((array) ($doc->files ?? []));
                if (($doc->factory ?? null) !== true || $problems || isset($doc->wasm) || isset($doc->descriptor)
                    || (($sealed || isset($item->wasmSha256)) && !preg_match(ModuleSource::HASH_PATTERN, (string) ($item->wasmSha256 ?? '')))) {
                    throw new ApiError(422, 'invalid_bundle', "Invalid module sources or missing build hash for $key.");
                }
            }
        }
        return new self($version, hash('sha256', CatalogStore::encode($manifest)), $items);
    }

    /** SemVer precedence ignores build metadata and compares numeric identifiers without integer overflow. */
    public static function compare(string $a, string $b): int
    {
        $parts = static fn(string $v): array => explode('-', explode('+', $v, 2)[0], 2);
        [$left, $right] = [$parts($a), $parts($b)];
        $numeric = static fn(string $x, string $y): int => (strlen($x) <=> strlen($y)) ?: strcmp($x, $y);
        $core = explode('.', $right[0]);
        foreach (explode('.', $left[0]) as $i => $value) {
            if ($cmp = $numeric($value, $core[$i])) return $cmp;
        }
        if (!isset($left[1], $right[1])) return isset($right[1]) <=> isset($left[1]);
        $l = explode('.', $left[1]);
        $r = explode('.', $right[1]);
        foreach ($l as $i => $value) {
            if (!isset($r[$i])) return 1;
            $ln = ctype_digit($value);
            $rn = ctype_digit($r[$i]);
            $cmp = $ln && $rn ? $numeric($value, $r[$i]) : (($rn <=> $ln) ?: strcmp($value, $r[$i]));
            if ($cmp) return $cmp;
        }
        return count($l) <=> count($r);
    }
}
