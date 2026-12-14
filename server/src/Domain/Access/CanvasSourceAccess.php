<?php
declare(strict_types=1);

namespace Scutoons\Domain\Access;

use Scutoons\Domain\ApiError;
use Scutoons\Domain\Catalog\CatalogStore;
use Scutoons\Domain\Content\EntityKey;
use Scutoons\Infrastructure\Database\Database;
use stdClass;

final class CanvasSourceAccess
{
    public function __construct(
        private readonly ToonGrants $grants,
        private readonly Database $db,
        private readonly CatalogStore $catalog,
    ) {
    }

    public function guard(string $userId, EntityKey $key, mixed $content): void
    {
        if (!$content instanceof stdClass) return;
        $sources = [];
        foreach (self::canvases($key->kind, $content) as $canvas) {
            if (is_string($canvas)) $canvas = json_decode($canvas);
            foreach (is_array($canvas->spores ?? null) ? $canvas->spores : [] as $spore) {
                if (($spore->kind ?? null) !== 'event:library') continue;
                $address = $spore->address ?? null;
                if (!is_string($address) || !preg_match('#^library:([a-z0-9_-]{1,64})/[^\r\n]+$#D', $address, $match)) {
                    throw new ApiError(422, 'invalid_library_source', 'Choose a Library item with a toon.');
                }
                $sources[] = $match[1];
            }
        }
        if ($sources === []) return;

        $toons = match ($key->kind) {
            'chapter' => [$key->toon],
            'rig' => [$this->rigToon((string) $key->id)],
            'show', 'experience' => [
                ...$this->storedToons($key),
                ...(is_array($content->toons ?? null) ? $content->toons : []),
            ],
            default => [],
        };
        $toons = array_values(array_unique(array_filter($toons, static fn(mixed $toon): bool =>
            is_string($toon) && preg_match(EntityKey::TOON_PATTERN, $toon) === 1)));
        $this->grants->scope($userId)->require(array_values(array_unique([...$toons, ...$sources])));
    }

    /**
     * Canvas documents can be inline weaves or JSON text in a chapter/show's canvas map.
     * @return iterable<mixed>
     */
    private static function canvases(string $kind, stdClass $content): iterable
    {
        switch ($kind) {
            case 'show':
                foreach (is_array($content->rows ?? null) ? $content->rows : [] as $row) {
                    yield $row->weave ?? null;
                }
                // Cell slots store the same canvas documents as chapter slots.
                // fall through
            case 'chapter':
                yield from (array) ($content->canvases ?? []);
                break;
            case 'rig':
                yield from (array) ($content->spore_canvas ?? []);
                break;
            case 'generator':
                yield $content;
                break;
            case 'experience':
                yield $content->logic->canvas ?? null;
                break;
        }
    }

    /** @return list<mixed> */
    private function storedToons(EntityKey $key): array
    {
        $stored = $this->storedDocument((string) $key);
        if ($stored !== null) return is_array($stored->toons ?? null) ? array_values($stored->toons) : [];
        if ($key->kind === 'experience') {
            $entry = $this->catalog->get('experiences', (string) $key->id);
            return is_array($entry['toons'] ?? null) ? array_values($entry['toons']) : [];
        }
        return $key->toon === null ? [] : [$key->toon];
    }

    private function storedDocument(string $key): ?stdClass
    {
        $json = $this->db->value(
            "SELECT json FROM entity_versions WHERE entity_key = ? ORDER BY (status = 'published') DESC, id DESC LIMIT 1",
            [$key],
        );
        $document = is_string($json) ? json_decode($json) : null;
        return $document instanceof stdClass ? $document : null;
    }

    private function rigToon(string $subject): ?string
    {
        [$kind, $id] = array_pad(explode('.', $subject, 3), 2, '');
        if ($kind === 'item') {
            $item = $this->catalog->get('items', $id);
            return is_string($item['toon'] ?? null) ? $item['toon'] : null;
        }
        if ($kind !== 'character') return null;
        $character = $this->storedDocument("character:$id");
        return $character !== null && is_string($character->own_toon ?? null) ? $character->own_toon : null;
    }
}
