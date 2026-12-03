<?php
declare(strict_types=1);

namespace Scutoons\Domain\Content;

use stdClass;

/**
 * A chapter's story scenes as the server reads them (unification MODEL.md §2, deck-space story.rs). The webtoon reads,
 * story scene by story scene, the webtoon scenes it picks, in the order of its picks: the core's rule
 * (deck/core/src/places.rs `webtoon_scenes`), applied here to what the reader is served and held to the same shared
 * vectors (server/tests/fixtures/story/story.json, `webtoon`). Documents decoded with objects or as arrays alike.
 */
final class StoryScenes
{
    public const WEBTOON = 'webtoon';

    /**
     * The webtoon scenes the chapter's webtoon reads, in reading order.
     * @return list<mixed>
     */
    public static function webtoon(mixed $chapter): array
    {
        $out = [];
        foreach (self::list($chapter, 'scenes') as $scene) {
            $reps = self::list($scene, 'representations');
            foreach (self::list($scene, 'picks') as $pick) {
                if (self::get($pick, 'by') !== self::WEBTOON) continue;
                foreach ($reps as $rep) {
                    if (self::get($rep, 'id') === self::get($pick, 'rep') && is_string(self::get($pick, 'rep'))) {
                        if (self::get($rep, 'kind') === self::WEBTOON) $out[] = $rep;
                        break;
                    }
                }
            }
        }
        return $out;
    }

    /**
     * Every webtoon scene the chapter holds, picked or not, in story order, with its JSON pointer (`/scenes/0/representations/2`):
     * what a check of the whole document walks.
     * @return list<array{0: string, 1: mixed}>
     */
    public static function every(mixed $chapter): array
    {
        $out = [];
        foreach (self::list($chapter, 'scenes') as $si => $scene) {
            foreach (self::list($scene, 'representations') as $ri => $rep) {
                if (self::get($rep, 'kind') === self::WEBTOON) $out[] = ["/scenes/$si/representations/$ri", $rep];
            }
        }
        return $out;
    }

    /**
     * A copy of the chapter with $fn applied to every webtoon scene it holds (only what changes is copied).
     * @param callable(mixed): mixed $fn
     */
    public static function mapWebtoon(stdClass $chapter, callable $fn): stdClass
    {
        if (!is_array($chapter->scenes ?? null)) return $chapter;
        $scenes = array_map(function (mixed $scene) use ($fn): mixed {
            if (!$scene instanceof stdClass || !is_array($scene->representations ?? null)) return $scene;
            $reps = array_map(fn(mixed $rep) => self::get($rep, 'kind') === self::WEBTOON ? $fn($rep) : $rep, $scene->representations);
            if ($reps === $scene->representations) return $scene;
            $out = clone $scene;
            $out->representations = $reps;
            return $out;
        }, $chapter->scenes);
        if ($scenes === $chapter->scenes) return $chapter;
        $out = clone $chapter;
        $out->scenes = $scenes;
        return $out;
    }

    /**
     * What the reader is served of a chapter (MODEL.md §2.9): each story scene with its id, its title and the webtoon
     * scenes the webtoon picks, in the order of the picks, with those picks; no other representation, no shots, no notes,
     * no canon. A story scene the webtoon picks nothing of is left out.
     */
    public static function forReader(stdClass $chapter): stdClass
    {
        $out = clone $chapter;
        $out->scenes = [];
        foreach (self::list($chapter, 'scenes') as $scene) {
            $picked = self::webtoon((object) ['scenes' => [$scene]]);
            if ($picked === []) continue;
            $reader = new stdClass();
            $reader->id = self::get($scene, 'id');
            if (self::get($scene, 'title') !== null) $reader->title = self::get($scene, 'title');
            $reader->representations = $picked;
            $reader->picks = array_map(fn(mixed $rep) => (object) ['by' => self::WEBTOON, 'rep' => self::get($rep, 'id')], $picked);
            $out->scenes[] = $reader;
        }
        return $out;
    }

    /** @return array<int, mixed> */
    private static function list(mixed $from, string $key): array
    {
        $value = self::get($from, $key);
        return is_array($value) && array_is_list($value) ? $value : [];
    }

    private static function get(mixed $from, string $key): mixed
    {
        if ($from instanceof stdClass) return $from->$key ?? null;
        if (is_array($from) && !array_is_list($from)) return $from[$key] ?? null;
        return null;
    }
}
