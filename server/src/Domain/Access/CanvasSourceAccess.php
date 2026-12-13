<?php
declare(strict_types=1);

namespace Scutoons\Domain\Access;

use Scutoons\Domain\ApiError;
use Scutoons\Domain\Catalog\CatalogStore;
use Scutoons\Domain\Content\CollectionDocs;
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
            'show', 'experience' => is_array($content->toons ?? null) ? $content->toons : [],
            default => [],
        };
        $toons = array_values(array_unique(array_filter($toons, static fn(mixed $toon): bool =>
            is_string($toon) && preg_match(EntityKey::TOON_PATTERN, $toon) === 1)));
        // A missing home cannot stand in for access to a toon. Only all-toon scope covers it.
        if ($toons === []) $toons = ['*'];
        $required = array_values(array_unique([...$toons, ...$sources]));
        if (count($required) > 1) $this->grants->scope($userId)->require($required);
    }

    /** Canvas documents can be inline weaves or JSON text in a chapter/show's canvas map. */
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

    private function rigToon(string $subject): ?string
    {
        [$kind, $id] = array_pad(explode('.', $subject, 3), 2, '');
        if ($kind === 'item') {
            $item = $this->catalog->get('items', $id);
            return is_string($item['toon'] ?? null) ? $item['toon'] : null;
        }
        if ($kind !== 'character') return null;
        $registry = CollectionDocs::published(CollectionDocs::CHARACTERS, $this->db);
        foreach ($registry->characters ?? [] as $character) {
            if (($character->id ?? null) === $id && is_string($character->own_toon ?? null)) return $character->own_toon;
        }
        return null;
    }
}
