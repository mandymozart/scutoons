<?php
declare(strict_types=1);

namespace Scutoons\Tests\Unit\Domain;

use PHPUnit\Framework\TestCase;
use Scutoons\Domain\Content\StoryScenes;

/** What the webtoon reads of a chapter: the core's rule (deck/core places.rs) held to the shared vectors */
final class StoryScenesTest extends TestCase
{
    /** @return list<array<string, mixed>> */
    private static function cases(): array
    {
        $v = json_decode((string) file_get_contents(__DIR__ . '/../../fixtures/story/story.json'), true);
        return $v['cases'];
    }

    public function testTheSharedVectorsReadAsRecorded(): void
    {
        $read = 0;
        foreach (self::cases() as $c) {
            if (!array_key_exists('webtoon', $c)) continue;
            foreach ([$c['chapter'], json_decode((string) json_encode($c['chapter']))] as $doc) {
                self::assertSame($c['webtoon'], array_map(fn($r) => is_array($r) ? $r['id'] : $r->id, StoryScenes::webtoon($doc)), $c['name']);
            }
            $read++;
        }
        self::assertGreaterThanOrEqual(3, $read);
    }

    public function testTheReaderGetsThePickedWebtoonScenesOnly(): void
    {
        $chapter = json_decode((string) json_encode(self::cases()[0]['chapter']));
        $reader = StoryScenes::forReader($chapter);
        self::assertSame(['story-25', 'story-28'], array_map(fn($s) => $s->id, $reader->scenes));
        $first = $reader->scenes[0];
        self::assertSame(['scene-25'], array_map(fn($r) => $r->id, $first->representations));
        self::assertFalse(property_exists($first, 'shots') || property_exists($first, 'canon') || property_exists($first, 'notes'));
        self::assertEquals([(object) ['by' => 'webtoon', 'rep' => 'scene-25']], $first->picks);
        self::assertSame(['scene-25', 'scene-28', 'scene-28-duel', 'scene-28-b'], array_map(fn($r) => $r->id, StoryScenes::webtoon($reader)), 'the reader form reads the same');
        self::assertTrue(property_exists($chapter->scenes[0], 'shots'), 'the stored chapter is untouched');
    }

    public function testEveryWebtoonSceneWithItsPointer(): void
    {
        $chapter = json_decode((string) json_encode(self::cases()[0]['chapter']));
        self::assertSame(['/scenes/0/representations/2', '/scenes/1/representations/0', '/scenes/1/representations/1', '/scenes/1/representations/2'],
            array_column(StoryScenes::every($chapter), 0));
    }

    /** #1111 unit 3: a from-slice is served resolved — the concrete file of the representation it shows, no `from`. */
    public function testAFromSliceIsServedResolvedAndTheStoredChapterKeepsItsFrom(): void
    {
        $read = 0;
        foreach (self::cases() as $c) {
            if (!array_key_exists('fromPictures', $c)) continue;
            $stored = json_decode((string) json_encode($c['chapter']));
            $reader = StoryScenes::forReader($stored);
            $served = [];
            $kept = [];
            foreach (StoryScenes::webtoon($reader) as $rep) $served[$rep->id] = $rep;
            foreach (StoryScenes::webtoon($stored) as $rep) $kept[$rep->id] = $rep;
            foreach ($c['fromPictures'] as $rep => $pictures) {
                self::assertArrayHasKey($rep, $served, 'the reader form holds the webtoon scene');
                foreach ($pictures as $i => $picture) {
                    $slice = $served[$rep]->slices[$i];
                    if ($picture === null) {
                        // nothing to serve: the slice stays as stored, its `from` still read by Story
                        self::assertSame($kept[$rep]->slices[$i], $slice, 'slice ' . ($i + 1) . ' of ' . $rep . ' stays as stored');
                        continue;
                    }
                    self::assertSame($picture, $slice->image, 'slice ' . ($i + 1) . ' of ' . $rep . ' carries the shown representation\'s file');
                    self::assertFalse(property_exists($slice, 'from'), 'the reader needs no from');
                    self::assertFalse(property_exists($slice, 'imageVariants'), 'the replaced own picture\'s variants go');
                    self::assertSame($kept[$rep]->slices[$i]->width ?? null, $slice->width ?? null, 'the slice keeps its own size');
                }
            }
            // the stored chapter is untouched: its webtoon scene still carries `from`
            $untouched = false;
            foreach (StoryScenes::webtoon($stored) as $rep) {
                foreach ($rep->slices ?? [] as $slice) $untouched = $untouched || property_exists($slice, 'from');
            }
            self::assertTrue($untouched, 'the stored chapter keeps its from');
            $read++;
        }
        self::assertGreaterThanOrEqual(1, $read);
    }

    /**
     * #1111 unit 7 — the proof: the page Story places and orders is the page the reader is served. The vectors'
     * `servedPage` records the served form's reading of one chapter; `forReader` serves exactly that reading —
     * per slice in order the resolved picture and the size (the flow is the stored renderer's, the same word the
     * core's `page()` reads; deck-story `the_page_story_places_is_the_page_the_reader_is_served` pins that side,
     * scripts/dev/story-reader-check.mjs reads it live on the local stack).
     */
    public function testTheServedPageAgreesPerSliceWithTheVectors(): void
    {
        $read = 0;
        foreach (self::cases() as $c) {
            if (!array_key_exists('servedPage', $c)) continue;
            $reader = StoryScenes::forReader(json_decode((string) json_encode($c['chapter'])));
            $served = [];
            foreach (StoryScenes::webtoon($reader) as $rep) $served[$rep->id] = $rep;
            $stored = [];
            foreach (StoryScenes::webtoon(json_decode((string) json_encode($c['chapter']))) as $rep) $stored[$rep->id] = $rep;
            foreach ($c['servedPage'] as $rep => $page) {
                self::assertArrayHasKey($rep, $served, 'the reader form holds the webtoon scene');
                $flow = isset($served[$rep]->renderer->type) && is_string($served[$rep]->renderer->type) ? $served[$rep]->renderer->type : 'vertical';
                self::assertSame($page['flow'], $flow, 'the flow of ' . $rep);
                self::assertSame(count($page['slices']), count($served[$rep]->slices ?? []), 'the slices of ' . $rep . ' in order');
                foreach ($page['slices'] as $i => $want) {
                    $slice = $served[$rep]->slices[$i];
                    self::assertSame($want['image'] ?? null, $slice->image ?? null, 'slice ' . ($i + 1) . ' of ' . $rep . ' carries the served picture');
                    self::assertSame($want['width'] ?? null, $slice->width ?? null, 'slice ' . ($i + 1) . ' of ' . $rep . ' keeps its width');
                    self::assertSame($want['height'] ?? null, $slice->height ?? null, 'slice ' . ($i + 1) . ' of ' . $rep . ' keeps its height');
                    // a resolved slice carries no `from` (the reader needs none); one served as stored keeps it, inert
                    $hadFrom = property_exists($stored[$rep]->slices[$i], 'from');
                    if ($hadFrom && ($c['fromPictures'][$rep][$i] ?? null) !== null) {
                        self::assertFalse(property_exists($slice, 'from'), 'slice ' . ($i + 1) . ' of ' . $rep . ' is served resolved: no from');
                    } elseif ($hadFrom) {
                        self::assertTrue(property_exists($slice, 'from'), 'slice ' . ($i + 1) . ' of ' . $rep . ' is served as stored: its from rides along');
                    }
                }
            }
            $read++;
        }
        self::assertGreaterThanOrEqual(1, $read);
    }
}
