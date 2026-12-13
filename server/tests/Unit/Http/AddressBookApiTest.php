<?php
declare(strict_types=1);

namespace Scutoons\Tests\Http;

use ParagonIE_Sodium_Compat;
use Psr\Http\Message\ResponseInterface;
use Scutoons\Domain\Auth\ApiTokens;
use Scutoons\Domain\Auth\Sessions;
use Scutoons\Domain\Content\EntityKey;
use Scutoons\Domain\Content\EntityStore;
use Scutoons\Domain\Decks\Decks;
use Scutoons\Domain\Roles\Roles;
use Scutoons\Generated\AddressBookTypes;
use Scutoons\Infrastructure\Clock\Clock;
use Scutoons\Infrastructure\Config\Settings;
use Scutoons\Kernel;
use Scutoons\Tests\TestCase;
use Slim\Psr7\Factory\ServerRequestFactory;

/**
 * GET /api/addresses/<toon> (#477): every addressable thing of a toon's catalog in the generated shape
 * (server/schema/api/address-book.schema.json) – read by the team (creator, admin, live) and approved decks, versioned by
 * the catalog it was built from (ETag, 304).
 */
final class AddressBookApiTest extends TestCase
{
    public function testTheDocument(): void
    {
        $this->catalog();
        [$creator] = $this->session([Roles::CREATOR], 'creator@scutoons.test');
        $r = $this->request('/api/addresses/catpope', $creator);
        self::assertSame(200, $r->getStatusCode(), (string) $r->getBody());
        $book = self::json($r);
        self::assertSame(AddressBookTypes::FORMAT, $book['address_book']);
        self::assertSame(['catpope', 'en'], [$book['toon'], $book['source']], 'the toon\'s source language');
        self::assertSame('"' . $book['version'] . '"', $r->getHeaderLine('ETag'));
        self::assertMatchesRegularExpression('/"labels":\{\}/', (string) $r->getBody(), 'an empty label map stays an object');
        $by = array_column($book['entries'], null, 'ref');
        // every key of the shape, nothing else (the generated PHP shape is what PHPStan checks; this is the wire)
        foreach ($book['entries'] as $e) {
            self::assertSame([], array_diff(array_keys($e), ['ref', 'address', 'kind', 'name', 'parent', 'labels', 'origin', 'moods', 'set', 'spot', 'version']), $e['ref']);
            self::assertContains($e['kind'], AddressBookTypes::ADDRESS_KIND);
            self::assertContains($e['origin']['state'], AddressBookTypes::ORIGIN_STATE);
            // an address only where a receiver of the kind exists, and then the reference's text (decisions/deck.md [address])
            $addressed = in_array($e['kind'], ['character', 'persona', 'look', 'item', 'scene'], true);
            self::assertSame($addressed ? $e['ref'] : null, $e['address'] ?? null, $e['ref']);
        }
        // characters: the cast (season order), then own_toon; the removed one and the other toon's are not in it
        $characters = array_values(array_filter($book['entries'], fn(array $e) => $e['kind'] === 'character'));
        self::assertSame(['character:catpope', 'character:boy', 'character:crow'], array_column($characters, 'ref'));
        self::assertSame(['address' => 'character:catpope', 'kind' => 'character', 'name' => 'catpope', 'labels' => ['de' => 'Katzenpapst', 'en' => 'Cat Pope'], 'origin' => ['key' => 'character:catpope', 'state' => 'published']],
            array_diff_key($by['character:catpope'], ['ref' => 1]));
        self::assertSame(['ref' => 'character:catpope.human', 'address' => 'character:catpope.human', 'kind' => 'persona', 'name' => 'human', 'parent' => 'character:catpope', 'labels' => ['de' => 'Mensch', 'en' => 'human']],
            array_diff_key($by['character:catpope.human'], ['origin' => 1]));
        self::assertSame(['ref' => 'character:catpope.human.helmet', 'address' => 'character:catpope.human.helmet', 'kind' => 'look', 'name' => 'helmet', 'parent' => 'character:catpope.human', 'moods' => ['neutral', 'happy']],
            array_diff_key($by['character:catpope.human.helmet'], ['origin' => 1, 'labels' => 1]));
        self::assertSame('draft', $by['character:boy']['origin']['state'], 'a newer draft: the draft is the entry');
        self::assertSame(['de' => 'Junge (neu)'], $by['character:boy']['labels']);
        self::assertArrayNotHasKey('character:ghost', $by, 'removed');
        self::assertArrayNotHasKey('character:mouse', $by, 'another toon\'s');
        // locations: the places whose toons hold it
        self::assertSame(['location:dom'], array_column(array_filter($book['entries'], fn(array $e) => $e['kind'] === 'location'), 'ref'));
        self::assertSame(['key' => 'place:dom', 'state' => 'published'], $by['location:dom']['origin']);
        // regions: the world map's, every toon's (migrate); the removed one is not in it
        self::assertSame(['region:hills'], array_column(array_values(array_filter($book['entries'], fn(array $e) => $e['kind'] === 'region')), 'ref'));
        self::assertSame(['hills', ['de' => 'Hügel'], ['key' => 'region:hills', 'state' => 'published']], [$by['region:hills']['name'], $by['region:hills']['labels'], $by['region:hills']['origin']]);
        // items: the toon's and the shared ones (the fixture catalog: catpope's and no toon's)
        self::assertSame(['de' => 'Kamera', 'en' => 'Camera'], $by['item:camera']['labels']);
        self::assertArrayHasKey('item:scutoons_tshirt', $by, 'a shared item');
        // chapters by number, each followed by its webtoon scenes (an id once; an id that isn't slug-safe is left out; the
        // last one's id is made by scenesOf, scene-5), then the variables of the one save game
        $chapters = array_values(array_filter($book['entries'], fn(array $e) => in_array($e['kind'], ['chapter', 'group'], true)));
        self::assertSame(['chapter:2', 'chapter:2.intro', 'chapter:2.das-ende', 'chapter:2.scene-5', 'chapter:10'], array_column($chapters, 'ref'));
        self::assertSame(['2', ['de' => 'Zwei']], [$by['chapter:2']['name'], $by['chapter:2']['labels']]);
        self::assertSame(['kind' => 'group', 'name' => 'das-ende', 'parent' => 'chapter:2', 'labels' => [], 'origin' => ['key' => 'chapter:catpope:2', 'state' => 'published']],
            array_diff_key($by['chapter:2.das-ende'], ['ref' => 1]), 'the name is the id as a jump stores it');
        $variables = array_values(array_filter($book['entries'], fn(array $e) => $e['kind'] === 'variable'));
        self::assertSame(array_fill(0, count($variables), 'variable'), array_column(array_slice($book['entries'], -count($variables)), 'kind'), 'variables last');
        self::assertSame(['variable:catpope.coins' => 'coins', 'variable:global.stars' => 'global.stars', 'variable:toptoy.luck' => 'toptoy.luck'],
            array_column($variables, 'name', 'ref'), 'as written in this toon');
        self::assertSame(['key' => 'toon:toptoy', 'state' => 'published'], $by['variable:toptoy.luck']['origin']);
        // what else a jump reaches (slice D): the seasons by number, the toon's products (the fixture catalog's are all
        // catpope's; a product's one name stands under the source language), every toon with this one first – references
        $refs = fn(array $book, string $kind) => array_column(array_values(array_filter($book['entries'], fn(array $e) => $e['kind'] === $kind)), 'ref');
        self::assertSame(['season:1', 'season:2'], $refs($book, 'season'));
        self::assertSame(['1', ['de' => 'Staffel Eins'], 'published'], [$by['season:1']['name'], $by['season:1']['labels'], $by['season:1']['origin']['state']]);
        self::assertSame('draft', $by['season:2']['origin']['state']);
        self::assertSame(['en' => 'Cat Pope Dago Hoodie'], $by['product:dago_hoodie']['labels']);
        self::assertSame(['product', 'dago_hoodie'], [$by['product:dago_hoodie']['kind'], $by['product:dago_hoodie']['name']]);
        self::assertSame(['toon:catpope', 'toon:toptoy'], $refs($book, 'toon'));
        self::assertSame(['toptoy', ['de' => 'Top Toy']], [$by['toon:toptoy']['name'], $by['toon:toptoy']['labels']]);

        // the other toon: only the shared items, its own character; the same variables, as written there
        $other = self::json($this->request('/api/addresses/toptoy', $creator));
        self::assertSame(['character:mouse'], array_column(array_filter($other['entries'], fn(array $e) => $e['kind'] === 'character'), 'ref'));
        self::assertNotContains('item:camera', array_column($other['entries'], 'ref'));
        $otherVariables = array_column(array_filter($other['entries'], fn(array $e) => $e['kind'] === 'variable'), 'name', 'ref');
        self::assertSame(['catpope.coins', 'luck'], [$otherVariables['variable:catpope.coins'], $otherVariables['variable:toptoy.luck']]);
        self::assertSame([[], [], ['toon:toptoy', 'toon:catpope']], [$refs($other, 'season'), $refs($other, 'product'), $refs($other, 'toon')], 'its own toon first');
    }

    public function testTheVersionIsTheCatalogs(): void
    {
        $this->catalog();
        [$creator] = $this->session([Roles::CREATOR], 'creator@scutoons.test');
        $first = $this->request('/api/addresses/catpope', $creator);
        $etag = $first->getHeaderLine('ETag');
        $again = $this->request('/api/addresses/catpope', $creator, ['If-None-Match' => $etag]);
        self::assertSame([304, '', $etag], [$again->getStatusCode(), (string) $again->getBody(), $again->getHeaderLine('ETag')]);
        self::assertSame($etag, $this->request('/api/addresses/catpope', $creator)->getHeaderLine('ETag'), 'unchanged: the same version');
        // a saved character changes it, and the new document has the change
        $this->store('character:catpope', ['name' => ['de' => 'Papst'], 'color' => 'red', 'personas' => []], false);
        $changed = $this->request('/api/addresses/catpope', $creator, ['If-None-Match' => $etag]);
        self::assertSame(200, $changed->getStatusCode());
        self::assertNotSame($etag, $changed->getHeaderLine('ETag'));
        $by = array_column(self::json($changed)['entries'], null, 'ref');
        self::assertSame(['de' => 'Papst'], $by['character:catpope']['labels']);
        self::assertArrayNotHasKey('character:catpope.human', $by);
        // a variable another toon sets (one save game) changes it too
        $before = $changed->getHeaderLine('ETag');
        $this->store('chapter:toptoy:2', ['number' => 2, 'scenes' => self::scenesOf([['id' => 'a', 'events' => [['type' => 'setVariable', 'params' => ['variable' => 'global.moons', 'value' => '1']]]]])], false);
        $moons = $this->request('/api/addresses/catpope', $creator, ['If-None-Match' => $before]);
        self::assertSame(200, $moons->getStatusCode());
        self::assertContains('variable:global.moons', array_column(self::json($moons)['entries'], 'ref'));
    }

    /**
     * #487: the deck scenes a toon's book lists – published only (a draft never leaves the editor), only for the toons its
     * `toons` names (none = in no book); `scene` is the deck scene only, never a chapter's group
     */
    public function testScenes(): void
    {
        $this->catalog();
        [$creator] = $this->session([Roles::CREATOR], 'creator@scutoons.test');
        $space = ['id' => 'space', 'kind' => 'space', 'set' => 'cathedral', 'spot' => 'spot_altar'];
        $scene = fn(string $id, array $toons, string $name, array $nodes = [], int $version = 1) => ['format' => 2, 'id' => $id, 'version' => $version, 'toons' => $toons, 'stage' => ['name' => $name], 'node' => $nodes, 'link' => []];
        $this->store('scene:nave', $scene('nave', ['catpope', 'toptoy'], 'Nave', [['id' => 'drone', 'kind' => 'osc'], $space], 2));
        $this->store('scene:nave', $scene('nave', ['catpope'], 'Nave (new)', [], 3), false);
        $this->store('scene:aisle', $scene('aisle', ['catpope'], 'Aisle with crows'), false);
        $this->store('scene:loose', $scene('loose', [], 'No toon'));
        $this->store('scene:shop', $scene('shop', ['toptoy'], 'untitled'));
        $refs = fn(array $book) => array_column(array_values(array_filter($book['entries'], fn(array $e) => $e['kind'] === 'scene')), 'ref');
        $first = $this->request('/api/addresses/catpope', $creator);
        $book = self::json($first);
        self::assertSame(['scene:loose', 'scene:nave'], $refs($book), 'the draft is in no book; a scene with no toons is a template, in every book (#509)');
        $by = array_column($book['entries'], null, 'ref');
        self::assertSame(['ref' => 'scene:nave', 'address' => 'scene:nave', 'kind' => 'scene', 'name' => 'nave', 'labels' => ['en' => 'Nave'], 'origin' => ['key' => 'scene:nave', 'state' => 'published'], 'set' => 'cathedral', 'spot' => 'spot_altar', 'version' => 2, 'aims' => ['spot:spot_altar']],
            $by['scene:nave'], 'the published version, not the newer draft: its name under the source language, its set, spot and version, what it can be aimed at (#680)');
        self::assertSame('variable', $book['entries'][count($book['entries']) - 1]['kind'], 'scenes before the variables');
        self::assertNotContains('scene', array_column(array_filter($book['entries'], fn(array $e) => str_starts_with($e['ref'], 'chapter:')), 'kind'), 'a chapter\'s group is never a scene');
        // the other toon: its own and the shared one; `untitled` is no name, a scene without a space node has no set
        $other = self::json($this->request('/api/addresses/toptoy', $creator));
        self::assertSame(['scene:loose', 'scene:nave', 'scene:shop'], $refs($other));
        $shop = array_column($other['entries'], null, 'ref')['scene:shop'];
        self::assertSame([[], 1], [$shop['labels'], $shop['version']]);
        self::assertArrayNotHasKey('set', $shop);

        // publishing a scene changes the version (the ETag), and the book lists it
        $etag = $first->getHeaderLine('ETag');
        self::assertSame(304, $this->request('/api/addresses/catpope', $creator, ['If-None-Match' => $etag])->getStatusCode());
        $this->get(EntityStore::class)->publish('scene:aisle', null);
        $published = $this->request('/api/addresses/catpope', $creator, ['If-None-Match' => $etag]);
        self::assertSame(200, $published->getStatusCode());
        self::assertNotSame($etag, $published->getHeaderLine('ETag'));
        self::assertSame(['scene:aisle', 'scene:loose', 'scene:nave'], $refs(self::json($published)), 'by id');
        // publishing the newer draft of nave: its new version, and it leaves toptoy's book
        $this->get(EntityStore::class)->publish('scene:nave', null);
        $by = array_column(self::json($this->request('/api/addresses/catpope', $creator))['entries'], null, 'ref');
        self::assertSame([['en' => 'Nave (new)'], 3], [$by['scene:nave']['labels'], $by['scene:nave']['version']]);
        self::assertArrayNotHasKey('set', $by['scene:nave']);
        self::assertSame(['scene:loose', 'scene:shop'], $refs(self::json($this->request('/api/addresses/toptoy', $creator))));
        // unpublished: out of the book again
        $before = $this->request('/api/addresses/catpope', $creator)->getHeaderLine('ETag');
        $this->get(EntityStore::class)->unpublish('scene:aisle');
        $after = $this->request('/api/addresses/catpope', $creator, ['If-None-Match' => $before]);
        self::assertSame(200, $after->getStatusCode());
        self::assertSame(['scene:loose', 'scene:nave'], $refs(self::json($after)));
    }

    /**
     * #504 / #509: the book agrees with the core on the shared vectors (server/tests/fixtures/scenes/book-entries.json, written
     * by deck-space's `is_template` / `placeholders`): a template (no toon) is in every toon's book, a toon's scene only in
     * its own; each entry's `placeholders` are the core's (absent when it has none), its `aims` the core's (#680)
     */
    public function testTheBookAgreesWithTheCore(): void
    {
        $this->catalog();
        [$creator] = $this->session([Roles::CREATOR], 'creator@scutoons.test');
        $dir = self::root() . '/tests/fixtures/scenes';
        $cases = (array) json_decode((string) file_get_contents("$dir/book-entries.json"), true)['cases'];
        foreach ($cases as $case) {
            $doc = isset($case['file']) ? (array) json_decode((string) file_get_contents("$dir/{$case['file']}"), true) : $case['scene'];
            $this->store("scene:{$doc['id']}", ['version' => 1] + $doc);
        }
        foreach (['catpope', 'toptoy'] as $toon) {
            $by = array_column(array_values(array_filter(self::json($this->request("/api/addresses/$toon", $creator))['entries'], fn(array $e) => $e['kind'] === 'scene')), null, 'ref');
            foreach ($cases as $case) {
                $doc = isset($case['file']) ? (array) json_decode((string) file_get_contents("$dir/{$case['file']}"), true) : $case['scene'];
                $ref = "scene:{$doc['id']}";
                $listed = $case['template'] || in_array($toon, $doc['toons'], true);
                self::assertSame($listed, isset($by[$ref]), "$toon: {$case['name']}");
                if ($listed) self::assertEquals($case['placeholders'], $by[$ref]['placeholders'] ?? [], "$toon: {$case['name']}");
                if ($listed) self::assertSame($case['aims'], $by[$ref]['aims'] ?? null, "$toon: {$case['name']}: aims (#680)");
            }
        }
    }

    /**
     * #708: several toons' books in one answer – what every one holds alike once (regions, toons, templates, variables, the
     * shared items), a section per toon with the rest of its own book, the home first; one version over all of them
     */
    public function testSeveralToonsInOneRequest(): void
    {
        $this->catalog();
        $scene = fn(string $id, array $toons) => ['format' => 2, 'id' => $id, 'version' => 1, 'toons' => $toons, 'stage' => ['name' => ucfirst($id)], 'node' => [], 'link' => []];
        $this->store('scene:nave', $scene('nave', ['catpope']));
        $this->store('scene:duet', $scene('duet', ['catpope', 'toptoy']));
        $this->store('scene:solo', $scene('solo', []));
        [$creator] = $this->session([Roles::CREATOR], 'creator@scutoons.test');
        $r = $this->request('/api/addresses?toons=catpope,toptoy', $creator);
        self::assertSame(200, $r->getStatusCode(), (string) $r->getBody());
        $books = self::json($r);
        self::assertSame([AddressBookTypes::FORMAT, ['catpope', 'toptoy']], [$books['address_book'], $books['toons']]);
        self::assertSame('"' . $books['version'] . '"', $r->getHeaderLine('ETag'));
        self::assertSame([['catpope', 'en'], ['toptoy', 'de']], array_map(fn(array $b) => [$b['toon'], $b['source']], $books['books']));
        $shared = array_column($books['shared'], 'ref');
        foreach (['region:hills', 'toon:catpope', 'toon:toptoy', 'scene:solo', 'item:scutoons_tshirt', 'variable:global.stars'] as $ref) self::assertContains($ref, $shared);
        self::assertSame(['toon:catpope', 'toon:toptoy'], array_values(array_filter($shared, fn(string $s) => str_starts_with($s, 'toon:'))), 'the home first');
        self::assertSame('coins', array_column($books['shared'], 'name', 'ref')['variable:catpope.coins'], 'as the home writes it');
        [$cat, $top] = [array_column($books['books'][0]['entries'], 'ref'), array_column($books['books'][1]['entries'], 'ref')];
        self::assertSame([], array_intersect($shared, array_merge($cat, $top)), 'a shared entry is in no section');
        foreach (['character:catpope', 'item:camera', 'chapter:2', 'scene:nave', 'scene:duet', 'location:dom'] as $ref) self::assertContains($ref, $cat);
        foreach (['character:mouse', 'chapter:1', 'scene:duet', 'location:shop'] as $ref) self::assertContains($ref, $top);
        self::assertNotContains('scene:nave', $top);
        self::assertNotContains('character:mouse', $cat);
        // each toon's own book is its section and the shared entries, the same order
        foreach (['catpope' => $cat, 'toptoy' => $top] as $toon => $section) {
            $one = array_column(self::json($this->request("/api/addresses/$toon", $creator))['entries'], 'ref');
            self::assertSame($one, array_values(array_filter($one, fn(string $ref) => in_array($ref, array_merge($section, $shared), true))));
            self::assertEqualsCanonicalizing($one, array_merge($section, $shared), $toon);
        }
        // the same version again: 304; the order asked is part of it (the home differs)
        $again = $this->request('/api/addresses?toons=catpope,toptoy', $creator, ['If-None-Match' => $r->getHeaderLine('ETag')]);
        self::assertSame(304, $again->getStatusCode());
        $swapped = $this->request('/api/addresses?toons=toptoy,catpope', $creator);
        self::assertSame(['toptoy', 'catpope'], self::json($swapped)['toons']);
        self::assertNotSame($r->getHeaderLine('ETag'), $swapped->getHeaderLine('ETag'));
        // a change in one toon changes the one version
        $this->store('character:mouse', ['name' => ['de' => 'Maus (neu)'], 'color' => 'yellow', 'own_toon' => 'toptoy', 'personas' => []], false);
        self::assertSame(200, $this->request('/api/addresses?toons=catpope,toptoy', $creator, ['If-None-Match' => $r->getHeaderLine('ETag')])->getStatusCode());
        // one toon is a book of one section; asked wrong: why
        self::assertSame(['catpope'], array_column(self::json($this->request('/api/addresses?toons=catpope', $creator))['books'], 'toon'));
        foreach (['/api/addresses', '/api/addresses?toons=', '/api/addresses?toons=Cat%20Pope', '/api/addresses?toons=a,b,c,d,e,f,g,h,i'] as $bad) {
            self::assertSame([400, 'invalid_toons'], [$this->request($bad, $creator)->getStatusCode(), self::json($this->request($bad, $creator))['error'] ?? null], $bad);
        }
        $unknown = $this->request('/api/addresses?toons=catpope,nope', $creator);
        self::assertSame([404, 'unknown_toon'], [$unknown->getStatusCode(), self::json($unknown)['error'] ?? null]);
        self::assertStringContainsString('nope', (string) $unknown->getBody());
        [$member] = $this->session([], 'reader@scutoons.test');
        self::assertSame(403, $this->request('/api/addresses?toons=catpope', $member)->getStatusCode());
    }

    public function testWhoReadsIt(): void
    {
        $this->catalog();
        $path = '/api/addresses/catpope';
        self::assertSame(401, $this->request($path)->getStatusCode());
        [$member] = $this->session([], 'reader@scutoons.test');
        self::assertSame([403, 'forbidden'], [$this->request($path, $member)->getStatusCode(), self::json($this->request($path, $member))['error'] ?? null]);
        foreach ([Roles::CREATOR, Roles::ADMIN, Roles::LIVE] as $role) {
            [$headers] = $this->session([$role], "$role@scutoons.test");
            self::assertSame(200, $this->request($path, $headers)->getStatusCode(), $role);
        }
        // an approved deck reads it with its own token (its member needs no role, as for show media)
        $deck = $this->deck($member);
        self::assertSame(200, $this->request($path, $deck)->getStatusCode());
        // an AI connection acts with its member's roles (only creators and the like have one)
        [$creator, $creatorUser] = $this->session([Roles::CREATOR], 'writer@scutoons.test');
        $ai = ['Authorization' => 'Bearer ' . $this->get(ApiTokens::class)->create($creatorUser, 'a script')['token']];
        self::assertSame(200, $this->request($path, $ai)->getStatusCode());
        self::assertSame([404, 'unknown_toon'], [$this->request('/api/addresses/nope', $creator)->getStatusCode(), self::json($this->request('/api/addresses/nope', $creator))['error'] ?? null]);
    }

    /**
     * #707 (decisions/deck.md D2 of the scenes epic): the story events and choice questions are `event:<id>` – a reference,
     * after their chapter's webtoon scenes, from the newest chapter (drafts included), a question with the options of its published
     * version; in the book of a content editor and of the `live` role, none in a reader's (a deck paired by a reader)
     */
    public function testEvents(): void
    {
        $this->catalog();
        $message = fn(string $id, string $character, array $text) => ['id' => $id, 'type' => 'showMessage', 'params' => ['character' => $character, 'text' => $text]];
        $choice = fn(string $id, array $label) => ['id' => $id, 'type' => 'addChoice', 'params' => ['label' => $label]];
        $groups = [
            ['id' => 'start', 'events' => [
                $message('e1hello', 'catpope', ['en' => 'Hello there', 'de' => 'Hallo']),
                ['id' => 'e2join', 'type' => 'joinScene', 'params' => ['characters' => [['character' => 'boy'], ['name' => 'crow']]]],
                $choice('e3left', ['en' => 'Left', 'de' => 'Links']),
                ['type' => 'addChoice', 'params' => ['label' => ['en' => 'Right']]],
                ['id' => 'e4which', 'type' => 'showChoices', 'params' => []],
            ]],
            ['id' => 'Not a slug!', 'slices' => [['events' => [['id' => 'e5slice', 'type' => 'fx', 'params' => []], ['type' => 'fx', 'params' => []]]]]],
        ];
        $this->store('chapter:catpope:3', ['number' => 3, 'title' => ['en' => 'Three'], 'scenes' => self::scenesOf($groups)]);
        // a newer draft: one more event, and a question changed only in the draft (its options stay the published ones)
        $groups[0]['events'][] = $message('e6draft', 'catpope', ['en' => 'Only a draft']);
        $groups[0]['events'][2] = $choice('e3left', ['en' => 'Left (new)']);
        $this->store('chapter:catpope:3', ['number' => 3, 'title' => ['en' => 'Three'], 'scenes' => self::scenesOf($groups)], false);
        // the same id again in a later chapter: listed once, where it comes first; another toon's events are not in this book
        $this->store('chapter:catpope:4', ['number' => 4, 'scenes' => self::scenesOf([['id' => 'x', 'events' => [$message('e1hello', 'boy', ['en' => 'again']), $message('e7four', 'boy', ['en' => str_repeat('a', 90)])]]])]);
        $this->store('chapter:toptoy:1', ['number' => 1, 'scenes' => self::scenesOf([['id' => 'start', 'events' => [$message('e9mouse', 'mouse', ['de' => 'Piep'])]]])], false);

        $events = fn(array $book) => array_column(array_values(array_filter($book['entries'], fn(array $e) => $e['kind'] === 'event')), null, 'ref');
        [$creator] = $this->session([Roles::CREATOR], 'creator@scutoons.test');
        $r = $this->request('/api/addresses/catpope', $creator);
        self::assertSame(200, $r->getStatusCode(), (string) $r->getBody());
        $book = self::json($r);
        $by = $events($book);
        self::assertSame(['event:e1hello', 'event:e2join', 'event:e3left', 'event:e4which', 'event:e6draft', 'event:e5slice', 'event:e7four'], array_keys($by), 'with an id, once, in document order; drafts included');
        self::assertSame(['ref' => 'event:e1hello', 'kind' => 'event', 'name' => 'e1hello', 'parent' => 'chapter:3.start', 'labels' => [], 'origin' => ['key' => 'chapter:catpope:3', 'state' => 'draft'], 'type' => 'showMessage', 'characters' => ['character:catpope'], 'excerpt' => 'Hello there'],
            $by['event:e1hello'], 'a reference (no address), under its group; its chapter\'s draft');
        self::assertMatchesRegularExpression('/"ref":"event:e1hello"[^}]*"labels":\{\}/', (string) $r->getBody(), 'an empty label map stays an object');
        self::assertSame(['character:boy', 'character:crow'], $by['event:e2join']['characters']);
        self::assertArrayNotHasKey('excerpt', $by['event:e2join']);
        self::assertSame(['type' => 'showChoices', 'options' => [['id' => 'e3left', 'label' => ['en' => 'Left', 'de' => 'Links']], ['label' => ['en' => 'Right']]]],
            array_intersect_key($by['event:e4which'], ['type' => 1, 'options' => 1, 'characters' => 1]), 'a choice question: its own type, the published version\'s options');
        self::assertSame('chapter:3', $by['event:e5slice']['parent'], 'a group the book does not list: the chapter');
        self::assertArrayNotHasKey('options', $by['event:e6draft']);
        self::assertSame(['chapter:catpope:4', 'published', 81], [$by['event:e7four']['origin']['key'], $by['event:e7four']['origin']['state'], mb_strlen($by['event:e7four']['excerpt'])]);
        $refs = array_column($book['entries'], 'ref');
        self::assertSame(array_search('chapter:3.start', $refs, true) + 1, array_search('event:e1hello', $refs, true), 'after its chapter\'s groups');
        self::assertLessThan(array_search('chapter:4', $refs, true), array_search('event:e6draft', $refs, true));
        foreach ($by as $e) self::assertArrayNotHasKey('address', $e);
        self::assertSame(['event:e9mouse'], array_keys($events(self::json($this->request('/api/addresses/toptoy', $creator)))), 'each toon its own');

        // live sees them too, and a deck of a live member; the reader's deck reads a book without events (another version)
        [$live] = $this->session([Roles::LIVE], 'live@scutoons.test');
        self::assertSame(array_keys($by), array_keys($events(self::json($this->request('/api/addresses/catpope', $live)))));
        self::assertSame(array_keys($by), array_keys($events(self::json($this->request('/api/addresses/catpope', $this->deck($live))))));
        [$reader] = $this->session([], 'reader@scutoons.test');
        self::assertSame(403, $this->request('/api/addresses/catpope', $reader)->getStatusCode(), 'a reader reads no book at all');
        $readerDeck = $this->deck($reader);
        $plain = $this->request('/api/addresses/catpope', $readerDeck);
        self::assertSame(200, $plain->getStatusCode());
        self::assertSame([], $events(self::json($plain)), 'a reader\'s book has none');
        self::assertNotSame($r->getHeaderLine('ETag'), $plain->getHeaderLine('ETag'));
        self::assertSame(200, $this->request('/api/addresses/catpope', $readerDeck, ['If-None-Match' => $r->getHeaderLine('ETag')])->getStatusCode(), 'the team\'s version is not the reader\'s');
        self::assertSame(array_values(array_filter($refs, fn(string $ref) => !str_starts_with($ref, 'event:'))), array_column(self::json($plain)['entries'], 'ref'), 'otherwise the same book');

        // several toons: each toon's events in its own section, none shared; none for the reader's deck
        $books = self::json($this->request('/api/addresses?toons=catpope,toptoy', $creator));
        self::assertSame([], array_filter($books['shared'], fn(array $e) => $e['kind'] === 'event'));
        self::assertSame([array_keys($by), ['event:e9mouse']], array_map(fn(array $s) => array_keys($events($s)), $books['books']));
        $readerBooks = self::json($this->request('/api/addresses?toons=catpope,toptoy', $readerDeck));
        self::assertSame([[], []], array_map(fn(array $s) => array_keys($events($s)), $readerBooks['books']));
        // a newly published question changes the version, and its options are the new ones
        $before = $r->getHeaderLine('ETag');
        $this->get(EntityStore::class)->publish('chapter:catpope:3', null);
        $after = $this->request('/api/addresses/catpope', $creator, ['If-None-Match' => $before]);
        self::assertSame(200, $after->getStatusCode());
        $now = $events(self::json($after));
        self::assertSame([['id' => 'e3left', 'label' => ['en' => 'Left (new)']], ['label' => ['en' => 'Right']]], $now['event:e4which']['options']);
        self::assertSame('published', $now['event:e6draft']['origin']['state']);
    }

    /** A small catalog: two toons, characters (cast, own toon, a draft, a removed one), places, chapters */
    private function catalog(): void
    {
        $look = fn(string $id, array $moods, bool $default = false) => ['id' => $id] + ($default ? ['default' => true] : [])
            + ['images' => array_fill_keys($moods, ['portrait' => "p/$id.webp"])];
        $this->store('toon:catpope', ['id' => 'catpope', 'sourceLanguage' => 'en', 'languages' => ['de', 'en'], 'title' => ['de' => 'Katzenpapst', 'en' => 'Cat Pope']]);
        $this->store('toon:toptoy', ['id' => 'toptoy', 'title' => ['de' => 'Top Toy']]);
        $this->store('cast:catpope', ['seasons' => ['2' => [['character' => 'boy', 'personas' => ['regular']]], '1' => [['character' => 'catpope', 'personas' => ['regular', 'human']], ['character' => 'ghost', 'personas' => ['regular']]]]]);
        $this->store('character:catpope', ['name' => ['de' => 'Katzenpapst', 'en' => 'Cat Pope'], 'color' => 'blue', 'personas' => [
            ['id' => 'regular', 'looks' => [$look('default', ['neutral'], true)]],
            ['id' => 'human', 'label' => ['de' => 'Mensch', 'en' => 'human'], 'looks' => [$look('default', ['neutral'], true), $look('helmet', ['neutral', 'happy'])]],
        ]]);
        $this->store('character:boy', ['name' => ['de' => 'Junge'], 'color' => 'green', 'personas' => [['id' => 'regular', 'looks' => [$look('default', [])]]]]);
        $this->store('character:boy', ['name' => ['de' => 'Junge (neu)'], 'color' => 'green', 'personas' => [['id' => 'regular', 'looks' => [$look('default', [])]]]], false);
        $this->store('character:ghost', ['removed' => true, 'name' => ['de' => 'Geist'], 'color' => 'white', 'personas' => []]);
        $this->store('character:crow', ['name' => ['de' => 'Krähe'], 'color' => 'black', 'own_toon' => 'catpope', 'personas' => []]);
        $this->store('character:mouse', ['name' => ['de' => 'Maus'], 'color' => 'yellow', 'own_toon' => 'toptoy', 'personas' => []]);
        $this->store('place:dom', ['name' => ['de' => 'Dom'], 'toons' => ['catpope'], 'x' => 1, 'y' => 2]);
        $this->store('place:shop', ['name' => ['de' => 'Laden'], 'toons' => ['toptoy'], 'x' => 1, 'y' => 2]);
        $this->store('place:gone', ['removed' => true, 'name' => ['de' => 'Weg'], 'toons' => ['catpope'], 'x' => 1, 'y' => 2]);
        $this->store('region:hills', ['name' => ['de' => 'Hügel'], 'cells' => [[0, 0]]]);
        $this->store('region:sunk', ['removed' => true, 'name' => ['de' => 'Versunken'], 'cells' => []]);
        $this->store('season:catpope:2', ['number' => 2, 'title' => ['de' => 'Staffel Zwei'], 'sequence' => []], false);
        $this->store('season:catpope:1', ['number' => 1, 'title' => ['de' => 'Staffel Eins'], 'sequence' => []]);
        $this->store('chapter:catpope:10', ['number' => 10, 'title' => ['de' => 'Zehn'], 'scenes' => self::scenesOf([])]);
        $set = fn(string $variable) => ['type' => 'setVariable', 'params' => ['variable' => $variable, 'value' => '1']];
        $this->store('chapter:catpope:2', ['number' => 2, 'title' => ['de' => 'Zwei'], 'scenes' => self::scenesOf([
            ['id' => 'intro', 'events' => [$set('coins')]],
            ['id' => 'das-ende'],
            ['id' => 'Das Ende?'],
            ['id' => 'intro'],
            ['events' => [$set('global.stars')]],
        ])]);
        $this->store('chapter:toptoy:1', ['number' => 1, 'title' => ['de' => 'Eins'], 'scenes' => self::scenesOf([['id' => 'start', 'events' => [$set('luck')]]])]);
    }

    /** @param array<mixed> $doc */
    private function store(string $key, array $doc, bool $publish = true): void
    {
        $store = $this->get(EntityStore::class);
        $json = (string) json_encode($doc, JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE);
        if ($publish) $store->insertPublished(EntityKey::parse($key), $json, null);
        else $store->insert(EntityKey::parse($key), $json, null, 'draft', null);
    }

    /**
     * @param array<string, string> $headers
     * @param array<string, string> $more
     */
    private function request(string $uri, array $headers = [], array $more = [], string $method = 'GET', mixed $body = null): ResponseInterface
    {
        $request = (new ServerRequestFactory())->createServerRequest($method, "http://localhost$uri", ['REMOTE_ADDR' => '127.0.0.1']);
        foreach ($headers + $more as $name => $value) $request = $request->withHeader($name, $value);
        if ($body !== null) {
            $request->getBody()->write((string) json_encode($body));
            $request->getBody()->rewind();
            $request = $request->withHeader('Content-Type', 'application/json');
        }
        $container = Kernel::container(Settings::fixed(self::root(), $this->settings()));
        $container->set(Clock::class, $this->clock);
        return Kernel::app($container)->handle($request);
    }

    /** @return array<string, mixed> */
    private static function json(ResponseInterface $response): array
    {
        return (array) json_decode((string) $response->getBody(), true);
    }

    /**
     * @param list<string> $roles
     * @return array{array<string, string>, array<string, mixed>} the session header + the user
     */
    private function session(array $roles, string $email): array
    {
        $user = $this->user($email);
        foreach ($roles as $role) $this->get(Roles::class)->grant((string) $user['id'], $role);
        return [['Authorization' => 'Bearer ' . $this->get(Sessions::class)->create((string) $user['id'])], $user];
    }

    /**
     * A deck paired by $member (the handshake, as DeckMediaApiTest) → its bearer header
     * @param array<string, string> $member
     * @return array<string, string>
     */
    private function deck(array $member): array
    {
        $pair = ParagonIE_Sodium_Compat::crypto_sign_keypair();
        $public = bin2hex(ParagonIE_Sodium_Compat::crypto_sign_publickey($pair));
        $r = $this->request('/api/decks/request', [], [], 'POST', ['public_key' => $public, 'build' => 's7', 'class' => 'web', 'hostname' => 'browser']);
        $code = (string) self::json($r)['deck']['code'];
        self::assertSame(200, $this->request('/api/me/decks/approve', $member, [], 'POST', ['code' => $code])->getStatusCode());
        $challenge = (string) self::json($this->request('/api/decks/challenge', [], [], 'POST', ['public_key' => $public]))['deck']['challenge'];
        $signature = bin2hex(ParagonIE_Sodium_Compat::crypto_sign_detached(Decks::SIGNED_PREFIX . $challenge . ':' . $public, ParagonIE_Sodium_Compat::crypto_sign_secretkey($pair)));
        $t = $this->request('/api/decks/token', [], [], 'POST', ['public_key' => $public, 'challenge' => $challenge, 'signature' => $signature]);
        self::assertSame(200, $t->getStatusCode(), (string) $t->getBody());
        return ['Authorization' => 'Bearer ' . self::json($t)['token']];
    }
}
