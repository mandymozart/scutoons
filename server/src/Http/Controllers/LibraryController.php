<?php
declare(strict_types=1);

namespace Scutoons\Http\Controllers;

use Psr\Http\Message\ResponseInterface as Response;
use Psr\Http\Message\ServerRequestInterface as Request;
use Scutoons\Domain\Access\ToonGrants;
use Scutoons\Domain\ApiError;
use Scutoons\Domain\Catalog\CatalogValidator;
use Scutoons\Domain\Library\Answer;
use Scutoons\Domain\Library\ChapterFiles;
use Scutoons\Domain\Library\DevicePresets;
use Scutoons\Domain\Library\Experiences;
use Scutoons\Domain\Library\Library;
use Scutoons\Domain\Library\SceneContent;
use Scutoons\Domain\Library\PlacementVersions;
use Scutoons\Http\Json;
use Scutoons\Domain\Roles\Roles;
use Scutoons\Http\CurrentSession;
use Scutoons\Http\Middleware\Cors;
use Scutoons\Http\Middleware\JsonBody;

/**
 * The reader's entity endpoints (agents/DATA.md §3, docs/API.md "Library"), public GETs:
 *   GET /api/library/toons[?locale=]                     ToonIndex[] (with a locale: without the toons closed in it)
 *   GET /api/library/toons/{toon}?locale=                { entry, toon, seasons, locations, routes }
 *   GET /api/library/toons/{toon}/seasons/{n}?locale=    SeasonOverview
 *   GET /api/library/toons/{toon}/chapters/{n}?locale=   Chapter (its story scenes with the webtoon scenes the webtoon picks)
 *   GET /api/library/toons/{toon}/chapters/{n}/files?locale=  the chapter's media with sizes + levels (ChapterFiles,
 *                                                        "save to device", research/PWA.md phase 3)
 *   GET /api/library/toons/{toon}/cast[?chapter=]        { registry, cast }
 *   GET /api/library/toons/{toon}/credits                { credits, people, roles }
 *   GET /api/library/characters                          CharacterRegistry (the whole registry)
 *   GET /api/library/map?locale=&toon=                  the world map for this reader (agents/MAP.md)
 *   GET /api/library/scene-content?sets=&characters=&items=  what a deck's scene needs: set models per level, portraits per
 *                                                        mood, rigs with their instruments / presets (SceneContent, #195, #258)
 *   GET /api/library/device-presets                      { presets: [{ version, document }] } – the catalog's device presets
 *   GET /api/library/experiences/{id}                    { experience, updatedAt } – a published XR experience (Experiences)
 *   GET /api/events                                      Event[]
 * `?draft=1` (role creator): the newest versions, no status gates, not cached. Public answers: `Cache-Control: public,
 * max-age=60`, ETag (304 on If-None-Match), `Content-Language` / `X-Content-Fallback` for localized answers, any
 * origin may read them (`*` like /api/products/).
 */
final class LibraryController
{
    private const EXPOSE = 'ETag, Content-Language, X-Content-Fallback, X-Content-Missing';

    public function __construct(
        private readonly Library $library,
        private readonly Roles $roles,
        private readonly Cors $cors,
        private readonly ChapterFiles $files,
        private readonly SceneContent $scenes,
        private readonly DevicePresets $devicePresets,
        private readonly Experiences $experiences,
        private readonly PlacementVersions $placements,
        private readonly ToonGrants $toonGrants,
    ) {
    }

    public function toons(Request $request, Response $response): Response
    {
        return $this->send($request, $response, $this->library->toons($this->draft($request), $this->locale($request)));
    }

    /** @param array{toon: string} $args */
    public function toon(Request $request, Response $response, array $args): Response
    {
        $locale = $this->locale($request);
        return $this->send($request, $response, $this->library->toon($args['toon'], $locale, $this->draft($request)));
    }

    /** @param array{toon: string, number: string} $args */
    public function season(Request $request, Response $response, array $args): Response
    {
        $locale = $this->locale($request);
        return $this->send($request, $response, $this->library->season($args['toon'], (int) $args['number'], $locale, $this->draft($request)));
    }

    /** @param array{toon: string, number: string} $args */
    public function chapter(Request $request, Response $response, array $args): Response
    {
        $locale = $this->locale($request);
        return $this->send($request, $response, $this->library->chapter($args['toon'], (int) $args['number'], $locale, $this->draft($request, $args['toon'])));
    }

    /**
     * The files to save a chapter to the device (published chapters only – no draft mode; ChapterFiles)
     * @param array{toon: string, number: string} $args
     */
    public function files(Request $request, Response $response, array $args): Response
    {
        $files = $this->files->of($args['toon'], (int) $args['number'], $this->locale($request));
        $body = (string) json_encode($files, JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE);
        return $this->send($request, $response, new Answer($body, '"f' . substr(sha1($body), 0, 24) . '"', false, $files['locale']));
    }

    /** @param array{toon: string} $args */
    public function cast(Request $request, Response $response, array $args): Response
    {
        $chapter = $request->getQueryParams()['chapter'] ?? null;
        if ($chapter !== null && (!is_string($chapter) || !preg_match('#^[0-9]{1,6}$#', $chapter))) {
            throw new ApiError(400, 'invalid_chapter', 'chapter must be a chapter number.');
        }
        return $this->send($request, $response, $this->library->cast($args['toon'], $chapter === null ? null : (int) $chapter, $this->draft($request)));
    }

    /** @param array{toon: string} $args */
    public function credits(Request $request, Response $response, array $args): Response
    {
        return $this->send($request, $response, $this->library->credits($args['toon'], $this->draft($request)));
    }

    public function characters(Request $request, Response $response): Response
    {
        return $this->send($request, $response, $this->library->characters($this->draft($request)));
    }

    /** GET /api/library/map?locale=&toon= (agents/MAP.md §2.3) */
    public function map(Request $request, Response $response): Response
    {
        $toon = $request->getQueryParams()['toon'] ?? null;
        if ($toon !== null && !is_string($toon)) throw new ApiError(400, 'invalid_toon', 'Invalid toon id.');
        return $this->send($request, $response, $this->library->map($this->locale($request), $toon === '' ? null : $toon, $this->draft($request)));
    }

    /**
     * GET /api/library/scene-content?sets=a,b&characters=c,d&items=e&presets=f (SceneContent; ids ≤ 32 each). `presets`
     * (#270): more factory presets for the map
     */
    public function sceneContent(Request $request, Response $response): Response
    {
        $ids = function (string $name, string $pattern = SceneContent::ID) use ($request): array {
            $raw = $request->getQueryParams()[$name] ?? '';
            if (!is_string($raw)) throw new ApiError(400, 'invalid_ids', "$name must be a comma-separated list of ids.");
            $list = array_values(array_unique(array_filter(array_map('trim', explode(',', $raw)), fn(string $s) => $s !== '')));
            foreach ($list as $id) {
                if (!preg_match($pattern, $id)) throw new ApiError(400, 'invalid_ids', "$name: '$id' is not an id.");
            }
            if (count($list) > SceneContent::MAX_IDS) throw new ApiError(400, 'invalid_ids', "$name: at most " . SceneContent::MAX_IDS . ' ids.');
            return $list;
        };
        $presets = $ids('presets', CatalogValidator::PRESET_ID);
        $placements = $ids('placements', '#^[a-z-]+:[A-Za-z0-9][A-Za-z0-9_.-]{0,99}(?:@[a-f0-9]{16})?$#D');
        $content = $this->scenes->of($ids('sets'), $ids('characters'), $ids('items', CatalogValidator::ID_PATTERN), $presets, $ids('locations'), $placements);
        $body = SceneContent::json($content);
        return $this->send($request, $response, new Answer($body, '"s' . substr(sha1($body), 0, 24) . '"', false, null));
    }

    public function retainPlacement(Request $request, Response $response): Response
    {
        $session = CurrentSession::of($request);
        $session->rejectCsrf();
        $this->roles->requireContentEditor($session->user());
        $selector = JsonBody::object($request)->placement ?? null;
        if (!is_string($selector)) throw new ApiError(400, 'invalid_pin', 'Send the placement and version.');
        $this->placements->retain($selector);
        return Json::response($response, 200, ['status' => 'success']);
    }

    /** GET /api/library/device-presets: what a deck recommends for the hardware it finds, beside its factory presets */
    public function devicePresets(Request $request, Response $response): Response
    {
        $body = (string) json_encode(['presets' => $this->devicePresets->listed()], JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_PRESERVE_ZERO_FRACTION);
        return $this->send($request, $response, new Answer($body, '"d' . substr(sha1($body), 0, 24) . '"', false, null));
    }

    /**
     * GET /api/library/experiences/{id}: what the reader's `/xr/<id>` plays – 404 until it is published
     * @param array{id: string} $args
     */
    public function experience(Request $request, Response $response, array $args): Response
    {
        $draft = $this->draft($request);
        $answer = $this->experiences->get($args['id'], $draft) ?? throw new ApiError(404, 'not_found', "No experience {$args['id']}.");
        $body = (string) json_encode($answer, JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_PRESERVE_ZERO_FRACTION);
        return $this->send($request, $response, new Answer($body, '"x' . substr(sha1($body), 0, 24) . '"', $draft, null));
    }

    public function events(Request $request, Response $response): Response
    {
        return $this->send($request, $response, $this->library->events($this->draft($request)));
    }

    private function locale(Request $request): ?string
    {
        $locale = $request->getQueryParams()['locale'] ?? null;
        if ($locale === null || $locale === '') return null;
        if (!is_string($locale) || !preg_match(Library::LOCALE_PATTERN, $locale)) {
            throw new ApiError(400, 'invalid_locale', 'locale must be a two-letter language code.');
        }
        return $locale;
    }

    /** `?draft=1` = creator preview, or a chapter draft for an account with rights to its toon. */
    private function draft(Request $request, ?string $chapterToon = null): bool
    {
        if (($request->getQueryParams()['draft'] ?? '') !== '1') return false;
        $session = CurrentSession::of($request);
        if ($chapterToon !== null) {
            $this->toonGrants->scope((string) $session->requireUser()['id'])->require([$chapterToon]);
        } else {
            $this->roles->requireContentEditor($session->user());
        }
        return true;
    }

    private function send(Request $request, Response $response, Answer $answer): Response
    {
        $origin = rtrim($request->getHeaderLine('Origin'), '/');
        $response = $response
            ->withHeader('Content-Type', 'application/json; charset=utf-8')
            ->withHeader('Cache-Control', $answer->draft ? 'private, no-store' : 'public, max-age=60')
            ->withHeader('ETag', $answer->etag)
            ->withHeader('Access-Control-Allow-Origin', $origin !== '' && $this->cors->isAllowed($origin) ? $origin : '*')
            ->withHeader('Access-Control-Expose-Headers', self::EXPOSE);
        if ($answer->locale !== null) $response = $response->withHeader('Content-Language', $answer->locale);
        if ($answer->fallback) $response = $response->withHeader('X-Content-Fallback', '1');
        if ($answer->missing !== []) $response = $response->withHeader('X-Content-Missing', implode(', ', $answer->missing));
        if (!$answer->draft && trim($request->getHeaderLine('If-None-Match')) === $answer->etag) return $response->withStatus(304);
        $response->getBody()->write($answer->body);
        return $response->withStatus(200);
    }
}
