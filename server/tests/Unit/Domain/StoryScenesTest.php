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
}
