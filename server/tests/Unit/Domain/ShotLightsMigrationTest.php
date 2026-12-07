<?php
declare(strict_types=1);

namespace Scutoons\Tests\Domain;

use Scutoons\Infrastructure\Database\MigrationRunner;
use Scutoons\Tests\TestCase;

/**
 * The shot lights migration (2026-12-07-shot-lights, #1187): a story shot's stored light becomes a key light (and a
 * rim light) of the scene its representation references, lighting that camera shot only; a camera shot's own light the
 * same; the `light` fields go from every chapter and scene version; a taken id or a camera id no item id can carry is
 * left; a second run changes nothing. The numbers are deck-space space/scene_look.rs's (fixture looks.json).
 */
final class ShotLightsMigrationTest extends TestCase
{
    private const LIKE = "(entity_key LIKE 'scene:tst-light-%' OR entity_key LIKE 'chapter:tstlight:%')";

    private function insert(string $key, string $kind, string $json): int
    {
        $this->db->run("INSERT INTO entity_versions (entity_key, kind, toon, locale, json, author, created_at, status, message) VALUES (?, ?, 'tst', NULL, ?, NULL, '2026-12-07 00:00:00', 'draft', NULL)",
            [$key, $kind, $json]);
        return (int) $this->db->pdo()->lastInsertId();
    }

    /** @return array<string, mixed> */
    private function row(int $id): array
    {
        $doc = json_decode((string) ($this->db->one('SELECT json FROM entity_versions WHERE id = ?', [$id])['json'] ?? 'null'), true);
        self::assertIsArray($doc);
        return $doc;
    }

    /** @return list<string> */
    private function rows(): array
    {
        return array_map(fn(array $r) => $r['entity_key'] . ' ' . $r['json'], $this->db->all('SELECT entity_key, json FROM entity_versions WHERE ' . self::LIKE . ' ORDER BY id'));
    }

    /**
     * @param array<string, mixed> $part
     * @param list<float> $turn
     */
    private static function assertLight(array $part, string $id, array $turn, float $intensity, ?float $soft, string $shot): void
    {
        self::assertSame($id, $part['id']);
        self::assertSame('light', $part['kind']);
        self::assertCount(3, $part['turn']);
        foreach ($turn as $i => $v) self::assertEqualsWithDelta($v, (float) $part['turn'][$i], 1e-3, "$id turn $i");
        self::assertEquals([1, 1, 1], $part['colour']);
        self::assertEqualsWithDelta($intensity, (float) $part['intensity'], 1e-6);
        if ($soft === null) self::assertArrayNotHasKey('soft', $part);
        else self::assertEqualsWithDelta($soft, (float) $part['soft'], 1e-6);
        self::assertSame([$shot], $part['shots']);
    }

    public function testStoredShotLightsBecomeLightItemsOfTheScene(): void
    {
        $this->db->exec('DELETE FROM entity_versions WHERE ' . self::LIKE);
        $camera = '"camera":{"shot":[{"id":"wide","target":[0,1.4,0],"yaw":-45,"pitch":10,"distance":4},'
            . '{"id":"close","target":[0,1.6,0],"yaw":25,"pitch":0,"distance":2},'
            . '{"id":"own","target":[0,1,0],"yaw":0,"pitch":0,"distance":3,"light":{"key":"top","note":{"de":"Oben"}}},'
            . '{"id":"dark","target":[0,1,0],"yaw":90,"pitch":0,"distance":3},'
            . '{"id":"taken","target":[0,1,0],"yaw":0,"pitch":0,"distance":3},'
            . '{"id":"Upper","target":[0,1,0],"yaw":0,"pitch":0,"distance":3}]}';
        $old = $this->insert('scene:tst-light-main', 'scene', '{"format":2,"id":"tst-light-main","version":1,' . $camera . '}');
        $now = $this->insert('scene:tst-light-main', 'scene', '{"format":2,"id":"tst-light-main","version":2,' . $camera
            . ',"item":[{"id":"light-taken","kind":"group"}],"holder":[{"id":"pope","ref":"character:catpope"}]}');
        $other = $this->insert('scene:tst-light-other', 'scene', '{"format":2,"id":"tst-light-other","version":1,"camera":{"shot":[{"id":"wide","target":[0,1,0],"yaw":0,"pitch":0,"distance":3}]}}');
        $shots = '[{"id":"first","camera":"wide","action":"Walks in.","light":{"azimuth":-80,"elevation":30,"rim":true,"soft":0.3}},'
            . '{"id":"second","camera":"close","action":"Looks up."},'
            . '{"id":"third","camera":"wide","light":{"key":"left"}},'
            . '{"id":"fourth","camera":"dark","light":{"source":"none","shadow":"none","note":{"de":"Schwarz"}}},'
            . '{"id":"fifth","camera":"taken","light":{"key":"front"}},'
            . '{"id":"sixth","camera":"Upper","light":{"key":"front"}},'
            . '{"id":"seventh","camera":"own","light":{"key":"back"}},'
            . '{"id":"unbound","light":{"key":"right"}}]';
        $story = '{"id":"story-1","canon":"blocking","representations":[{"kind":"scene","id":"blocking","ref":"scene:tst-light-main@2"},{"kind":"script","id":"script","ref":"season-script:tst:1","scene":1}],"shots":' . $shots . '}';
        $stale = $this->insert('chapter:tstlight:1', 'chapter', '{"number":1,"scenes":[{"id":"story-1","canon":"blocking","representations":[{"kind":"scene","id":"blocking","ref":"scene:tst-light-main"}],"shots":[{"id":"first","camera":"wide","light":{"key":"right"}}]}]}');
        $chapter = $this->insert('chapter:tstlight:1', 'chapter', '{"number":1,"title":{"de":"Eins"},"scenes":[' . $story . ',{"id":"story-2","canon":"w","representations":[{"kind":"webtoon","id":"w"}]}]}');

        $statements = MigrationRunner::statements(self::root() . '/migrations/mysql/2026-12-07-shot-lights.mysql.sql');
        self::assertCount(4, $statements);
        foreach ($statements as $statement) $this->db->exec($statement);
        $after = $this->rows();

        foreach ([$old, $now] as $id) {
            $doc = $this->row($id);
            $items = array_values(array_filter($doc['item'], fn(array $p) => $p['kind'] === 'light'));
            // wide: the first story shot's light (the newest chapter version's), its rim; own: the camera's own light
            // over the story's; dark: no key, a rim
            // the older version has no item `light-taken` yet: its shot gets its light
            $ids = ['light-wide', 'light-wide-rim', 'light-own', 'light-dark', 'light-dark-rim', ...($id === $old ? ['light-taken'] : [])];
            self::assertSame($ids, array_column($items, 'id'), "version $id");
            self::assertLight($items[0], 'light-wide', [-134.8121, -45.1866, 0], 1, 0.3, 'wide');
            self::assertLight($items[1], 'light-wide-rim', [-157.0102, 42.6319, 0], 1.044, null, 'wide');
            self::assertLight($items[2], 'light-own', [-90, 0, 0], 1, null, 'own');
            self::assertLight($items[3], 'light-dark', [-39.2315, 37.7612, 0], 0, null, 'dark');
            self::assertSame('light-dark-rim', $items[4]['id']);
            foreach ($doc['camera']['shot'] as $shot) self::assertArrayNotHasKey('light', $shot, 'the camera shot keeps no light');
        }
        self::assertSame(['light-taken'], array_values(array_filter(array_column($this->row($now)['item'], 'id'), fn(string $id) => str_starts_with($id, 'light-taken'))), 'a taken id stays the item it was');
        self::assertFalse(in_array('light-Upper', array_column($this->row($now)['item'], 'id'), true), 'no item id from a camera id it cannot carry');
        self::assertSame('group', $this->row($now)['item'][0]['kind']);
        self::assertSame([['id' => 'pope', 'ref' => 'character:catpope']], $this->row($now)['holder']);
        self::assertArrayNotHasKey('item', $this->row($other), 'a scene no chapter references with a light is left');

        foreach ([$stale, $chapter] as $id) {
            foreach ($this->row($id)['scenes'] as $scene) {
                foreach ($scene['shots'] ?? [] as $shot) self::assertArrayNotHasKey('light', $shot);
            }
        }
        $doc = $this->row($chapter);
        self::assertSame(['de' => 'Eins'], $doc['title']);
        self::assertSame(['id' => 'first', 'camera' => 'wide', 'action' => 'Walks in.'], $doc['scenes'][0]['shots'][0]);
        self::assertSame(['first', 'second', 'third', 'fourth', 'fifth', 'sixth', 'seventh', 'unbound'], array_column($doc['scenes'][0]['shots'], 'id'));
        self::assertSame(['id' => 'story-2', 'canon' => 'w', 'representations' => [['kind' => 'webtoon', 'id' => 'w']]], $doc['scenes'][1]);

        foreach ($statements as $statement) $this->db->exec($statement);
        self::assertSame($after, $this->rows(), 'a second run changes nothing');
        $this->db->exec('DELETE FROM entity_versions WHERE ' . self::LIKE);
    }
}
