<?php
declare(strict_types=1);

namespace Scutoons\Domain\Rigs;

use RuntimeException;
use Scutoons\Domain\ApiError;
use Scutoons\Infrastructure\AssetStorage\HttpClient;
use Scutoons\Infrastructure\Config\Settings;

/**
 * Instruments, presets and rigs are checked by the Rust core (#313, owner 2026-11-02: "the rigs are also fundamentally
 * rust modules running with the core and are universal"): the API keeps no rule of its own – it sends the document with
 * what it names, by value (a code rig's policy module as its descriptor, #414), to the build service's `POST /validate` (deck/build; deck-space rig/validate.rs, the code the
 * decks play with) and returns the core's problems unchanged. The service is the module compiler's (`MODULE_BUILD_URL`,
 * the shared secret `MODULE_BUILD_TOKEN` as `X-Build-Token`); without it nothing of these kinds reaches the catalog –
 * 503, never a silent pass. Drafts are saved without it (CatalogDocs::guardSave).
 */
final class CoreValidator
{
    public function __construct(private readonly Settings $settings, private readonly HttpClient $http)
    {
    }

    /**
     * The core's problems of $document as catalog entry $id of $kind (none = valid)
     * @param 'instruments'|'presets'|'rigs'|'device-presets'|'rig-presets'|'experiences'|'canvases'|'canvas-bundles'|'canvas-uses' $kind
     * @param list<mixed> $instruments the instruments it names, decoded with objects
     * @param list<mixed> $presets the presets it names and their ancestors (without itself), decoded with objects
     * @param list<mixed> $modules a code rig's policy module (#414): the descriptor of its `module:<id>` document, decoded with
     *        objects; sent as `modules` only when there is one (a declarative rig's request stays what #313 fixed)
     * @return list<string>
     */
    public function problems(string $kind, string $id, mixed $document, array $instruments, array $presets, array $modules = [], ?\stdClass $content = null): array
    {
        $url = rtrim($this->settings->get('MODULE_BUILD_URL'), '/');
        $token = $this->settings->get('MODULE_BUILD_TOKEN');
        if ($url === '' || $token === '') throw new ApiError(503, 'no_build_service', 'The build service that checks instruments, presets and rigs is not set up.');
        $request = ['kind' => $kind, 'id' => $id, 'document' => $document, 'instruments' => $instruments, 'presets' => $presets];
        if ($modules !== []) $request['modules'] = $modules;
        if ($content !== null) $request['content'] = $content;
        return $this->ask($url, $token, $request, "$kind $id");
    }

    /**
     * #90: the core's problems of a show and the whole tree under it (deck-show's `validate` and `resolve`)
     * @param list<mixed> $shows every show the tree names, by value, decoded with objects
     * @return list<string>
     */
    public function showProblems(string $id, mixed $document, array $shows): array
    {
        $url = rtrim($this->settings->get('MODULE_BUILD_URL'), '/');
        $token = $this->settings->get('MODULE_BUILD_TOKEN');
        if ($url === '' || $token === '') throw new ApiError(503, 'no_build_service', 'The build service that checks shows is not set up.');
        return $this->ask($url, $token, ['kind' => 'shows', 'id' => $id, 'document' => $document, 'shows' => $shows], "show $id");
    }

    /**
     * #243: the core's problems of a scene document `scene:<id>` – what a deck would refuse to load (deck-space
     * rig/validate.rs kind `scenes`: the document's form and id, the graph, the browser engine's split); the requests and
     * answers with module nodes: server/tests/fixtures/scenes/modules.json
     * @param list<mixed> $modules the descriptors of the modules its nodes name, sent as `modules` when there are any
     * @param ?\stdClass $content #815: scene-content's answer for its holders' rigs (Scenes::rigs), sent as `content` when
     *        there is one – the core resolves the holders with the rigs a deck plays
     * @param ?array<string, string> $files the kind of each resolved Library image reference, by file path
     * @return list<string>
     */
    public function sceneProblems(string $id, mixed $document, array $modules = [], ?\stdClass $content = null, ?array $files = null): array
    {
        $url = rtrim($this->settings->get('MODULE_BUILD_URL'), '/');
        $token = $this->settings->get('MODULE_BUILD_TOKEN');
        if ($url === '' || $token === '') throw new ApiError(503, 'no_build_service', 'The build service that checks scenes is not set up.');
        $request = ['kind' => 'scenes', 'id' => $id, 'document' => $document];
        if ($modules !== []) $request['modules'] = $modules;
        if ($content !== null) $request['content'] = $content;
        if ($files !== null) $request['files'] = (object) $files;
        return $this->ask($url, $token, $request, "scene $id");
    }

    /**
     * #504: the core's problems of a use `{ scene, with }` of scene `<id>` in a toon's book (deck-space rig/validate.rs kind
     * `uses`, scene_resolve.rs `Use::problems`: the scene and every filler in the book, each filler against its placeholder's
     * `fill`, the scene resolved with them); the requests and answers: server/tests/fixtures/scenes/uses.json
     * @param mixed $use the use as sent, decoded with objects
     * @param ?\stdClass $scene the scene's published document; null = none published (the core names it)
     * @param list<string> $book the references of the toon's address book
     * @param list<mixed> $modules the descriptors of the modules the scene's nodes name, sent when there are any
     * @return list<string>
     */
    public function useProblems(string $id, mixed $use, ?\stdClass $scene, array $book, array $modules = []): array
    {
        $url = rtrim($this->settings->get('MODULE_BUILD_URL'), '/');
        $token = $this->settings->get('MODULE_BUILD_TOKEN');
        if ($url === '' || $token === '') throw new ApiError(503, 'no_build_service', 'The build service that checks scenes is not set up.');
        $request = ['kind' => 'uses', 'id' => $id, 'document' => $use, 'scenes' => $scene !== null ? [$scene] : [], 'book' => $book];
        if ($modules !== []) $request['modules'] = $modules;
        return $this->ask($url, $token, $request, "a use of scene $id");
    }

    /**
     * #724: the core's problems of a model version's spots (deck-catalog spot.rs `Spots::problems`, kind `spots`): names,
     * doubles, hand edits of what the file does not have, a bone or node the model does not have – and, with the
     * descriptor of the module this model is the body of, its port spots against the module's ports; the requests and
     * answers: server/tests/fixtures/assets/spots.json
     * @param array<string, mixed> $spots the document as sent
     * @param list<mixed> $modules the module's descriptor, when the model is a module's body
     * @return list<string>
     */
    public function spotProblems(string $assetId, array $spots, array $modules = []): array
    {
        $url = rtrim($this->settings->get('MODULE_BUILD_URL'), '/');
        $token = $this->settings->get('MODULE_BUILD_TOKEN');
        if ($url === '' || $token === '') throw new ApiError(503, 'no_build_service', 'The build service that checks spots is not set up.');
        $request = ['kind' => 'spots', 'id' => $assetId, 'document' => $spots];
        if ($modules !== []) $request['modules'] = $modules;
        return $this->ask($url, $token, $request, "the spots of asset $assetId");
    }

    /**
     * #817: the core's problems of a model's or an animation's skeleton (deck-catalog skeleton.rs `Skeleton::problems`,
     * kind `skeleton`); the requests and answers: server/tests/fixtures/assets/skeletons.json
     * @return list<string>
     */
    public function skeletonProblems(string $assetId, object $skeleton): array
    {
        return $this->askService(['kind' => 'skeleton', 'id' => $assetId, 'document' => $skeleton], "the skeleton of asset $assetId", 'skeletons');
    }

    /**
     * #817: whether a character's idle plays on its model (deck-catalog skeleton.rs `FitCheck`, kind `animation-fit`: a
     * library animation's turned joints all in the model, or a clip of the model by name) – the one rule the creator's
     * picker and the stage ask too; the requests and answers: server/tests/fixtures/assets/skeletons.json
     * @param string $id what names the idle (`character:<id>/<persona>`)
     * @return list<string>
     */
    public function fitProblems(string $id, object $check): array
    {
        return $this->askService(['kind' => 'animation-fit', 'id' => $id, 'document' => $check], "the idle of $id", 'idles');
    }

    /**
     * @param array<string, mixed> $request
     * @return list<string>
     */
    private function askService(array $request, string $what, string $checks): array
    {
        $url = rtrim($this->settings->get('MODULE_BUILD_URL'), '/');
        $token = $this->settings->get('MODULE_BUILD_TOKEN');
        if ($url === '' || $token === '') throw new ApiError(503, 'no_build_service', "The build service that checks $checks is not set up.");
        return $this->ask($url, $token, $request, $what);
    }

    /**
     * @param array<string, mixed> $request
     * @return list<string>
     */
    private function ask(string $url, string $token, array $request, string $what): array
    {
        $body = (string) json_encode($request, JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_PRESERVE_ZERO_FRACTION);
        try {
            $response = $this->http->send('POST', "$url/validate", ['Content-Type' => 'application/json', 'X-Build-Token' => $token], $body);
        } catch (RuntimeException) {
            throw new ApiError(503, 'build_unavailable', 'The build service that checks instruments, presets and rigs does not answer – nothing was saved.');
        }
        $answer = json_decode($response['body'], true);
        $problems = is_array($answer) ? ($answer['problems'] ?? null) : null;
        if ($response['status'] === 200 && is_array($problems) && array_is_list($problems) && array_filter($problems, fn($p) => !is_string($p)) === []) {
            /** @var list<string> $problems */
            return $problems;
        }
        if ($response['status'] === 503) throw new ApiError(503, 'build_unavailable', 'The build service that checks instruments, presets and rigs is not available – nothing was saved.');
        throw new ApiError(502, 'build_failed', 'The build service answered ' . $response['status'] . ' to a check of ' . $what . '.');
    }
}
