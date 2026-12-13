<?php
declare(strict_types=1);

namespace Scutoons\Tests\Http;

use Psr\Http\Message\ResponseInterface;
use Scutoons\Domain\Access\Clearances;
use Scutoons\Domain\Auth\ApiTokens;
use Scutoons\Domain\Auth\Sessions;
use Scutoons\Domain\Roles\Roles;
use Scutoons\Infrastructure\Clock\Clock;
use Scutoons\Infrastructure\Config\Settings;
use Scutoons\Infrastructure\Database\MigrationRunner;
use Scutoons\Kernel;
use Scutoons\Tests\TestCase;
use Slim\Psr7\Factory\ServerRequestFactory;

/**
 * Clearance (#1247): an admin switches "may run paid services" on and off at the user; GET /api/me/clearances is the
 * one check the spore runner asks.
 */
final class ClearancesApiTest extends TestCase
{
    public function testAllowedNotAllowedAndSwitchedOff(): void
    {
        [$admin] = $this->session([Roles::ADMIN], 'owner@scutoons.test');
        [$member, $user] = $this->session([Roles::CREATOR], 'maker@scutoons.test');
        $id = (string) $user['id'];
        $rule = "/api/admin/users/$id/clearances/paid";

        // not allowed: nobody is cleared until an admin says so, not even an admin by role
        self::assertSame(['status' => 'success', 'clearances' => [], 'paid' => false, 'toon_scope' => null], self::json($this->request('GET', '/api/me/clearances', $member)));
        self::assertFalse(self::json($this->request('GET', '/api/me/clearances', $admin))['paid']);
        self::assertSame([], self::json($this->request('GET', "/api/admin/users/$id", $admin))['user']['clearances']);

        // allowed: the admin switches the rule on at the user
        $r = $this->request('PUT', $rule, $admin);
        self::assertSame(200, $r->getStatusCode(), (string) $r->getBody());
        self::assertSame(['status' => 'success', 'changed' => true, 'clearances' => ['paid']], self::json($r));
        self::assertFalse(self::json($this->request('PUT', $rule, $admin))['changed'], 'on twice: one rule');
        self::assertSame(['status' => 'success', 'clearances' => ['paid'], 'paid' => true, 'toon_scope' => null], self::json($this->request('GET', '/api/me/clearances', $member)));
        self::assertSame(['paid'], self::json($this->request('GET', "/api/admin/users/$id", $admin))['user']['clearances']);
        self::assertTrue($this->get(Clearances::class)->allows($id, Clearances::PAID));

        // switched off: the next check says no
        $r = $this->request('DELETE', $rule, $admin);
        self::assertSame(['status' => 'success', 'changed' => true, 'clearances' => []], self::json($r));
        self::assertFalse(self::json($this->request('GET', '/api/me/clearances', $member))['paid']);
        self::assertFalse($this->get(Clearances::class)->allows($id, Clearances::PAID));
        self::assertFalse(self::json($this->request('DELETE', $rule, $admin))['changed']);
    }

    public function testRefusals(): void
    {
        [$admin] = $this->session([Roles::ADMIN], 'owner@scutoons.test');
        [$member, $user] = $this->session([Roles::CREATOR], 'maker@scutoons.test');
        $id = (string) $user['id'];
        self::assertSame(401, $this->request('GET', '/api/me/clearances')->getStatusCode());
        self::assertSame(403, $this->request('PUT', "/api/admin/users/$id/clearances/paid", $member)->getStatusCode(), 'members do not clear themselves');
        $r = $this->request('PUT', "/api/admin/users/$id/clearances/budget", $admin);
        self::assertSame([400, 'unknown_clearance'], [$r->getStatusCode(), self::json($r)['error']]);
        self::assertSame(404, $this->request('PUT', '/api/admin/users/00000000-0000-0000-0000-000000000000/clearances/paid', $admin)->getStatusCode());
        // an AI connection of the admin reads, it does not clear
        $this->get(Roles::class)->grant($id, Roles::ADMIN);
        $ai = $this->get(ApiTokens::class)->create($user, 'claude')['token'];
        $r = $this->request('PUT', "/api/admin/users/$id/clearances/paid", ['Authorization' => "Bearer $ai"]);
        self::assertSame([403, 'not_for_ai'], [$r->getStatusCode(), self::json($r)['error']]);
        self::assertSame(200, $this->request('GET', '/api/me/clearances', ['Authorization' => "Bearer $ai"])->getStatusCode());
    }

    public function testTheMigrationPlansAndReplays(): void
    {
        $file = '2026-12-13-user-clearances.mysql.sql';
        $runner = new MigrationRunner($this->db, self::root() . '/migrations');
        $this->db->exec('DROP TABLE user_clearances');
        $this->db->run('DELETE FROM schema_migrations WHERE name = ?', [$file]);
        $plans = $runner->plan();
        self::assertCount(1, $plans);
        self::assertSame([$file, 'ddl', false, null], [$plans[0]['name'], $plans[0]['kind'], $plans[0]['dry_run'], $plans[0]['error']]);
        [$member, $user] = $this->session([], 'maker@scutoons.test');
        self::assertFalse(self::json($this->request('GET', '/api/me/clearances', $member))['paid'], 'before the migration nobody is cleared');

        $log = static fn(string $line) => null;
        $runner->applyFile($file, $log);
        $this->get(Clearances::class)->set((string) $user['id'], Clearances::PAID, true, 'admin:test');
        self::assertSame(1, $runner->applyFile($file, $log)['statements']);
        self::assertTrue($this->get(Clearances::class)->allows((string) $user['id'], Clearances::PAID), 'a replay keeps the rule');
        $this->db->run('DELETE FROM users WHERE id = ?', [$user['id']]);
        self::assertNull($this->db->value('SELECT clearance FROM user_clearances WHERE user_id = ?', [$user['id']]));
    }

    /** @param array<string, string> $headers */
    private function request(string $method, string $uri, array $headers = []): ResponseInterface
    {
        $request = (new ServerRequestFactory())->createServerRequest($method, "http://localhost$uri", ['REMOTE_ADDR' => '127.0.0.1']);
        foreach ($headers as $name => $value) $request = $request->withHeader($name, $value);
        $container = Kernel::container(Settings::fixed(self::root(), $this->settings()));
        $container->set(Clock::class, $this->clock);
        return Kernel::app($container)->handle($request);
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
}
