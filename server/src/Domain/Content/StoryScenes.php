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
     * no canon. A story scene the webtoon picks nothing of is left out. A slice showing another representation of the
     * same story scene (`from`, #1111 unit 3) is served resolved: it carries that representation's file as its `image`
     * and no `from` — the server resolves, the reader reads (RULES A6). The core's rule (deck-story
     * `StoryScene::from_picture`), held to the same shared vectors (`fromPictures` in story.json).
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
            $reader->representations = array_map(fn(mixed $rep) => self::served($scene, $rep), $picked);
            $reader->picks = array_map(fn(mixed $rep) => (object) ['by' => self::WEBTOON, 'rep' => self::get($rep, 'id')], $picked);
            $out->scenes[] = $reader;
        }
        return $out;
    }

    /**
     * A picked webtoon scene as the reader is served it: its from-slices resolved to their concrete picture
     * (`fromPicture`), only what changes copied — the stored chapter is never touched.
     */
    private static function served(mixed $scene, mixed $rep): mixed
    {
        $slices = self::get($rep, 'slices');
        if (!is_array($slices) || $slices === []) return $rep;
        $resolved = array_map(function (mixed $slice) use ($scene): mixed {
            $image = self::fromPicture($scene, $slice);
            if ($image === null || !$slice instanceof stdClass) return $slice;
            $out = clone $slice;
            $out->image = $image;
            unset($out->from, $out->imageVariants);
            return $out;
        }, $slices);
        if ($resolved === $slices || !$rep instanceof stdClass) return $rep;
        $out = clone $rep;
        $out->slices = $resolved;
        return $out;
    }

    /**
     * The concrete file a slice's `from` shows, from the story scene's stored representations (deck-story
     * `StoryScene::from_picture`, the shared vectors): a still or sketch rep shows its `image:` Library file; a scene
     * through `from.camera` the still of the story shot that holds that camera (its `asset` slot, #1184 — the first
     * shot with that camera). null when `from` names nothing with a file to serve (a script, song or video rep, a
     * `generator:` ref, a camera no shot still answers) — the slice is served as stored.
     */
    private static function fromPicture(mixed $scene, mixed $slice): ?string
    {
        $from = self::get($slice, 'from');
        $id = self::get($from, 'rep');
        if (!is_string($id) || $id === '') return null;
        $file = function (mixed $reference): ?string {
            if (!is_string($reference) || !str_starts_with($reference, 'image:')) return null;
            $path = substr($reference, strlen('image:'));
            return $path === '' ? null : $path;
        };
        foreach (self::list($scene, 'representations') as $rep) {
            if (self::get($rep, 'id') !== $id) continue;
            $kind = self::get($rep, 'kind');
            if ($kind === 'still' || $kind === 'sketch') return $file(self::get($rep, 'ref'));
            if ($kind === 'scene') {
                $camera = self::get($from, 'camera');
                if (!is_string($camera) || $camera === '') return null;
                foreach (self::list($scene, 'shots') as $shot) {
                    if (self::get($shot, 'camera') === $camera) return $file(self::get($shot, 'asset'));
                }
            }
            return null;
        }
        return null;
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
