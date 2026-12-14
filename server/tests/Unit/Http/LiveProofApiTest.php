<?php
declare(strict_types=1);

namespace Scutoons\Tests\Http;

use ParagonIE_Sodium_Compat;
use PHPUnit\Framework\Attributes\DataProvider;
use Psr\Http\Message\ResponseInterface;
use Scutoons\Domain\Access\ToonGrants;
use Scutoons\Domain\Auth\ApiTokens;
use Scutoons\Domain\Auth\Sessions;
use Scutoons\Domain\Content\EntityKey;
use Scutoons\Domain\Content\EntityStore;
use Scutoons\Domain\Decks\Decks;
use Scutoons\Domain\Live\LiveSessions;
use Scutoons\Domain\Roles\Roles;
use Scutoons\Infrastructure\Clock\Clock;
use Scutoons\Infrastructure\Config\Settings;
use Scutoons\Infrastructure\Database\MigrationRunner;
use Scutoons\Kernel;
use Scutoons\Tests\TestCase;
use Slim\Psr7\Factory\ServerRequestFactory;

/**
 * A client's proof for a live session (#478, LiveProofController): a member's account roles among member, creator, admin,
 * live; an approved deck's own token `approved` and its member's roles (#481); nothing about who it is. The shared vector with the relay:
 * deck/protocol/fixtures/live-proof.json.
 */
final class LiveProofApiTest extends TestCase
{
    protected function settings(): array
    {
        return ['LIVE_TOKEN_SECRET' => 'proof-test-secret'] + parent::settings();
    }

    public function testAMemberGetsItsAccountFactsAndNothingElse(): void
    {
        [$member] = $this->session([Roles::CREATOR, Roles::LIVE, Roles::DEVELOPER], 'anna@scutoons.test');
        $r = $this->request('GET', '/api/live/proof?session=A7K2', $member);
        self::assertSame(200, $r->getStatusCode(), (string) $r->getBody());
        self::assertSame('no-store', $r->getHeaderLine('Cache-Control'));
        $body = self::json($r);
        self::assertSame(LiveSessions::PROOF_SECONDS, $body['expires_in']);
        self::assertFalse($body['dev']);
        $claims = self::claims($body['proof'], 'proof-test-secret');
        // the facts only: no account id, no name, no mail; developer is no fact
        self::assertSame(['session' => 'A7K2', 'facts' => ['account' => ['member', 'creator', 'live'], 'approved' => false], 'exp' => $this->clock->time() + 3600], $claims);
        self::assertStringNotContainsString('anna', (string) $r->getBody());
    }

    public function testAnApprovedDeckIsApprovedAndCarriesItsMembersAccountFacts(): void
    {
        // #481: a paired deck is tied to an account – its proof says that account's roles (whether its person may reject a
        // flash is one), and still nothing about who it is
        [$member] = $this->session([Roles::LIVE, Roles::DEVELOPER], 'owner@scutoons.test');
        $r = $this->request('GET', '/api/live/proof?session=CATH', $this->deck($member));
        self::assertSame(200, $r->getStatusCode(), (string) $r->getBody());
        self::assertSame(['account' => ['member', 'live'], 'approved' => true], self::claims(self::json($r)['proof'], 'proof-test-secret')['facts']);
        self::assertStringNotContainsString('owner', (string) $r->getBody());
        // a deck of a member without `live`: approved, and a member
        [$plain] = $this->session([], 'guest@scutoons.test');
        $r = $this->request('GET', '/api/live/proof?session=CATH', $this->deck($plain));
        self::assertSame(['account' => ['member'], 'approved' => true], self::claims(self::json($r)['proof'], 'proof-test-secret')['facts']);
    }

    public function testRefusals(): void
    {
        self::assertSame(401, $this->request('GET', '/api/live/proof?session=A7K2')->getStatusCode(), 'nobody: a guest needs no proof');
        [$member, $user] = $this->session([], 'reader@scutoons.test');
        self::assertSame(400, $this->request('GET', '/api/live/proof', $member)->getStatusCode());
        self::assertSame(400, $this->request('GET', '/api/live/proof?session=' . rawurlencode('A7/../x'), $member)->getStatusCode());
        $this->get(Roles::class)->grant((string) $user['id'], Roles::CREATOR);
        $ai = $this->get(ApiTokens::class)->create($user, 'claude')['token'];
        $r = $this->request('GET', '/api/live/proof?session=A7K2', ['Authorization' => "Bearer $ai"]);
        self::assertSame(403, $r->getStatusCode(), (string) $r->getBody());
        self::assertSame('not_for_ai', self::json($r)['error']);
    }

    public function testWithoutASecretTheFactsAreSignedWithTheEmptyKey(): void
    {
        [$member] = $this->session([], 'dev@scutoons.test');
        $body = self::json($this->request('GET', '/api/live/proof?session=A7K2', $member, ['LIVE_TOKEN_SECRET' => '']));
        self::assertTrue($body['dev']);
        self::assertSame(['member'], self::claims($body['proof'], '')['facts']['account']);
    }

    public function testTheProofIsWhatTheRelayExpects(): void
    {
        // the same file as deck/relay/src/token.rs `the_shared_vector`
        $v = json_decode((string) file_get_contents(self::root() . '/../deck/protocol/fixtures/live-proof.json'), true);
        self::assertIsArray($v);
        self::assertSame($v['proof'], LiveSessions::sign($v['secret'], $v['claims']));
        self::assertSame($v['facts'], self::claims($v['proof'], $v['secret'])['facts']);
    }

    /** #1264: the MCP proposes an account's toon grants; the stored proposal keeps the change for the admin's Apply */
    public function testAToonGrantsProposalIsStoredForTheAdminsApply(): void
    {
        [$admin] = $this->session([Roles::ADMIN], 'admin@scutoons.test');
        [, $creatorUser] = $this->session([Roles::CREATOR], 'creator@scutoons.test');
        $change = ['type' => 'toon_grants', 'user' => (string) $creatorUser['id'], 'email' => 'creator@scutoons.test', 'base' => [],
            'grants' => [['toon' => 'catpope', 'access' => 'use']]];
        $r = $this->request('POST', '/api/admin/proposals', $admin, body: ['title' => 'Cat Pope for a creator', 'changes' => [$change], 'source' => 'agent']);
        self::assertSame(201, $r->getStatusCode(), (string) $r->getBody());
        $id = (string) self::json($r)['proposal']['id'];
        self::assertSame([$change], self::json($this->request('GET', "/api/admin/proposals/$id", $admin))['proposal']['changes']);
        $r = $this->request('POST', '/api/admin/proposals', $admin, body: ['title' => 'x', 'changes' => [['type' => 'roles']]]);
        self::assertSame(400, $r->getStatusCode(), 'still only the known kinds');
    }

    public function testDraftReadsAndLiveProofUseTheSameToonGrants(): void
    {
        $store = $this->get(EntityStore::class);
        foreach (['lane-first', 'lane-second', 'lane-third'] as $toon) {
            $store->insert(EntityKey::parse("toon:$toon"), '{}', null, 'draft', null);
            $version = $store->insert(EntityKey::parse("chapter:$toon:1"), '{"title":"Synthetic draft"}', null, 'draft', null);
        }
        [$admin] = $this->session([Roles::ADMIN], 'admin@scutoons.test');
        [$creator, $creatorUser] = $this->session([Roles::CREATOR], 'creator@scutoons.test');
        [$member, $memberUser] = $this->session([Roles::LIVE], 'member@scutoons.test');
        $creatorId = (string) $creatorUser['id'];
        $memberId = (string) $memberUser['id'];
        $grants = [
            ['toon' => 'lane-first', 'access' => 'owner'],
            ['toon' => 'lane-second', 'access' => 'use'],
        ];
        foreach ([$creatorId, $memberId] as $id) {
            $r = $this->request('PUT', "/api/admin/users/$id/toon-grants", $admin, body: ['grants' => $grants]);
            self::assertSame(200, $r->getStatusCode(), (string) $r->getBody());
            self::assertSame($grants, self::json($r)['grants']);
        }
        $scope = self::json($this->request('GET', '/api/me/clearances', $creator))['toon_scope'];
        self::assertSame(['all' => false, 'toons' => ['lane-first', 'lane-second']], $scope);
        $grantPath = "/api/admin/users/$creatorId/toon-grants";
        self::assertSame(403, $this->request('PUT', $grantPath, $creator, body: ['grants' => []])->getStatusCode());
        self::assertSame(400, $this->request('PUT', $grantPath, $admin, body: ['grants' => (object) []])->getStatusCode());
        self::assertSame(422, $this->request('PUT', $grantPath, $admin, body: ['grants' => [['toon' => 'absent', 'access' => 'use']]])->getStatusCode());
        self::assertSame($grants, self::json($this->request('GET', $grantPath, $admin))['grants']);

        $draft = fn(string $toon): string => "/api/entities/chapter:$toon:1?draft=1";
        self::assertSame(401, $this->request('GET', $draft('lane-first'))->getStatusCode());
        self::assertSame(200, $this->request('GET', $draft('lane-third'), $admin)->getStatusCode());
        $deck = $this->deck($creator);
        foreach ([$creator, $deck] as $auth) {
            self::assertSame(200, $this->request('GET', $draft('lane-second'), $auth)->getStatusCode());
            self::assertSame(403, $this->request('GET', $draft('lane-third'), $auth)->getStatusCode());
        }
        self::assertSame(200, $this->request('GET', $draft('lane-first'), $member)->getStatusCode());
        self::assertSame(403, $this->request('GET', $draft('lane-second'), $member)->getStatusCode());
        foreach (["?version=$version", '?only=version', '/versions'] as $suffix) {
            self::assertSame(403, $this->request('GET', '/api/entities/chapter:lane-third:1' . $suffix, $creator)->getStatusCode());
        }
        foreach (['?kinds=chapter', '?toon=lane-third'] as $query) {
            $r = $this->request('GET', '/api/entities' . $query, $creator);
            self::assertSame(200, $r->getStatusCode());
            self::assertNotContains('chapter:lane-third:1', array_column(self::json($r)['entities'], 'key'));
        }

        $scope = $this->get(ToonGrants::class)->scope($creatorId);
        self::assertTrue($scope->allows(['lane-first', 'lane-second']));
        self::assertFalse($scope->allows(['lane-first', 'lane-third']));
        $facts = function (array $auth): array {
            $r = $this->request('GET', '/api/live/proof?session=A7K2', $auth);
            self::assertSame(200, $r->getStatusCode());
            return self::claims(self::json($r)['proof'], 'proof-test-secret')['facts'];
        };
        self::assertSame(['all' => true, 'toons' => []], $facts($admin)['draft_toons']);
        self::assertSame(['all' => false, 'toons' => ['lane-first', 'lane-second']], $facts($creator)['draft_toons']);
        self::assertSame($facts($creator)['draft_toons'], $facts($deck)['draft_toons']);
        self::assertSame(['all' => false, 'toons' => ['lane-first']], $facts($member)['draft_toons']);

        self::assertSame(200, $this->request('PUT', $grantPath, $admin, body: ['grants' => []])->getStatusCode());
        self::assertSame(403, $this->request('GET', $draft('lane-second'), $deck)->getStatusCode());
        self::assertArrayNotHasKey('draft_toons', $facts($creator));
    }

    /** @return array<string, array{list<string>, ?string, ?string}> */
    public static function canvasGrantRoles(): array
    {
        return [
            'admin needs no list' => [[Roles::ADMIN], null, null],
            'creator needs both listed' => [[Roles::CREATOR], 'use', 'use'],
            'member needs ownership of both' => [[], 'use', 'owner'],
        ];
    }

    /** @param list<string> $roles */
    #[DataProvider('canvasGrantRoles')]
    public function testShowCanvasSaveChecksBothToons(array $roles, ?string $deniedAccess, ?string $allowedAccess): void
    {
        $store = $this->get(EntityStore::class);
        foreach (['lane-home', 'lane-source'] as $toon) {
            $store->insert(EntityKey::parse("toon:$toon"), '{}', null, 'draft', null);
        }
        [$auth, $user] = $this->session(array_values([Roles::LIVE, ...$roles]), 'canvas@scutoons.test');
        $grants = $this->get(ToonGrants::class);
        $userId = (string) $user['id'];
        $grant = static fn(string $toon, string $access): object => (object) ['toon' => $toon, 'access' => $access];
        $path = '/api/shows/canvas-grants';
        $baseline = $store->insert(EntityKey::parse('show:canvas-grants'), '{"id":"canvas-grants","toons":["lane-home"],"rows":[]}', null, 'draft', null);
        $canvas = ['spores' => [['kind' => 'event:library', 'address' => 'library:lane-source/scene:nave']]];
        $show = ['id' => 'canvas-grants', 'toons' => ['lane-home'], 'rows' => [['id' => 'row', 'weave' => $canvas]]];
        $save = fn(array $content): ResponseInterface => $this->request('PUT', $path, $auth, body: ['content' => $content]);
        $assertRefused = function (array $content) use ($save, $store, $baseline): void {
            $r = $save($content);
            self::assertSame(403, $r->getStatusCode(), (string) $r->getBody());
            self::assertStringContainsString('This needs access to every toon involved.', (string) $r->getBody());
            self::assertSame($baseline, (int) ($store->latest('show:canvas-grants')['id'] ?? 0));
        };
        if ($allowedAccess !== null) {
            $grants->replace($userId, [$grant('lane-source', $allowedAccess)]);
            $assertRefused($show);
            $assertRefused(array_replace($show, ['toons' => ['lane-source']]));
            $grants->replace($userId, [$grant('lane-home', $allowedAccess)]);
            // A cell slot's canvas is encoded as JSON text in the same show.
            $assertRefused(array_replace($show, ['rows' => [], 'canvases' => ['generator:cell' => json_encode($canvas)]]));
            if ($deniedAccess !== $allowedAccess) {
                $grants->replace($userId, [$grant('lane-home', $allowedAccess), $grant('lane-source', (string) $deniedAccess)]);
                $assertRefused($show);
            }
            $grants->replace($userId, [$grant('lane-home', $allowedAccess), $grant('lane-source', $allowedAccess)]);
        }
        $r = $save($show);
        self::assertSame(200, $r->getStatusCode(), (string) $r->getBody());
        $saved = self::json($this->request('GET', "$path?draft=1", $auth))['content'];
        self::assertSame($canvas, $saved['rows'][0]['weave']);
    }

    public function testShowWithoutAHomeStillRequiresItsSingleSourceToon(): void
    {
        $store = $this->get(EntityStore::class);
        $store->insert(EntityKey::parse('toon:lane-source'), '{}', null, 'draft', null);
        [$auth, $user] = $this->session([Roles::LIVE], 'one-source@scutoons.test');
        $show = ['id' => 'single-toon', 'toons' => ['lane-source'], 'rows' => [[
            'id' => 'row', 'weave' => ['spores' => [['kind' => 'event:library', 'address' => 'library:lane-source/scene:nave']]],
        ]]];
        $save = fn(array $content) => $this->request('PUT', '/api/shows/single-toon', $auth, body: ['content' => $content]);
        $r = $save($show);
        self::assertSame(403, $r->getStatusCode(), (string) $r->getBody());
        self::assertNull($store->latest('show:single-toon'));
        $this->get(ToonGrants::class)->replace((string) $user['id'], [(object) ['toon' => 'lane-source', 'access' => 'owner']]);
        unset($show['toons']);
        $r = $save($show);
        self::assertSame(200, $r->getStatusCode(), (string) $r->getBody());
    }

    public function testNewShowCanvasSaveRequiresTheIncomingHomeToon(): void
    {
        $store = $this->get(EntityStore::class);
        foreach (['lane-home', 'lane-source'] as $toon) {
            $store->insert(EntityKey::parse("toon:$toon"), '{}', null, 'draft', null);
        }
        [$auth, $user] = $this->session([Roles::LIVE], 'new-show-canvas@scutoons.test');
        $this->get(ToonGrants::class)->replace((string) $user['id'], [(object) ['toon' => 'lane-source', 'access' => 'owner']]);
        $show = ['id' => 'new-canvas-show', 'toons' => ['lane-home'], 'rows' => [[
            'id' => 'row', 'weave' => ['spores' => [['kind' => 'event:library', 'address' => 'library:lane-source/scene:nave']]],
        ]]];

        $r = $this->request('PUT', '/api/shows/new-canvas-show', $auth, body: ['content' => $show]);
        self::assertSame(403, $r->getStatusCode(), (string) $r->getBody());
        self::assertStringContainsString('This needs access to every toon involved.', (string) $r->getBody());
        self::assertNull($store->latest('show:new-canvas-show'));
    }

    public function testChapterSaveAndRestoreRequireTheSameToonAsItsLibrarySource(): void
    {
        $store = $this->get(EntityStore::class);
        $store->insert(EntityKey::parse('toon:lane-source'), '{}', null, 'draft', null);
        [$auth, $user] = $this->session([Roles::CREATOR], 'chapter-source@scutoons.test');
        $key = EntityKey::parse('chapter:lane-source:1');
        $path = "/api/entities/$key";
        $canvas = ['spores' => [['kind' => 'event:library', 'address' => 'library:lane-source/scene:nave']]];
        $chapter = ['author' => 'Author', 'description' => (object) [], 'number' => 1, 'release' => (object) [],
            'scenes' => [], 'thumbnail' => '', 'title' => ['en' => 'Chapter'], 'canvases' => ['generator:cell' => json_encode($canvas)]];
        $old = $store->insert($key, json_encode($chapter, JSON_THROW_ON_ERROR), null, 'draft', null);
        $latest = $store->insert($key, json_encode(array_diff_key($chapter, ['canvases' => true]), JSON_THROW_ON_ERROR), null, 'draft', null);
        $save = fn() => $this->request('PUT', $path, $auth, body: ['content' => $chapter]);
        $restore = fn() => $this->request('POST', "$path/restore", $auth, body: ['id' => $old]);
        foreach ([$save(), $restore()] as $r) {
            self::assertSame(403, $r->getStatusCode(), (string) $r->getBody());
            self::assertStringContainsString('This needs access to every toon involved.', (string) $r->getBody());
        }
        self::assertSame($latest, (int) ($store->latest((string) $key)['id'] ?? 0));
        $this->get(ToonGrants::class)->replace((string) $user['id'], [(object) ['toon' => 'lane-source', 'access' => 'use']]);
        foreach ([$restore(), $save()] as $r) {
            self::assertSame(200, $r->getStatusCode(), (string) $r->getBody());
        }
    }

    /** @return list<array{string}> */
    public static function characterRigStatuses(): array
    {
        return [['published'], ['draft']];
    }

    #[DataProvider('characterRigStatuses')]
    public function testRigCanvasSaveUsesTheSubjectsStoredToon(string $status): void
    {
        $store = $this->get(EntityStore::class);
        foreach (['lane-home', 'lane-source'] as $toon) {
            $store->insert(EntityKey::parse("toon:$toon"), '{}', null, 'published', null);
        }
        $store->insert(EntityKey::parse('character:lane-actor'), '{"id":"lane-actor","own_toon":"lane-home"}', null, $status, null);
        [$auth, $user] = $this->session([Roles::CREATOR], 'rig@scutoons.test');
        $grants = $this->get(ToonGrants::class);
        $source = (object) ['toon' => 'lane-source', 'access' => 'use'];
        $home = (object) ['toon' => 'lane-home', 'access' => 'use'];
        $grants->replace((string) $user['id'], [$source]);
        $path = '/api/entities/rig:character.lane-actor';
        $canvas = ['spores' => [[
            'id' => 'nave', 'kind' => 'event:library', 'address' => 'library:lane-source/scene:nave',
            'driver' => 'server', 'family' => 'event', 'label' => 'Nave', 'ports' => [],
        ]]];
        $rig = ['subject' => 'character.lane-actor', 'track' => [], 'spore_canvas' => (object) ['' => $canvas]];
        $save = fn(): ResponseInterface => $this->request('PUT', $path, $auth, body: ['content' => $rig]);
        $r = $save();
        self::assertSame(403, $r->getStatusCode(), (string) $r->getBody());
        self::assertStringContainsString('This needs access to every toon involved.', (string) $r->getBody());
        $grants->replace((string) $user['id'], [$source, $home]);
        $r = $save();
        self::assertSame(200, $r->getStatusCode(), (string) $r->getBody());
        $draft = $this->request('GET', "$path?draft=1", $auth);
        self::assertSame(200, $draft->getStatusCode(), (string) $draft->getBody());
        self::assertSame($canvas, self::json($draft)['spore_canvas']['']);
    }

    public function testToonGrantMigrationPlansAndReplays(): void
    {
        $file = '2026-12-13-toon-grants.mysql.sql';
        $runner = new MigrationRunner($this->db, self::root() . '/migrations');
        $this->db->exec('DROP TABLE user_toon_grants');
        $this->db->run('DELETE FROM schema_migrations WHERE name = ?', [$file]);
        $plans = $runner->plan();
        self::assertCount(1, $plans);
        self::assertSame([$file, 'ddl', false, null], [$plans[0]['name'], $plans[0]['kind'], $plans[0]['dry_run'], $plans[0]['error']]);
        self::assertCount(1, $plans[0]['statements']);
        [$creator] = $this->session([Roles::CREATOR], 'creator@scutoons.test');
        self::assertSame(403, $this->request('GET', '/api/entities/chapter:lane-first:1?draft=1', $creator)->getStatusCode());

        $log = static fn(string $line) => null;
        $runner->applyFile($file, $log);
        $user = $this->user('owner@scutoons.test');
        $this->db->run("INSERT INTO user_toon_grants (user_id, toon_id, access) VALUES (?, 'lane-first', 'owner')", [$user['id']]);
        self::assertSame(1, $runner->applyFile($file, $log)['statements']);
        self::assertSame('owner', $this->db->value('SELECT access FROM user_toon_grants WHERE user_id = ?', [$user['id']]));
        $this->db->run('DELETE FROM users WHERE id = ?', [$user['id']]);
        self::assertNull($this->db->value('SELECT access FROM user_toon_grants WHERE user_id = ?', [$user['id']]));
    }

    /**
     * The claims of a signed proof, its signature checked
     * @return array<string, mixed>
     */
    private static function claims(string $proof, string $secret): array
    {
        [$payload, $sig] = explode('.', $proof);
        self::assertSame(rtrim(strtr(base64_encode(hash_hmac('sha256', $payload, $secret, true)), '+/', '-_'), '='), $sig);
        return (array) json_decode((string) base64_decode(strtr($payload, '-_', '+/')), true);
    }

    /**
     * @param array<string, string> $headers
     * @param array<string, string> $settings
     * @param array<string, mixed>|null $body
     */
    private function request(string $method, string $uri, array $headers = [], array $settings = [], ?array $body = null): ResponseInterface
    {
        $request = (new ServerRequestFactory())->createServerRequest($method, "http://localhost$uri", ['REMOTE_ADDR' => '127.0.0.1']);
        foreach ($headers as $name => $value) $request = $request->withHeader($name, $value);
        if ($body !== null) {
            $request = $request->withHeader('Content-Type', 'application/json');
            $request->getBody()->write((string) json_encode($body));
            $request->getBody()->rewind();
        }
        $container = Kernel::container(Settings::fixed(self::root(), $settings + $this->settings()));
        $container->set(Clock::class, $this->clock);
        return Kernel::app($container)->handle($request);
    }

    /**
     * POST with a JSON body (the deck's handshake)
     * @param array<string, string> $headers
     * @param array<string, mixed> $body
     */
    private function post(string $uri, array $headers, array $body): ResponseInterface
    {
        $request = (new ServerRequestFactory())->createServerRequest('POST', "http://localhost$uri", ['REMOTE_ADDR' => '127.0.0.1']);
        foreach ($headers as $name => $value) $request = $request->withHeader($name, $value);
        $request->getBody()->write((string) json_encode($body));
        $request->getBody()->rewind();
        $container = Kernel::container(Settings::fixed(self::root(), $this->settings()));
        $container->set(Clock::class, $this->clock);
        return Kernel::app($container)->handle($request->withHeader('Content-Type', 'application/json'));
    }

    /** @return array<string, mixed> */
    private static function json(ResponseInterface $response): array
    {
        return (array) json_decode((string) $response->getBody(), true);
    }

    /**
     * A signed-in account with `member` and these roles → its bearer header and its row
     * @param list<string> $roles
     * @return array{0: array<string, string>, 1: array<string, mixed>}
     */
    private function session(array $roles, string $email): array
    {
        $user = $this->user($email);
        foreach ([Roles::MEMBER, ...$roles] as $role) $this->get(Roles::class)->grant((string) $user['id'], $role);
        return [['Authorization' => 'Bearer ' . $this->get(Sessions::class)->create((string) $user['id'])], $user];
    }

    /**
     * A deck paired by $member (deck-link's handshake, as DeckMediaApiTest) → its bearer header
     * @param array<string, string> $member
     * @return array<string, string>
     */
    private function deck(array $member): array
    {
        $pair = ParagonIE_Sodium_Compat::crypto_sign_keypair();
        $public = bin2hex(ParagonIE_Sodium_Compat::crypto_sign_publickey($pair));
        $code = (string) self::json($this->post('/api/decks/request', [], ['public_key' => $public, 'hostname' => 'deck']))['deck']['code'];
        self::assertSame(200, $this->post('/api/me/decks/approve', $member, ['code' => $code])->getStatusCode());
        $challenge = (string) self::json($this->post('/api/decks/challenge', [], ['public_key' => $public]))['deck']['challenge'];
        $signature = bin2hex(ParagonIE_Sodium_Compat::crypto_sign_detached(Decks::SIGNED_PREFIX . $challenge . ':' . $public, ParagonIE_Sodium_Compat::crypto_sign_secretkey($pair)));
        $t = $this->post('/api/decks/token', [], ['public_key' => $public, 'challenge' => $challenge, 'signature' => $signature]);
        self::assertSame(200, $t->getStatusCode(), (string) $t->getBody());
        return ['Authorization' => 'Bearer ' . self::json($t)['token']];
    }
}
