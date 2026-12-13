<?php
declare(strict_types=1);

namespace Scutoons\Domain\Access;

use PDOException;
use Scutoons\Domain\ApiError;
use Scutoons\Infrastructure\Clock\Clock;
use Scutoons\Infrastructure\Database\Database;

/**
 * Clearance rules on the account (#1247, epic #1147): an admin switches them on and off at the user. `paid` = may run
 * paid services registered through a driver (gen-AI services, a rented GPU). The rule holds while it is on; no budget
 * (later, #1147). Admins hold no clearance by role: the rule is set on their account like on any other.
 */
final class Clearances
{
    public const PAID = 'paid';
    public const ALL = [self::PAID];

    public function __construct(private readonly Database $db, private readonly Clock $clock)
    {
    }

    /** The one check: may `$userId` run what `$clearance` guards now (for `paid`: paid driver services). */
    public function allows(string $userId, string $clearance): bool
    {
        return in_array($clearance, $this->of($userId), true);
    }

    /** @return list<string> the rules switched on for the account */
    public function of(string $userId): array
    {
        try {
            return array_map(static fn(array $row) => (string) $row['clearance'],
                $this->db->all('SELECT clearance FROM user_clearances WHERE user_id = ? ORDER BY clearance', [$userId]));
        } catch (PDOException $error) {
            if ($error->getCode() !== '42S02') throw $error;
            return []; // the API may go live a moment before the migration: nobody is cleared
        }
    }

    /** Switch `$clearance` on or off for the account; false when it already was. 400 unknown_clearance. */
    public function set(string $userId, string $clearance, bool $on, string $by): bool
    {
        if (!in_array($clearance, self::ALL, true)) {
            throw new ApiError(400, 'unknown_clearance', 'Unknown clearance.', ['clearances' => self::ALL]);
        }
        try {
            if (!$on) return $this->db->run('DELETE FROM user_clearances WHERE user_id = ? AND clearance = ?', [$userId, $clearance])->rowCount() > 0;
            if ($this->allows($userId, $clearance)) return false;
            $this->db->run('INSERT INTO user_clearances (user_id, clearance, granted_at, granted_by) VALUES (?, ?, ?, ?)',
                [$userId, $clearance, $this->clock->utc(), substr($by, 0, 255)]);
            return true;
        } catch (PDOException $error) {
            if ($error->getCode() !== '42S02') throw $error;
            throw new ApiError(503, 'clearances_unavailable', 'Clearances are temporarily unavailable.');
        }
    }
}
