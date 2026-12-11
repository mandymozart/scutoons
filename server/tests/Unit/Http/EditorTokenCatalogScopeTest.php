<?php
declare(strict_types=1);

namespace Scutoons\Tests\Http;

use PHPUnit\Framework\TestCase;
use Scutoons\Domain\ApiError;
use Scutoons\Http\EditorTokenScope;

final class EditorTokenCatalogScopeTest extends TestCase
{
    public function testTheLevelRowsPassTheScope(): void
    {
        EditorTokenScope::guard('PUT', '/api/admin/catalog/toons/catpope');
        EditorTokenScope::guard('PUT', '/api/admin/catalog/toons/catpope/');
        EditorTokenScope::guard('PUT', '/api/admin/catalog/meta/canvases');
        EditorTokenScope::guard('GET', '/api/admin/catalog/toons');
        self::addToAssertionCount(1);
    }

    /** @return array<string, array{string, string}> */
    public static function refused(): array
    {
        return [
            'other meta entry' => ['PUT', '/api/admin/catalog/meta/other'],
            'other catalog table' => ['PUT', '/api/admin/catalog/chapters/c1'],
            'toons collection' => ['PUT', '/api/admin/catalog/toons'],
            'nested toon path' => ['PUT', '/api/admin/catalog/toons/a/b'],
            'canvases below meta' => ['PUT', '/api/admin/catalog/meta/canvases/x'],
            'delete a toon' => ['DELETE', '/api/admin/catalog/toons/catpope'],
            'post a toon' => ['POST', '/api/admin/catalog/toons/catpope'],
            'patch canvases' => ['PATCH', '/api/admin/catalog/meta/canvases'],
        ];
    }

    #[\PHPUnit\Framework\Attributes\DataProvider('refused')]
    public function testEverythingElseOnTheCatalogStaysRefused(string $method, string $path): void
    {
        try {
            EditorTokenScope::guard($method, $path);
            self::fail("$method $path passed");
        } catch (ApiError $e) {
            self::assertSame('not_for_editor', $e->errorCode);
        }
    }
}
