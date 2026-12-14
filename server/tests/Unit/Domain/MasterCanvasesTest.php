<?php
declare(strict_types=1);

namespace Scutoons\Tests\Domain;

use Psr\Http\Message\ResponseInterface;
use Scutoons\Domain\ApiError;
use Scutoons\Domain\Auth\Sessions;
use Scutoons\Domain\Catalog\CatalogStore;
use Scutoons\Domain\Catalog\CatalogValidator;
use Scutoons\Domain\Catalog\PublishOrder;
use Scutoons\Domain\Content\EntityKey;
use Scutoons\Domain\Content\EntityStore;
use Scutoons\Domain\Library\PlacementVersions;
use Scutoons\Domain\Roles\Roles;
use Scutoons\Http\EditorTokenScope;
use Scutoons\Infrastructure\AssetStorage\HttpClient;
use Scutoons\Infrastructure\Clock\Clock;
use Scutoons\Infrastructure\Config\Settings;
use Scutoons\Kernel;
use Scutoons\Tests\FakeCore;
use Scutoons\Tests\TestCase;
use Slim\Psr7\Factory\ServerRequestFactory;
use stdClass;

/**
 * #1179: master canvases (`generator:<id>`, catalog kind `canvases`) and their bundles (`canvas-bundle:<id>`, kind
 * `canvas-bundles`) are catalog documents: drafts without the core, published through it (`/validate`, deck-story
 * masters.rs), a master's published versions kept as placement versions; the bundles a level uses on a toon and in the
 * universe's meta entry. The core's own words are tested in Rust (deck-space rig/validate.rs `canvases_and_their_bundles`).
 */
final class MasterCanvasesTest extends TestCase
{
    private FakeCore $core;

    protected function settings(): array
    {
        return FakeCore::settings() + parent::settings();
    }

    protected function setUp(): void
    {
        parent::setUp();
        $this->core = new FakeCore();
        $this->container->set(HttpClient::class, $this->core);
    }

    /** @return array<string, mixed> */
    private static function master(string $id, string $name, int $version = 1): array
    {
        return ['canvas' => 1, 'id' => "generator:$id", 'name' => $name, 'home' => 'library', 'version' => $version, 'spores' => [], 'threads' => []];
    }

    public function testAMasterPublishesThroughTheCoreKeepsEachVersionAndIsListed(): void
    {
        $writer = $this->creator('writer@example.com');
        self::assertSame(200, $this->request('PUT', '/api/entities/generator:shot-picture', $writer, ['content' => self::master('shot-picture', 'Shot picture')])->getStatusCode());
        self::assertSame([], $this->core->requests, 'a draft is saved without the core');

        $published = $this->request('POST', '/api/entities/generator:shot-picture/publish', $writer, (object) []);
        self::assertSame(200, $published->getStatusCode(), (string) $published->getBody());
        $sent = $this->core->requests[count($this->core->requests) - 1]['request'];
        self::assertSame(['canvases', 'shot-picture', self::master('shot-picture', 'Shot picture')], [$sent['kind'], $sent['id'], $sent['document']]);
        self::assertNotNull($this->db->value("SELECT data FROM catalog_canvases WHERE id = 'shot-picture'"));
        $first = (string) $this->db->value("SELECT version FROM placement_versions WHERE entity_key = 'generator:shot-picture'");
        self::assertMatchesRegularExpression('/^[a-f0-9]{16}$/', $first, 'the published version is kept');

        $this->request('PUT', '/api/entities/generator:shot-picture', $writer, ['content' => self::master('shot-picture', 'Shot picture', 2)]);
        self::assertSame(200, $this->request('POST', '/api/entities/generator:shot-picture/publish', $writer, (object) [])->getStatusCode());
        self::assertSame(2, (int) $this->db->value("SELECT COUNT(*) FROM placement_versions WHERE entity_key = 'generator:shot-picture'"));
        // the deck editor reads the masters and the bundles a creator may use (the canvas's tab, the Library's bundles)
        $listed = self::json($this->request('GET', '/api/catalog/docs/canvases', $writer, null));
        self::assertSame(['shot-picture'], array_column($listed['entries'], 'id'));
        self::assertSame(200, $this->request('GET', '/api/catalog/docs/canvas-bundles', $writer, null)->getStatusCode());
        $placements = $this->get(PlacementVersions::class);
        $kept = $placements->get('generator:shot-picture', $first);
        self::assertSame(1, $kept['data']->version ?? null, 'the version an instance took reads as it was');
        $newest = $placements->get('generator:shot-picture');
        self::assertNotSame($first, $newest['version'] ?? null);
        self::assertSame(['generator:shot-picture', $first], PlacementVersions::selector("generator:shot-picture@$first"));

        $index = self::json($this->request('GET', '/api/library?limit=5000', $writer, null));
        $byAddress = array_column($index['entries'], 'name', 'address');
        self::assertSame('Shot picture', $byAddress['generator:shot-picture'] ?? null);
        self::assertSame('Scene to video', $byAddress['generator:render'] ?? null, 'the shipped canvas stays');
        self::assertSame('Ink', $byAddress['generator:ink'] ?? null, 'the shipped Ink look stays');
    }

    public function testAChapterFreezesTheMasterVersionsItsSlotsArePinnedTo(): void
    {
        $writer = $this->creator('writer@example.com');
        $store = $this->get(CatalogStore::class);
        $placements = $this->get(PlacementVersions::class);
        $store->save('canvases', 'shot-picture', (object) self::master('shot-picture', 'Shot picture'), 'seed');
        $first = (string) ($placements->get('generator:shot-picture')['version'] ?? '');
        $kept = fn(): array => array_column($this->db->all("SELECT version FROM placement_versions WHERE entity_key = 'generator:shot-picture'"), 'version');
        self::assertSame([], $kept(), 'a master the catalog holds, its version kept by nobody yet');

        $chapter = fn(?array $rep, ?array $slice = null, ?array $shot = null): stdClass => json_decode((string) json_encode(['scenes' => [[
            'id' => 'one', 'canon' => 'picture',
            'representations' => [
                ['kind' => 'still', 'id' => 'picture', 'ref' => 'generator:shot-picture'] + ($rep === null ? [] : ['pin' => $rep]),
                ['kind' => 'webtoon', 'id' => 'pages', 'slices' => [['image' => 'generator:shot-picture', 'width' => 390, 'height' => 624] + ($slice === null ? [] : ['pin' => $slice])]],
            ],
            'shots' => [['id' => 'a', 'asset' => 'generator:shot-picture'] + ($shot === null ? [] : ['pin' => $shot])],
        ]]]));
        $entities = $this->get(EntityStore::class);
        $key = EntityKey::parse('chapter:catpope:7');
        $user = ['id' => (string) $this->db->value("SELECT id FROM users WHERE email = 'writer@example.com'"), 'email' => 'writer@example.com'];
        $save = fn(stdClass $doc): int => (int) $entities->save($user, $key, (object) ['content' => $doc])['version']['id'];
        $pin = ['id' => 'shot-picture', 'version' => $first];

        $entities->publish((string) $key, $save($chapter(null)));
        self::assertSame([], $kept(), 'a chapter without pins publishes as before');

        // the publish alone keeps the version (a draft stored before the pin was remembered)
        $id = $entities->insert($key, (string) json_encode($chapter($pin)), null, 'draft', null);
        self::assertSame(200, $this->request('POST', '/api/entities/chapter:catpope:7/publish', $writer, (object) ['version' => $id])->getStatusCode());
        self::assertSame([$first], $kept());

        $store->save('canvases', 'shot-picture', (object) self::master('shot-picture', 'Shot picture', 2), 'seed');
        $this->db->run("DELETE FROM catalog_history WHERE kind = 'canvases'");
        $newest = (string) ($placements->get('generator:shot-picture')['version'] ?? '');
        self::assertNotSame($first, $newest);
        self::assertSame(1, $placements->get('generator:shot-picture', $first)['data']->version ?? null, 'the pinned version reads as it was');
        $live = json_decode((string) ($entities->published((string) $key)['json'] ?? ''), true);
        self::assertSame($pin, $live['scenes'][0]['representations'][0]['pin'], 'the chapter stays on it');
        $save($chapter($pin, ['id' => 'shot-picture', 'version' => $newest]));
        self::assertEqualsCanonicalizing([$first, $newest], $kept(), 'a draft save keeps what it pins');

        // a missing version: the draft is stored, its publish refused by the pin's path, what was live stays
        $gone = ['id' => 'shot-picture', 'version' => '00000000000000aa'];
        foreach ([
            '/scenes/0/representations/0/pin' => $chapter($gone),
            '/scenes/0/representations/1/slices/0/pin' => $chapter($pin, $gone),
            '/scenes/0/shots/0/pin' => $chapter($pin, $pin, $gone),
        ] as $path => $doc) {
            $refused = $this->request('POST', '/api/entities/chapter:catpope:7/publish', $writer, (object) ['version' => $save($doc)]);
            self::assertSame([422, 'invalid_placement_pin'], [$refused->getStatusCode(), self::json($refused)['error'] ?? null]);
            self::assertSame(["$path: generator:shot-picture@00000000000000aa (version is missing)"], self::json($refused)['problems'] ?? null);
            self::assertSame($id, (int) ($entities->published((string) $key)['id'] ?? 0));
        }
        // a pin of another master, and one left beside a file
        $refused = $this->request('POST', '/api/entities/chapter:catpope:7/publish', $writer, (object) ['version' => $save($chapter(['id' => 'other', 'version' => $first]))]);
        self::assertStringContainsString('invalid version pin', (string) $refused->getBody());
        $file = $chapter($gone);
        $file->scenes[0]->representations[0]->ref = 'image:a.webp';
        self::assertSame(200, $this->request('POST', '/api/entities/chapter:catpope:7/publish', $writer, (object) ['version' => $save($file)])->getStatusCode());
    }

    public function testAMasterIsRefusedTheIdOfAShippedCanvasAndADifferentAddress(): void
    {
        $writer = $this->creator('writer@example.com');
        $render = $this->request('PUT', '/api/entities/generator:render', $writer, ['content' => self::master('render', 'Mine')]);
        self::assertSame([422, 'invalid_catalog'], [$render->getStatusCode(), self::json($render)['error'] ?? null]);
        self::assertStringContainsString('generator:render is shipped with the platform', (string) $render->getBody());
        $validator = $this->get(CatalogValidator::class);
        self::assertSame(['id "Bad" is not a valid canvases id'], $validator->problems('canvases', 'Bad', self::master('Bad', 'B'), null, false));
        $this->core->answer = fn(array $request): array => ['master x: the canvas\'s address is generator:y, its key\'s generator:x'];
        self::assertSame(['master x: the canvas\'s address is generator:y, its key\'s generator:x'], $validator->problems('canvases', 'x', self::master('y', 'Y')));
    }

    public function testABundlePublishesAfterItsMastersAndIsCheckedAgainstTheUniverse(): void
    {
        $writer = $this->creator('writer@example.com');
        $bundle = ['id' => 'cat-pope-noir', 'name' => 'Cat Pope noir', 'masters' => ['generator:shot-picture'], 'starts' => ['still' => 'generator:shot-picture']];
        self::assertSame(['generator:shot-picture'], PublishOrder::refs(EntityKey::parse('canvas-bundle:cat-pope-noir'), $bundle), 'its masters go live first');
        $store = $this->get(CatalogStore::class);
        $store->save('canvases', 'shot-picture', (object) self::master('shot-picture', 'Shot picture'), 'seed');
        $store->save('canvas-bundles', 'rough', (object) ['id' => 'rough', 'name' => 'Rough'], 'seed');

        self::assertSame(200, $this->request('PUT', '/api/entities/canvas-bundle:cat-pope-noir', $writer, ['content' => $bundle])->getStatusCode());
        self::assertSame([], $this->core->requests, 'a draft is saved without the core');
        self::assertSame(200, $this->request('POST', '/api/entities/canvas-bundle:cat-pope-noir/publish', $writer, (object) [])->getStatusCode());
        $sent = $this->core->requests[count($this->core->requests) - 1]['request'];
        self::assertSame(['canvas-bundles', 'cat-pope-noir', $bundle], [$sent['kind'], $sent['id'], $sent['document']]);
        self::assertSame([['id' => 'rough', 'name' => 'Rough']], $sent['content']['bundles'], 'the other bundles, not itself');
        self::assertSame(['generator:shot-picture', 'generator:render', 'generator:ink'], $sent['content']['masters'], 'the stored masters and the shipped canvases');
        self::assertArrayNotHasKey('before', $sent['content']);

        $bundle['name'] = 'Noir';
        $this->request('PUT', '/api/entities/canvas-bundle:cat-pope-noir', $writer, ['content' => $bundle]);
        $this->request('POST', '/api/entities/canvas-bundle:cat-pope-noir/publish', $writer, (object) []);
        $sent = $this->core->requests[count($this->core->requests) - 1]['request'];
        self::assertSame('Cat Pope noir', $sent['content']['before']['name'] ?? null, 'the stored one it replaces');
        self::assertSame('Noir', json_decode((string) $this->db->value("SELECT data FROM catalog_canvas_bundles WHERE id = 'cat-pope-noir'"), true)['name']);

        $this->get(CatalogStore::class)->forget();
        self::assertSame(['canvas bundle cat-pope-noir'], $this->get(CatalogValidator::class)->uses('canvases', 'shot-picture'), 'a master stays while a bundle holds it');
    }

    public function testAToonAndTheUniverseNameTheBundlesTheyUse(): void
    {
        $validator = $this->get(CatalogValidator::class);
        $toon = ['id' => 'catpope', 'name' => 'Cat Pope', 'redirectUrl' => 'https://scutoons.com/catpope'];
        self::assertSame([], $validator->problems('toons', 'catpope', $toon));
        self::assertSame([], $this->core->requests, 'a toon without bundles asks no core');

        $uses = ['add' => ['cat-pope-noir'], 'leave' => ['rough']];
        self::assertSame([], $validator->problems('toons', 'catpope', $toon + ['bundles' => $uses]));
        $sent = $this->core->requests[0]['request'];
        self::assertSame(['canvas-uses', 'toon:catpope', $uses], [$sent['kind'], $sent['id'], $sent['document']]);
        self::assertSame(['bundles must be { add?, leave? } (bundle ids)'], $validator->problems('toons', 'catpope', $toon + ['bundles' => 'rough']));

        $this->core->answer = fn(array $request): array => ['the bundles of universe: the universe has no parent to leave a bundle of'];
        self::assertSame(['the bundles of universe: the universe has no parent to leave a bundle of'], $validator->problems('meta', 'canvases', ['version' => 1, 'bundles' => $uses]));
        self::assertSame('universe', $this->core->requests[1]['request']['id']);
        self::assertSame([], $validator->problems('meta', 'canvases', ['version' => 1, 'bundles' => ['add' => ['shipped']]], null, false), 'no core for a draft');
    }

    public function testTheDeckEditorMayPublishMastersAndBundles(): void
    {
        EditorTokenScope::guardPublishKey(EntityKey::parse('generator:shot-picture'));
        EditorTokenScope::guardPublishKey(EntityKey::parse('canvas-bundle:cat-pope-noir'));
        $this->expectException(ApiError::class);
        EditorTokenScope::guardPublishKey(EntityKey::parse('item:camera'));
    }

    // ── Helpers ───────────────────────────────────────────────────────────────────────────────────────────

    /** @return array<string, mixed> */
    private function creator(string $email): array
    {
        $user = $this->user($email);
        $this->get(Roles::class)->grant((string) $user['id'], Roles::CREATOR);
        return $user;
    }

    /** @param array<string, mixed> $user */
    private function request(string $method, string $uri, array $user, mixed $body): ResponseInterface
    {
        $request = (new ServerRequestFactory())->createServerRequest($method, "http://localhost$uri", ['REMOTE_ADDR' => '127.0.0.1'])
            ->withHeader('Authorization', 'Bearer ' . $this->get(Sessions::class)->create((string) $user['id']))
            ->withHeader('Content-Type', 'application/json');
        if ($body !== null) {
            $request->getBody()->write((string) json_encode($body, JSON_PRESERVE_ZERO_FRACTION));
            $request->getBody()->rewind();
        }
        $container = Kernel::container(Settings::fixed(self::root(), $this->settings()));
        $container->set(Clock::class, $this->clock);
        $container->set(HttpClient::class, $this->core);
        return Kernel::app($container)->handle($request);
    }

    /** @return array<string, mixed> */
    private static function json(ResponseInterface $response): array
    {
        return (array) json_decode((string) $response->getBody(), true);
    }
}
