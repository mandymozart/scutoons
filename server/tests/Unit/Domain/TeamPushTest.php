<?php
declare(strict_types=1);

namespace Scutoons\Tests\Domain;

use Psr\Http\Message\ResponseInterface;
use Scutoons\Domain\Admin\Proposals;
use Scutoons\Domain\Auth\Sessions;
use Scutoons\Domain\Push\PushSender;
use Scutoons\Domain\Push\PushSubscriptions;
use Scutoons\Domain\Push\TeamPush;
use Scutoons\Domain\Push\WebPushCrypto;
use Scutoons\Domain\Roles\Roles;
use Scutoons\Infrastructure\AssetStorage\HttpClient;
use Scutoons\Kernel;
use Scutoons\Tests\TestCase;
use Slim\Psr7\Factory\ServerRequestFactory;

/**
 * Team push (agents/research/PWA-APPS.md §5, owner 2026-10-18): each kind to its own tool's browsers, never to the
 * person who made the change, once per thing, the person's own switch, the admin's test.
 */
final class TeamPushTest extends TestCase
{
    private const UA_KEY = 'BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4';
    private const AUTH = 'BTBZMqHH6r4Tts7J_aSIgg';

    /** @var array{public: string, private: string} */
    private static array $keys;
    /** @var object{sent: list<array{url: string, body: string}>} */
    private object $push;
    /** how many sends `received()` has handed out already */
    private int $seen = 0;

    protected function settings(): array
    {
        self::$keys ??= WebPushCrypto::generateKeys();
        return ['VAPID_PUBLIC_KEY' => self::$keys['public'], 'VAPID_PRIVATE_KEY' => self::$keys['private']] + parent::settings();
    }

    protected function setUp(): void
    {
        parent::setUp();
        $this->push = new class implements HttpClient {
            /** @var list<array{url: string, body: string}> */
            public array $sent = [];

            public function send(string $method, string $url, array $headers = [], ?string $body = null, ?string $bodyFile = null, ?string $sinkFile = null): array
            {
                $this->sent[] = ['url' => $url, 'body' => (string) $body];
                return ['status' => 201, 'body' => '', 'headers' => []];
            }
        };
        $this->get(PushSender::class)->useHttp($this->push);
    }

    /**
     * a user with roles and (optionally) a browser in an app – the endpoint names the person
     * @param list<string> $roles
     */
    private function person(string $name, array $roles = [], ?string $app = null): string
    {
        $id = (string) $this->user("$name@example.com")['id'];
        foreach ($roles as $role) $this->get(Roles::class)->grant($id, $role);
        if ($app !== null) $this->browser($id, $app, $name);
        return $id;
    }

    private function browser(string $userId, string $app, string $name): void
    {
        $endpoint = "https://fcm.googleapis.com/fcm/send/$name-$app";
        $this->db->run('INSERT INTO push_subscriptions (id, endpoint, p256dh, auth, user_id, locale, app, failures, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, 0, ?, ?)',
            [hash('sha256', $endpoint), $endpoint, self::UA_KEY, self::AUTH, $userId, 'de', $app, $this->clock->utc(), $this->clock->utc()]);
    }

    /** @return list<string> who got something since the last call (the endpoint's name part) */
    private function received(): array
    {
        $new = array_slice($this->push->sent, $this->seen);
        $this->seen = count($this->push->sent);
        $names = array_map(static fn(array $s): string => (string) preg_replace('~^.*/send/~', '', $s['url']), $new);
        sort($names);
        return $names;
    }

    // ── preferences ──────────────────────────────────────────────────────────────────────────────────────

    public function testTheKindsFollowTheRoles(): void
    {
        $team = $this->get(TeamPush::class);
        $creator = ['id' => $this->person('cora', [Roles::CREATOR])];
        $admin = ['id' => $this->person('ada', [Roles::ADMIN])];
        $liaison = ['id' => $this->person('lia', ['liaison'])];
        self::assertSame([], $team->kindsFor($creator, 'creator'));
        self::assertSame([], $team->kindsFor($creator, 'admin'));
        self::assertSame(['admin.proposals'], $team->kindsFor($admin, 'admin'));
        self::assertSame([], $team->kindsFor($admin, 'creator'), 'the creator has no team push');
        self::assertSame(['embassy.due', 'embassy.mail'], $team->kindsFor($liaison, 'embassy'));

        $prefs = $team->prefs($liaison, 'embassy');
        self::assertSame(self::$keys['public'], $prefs['key']);
        self::assertSame([['kind' => 'embassy.due', 'on' => true, 'push' => true], ['kind' => 'embassy.mail', 'on' => true, 'push' => false]], $prefs['kinds']);
        $team->setPref($liaison, 'embassy.mail', false);
        self::assertFalse($team->on((string) $liaison['id'], 'embassy.mail'));
        self::assertTrue($team->on((string) $liaison['id'], 'embassy.due'));
        $this->expectExceptionMessage('Not for this account.');
        $team->setPref($creator, 'admin.proposals', false);
    }

    // ── the kinds ────────────────────────────────────────────────────────────────────────────────────────

    public function testANewProposalGoesToTheOtherAdminsInTheAdminAppOnce(): void
    {
        $author = $this->person('ada', [Roles::ADMIN], 'admin');
        $this->person('bob', [Roles::ADMIN], 'admin');
        $this->person('cleo', [Roles::ADMIN], 'embassy'); // an admin without a browser in the admin app
        $this->person('cora', [Roles::CREATOR], 'admin'); // not an admin
        $off = $this->person('dan', [Roles::ADMIN], 'admin');
        $this->get(TeamPush::class)->setPref(['id' => $off], 'admin.proposals', false);

        $proposal = $this->get(Proposals::class)->create(['title' => 'Neue Edition', 'changes' => [['type' => 'catalog']]], ['id' => $author, 'email' => 'ada@example.com']);
        self::assertSame(['bob-admin'], $this->received(), 'never the author, only the admin app, not when switched off');
        $this->get(TeamPush::class)->proposalCreated($proposal, ['id' => $author]);
        self::assertSame([], $this->received(), 'once per proposal');
        self::assertSame('admin.proposals', $this->db->value('SELECT kind FROM push_sends ORDER BY id DESC LIMIT 1'));
    }

    public function testTheEmbassyReminderOncePerDay(): void
    {
        $lia = $this->person('lia', ['liaison'], 'embassy');
        $team = $this->get(TeamPush::class);
        self::assertTrue($team->embassyDue($lia, 3, true, '2026-10-18'));
        self::assertFalse($team->embassyDue($lia, 3, true, '2026-10-18'));
        self::assertTrue($team->embassyDue($lia, 1, true, '2026-10-19'));
        self::assertFalse($team->embassyDue($lia, 0, true, '2026-10-20'), 'nothing due: nothing');
        self::assertSame(['lia-embassy', 'lia-embassy'], $this->received());
        $payload = $this->db->value('SELECT COUNT(*) FROM push_notified WHERE user_id = ? AND kind = ?', [$lia, 'embassy.due']);
        self::assertSame(2, (int) $payload);
    }

    public function testTheReadersNewChapterNeverReachesATool(): void
    {
        $ada = $this->person('ada', [Roles::ADMIN], 'admin');
        $this->browser($ada, 'viewer', 'ada');
        $recipients = $this->get(PushSubscriptions::class)->recipients(null);
        self::assertSame(['https://fcm.googleapis.com/fcm/send/ada-viewer'], array_map(static fn(array $r) => $r['endpoint'], $recipients));
    }

    // ── HTTP ────────────────────────────────────────────────────────────────────────────────────────────

    /** @param array<string, mixed>|null $body */
    private function request(string $method, string $uri, ?array $body = null, ?string $token = null): ResponseInterface
    {
        $request = (new ServerRequestFactory())->createServerRequest($method, "http://localhost$uri", ['REMOTE_ADDR' => '127.0.0.1']);
        if ($token !== null) $request = $request->withHeader('Authorization', "Bearer $token");
        if ($body !== null) {
            $request = $request->withHeader('Content-Type', 'application/json');
            $request->getBody()->write((string) json_encode($body));
            $request->getBody()->rewind();
        }
        return Kernel::app($this->container)->handle($request);
    }

    /** @return array<string, mixed> */
    private static function json(ResponseInterface $response): array
    {
        return (array) json_decode((string) $response->getBody(), true);
    }

    public function testThePrefsAndTheAdminsTest(): void
    {
        $ada = $this->person('ada', [Roles::ADMIN]);
        $token = $this->get(Sessions::class)->create($ada);

        self::assertSame(401, $this->request('GET', '/api/push/prefs?app=admin')->getStatusCode());
        self::assertSame(400, $this->request('GET', '/api/push/prefs?app=shop', null, $token)->getStatusCode());
        self::assertSame(400, $this->request('GET', '/api/push/prefs?app=creator', null, $token)->getStatusCode(), 'the creator has no notification preferences');
        $prefs = self::json($this->request('GET', '/api/push/prefs?app=admin', null, $token));
        self::assertSame([['kind' => 'admin.proposals', 'on' => true, 'push' => true]], $prefs['kinds']);
        $set = self::json($this->request('PUT', '/api/push/prefs', ['kind' => 'admin.proposals', 'on' => false], $token));
        self::assertFalse($set['kinds'][0]['on']);

        // subscribing in a tool remembers the app
        $sub = $this->request('POST', '/api/push/subscribe', ['subscription' => ['endpoint' => 'https://fcm.googleapis.com/fcm/send/ada-x', 'keys' => ['p256dh' => self::UA_KEY, 'auth' => self::AUTH]], 'locale' => 'en', 'app' => 'admin'], $token);
        self::assertSame(200, $sub->getStatusCode());
        self::assertSame('admin', $this->db->value("SELECT app FROM push_subscriptions WHERE endpoint LIKE '%ada-x'"));
        self::assertSame(400, $this->request('POST', '/api/push/subscribe', ['subscription' => ['endpoint' => 'https://fcm.googleapis.com/fcm/send/y', 'keys' => ['p256dh' => self::UA_KEY, 'auth' => self::AUTH]], 'app' => 'creator'])->getStatusCode(), 'the creator no longer takes push subscriptions');

        // the admin's test: to their own admin browser, also with the kind switched off
        $test = self::json($this->request('POST', '/api/admin/push/team-test', ['kind' => 'admin.proposals'], $token));
        self::assertSame(1, $test['delivered']);
        self::assertSame(['ada-x'], $this->received());
    }
}
