<?php
declare(strict_types=1);

namespace Scutoons\Tests\Domain;

use Scutoons\Infrastructure\Database\MigrationRunner;
use Scutoons\Tests\TestCase;

/**
 * The one-model migration (2026-12-03-story-scenes, #1085): a chapter's groups become story scenes – gathered by the
 * newest storyboard's scene or a `scene-<n>` id, neighbours only – with the groups as webtoon scenes, ids kept and
 * picked in order; a storyboard scene becomes a blocking row (holders, location, camera shots, take moves), a script
 * piece, the story scene's shots, title and notes, the canon and the webtoon scenes' base; the storyboards move to
 * legacy; every version moves; a second run changes nothing.
 */
final class StoryScenesMigrationTest extends TestCase
{
    private function insert(string $key, string $kind, string $json, string $status = 'draft'): int
    {
        $this->db->run("INSERT INTO entity_versions (entity_key, kind, toon, locale, json, author, created_at, status, message) VALUES (?, ?, 'tst', NULL, ?, NULL, '2026-12-03 00:00:00', ?, NULL)",
            [$key, $kind, $json, $status]);
        return (int) $this->db->pdo()->lastInsertId();
    }

    /** @return array<string, mixed> */
    private function row(int $id): array
    {
        $doc = json_decode((string) ($this->db->one('SELECT json FROM entity_versions WHERE id = ?', [$id])['json'] ?? 'null'), true);
        self::assertIsArray($doc);
        return $doc;
    }

    /** @return array<string, mixed> */
    private function scene(string $key): array
    {
        $doc = json_decode((string) ($this->db->one('SELECT json FROM entity_versions WHERE entity_key = ?', [$key])['json'] ?? 'null'), true);
        self::assertIsArray($doc, "$key exists");
        return $doc;
    }

    /** @return list<string> */
    private function rows(): array
    {
        return array_map(fn(array $r) => $r['entity_key'] . ' ' . $r['json'], $this->db->all("SELECT entity_key, json FROM entity_versions WHERE toon = 'tst' OR entity_key LIKE 'scene:tst-%' ORDER BY id"));
    }

    private static function group(string $id, int $slices, string $renderer = 'vertical'): string
    {
        $s = implode(',', array_map(fn(int $i) => '{"image":"' . $id . '-' . $i . '.webp","width":390,"height":624}', range(1, $slices)));
        return '{"renderer":{"type":"' . $renderer . '"},"continues":true,"slices":[' . $s . '],"id":"' . $id . '"}';
    }

    public function testGroupsBecomeStoryScenesAndTheStoryboardTheBlocking(): void
    {
        $this->insert('season:tst:1', 'season', '{"sequence":[{"number":3},{"number":4}]}', 'published');
        $old = $this->insert('chapter:tst:3', 'chapter', '{"title":{"de":"Drei"},"number":3,"groups":[' . self::group('chapter-3', 2) . ']}');
        $groups = [self::group('scene-25', 2), self::group('scene-26', 1), self::group('scene-26-b', 3, 'horizontal'), self::group('extra', 1), self::group('scene-25-late', 1)];
        $now = $this->insert('chapter:tst:3', 'chapter', '{"title":{"de":"Drei"},"number":3,"groups":[' . implode(',', $groups) . ']}', 'published');
        $four = $this->insert('chapter:tst:4', 'chapter', '{"number":4,"groups":[' . self::group('scene-1', 1) . ',' . self::group('scene-1-b', 1) . ',' . self::group('intro', 1) . ']}');
        $this->insert('storyboard:tst:3', 'storyboard', '{"storyboard":2,"toon":"tst","chapter":3,"scenes":[{"source":{"scene":25},"groups":[{"label":"scene-25"}]}]}');
        $take = '{"on":true,"active":"t1","takes":[{"id":"t1","created":"x","smooth":0.8,"scale":2,"in":0,"out":1,"samples":['
            . '{"t":0,"position":[0,1,2],"quaternion":[0,0,0,1]},{"t":0,"position":[0,1,2],"quaternion":[0,0,0,1]},'
            . '{"t":0.5,"position":[0,1,3],"quaternion":[0,0.7071068,0,0.7071068]},{"t":2,"position":[0,1,4],"quaternion":[0,0,0,1]}]}]}';
        $board = '{"storyboard":2,"toon":"tst","chapter":3,"scenes":['
            . '{"source":{"script":"script:tst:de","scene":25,"heading":"EXT. DORF"},"notes":["Ask about the snow"],'
            . '"cast":[{"ref":"hero","character":"cat","persona":"human","look":"default"},{"ref":"bird","character":null,"new":"A bird","look":"default"}],'
            . '"locations":[{"ref":"village","place":"mountain-village","time":"snow"},{"ref":"path","place":"mountain-path"}],'
            . '"groups":[{"label":"scene-25","shots":['
            . '{"id":"sb-25-1","format":"viewport","aspect":"9:16","shot":{"size":"wide","angle":"high"},"move":"hold","action":{"de":"Weit"},"camera":{"pos":[0,3,4],"target":[0,0,0],"fov":50}},'
            . '{"id":"sb-25-2","format":"vertical","aspect":"1:3","shot":{"size":"cu","angle":"eye"},"move":"tilt-down","action":{"de":"Nah"},"takes":' . $take . '}]}]},'
            . '{"source":{"scene":26},"cast":[],"locations":[],"groups":[{"label":"scene-26","shots":[{"id":"sb-26-1","format":"viewport","aspect":"9:16","action":{"de":"Eins"}}]},{"label":"scene-26-b"}]}]}';
        $this->insert('storyboard:tst:3', 'storyboard', $board, 'published');
        $this->insert('chapter:other:1', 'chapter', '{"scenes":[]}');

        $statements = MigrationRunner::statements(self::root() . '/migrations/mysql/2026-12-03-story-scenes.mysql.sql');
        self::assertCount(5, $statements);
        foreach ($statements as $statement) $this->db->exec($statement);
        $after = $this->rows();

        $blocking = $this->scene('scene:tst-3-25-blocking');
        self::assertSame([2, 'tst-3-25-blocking', 1, ['tst']], [$blocking['format'], $blocking['id'], $blocking['version'], $blocking['toons']]);
        self::assertSame([['id' => 'hero', 'ref' => 'character:cat.human.default'], ['id' => 'bird', 'fill' => ['kind' => ['character']], 'label' => ['de' => 'A bird']]], $blocking['holder']);
        self::assertSame(['id' => 'village', 'fill' => ['kind' => ['location']], 'label' => ['de' => 'place:mountain-village (snow)']], $blocking['location']);
        [$free, $preset] = $blocking['camera']['shot'];
        self::assertSame(['sb-25-1', [0.0, 0.0, 0.0], 0.0, 36.87, 5.0],[$free['id'], array_map('floatval', $free['target']), (float) $free['yaw'], round((float) $free['pitch'], 2), (float) $free['distance']], 'the stored camera: aim, turn, tilt, distance');
        self::assertEqualsWithDelta(25.73, (float) $free['lens']['focal'], 0.01);
        self::assertSame(['sb-25-2', 0.0, 8.0, 1.6], [$preset['id'], (float) $preset['yaw'], (float) $preset['pitch'], (float) $preset['distance']], 'size and angle: cu at eye height, tilted by its vertical move');
        $move = $blocking['camera']['move'][0];
        self::assertSame(['sb-25-2-t1', 'sb-25-2', 'take', 'linear'], [$move['id'], $move['to'], $move['kind'], $move['ease']]);
        $keys = $move['take']['key'];
        self::assertCount(2, $keys, 'the take between in and out, a sample at the same time once');
        self::assertSame([[0.0, 2.0, 4.0], 0.0, 0.0], [array_map('floatval', $keys[0]['at']), (float) $keys[0]['yaw'], (float) $keys[0]['time']['seconds']], 'the eye scaled, looking along -z');
        self::assertEqualsWithDelta(90.0, (float) $keys[1]['yaw'], 0.01, 'turned a quarter round y');
        self::assertSame(0.5, (float) $move['length']['seconds']);
        self::assertSame([['id' => 'sb-26-1', 'target' => $this->scene('scene:tst-3-26-blocking')['camera']['shot'][0]['target']]], array_map(fn(array $s) => ['id' => $s['id'], 'target' => $s['target']], $this->scene('scene:tst-3-26-blocking')['camera']['shot']));
        self::assertArrayNotHasKey('location', $this->scene('scene:tst-3-26-blocking'));

        $doc = $this->row($now);
        self::assertArrayNotHasKey('groups', $doc);
        self::assertSame(['de' => 'Drei'], $doc['title']);
        self::assertSame(['story-25', 'story-26', 'story-extra', 'story-scene-25-late'], array_column($doc['scenes'], 'id'), 'neighbours only; a later run of 25 stands alone');
        [$s25, $s26, $extra, $late] = $doc['scenes'];
        self::assertSame(['de' => 'EXT. DORF'], $s25['title']);
        self::assertSame('story-25-blocking', $s25['canon']);
        self::assertSame([['kind' => 'script', 'id' => 'story-25-script', 'ref' => 'season-script:tst:1', 'scene' => 25], ['kind' => 'scene', 'id' => 'story-25-blocking', 'ref' => 'scene:tst-3-25-blocking']], array_slice($s25['representations'], 0, 2));
        $webtoon = $s25['representations'][2];
        self::assertSame(['webtoon', 'scene-25', ['on' => 'story-25-blocking', 'seen' => 1]], [$webtoon['kind'], $webtoon['id'], $webtoon['based']]);
        self::assertEquals(json_decode($groups[0], true), array_diff_key($webtoon, ['kind' => 1, 'based' => 1]), 'the group as it was');
        self::assertSame([['by' => 'webtoon', 'rep' => 'scene-25']], $s25['picks']);
        self::assertSame(['sb-25-1', 'sb-25-2'], array_column($s25['shots'], 'camera'));
        self::assertArrayNotHasKey('takes', $s25['shots'][1]);
        self::assertSame(['de' => 'Weit'], $s25['shots'][0]['action']);
        self::assertSame("Locations to place: path = place:mountain-path\nAsk about the snow", $s25['notes']);
        self::assertSame(['scene-26', 'scene-26-b'], array_column($s26['picks'], 'rep'));
        self::assertSame(['script', 'scene', 'webtoon', 'webtoon'], array_column($s26['representations'], 'kind'));
        self::assertSame(['extra', ['webtoon']], [$extra['canon'], array_column($extra['representations'], 'kind')], 'no storyboard: the webtoon scene is the canon');
        self::assertArrayNotHasKey('based', $late['representations'][0]);
        self::assertSame(['scene-25', 'scene-26', 'scene-26-b', 'extra', 'scene-25-late'], array_column(array_merge(...array_column($doc['scenes'], 'picks')), 'rep'), 'today\'s order');

        self::assertSame([['id' => 'story-chapter-3', 'canon' => 'chapter-3']], array_map(fn(array $s) => ['id' => $s['id'], 'canon' => $s['canon']], $this->row($old)['scenes']), 'an old version moves too');
        self::assertSame([['story-1', 2], ['story-intro', 1]], array_map(fn(array $s) => [$s['id'], count($s['representations'])], $this->row($four)['scenes']), 'without a storyboard: by scene-<n>');

        self::assertSame(0, (int) $this->db->value("SELECT COUNT(*) FROM entity_versions WHERE kind = 'storyboard'"));
        self::assertSame(2, (int) $this->db->value("SELECT COUNT(*) FROM entity_versions_legacy WHERE entity_key = 'storyboard:tst:3'"));
        self::assertSame(['scenes' => []], json_decode((string) $this->db->value("SELECT json FROM entity_versions WHERE entity_key = 'chapter:other:1'"), true));

        foreach ($statements as $statement) $this->db->exec($statement);
        self::assertSame($after, $this->rows(), 'a second run changes nothing');
        self::assertSame(2, (int) $this->db->value("SELECT COUNT(*) FROM entity_versions_legacy WHERE entity_key = 'storyboard:tst:3'"));
    }
}
