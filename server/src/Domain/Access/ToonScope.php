<?php
declare(strict_types=1);

namespace Scutoons\Domain\Access;

use Scutoons\Domain\ApiError;

/** Resolved toon rights, also carried in the API's signed proof for the relay. */
final class ToonScope
{
    /** @param list<string> $toons */
    public function __construct(private readonly bool $all, private readonly array $toons = [])
    {
    }

    /** @param list<string> $required */
    public function allows(array $required): bool
    {
        return $required !== [] && ($this->all || array_diff($required, $this->toons) === []);
    }

    /** @param list<string> $required */
    public function require(array $required): void
    {
        if (!$this->allows($required)) throw new ApiError(403, 'toon_access_required', 'This needs access to every toon involved.');
    }

    /** @return array{all: bool, toons: list<string>}|null */
    public function proof(): ?array
    {
        return $this->all || $this->toons !== [] ? ['all' => $this->all, 'toons' => $this->toons] : null;
    }
}
