<?php
declare(strict_types=1);

namespace Scutoons\Tests\Http;

use Psr\Http\Message\ResponseInterface;
use Scutoons\Domain\Auth\Sessions;
use Scutoons\Domain\Catalog\CatalogStore;
use Scutoons\Domain\Library\PlacementVersions;
use Scutoons\Domain\Live\LiveSessions;
use Scutoons\Domain\Roles\Roles;
use Scutoons\Infrastructure\AssetStorage\HttpClient;
use Scutoons\Infrastructure\Clock\Clock;
use Scutoons\Infrastructure\Config\Settings;
use Scutoons\Kernel;
use Scutoons\Tests\FakeCore;
use Scutoons\Tests\TestCase;
use Slim\Psr7\Factory\ServerRequestFactory;

/** Show documents with versions and the `live` role (#90, research/SHOW.md §4b); live sessions (LIVE.md B.6). */
final class ShowsApiTest extends TestCase
{
    private FakeCore $core;

    protected function settings(): array
    {
        return FakeCore::settings() + ['LIVE_TOKEN_SECRET' => ''] + parent::settings();
    }

    protected function setUp(): void
    {
        parent::setUp();
        $this->core = new FakeCore();
    }

    /**
     * @param array<string, string> $headers
     * @param array<string, string> $settings
     */
    private function request(string $method, string $uri, array $headers = [], mixed $body = null, array $settings = []): ResponseInterface
    {
        $request = (new ServerRequestFactory())->createServerRequest($method, "http://localhost$uri", ['REMOTE_ADDR' => '127.0.0.1']);
        foreach ($headers as $name => $value) $request = $request->withHeader($name, $value);
        if ($body !== null) {
            $request->getBody()->write((string) json_encode($body));
            $request->getBody()->rewind();
            $request = $request->withHeader('Content-Type', 'application/json');
        }
        $container = Kernel::container(Settings::fixed(self::root(), $settings + $this->settings()));
        $container->set(Clock::class, $this->clock);
        $container->set(HttpClient::class, $this->core);
        return Kernel::app($container)->handle($request);
    }

    /** @return array<string, mixed> */
    private static function json(ResponseInterface $response): array
    {
        return (array) json_decode((string) $response->getBody(), true);
    }

    /**
     * @param list<string> $roles
     * @return array<string, string>
     */
    private function session(array $roles, string $email): array
    {
        $user = $this->user($email);
        foreach ($roles as $role) $this->get(Roles::class)->grant((string) $user['id'], $role);
        return ['Authorization' => 'Bearer ' . $this->get(Sessions::class)->create((string) $user['id'])];
    }

    /**
     * @param list<array<string, mixed>> $seats
     * @return array<string, mixed>
     */
    private static function show(string $id, array $seats = []): array
    {
        return ['id' => $id, 'outlets' => [['id' => 'left']], 'seats' => $seats, 'rows' => []];
    }

    public function testShowsAreSavedWithVersionsAndTheLiveRoleDecides(): void
    {
        $live = $this->session([Roles::LIVE], 'live@example.test');
        $creator = $this->session([Roles::CREATOR], 'creator@example.test');

        self::assertSame(403, $this->request('PUT', '/api/shows/top', $creator, ['content' => self::show('top')])->getStatusCode(), 'creator does not imply live');
        self::assertSame(401, $this->request('GET', '/api/shows')->getStatusCode());
        self::assertSame(403, $this->request('PUT', '/api/entities/show:top', $live, ['content' => self::show('top')])->getStatusCode(), 'only /api/shows takes a show');

        $r = $this->request('PUT', '/api/shows/top', $live, ['content' => self::show('top')]);
        self::assertSame(200, $r->getStatusCode(), (string) $r->getBody());
        $doc = self::json($this->request('GET', '/api/shows/top?draft=1', $live))['content'];
        self::assertSame(1, $doc['version']);

        // an unchanged document keeps its number, a changed one gets the next; both stay readable by the number a seat pins
        $this->request('PUT', '/api/shows/top', $live, ['content' => self::show('top')]);
        self::assertSame(1, self::json($this->request('GET', '/api/shows/top?draft=1', $live))['content']['version']);
        $changed = self::show('top');
        $changed['rows'] = [['id' => 'a']];
        $this->request('PUT', '/api/shows/top', $live, ['content' => $changed]);
        self::assertSame(2, self::json($this->request('GET', '/api/shows/top?draft=1', $live))['content']['version']);
        self::assertSame([], self::json($this->request('GET', '/api/shows/top?v=1', $live))['show']['rows']);
        self::assertSame(404, $this->request('GET', '/api/shows/top?v=9', $live)->getStatusCode());

        $listed = self::json($this->request('GET', '/api/shows/top/versions', $live));
        self::assertCount(2, $listed['versions']);
        self::assertArrayHasKey('id', $listed['versions'][0]);
        self::assertSame('show:top', self::json($this->request('GET', '/api/shows', $live))['shows'][0]['key']);

        // the document names itself
        self::assertSame(422, $this->request('PUT', '/api/shows/top', $live, ['content' => self::show('other')])->getStatusCode());
    }

    /** #687: the History's reverts – a new draft, stamped anew; a stored version read by its id */
    public function testARevertIsANewStampedDraft(): void
    {
        $live = $this->session([Roles::LIVE], 'revert@example.test');
        $ids = [];
        $base = null;
        foreach ([[], [['id' => 'a']], [['id' => 'a'], ['id' => 'b']]] as $rows) {
            $doc = self::show('top');
            $doc['rows'] = $rows;
            $base = self::json($this->request('PUT', '/api/shows/top', $live, ['content' => $doc, 'base' => $base]))['version']['id'];
            $ids[] = $base;
        }
        self::assertSame([['id' => 'a']], self::json($this->request('GET', "/api/shows/top?draft=1&at=$ids[1]", $live))['content']['rows']);

        $reverted = self::show('top');
        $reverted['rows'] = [['id' => 'b']];
        $done = self::json($this->request('POST', '/api/shows/top/revert', $live, ['version' => $ids[1], 'content' => $reverted, 'base' => $ids[2]]));
        self::assertSame("revert #$ids[1]", $done['version']['message']);
        $now = self::json($this->request('GET', '/api/shows/top?draft=1', $live))['content'];
        self::assertSame([[['id' => 'b']], 4], [$now['rows'], $now['version']]);

        self::assertSame(409, $this->request('POST', '/api/shows/top/revert-to', $live, ['version' => $ids[0], 'base' => $ids[2]])->getStatusCode());
        $back = self::json($this->request('POST', '/api/shows/top/revert-to', $live, ['version' => $ids[0], 'base' => $done['version']['id']]));
        self::assertSame("back to #$ids[0]", $back['version']['message']);
        $now = self::json($this->request('GET', '/api/shows/top?draft=1', $live))['content'];
        self::assertSame([[], 5], [$now['rows'], $now['version']]);
        self::assertSame(403, $this->request('POST', '/api/shows/top/revert-to', $this->session([Roles::CREATOR], 'c@example.test'), ['version' => $ids[0], 'base' => $back['version']['id']])->getStatusCode());
    }

    public function testPublishingAsksTheCoreWithTheWholeTreeByValue(): void
    {
        $live = $this->session([Roles::LIVE], 'tree@example.test');
        $this->request('PUT', '/api/shows/foyer', $live, ['content' => self::show('foyer')]);
        $seat = ['id' => 'foyer', 'show' => ['id' => 'foyer', 'version' => 1], 'word' => 'follow'];
        $this->request('PUT', '/api/shows/top', $live, ['content' => self::show('top', [$seat])]);

        $this->core->answer = fn(array $request): array => ['a problem'];
        $r = $this->request('POST', '/api/shows/top/publish', $live, []);
        self::assertSame(422, $r->getStatusCode());
        self::assertSame(['a problem'], self::json($r)['problems']);
        $asked = $this->core->requests[0]['request'];
        self::assertSame('shows', $asked['kind']);
        self::assertSame('foyer', $asked['shows'][0]['id']);

        $this->core->answer = fn(array $request): array => [];
        self::assertSame(200, $this->request('POST', '/api/shows/top/publish', $live, [])->getStatusCode());
    }

    /** a show cell's exact master pin is retained with the draft and checked again on publish. */
    public function testAShowCellCanvasPinIsKeptAndCheckedOnPublish(): void
    {
        $live = $this->session([Roles::LIVE], 'canvas@example.test');
        $master = fn(int $version): array => ['canvas' => 1, 'id' => 'generator:shot-picture', 'name' => 'Shot picture', 'home' => 'library', 'version' => $version, 'spores' => [], 'threads' => []];
        $store = $this->get(CatalogStore::class);
        $placements = $this->get(PlacementVersions::class);
        $store->save('canvases', 'shot-picture', (object) $master(1), 'seed');
        $first = (string) ($placements->get('generator:shot-picture')['version'] ?? '');
        self::assertMatchesRegularExpression('/^[a-f0-9]{16}$/', $first);

        $show = fn(string $version): array => [
            'id' => 'top', 'outlets' => [['id' => 'left']], 'reads' => 4,
            'canvases' => ["generator:shot-picture@$version" => (string) json_encode(['id' => 'generator:shot-picture'])],
            'rows' => [[
                'id' => 'opening',
                'cells' => ['left' => ['mode' => 'play', 'piece' => 'generator:shot-picture', 'canvas' => [
                    'slot' => 'cell-opening-left', 'pin' => ['id' => 'shot-picture', 'version' => $version], 'source' => 'scene:nave',
                ]]],
            ]],
        ];
        $saved = $this->request('PUT', '/api/shows/top', $live, ['content' => $show($first)]);
        self::assertSame(200, $saved->getStatusCode(), (string) $saved->getBody());
        self::assertSame([$first], array_column($this->db->all("SELECT version FROM placement_versions WHERE entity_key = 'generator:shot-picture'"), 'version'), 'the draft keeps its exact master copy');

        $store->save('canvases', 'shot-picture', (object) $master(2), 'seed');
        $this->db->run("DELETE FROM catalog_history WHERE kind = 'canvases'");
        self::assertNotSame($first, (string) ($placements->get('generator:shot-picture')['version'] ?? ''), 'the catalog moved on');
        self::assertSame(1, $placements->get('generator:shot-picture', $first)['data']->version ?? null, 'the show stays on the exact copy it pinned');
        $published = $this->request('POST', '/api/shows/top/publish', $live, []);
        self::assertSame(200, $published->getStatusCode(), (string) $published->getBody());

        $gone = '00000000000000aa';
        $bad = $this->request('PUT', '/api/shows/top', $live, ['content' => $show($gone)]);
        self::assertSame(200, $bad->getStatusCode(), 'a draft may hold a pin its publish refuses');
        $refused = $this->request('POST', '/api/shows/top/publish', $live, []);
        self::assertSame([422, 'invalid_placement_pin'], [$refused->getStatusCode(), self::json($refused)['error'] ?? null]);
        self::assertSame(["/rows/0/cells/left/canvas/pin: generator:shot-picture@$gone (version is missing)"], self::json($refused)['problems'] ?? null);
    }

    public function testADeckReadsThePublishedShowsOnlyByToonWithoutTheLiveRole(): void
    {
        $live = $this->session([Roles::LIVE], 'published@example.test');
        $this->core->answer = fn(array $request): array => [];
        foreach (['demo-a' => 'sandbox', 'demo-draft' => 'sandbox', 'choir' => 'catpope', 'mixed' => 'catpope,sandbox'] as $id => $toon) {
            $this->request('PUT', "/api/shows/$id", $live, ['content' => ['toons' => explode(',', $toon)] + self::show($id)]);
        }
        $this->request('POST', '/api/shows/demo-a/publish', $live, []);
        $this->request('POST', '/api/shows/choir/publish', $live, []);
        $this->request('POST', '/api/shows/mixed/publish', $live, []);
        // a newer draft of a published show is not what a deck gets
        $changed = ['toons' => ['sandbox']] + self::show('demo-a');
        $changed['rows'] = [['id' => 'draft row']];
        $this->request('PUT', '/api/shows/demo-a', $live, ['content' => $changed]);

        $r = $this->request('GET', '/api/shows/published?toon=sandbox');
        self::assertSame(200, $r->getStatusCode(), (string) $r->getBody());
        $shows = self::json($r)['shows'];
        self::assertSame(['show:demo-a'], array_column($shows, 'key'), 'published only, the toon asked; a show of several toons only under its home');
        self::assertSame([], $shows[0]['content']['rows'], 'the published version, not the newer draft');
        self::assertSame(['key', 'content'], array_keys($shows[0]), 'who saved it stays in the history');
        self::assertSame(['show:choir', 'show:mixed'], array_column(self::json($this->request('GET', '/api/shows/published?toon=catpope'))['shows'], 'key'));
        self::assertSame(['show:demo-a', 'show:choir', 'show:mixed'], array_column(self::json($this->request('GET', '/api/shows/published'))['shows'], 'key'));
        self::assertSame(401, $this->request('GET', '/api/shows/demo-a')->getStatusCode(), 'the other routes still need the role');
    }

    public function testASessionIsACodeAndTheRelaysTokens(): void
    {
        $live = $this->session([Roles::LIVE], 'session@example.test');
        self::assertSame(403, $this->request('POST', '/api/live/sessions', $this->session([Roles::CREATOR], 'c2@example.test'), [])->getStatusCode());

        $r = $this->request('POST', '/api/live/sessions', $live, ['show' => 'top']);
        self::assertSame(200, $r->getStatusCode(), (string) $r->getBody());
        $open = self::json($r);
        self::assertMatchesRegularExpression('/^[A-Z2-9]{6}$/', $open['code']);
        self::assertSame('dev', $open['token'], 'no secret: the relay in dev mode takes any token');

        $signed = self::json($this->request('POST', '/api/live/sessions', $live, ['show' => 'top'], ['LIVE_TOKEN_SECRET' => 's3cret']));
        self::assertFalse($signed['dev']);
        [$payload] = explode('.', $signed['tokens']['seat']);
        $claims = json_decode((string) base64_decode(strtr($payload, '-_', '+/')), true);
        self::assertSame('seat', $claims['role']);
        self::assertSame($signed['code'], $claims['session']);
    }

    public function testTheTokenIsWhatTheRelayExpects(): void
    {
        // the same vector as deck/relay/src/token.rs `signs_like_the_api`
        self::assertSame(
            'eyJzZXNzaW9uIjoiQTdLMiIsInJvbGUiOiJjb25kdWN0b3IiLCJleHAiOjIwMDAsInNob3ciOiJ0b3AifQ.VKZMHFY4kDbr-uvH_Wiu-Pw07Cpc9UdvLkp6oc8B-6Y',
            LiveSessions::sign('shared-with-the-api', ['session' => 'A7K2', 'role' => 'conductor', 'exp' => 2000, 'show' => 'top'])
        );
    }
}
