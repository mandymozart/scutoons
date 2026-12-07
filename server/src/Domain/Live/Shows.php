<?php
declare(strict_types=1);

namespace Scutoons\Domain\Live;

use Scutoons\Domain\ApiError;
use Scutoons\Domain\Content\EntityKey;
use Scutoons\Domain\Content\EntityStore;
use Scutoons\Domain\Rigs\CoreValidator;
use Scutoons\Domain\Library\PlacementVersions;
use stdClass;

/**
 * Show documents (#90, research/SHOW.md §4b; one per conductor, the seats saved in the parent's): `show:<id>` in entity_versions,
 * drafts and history like every document. The `version` a seat pins is the number the server stamps on each change of a
 * document, kept with it; `entity_versions.id` is the save, a pin never uses it. What makes a show valid is the Rust core's
 * (deck-show, over the build service's `POST /validate`, as for rigs, #313): drafts are saved unchecked, publishing asks it
 * with every show the tree names by value. Without the service nothing is published, 503.
 */
final class Shows
{
    public function __construct(private readonly EntityStore $store, private readonly CoreValidator $core, private readonly PlacementVersions $placements)
    {
    }

    /**
     * A new draft: the document names itself, the version comes from here (EntityStore::saveStamped).
     * @param array<string, mixed> $user
     * @return array<string, mixed>
     */
    public function save(array $user, EntityKey $key, stdClass $body): array
    {
        return $this->store->saveStamped($user, $key, $body, 'show');
    }

    /** The document at an exact version a seat pins */
    public function atVersion(string $id, int $version): ?stdClass
    {
        return $this->store->atStamp("show:$id", $version);
    }

    /**
     * Publish after the core's check of the whole tree.
     * @return array<string, mixed>
     */
    public function publish(string $key, ?int $version): array
    {
        $row = $this->store->read($key, true, $version ?? 0);
        $doc = json_decode((string) $row['json']);
        if (!$doc instanceof stdClass) throw new ApiError(422, 'invalid_content', 'Not a show document.', ['problems' => ['/: not an object']]);
        $library = $this->library($doc);
        $this->scenePins($doc, '');
        foreach ($library as $child) $this->scenePins($child, "/show/{$child->id}@{$child->version}");
        $problems = $this->core->showProblems((string) ($doc->id ?? ''), $doc, $library);
        if ($problems !== []) throw new ApiError(422, 'invalid_show', 'This show has problems.', ['problems' => $problems]);
        return $this->store->publish($key, (int) $row['id']);
    }

    /** Resolve explicit scene pins, including the placements in each referenced scene. */
    private function scenePins(stdClass $doc, string $prefix): void
    {
        foreach ($doc->rows ?? [] as $i => $row) {
            foreach ($row->cells ?? [] as $column => $cell) {
                $piece = $cell->piece ?? null;
                if (!is_string($piece) || !str_starts_with($piece, 'scene:')) continue;
                $parts = explode('@', $piece, 2);
                $key = $parts[0];
                $stamp = $parts[1] ?? null;
                if (!EntityKey::isValid($key)) continue;
                $path = "$prefix/rows/$i/cells/$column/piece";
                $scene = $stamp === null
                    ? json_decode((string) ($this->store->published($key)['json'] ?? ''))
                    : (ctype_digit($stamp) && (int) $stamp > 0 ? $this->store->sceneAtPublishedStamp($key, (int) $stamp) : null);
                if (!$scene instanceof stdClass) {
                    if ($stamp === null) continue;
                    $problem = "$path: $piece is missing.";
                    throw new ApiError(422, 'invalid_show', $problem, ['problems' => [$problem]]);
                }
                try {
                    $this->placements->scene($scene, false);
                } catch (ApiError $e) {
                    $problem = "$path: $piece" . $e->getMessage();
                    throw new ApiError(422, 'invalid_show', $problem, ['problems' => [$problem]]);
                }
            }
        }
    }

    /**
     * Every show the tree under $doc names, by value, each once. A seat that finds nothing is left out: the core reports it.
     * @return list<stdClass>
     */
    private function library(stdClass $doc): array
    {
        $seen = [];
        $found = [];
        $todo = [$doc];
        while ($todo !== []) {
            $show = array_pop($todo);
            foreach (is_array($show->seats ?? null) ? $show->seats : [] as $seat) {
                $pin = $seat->show ?? null;
                if (!$pin instanceof stdClass || !is_string($pin->id ?? null) || !is_int($pin->version ?? null)) continue;
                $name = $pin->id . '@' . $pin->version;
                if (isset($seen[$name])) continue;
                $seen[$name] = true;
                $child = $this->atVersion($pin->id, $pin->version);
                if ($child !== null) {
                    $found[] = $child;
                    $todo[] = $child;
                }
            }
        }
        return $found;
    }
}
