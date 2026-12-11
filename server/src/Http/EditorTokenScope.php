<?php
declare(strict_types=1);

namespace Scutoons\Http;

use Scutoons\Domain\ApiError;
use Scutoons\Domain\Content\EntityKey;

/**
 * What the native editor's token (`Bearer sce_…`, Domain\Decks\Decks, kind editor) may do: read with its member's
 * rights, save drafts and publish rigging documents and master canvases through Creator's endpoints. The write handlers narrow the
 * publish and review routes to rigging documents before applying the member's normal authorization.
 */
final class EditorTokenScope
{
    private const READ = ['GET', 'HEAD'];
    /** read routes the editor still may not use */
    private const REFUSED = '#^/api/(me/(tokens|decks)|auth)(/.*)?$#';
    /** the draft saves */
    private const DRAFTS = '#^/api/(entities|shows|scenes)/[^/]+$#';
    /** the levels' bundle-use rows of the admin catalog (#1179): a toon's row and the universe's canvases entry; the admin role still applies */
    private const CATALOG_ROWS = '#^/api/admin/catalog/(toons/[^/]+|meta/canvases)$#';
    private const PUBLISH = ['/api/entities/publish/plan', '/api/entities/publish', '/api/modules/compile', '/api/reviews', '/api/reviews/publish'];

    public static function guard(string $method, string $path): void
    {
        $method = strtoupper($method);
        if ($method === 'OPTIONS') return;
        $path = rtrim(rawurldecode($path), '/');
        if ($method === 'POST' && $path === '/api/library/scene-content/keep') return; // keep the version confirmed for a draft
        if (preg_match('#^/api/decks/(request|challenge|token)$#', $path) === 1) return;
        if (in_array($method, self::READ, true)) {
            if (preg_match(self::REFUSED, $path) === 1) throw self::refused();
            return;
        }
        if ($method === 'POST' && in_array($path, self::PUBLISH, true)) return;
        if ($method === 'PUT' && preg_match(self::DRAFTS, $path) === 1) return;
        if ($method === 'PUT' && preg_match(self::CATALOG_ROWS, $path) === 1) return;
        if ($method === 'PUT' && $path === '/api/thumbs') return; // the editor's stills
        if ($method === 'PUT' && $path === '/api/me/session') return; // the deck's own row for the creator's switcher (#859, #873): own rows only
        throw self::refused();
    }

    public static function guardPublishKey(EntityKey $key): void
    {
        if (!in_array($key->kind, ['rig', 'module', 'instrument', 'preset', 'rig-preset', 'generator', 'canvas-bundle'], true)) throw self::refused();
    }

    public static function guardPublishVersion(EntityKey $key, mixed $version): void
    {
        self::guardPublishKey($key);
        if (!is_int($version) || $version < 1) throw self::refused();
    }

    public static function refused(): ApiError
    {
        return new ApiError(403, 'not_for_editor', 'This action is outside the editor session permissions.');
    }
}
