<?php
declare(strict_types=1);

namespace Scutoons\Console;

use Scutoons\Domain\ApiError;
use Scutoons\Domain\Catalog\CatalogStore;
use Scutoons\Domain\Modules\FactoryBundle;
use Scutoons\Domain\Modules\FactoryInstaller;
use Scutoons\Domain\Modules\ModuleCompiler;
use Scutoons\Infrastructure\Config\Settings;
use Symfony\Component\Console\Attribute\AsCommand;
use Symfony\Component\Console\Command\Command;
use Symfony\Component\Console\Input\InputInterface;
use Symfony\Component\Console\Input\InputOption;
use Symfony\Component\Console\Output\OutputInterface;

#[AsCommand(name: 'factory:bundle', description: 'Plan or install the platform factory bundle')]
final class FactoryBundleCommand extends Command
{
    public function __construct(private readonly Settings $settings, private readonly FactoryInstaller $installer, private readonly ModuleCompiler $compiler)
    {
        parent::__construct();
    }

    protected function configure(): void
    {
        $this->addOption('apply', null, InputOption::VALUE_NONE, 'Apply the plan')
            ->addOption('seal', null, InputOption::VALUE_NONE, 'Build and record release hashes in the repository manifest');
    }

    protected function execute(InputInterface $input, OutputInterface $output): int
    {
        $path = $this->settings->root() . '/factory/manifest.json';
        if ($input->getOption('seal')) {
            if ($input->getOption('apply')) throw new \InvalidArgumentException('Seal and install are separate operations.');
            $original = (string) file_get_contents($path);
            $manifest = json_decode($original, false, 512, JSON_THROW_ON_ERROR);
            $bundle = FactoryBundle::parse($manifest, false);
            foreach ($bundle->items as $key => $item) {
                if (!str_starts_with($key, 'module:')) continue;
                $built = $this->compiler->bundleBuild($item->document);
                $hash = $built->wasm['hash'];
                if (isset($item->wasmSha256) && $item->wasmSha256 !== $hash) throw new ApiError(409, 'factory_build_conflict', "$key differs from its release hash.");
                $item->wasmSha256 = $hash;
                $output->writeln("$key $hash");
            }
            FactoryBundle::parse($manifest);
            $json = json_encode($manifest, CatalogStore::JSON_FLAGS | JSON_PRETTY_PRINT | JSON_THROW_ON_ERROR) . "\n";
            if ($json !== $original) {
                $tmp = tempnam(dirname($path), 'factory');
                if ($tmp === false) throw new \RuntimeException('Cannot create temporary release manifest.');
                try {
                    if (file_put_contents($tmp, $json) !== strlen($json) || file_get_contents($path) !== $original || !rename($tmp, $path)) {
                        throw new \RuntimeException('Could not replace the original manifest.');
                    }
                } finally {
                    if (is_file($tmp)) unlink($tmp);
                }
            }
        } else {
            $result = $this->installer->install(FactoryBundle::read($path), (bool) $input->getOption('apply'));
            $output->writeln(json_encode($result, JSON_PRETTY_PRINT | JSON_THROW_ON_ERROR));
        }
        return self::SUCCESS;
    }
}
