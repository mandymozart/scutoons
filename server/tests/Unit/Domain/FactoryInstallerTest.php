<?php
declare(strict_types=1);

namespace Scutoons\Tests\Domain;

use Scutoons\Domain\ApiError;
use Scutoons\Domain\Catalog\CatalogDocs;
use Scutoons\Domain\Catalog\CatalogStore;
use Scutoons\Domain\Content\EntityKey;
use Scutoons\Domain\Content\EntityStore;
use Scutoons\Domain\Library\SceneContent;
use Scutoons\Domain\Modules\FactoryBundle;
use Scutoons\Domain\Modules\FactoryInstaller;
use Scutoons\Infrastructure\AssetStorage\HttpClient;
use Scutoons\Tests\TestCase;
use stdClass;

final class FactoryInstallerTest extends TestCase
{
    protected function settings(): array
    {
        return ['MODULE_BUILD_URL' => 'http://fixture', 'MODULE_BUILD_TOKEN' => 'test',
            'ASSET_STORAGE' => 'local', 'ASSET_LOCAL_ROOT' => $this->dir . '/media'] + parent::settings();
    }

    private function manifest(): stdClass
    {
        $manifest = json_decode((string) file_get_contents(self::root() . '/factory/manifest.json'));
        $answer = (string) file_get_contents(self::root() . '/tests/fixtures/modules/service-answer-walk.json');
        $module = $manifest->items->{'module:walk'};
        $module->wasmSha256 = json_decode($answer)->hash;
        $manifest->items = (object) ['module:walk' => $module, 'rig:character.default' => $manifest->items->{'rig:character.default'}];
        $this->container->set(HttpClient::class, new class($answer) implements HttpClient {
            public function __construct(private readonly string $answer) {}
            public function send(string $method, string $url, array $headers = [], ?string $body = null, ?string $bodyFile = null, ?string $sinkFile = null): array
            {
                return ['status' => 200, 'headers' => [], 'body' => str_ends_with($url, '/compile') ? $this->answer : '{"problems":[]}'];
            }
        });
        return $manifest;
    }

    /** @return array<string, mixed> */
    private function runInstall(stdClass $manifest, bool $apply = true): array
    {
        return $this->get(FactoryInstaller::class)->install(FactoryBundle::parse($manifest), $apply);
    }

    private function expectConflict(string $code, callable $call): void
    {
        try {
            $call();
            self::fail("Expected $code");
        } catch (ApiError $e) {
            self::assertSame($code, $e->errorCode, $e->getMessage());
        }
    }

    public function testFreshInstallAdoptionReplayAndConflicts(): void
    {
        $manifest = $this->manifest();
        // One missing catalog row and one historical migration original.
        $this->db->exec("DELETE FROM catalog_modules WHERE id = 'walk'");
        $this->db->exec("DELETE FROM entity_versions WHERE entity_key = 'module:walk'");
        $plan = $this->runInstall($manifest, false);
        self::assertSame(['create' => 1, 'adopt' => 1], $plan['counts']);
        self::assertSame(0, (int) $this->db->value('SELECT COUNT(*) FROM factory_releases'));
        $this->runInstall($manifest);
        $versionCount = $this->db->value('SELECT COUNT(*) FROM entity_versions');
        self::assertSame(['keep' => 2], $this->runInstall($manifest)['counts']);
        self::assertSame($versionCount, $this->db->value('SELECT COUNT(*) FROM entity_versions'));
        $hash = $manifest->items->{'module:walk'}->wasmSha256;
        self::assertSame($hash, hash_file('sha256', "$this->dir/media/modules/$hash.wasm"));
        $this->expectConflict('factory_item', fn() => $this->get(CatalogDocs::class)->guardFactory(EntityKey::parse('rig:character.default')));

        $rig = $manifest->items->{'rig:character.default'};
        $rig->revision++;
        $rig->document->track[0]->gain = 0.75;
        $rig->sha256 = hash('sha256', CatalogStore::encode($rig->document));
        $this->expectConflict('factory_version_conflict', fn() => $this->runInstall($manifest));
        $manifest->version = '1.1.0';
        $entities = $this->get(EntityStore::class);
        $stored = $this->get(CatalogStore::class)->row('rigs', 'character.default');
        self::assertNotNull($stored);
        $scene = ['format' => 2, 'id' => 'factory-test', 'holder' => [['id' => 'singer', 'rig' => ['ref' => 'rig:character.default', 'version' => SceneContent::version($stored['data'])]]]];
        $entities->insertPublished(EntityKey::parse('scene:factory-test'), CatalogStore::encode($scene), 'fixture');
        $this->expectConflict('factory_item_pinned', fn() => $this->runInstall($manifest));
        unset($manifest->items->{'rig:character.default'});
        $this->expectConflict('factory_item_pinned', fn() => $this->runInstall($manifest));
        self::assertSame(1, (int) $this->db->value('SELECT COUNT(*) FROM factory_releases'));
        $entities->unpublish('scene:factory-test');

        // A new publication freezes its pin without rewriting the saved scene. The guard must read that edition.
        $key = EntityKey::parse('scene:factory-test');
        $scene['version'] = 1;
        $edition = json_decode(CatalogStore::encode($scene));
        unset($scene['holder'][0]['rig']['version']);
        $id = $entities->insert($key, CatalogStore::encode($scene), null, 'draft', 'authored scene');
        $checked = $entities->byId($id);
        self::assertNotNull($checked);
        $entities->publishStamped($key, $checked, $edition, true);
        $this->expectConflict('factory_item_pinned', fn() => $this->runInstall($manifest));
        $entities->unpublish((string) $key);

        $this->runInstall($manifest);
        self::assertNull($this->get(CatalogStore::class)->row('rigs', 'character.default'));
        self::assertSame(1, (int) $this->db->value("SELECT COUNT(*) FROM factory_items WHERE entity_key = 'rig:character.default'"));
    }

    public function testLocalCollisionAndWrongBuildHashLeaveNoRelease(): void
    {
        $manifest = $this->manifest();
        $original = $this->db->value("SELECT data FROM catalog_rigs WHERE id = 'character.default'");
        $this->db->run("UPDATE catalog_rigs SET updated_by = 'creator' WHERE id = 'character.default'");
        $this->expectConflict('factory_id_conflict', fn() => $this->runInstall($manifest));
        self::assertSame($original, $this->db->value("SELECT data FROM catalog_rigs WHERE id = 'character.default'"));
        unset($manifest->items->{'rig:character.default'});
        $manifest->items->{'module:walk'}->wasmSha256 = str_repeat('0', 64);
        $this->expectConflict('factory_build_conflict', fn() => $this->runInstall($manifest));
        self::assertSame(0, (int) $this->db->value('SELECT COUNT(*) FROM factory_releases'));
    }

    public function testUpdatePreservesTheOldVersionAndRollsBackAFailedCatalogCheck(): void
    {
        $manifest = $this->manifest();
        unset($manifest->items->{'module:walk'});
        $this->runInstall($manifest);
        $key = 'rig:character.default';
        $entities = $this->get(EntityStore::class);
        $first = $entities->published($key);
        self::assertNotNull($first);
        $manifest->version = '2.0.0';
        $rig = $manifest->items->{$key};
        $rig->document->track[0]->gain = 0.75;
        $rig->sha256 = hash('sha256', CatalogStore::encode($rig->document));
        $this->expectConflict('factory_revision_conflict', fn() => $this->runInstall($manifest));
        $rig->revision++;
        $this->runInstall($manifest);
        self::assertNotSame($first['id'], $entities->published($key)['id'] ?? null);
        self::assertSame($first['json'], $entities->byId((int) $first['id'])['json'] ?? null);
        $manifest->version = '2.1.0';
        $bad = (object) ['id' => 'bad', 'subject' => 'wrong'];
        $manifest->items->{'rig:bad'} = (object) ['document' => $bad, 'sha256' => hash('sha256', CatalogStore::encode($bad)), 'revision' => 1];
        $this->expectConflict('invalid_catalog', fn() => $this->runInstall($manifest));
        self::assertNull($entities->latest('rig:bad'));
        self::assertNull($this->get(CatalogStore::class)->row('rigs', 'bad'));
        self::assertSame('2.0.0', $this->db->value('SELECT version FROM factory_platform WHERE id = 1'));
    }
}
