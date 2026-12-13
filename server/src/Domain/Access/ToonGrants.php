<?php
declare(strict_types=1);

namespace Scutoons\Domain\Access;

use PDOException;
use Scutoons\Domain\ApiError;
use Scutoons\Domain\Content\EntityKey;
use Scutoons\Domain\Roles\Roles;
use Scutoons\Infrastructure\Database\Database;
use stdClass;

/** Account rights for private toon content. Publishing review rules are independent. */
final class ToonGrants
{
    public function __construct(private readonly Database $db, private readonly Roles $roles)
    {
    }

    /** @param list<string>|null $roles already read for this account, e.g. when issuing a live proof */
    public function scope(string $userId, ?array $roles = null): ToonScope
    {
        $roles ??= $this->roles->of($userId);
        if (in_array(Roles::ADMIN, $roles, true)) return new ToonScope(true);
        $creator = in_array(Roles::CREATOR, $roles, true);
        $toons = [];
        foreach ($this->grants($userId) as $grant) {
            if ($creator || $grant['access'] === 'owner') $toons[] = $grant['toon'];
        }
        return new ToonScope(false, $toons);
    }

    /** @return list<array{toon: string, access: string}> */
    public function grants(string $userId): array
    {
        try {
            return array_map(static fn(array $row) => ['toon' => (string) $row['toon_id'], 'access' => (string) $row['access']],
                $this->db->all('SELECT toon_id, access FROM user_toon_grants WHERE user_id = ? ORDER BY toon_id', [$userId]));
        } catch (PDOException $error) {
            if ($error->getCode() !== '42S02') throw $error;
            return []; // API deployment may briefly precede the migration. Private reads fail closed.
        }
    }

    /** @return list<array{toon: string, access: string}> */
    public function replace(string $userId, mixed $grants): array
    {
        if (!is_array($grants) || !array_is_list($grants)) throw self::invalid();
        $byToon = [];
        foreach ($grants as $grant) {
            if (!$grant instanceof stdClass) throw self::invalid();
            $toon = $grant->toon ?? null;
            $access = $grant->access ?? null;
            if (!is_string($toon) || !EntityKey::isValid("toon:$toon") || isset($byToon[$toon]) || !in_array($access, ['use', 'owner'], true)) {
                throw self::invalid();
            }
            $byToon[$toon] = $access;
        }

        try {
            return $this->db->transaction(function () use ($userId, $byToon): array {
                if ($this->db->value('SELECT id FROM users WHERE id = ? FOR UPDATE', [$userId]) === null) {
                    throw new ApiError(404, 'not_found', 'Unknown account.');
                }
                foreach ($byToon as $toon => $access) {
                    if ($this->db->value('SELECT 1 FROM entity_versions WHERE entity_key = ? LIMIT 1', ["toon:$toon"]) === null
                        && $this->db->value('SELECT 1 FROM toons WHERE id = ?', [(string) $toon]) === null) {
                        throw new ApiError(422, 'unknown_toon', 'Unknown toon.', ['toon' => (string) $toon]);
                    }
                }
                $this->db->run('DELETE FROM user_toon_grants WHERE user_id = ?', [$userId]);
                foreach ($byToon as $toon => $access) {
                    $this->db->run('INSERT INTO user_toon_grants (user_id, toon_id, access) VALUES (?, ?, ?)', [$userId, (string) $toon, $access]);
                }
                return $this->grants($userId);
            });
        } catch (PDOException $error) {
            if ($error->getCode() !== '42S02') throw $error;
            throw new ApiError(503, 'toon_grants_unavailable', 'Toon grants are temporarily unavailable.');
        }
    }

    private static function invalid(): ApiError
    {
        return new ApiError(400, 'invalid_toon_grants', 'grants: a list of distinct toon ids with access use or owner.');
    }
}
