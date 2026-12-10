<?php
declare(strict_types=1);

namespace Scutoons\Tests\Domain;

use PHPUnit\Framework\TestCase;
use Scutoons\Domain\ApiError;
use Scutoons\Domain\Modules\FactoryBundle;

final class FactoryBundleTest extends TestCase
{
    public function testReleaseSourcesMatchTheModulesBuiltByTheDeck(): void
    {
        $root = dirname(__DIR__, 4);
        $bundle = FactoryBundle::read("$root/server/factory/manifest.json", false);
        $kinds = [];
        foreach ($bundle->items as $key => $item) {
            [$kind, $id] = explode(':', $key);
            $kinds[] = $kind;
            if ($kind !== 'module') continue;
            $files = [];
            foreach (glob("$root/deck/modules/$id/src/*.rs") ?: [] as $path) {
                $files[basename($path)] = str_replace("\r\n", "\n", (string) file_get_contents($path));
            }
            ksort($files);
            self::assertSame($files, (array) $item->document->files, $key);
        }
        self::assertEqualsCanonicalizing(['module', 'instrument', 'preset', 'rig', 'rig-preset', 'canvas-bundle'], array_unique($kinds));
        self::assertSame(['generator:render', 'generator:ink'], $bundle->items['canvas-bundle:shipped']->document->masters);
    }

    public function testChangedSourceAndUnsealedModuleCannotInstall(): void
    {
        $manifest = json_decode((string) file_get_contents(dirname(__DIR__, 3) . '/factory/manifest.json'));
        $module = $manifest->items->{'module:walk'};
        unset($module->wasmSha256);
        try {
            FactoryBundle::parse($manifest);
            self::fail('Unsealed module accepted');
        } catch (ApiError $e) {
            self::assertSame('invalid_bundle', $e->errorCode);
        }
        $module->document->files->{'lib.rs'} .= "\n";
        $this->expectException(ApiError::class);
        FactoryBundle::parse($manifest, false);
    }

    public function testReleaseOrdering(): void
    {
        $ordered = ['1.0.0-alpha', '1.0.0-alpha.1', '1.0.0-beta.2', '1.0.0-beta.11', '1.0.0', '1.0.10', '2.0.0'];
        foreach (array_slice($ordered, 1) as $i => $version) {
            self::assertGreaterThan(0, FactoryBundle::compare($version, $ordered[$i]));
        }
        self::assertSame(0, FactoryBundle::compare('1.0.0+x', '1.0.0+y'));
    }
}
