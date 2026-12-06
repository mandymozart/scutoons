<?php
declare(strict_types=1);

namespace Scutoons\Tests\Http;

use Psr\Http\Message\ResponseInterface;
use Scutoons\Domain\Auth\Sessions;
use Scutoons\Domain\Catalog\CatalogStore;
use Scutoons\Domain\Roles\Roles;
use Scutoons\Infrastructure\AssetStorage\HttpClient;
use Scutoons\Infrastructure\Clock\Clock;
use Scutoons\Infrastructure\Config\Settings;
use Scutoons\Kernel;
use Scutoons\Tests\FakeCore;
use Scutoons\Tests\TestCase;
use Slim\Psr7\Factory\ServerRequestFactory;

final class PresetLibraryApiTest extends TestCase
{
    protected function settings(): array
    {
        return FakeCore::settings() + parent::settings();
    }

    public function testPresetLifecycleUsesTheSamePublishedCatalogAsOtherSoundThings(): void
    {
        $owner = $this->session([Roles::CREATOR], 'preset-owner@scutoons.test');
        $other = $this->session([Roles::CREATOR], 'preset-other@scutoons.test');
        $live = $this->session([Roles::LIVE], 'preset-live@scutoons.test');
        $member = $this->session([], 'preset-member@scutoons.test');
        $before = $this->page($owner);
        $factory = $this->page($owner, 'type=preset');
        self::assertContains('preset:drone.base', array_column($factory['entries'], 'address'));
        $base = $this->get(CatalogStore::class)->get('presets', 'drone.base');
        self::assertIsArray($base);
        $id = 'drone.library_saved';
        $key = "preset:$id";
        $content = ['id' => $id, 'instrument' => 'drone', 'parent' => 'drone.base',
            'name' => ['en' => 'Saved working values'], 'values' => ['drone.freq' => 41],
            'rights' => $base['rights'] ?? ['lent' => ['play', 'tweak'], 'owned' => ['play', 'tweak', 'derive', 'copy'], 'core' => ['play', 'tweak', 'derive']]];
        if (isset($base['tags'])) $content['tags'] = $base['tags'];

        $this->save($owner, $key, $content);
        $read = $this->request('GET', "/api/entities/$key?draft=1", $owner);
        self::assertSame(200, $read->getStatusCode(), (string) $read->getBody());
        self::assertSame($content, self::json($read));
        $this->assertVisibility([$owner, $other, $live], $key, false);
        self::assertSame($before['counts'], $this->page($owner)['counts']);

        $this->publish($owner, $key);
        $this->assertVisibility([$owner, $other, $live], $key, true, 'Saved working values');
        $published = $this->page($owner);
        $counts = $before['counts'];
        $counts['preset']++;
        self::assertSame($counts, $published['counts']);
        self::assertSame($before['total'] + 1, $published['total']);
        $withoutOwn = array_values(array_filter($published['entries'], fn(array $e): bool => $e['address'] !== $key));
        self::assertSame($before['entries'], $withoutOwn);

        $content['name']['en'] = 'Unpublished rename';
        $this->save($owner, $key, $content);
        $this->assertVisibility([$owner, $other, $live], $key, true, 'Saved working values');
        $this->save($owner, $key, $content + ['removed' => true]);
        $this->assertVisibility([$owner, $other, $live], $key, true, 'Saved working values');
        $this->publish($owner, $key);
        $this->assertVisibility([$owner, $other, $live], $key, false);
        self::assertSame($before['counts'], $this->page($owner)['counts']);
        self::assertSame($before['entries'], $this->page($owner)['entries']);

        foreach ([[$member, 403], [[], 401]] as [$headers, $status]) {
            foreach (['/api/library?type=preset', '/api/library?at=preset:drone.base', "/api/library?at=$key"] as $uri) {
                self::assertSame($status, $this->request('GET', $uri, $headers)->getStatusCode());
            }
        }
    }

    public function testPresetFiltersAddressOrderingPaginationAndInvalidKinds(): void
    {
        $creator = $this->session([Roles::CREATOR], 'preset-filter@scutoons.test');
        $whole = $this->page($creator);
        $presets = $this->page($creator, 'type=preset');
        $expected = array_values(array_filter($whole['entries'], fn(array $e): bool => ($e['type'] ?? null) === 'preset'));
        self::assertNotEmpty($expected);
        self::assertSame($expected, $presets['entries']);
        self::assertSame($whole['counts'], $presets['counts']);
        self::assertSame(count($expected), $presets['total']);
        $addresses = array_column($expected, 'address');
        $sorted = $addresses;
        sort($sorted, SORT_STRING);
        self::assertSame($sorted, $addresses);
        $seen = [];
        $cursor = null;
        do {
            $page = $this->page($creator, 'type=preset&limit=1' . ($cursor === null ? '' : '&cursor=' . rawurlencode($cursor)));
            self::assertSame($presets['counts'], $page['counts']);
            self::assertSame($presets['total'], $page['total']);
            $seen = [...$seen, ...$page['entries']];
            $cursor = $page['next'];
            self::assertLessThanOrEqual(count($expected), count($seen));
        } while ($cursor !== null);
        self::assertSame($expected, $seen);
        foreach ($expected as $entry) {
            self::assertSame('preset', $entry['type']);
            self::assertArrayNotHasKey('kind', $entry);
            self::assertArrayNotHasKey('factory', $entry);
            self::assertArrayNotHasKey('bundle_version', $entry);
            $step = $this->request('GET', '/api/library?at=' . rawurlencode($entry['address']), $creator);
            self::assertSame(200, $step->getStatusCode());
            self::assertSame($entry, self::json($step)['at']);
        }
        $mixed = $this->page($creator, 'type=instrument,preset');
        self::assertSame(array_values(array_filter($whole['entries'], fn(array $e): bool => in_array($e['type'] ?? null, ['instrument', 'preset'], true))), $mixed['entries']);
        foreach (['kind=preset' => 'invalid_kind', 'type=not-a-thing' => 'invalid_type', 'kind=not-a-file' => 'invalid_kind'] as $query => $error) {
            $bad = $this->request('GET', "/api/library?$query", $creator);
            self::assertSame(400, $bad->getStatusCode());
            self::assertSame($error, self::json($bad)['error']);
        }
    }

    /** @param list<array<string, string>> $sessions */
    private function assertVisibility(array $sessions, string $key, bool $visible, ?string $name = null): void
    {
        foreach ($sessions as $headers) {
            $by = array_column($this->page($headers, 'type=preset')['entries'], null, 'address');
            self::assertSame($visible, isset($by[$key]), $key);
            $step = $this->request('GET', '/api/library?at=' . rawurlencode($key), $headers);
            self::assertSame($visible ? 200 : 404, $step->getStatusCode());
            if ($visible) {
                self::assertSame($name, $by[$key]['name']);
                self::assertSame($by[$key], self::json($step)['at']);
            }
        }
    }

    /**
     * @param array<string, string> $headers
     * @param array<string, mixed> $content
     */
    private function save(array $headers, string $key, array $content): void
    {
        $response = $this->request('PUT', "/api/entities/$key", $headers, ['content' => $content]);
        self::assertSame(200, $response->getStatusCode(), (string) $response->getBody());
    }

    /** @param array<string, string> $headers */
    private function publish(array $headers, string $key): void
    {
        $response = $this->request('POST', "/api/entities/$key/publish", $headers, new \stdClass());
        self::assertSame(200, $response->getStatusCode(), (string) $response->getBody());
    }

    /**
     * @param array<string, string> $headers
     * @return array<string, mixed>
     */
    private function page(array $headers, string $query = ''): array
    {
        $response = $this->request('GET', '/api/library?limit=5000&' . $query, $headers);
        self::assertSame(200, $response->getStatusCode(), (string) $response->getBody());
        return self::json($response);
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

    /** @param array<string, string> $headers */
    private function request(string $method, string $uri, array $headers, mixed $body = null): ResponseInterface
    {
        $request = (new ServerRequestFactory())->createServerRequest($method, "http://localhost$uri", ['REMOTE_ADDR' => '127.0.0.1']);
        parse_str((string) parse_url($uri, PHP_URL_QUERY), $query);
        $request = $request->withQueryParams($query);
        foreach ($headers as $name => $value) $request = $request->withHeader($name, $value);
        if ($body !== null) {
            $request->getBody()->write((string) json_encode($body));
            $request->getBody()->rewind();
            $request = $request->withHeader('Content-Type', 'application/json');
        }
        $container = Kernel::container(Settings::fixed(self::root(), $this->settings()));
        $container->set(Clock::class, $this->clock);
        $container->set(HttpClient::class, new FakeCore());
        return Kernel::app($container)->handle($request);
    }

    /** @return array<string, mixed> */
    private static function json(ResponseInterface $response): array
    {
        return (array) json_decode((string) $response->getBody(), true);
    }
}
