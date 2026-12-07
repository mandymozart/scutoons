// Season downloads (season.download, moved from the toon settings 2026-09-30).   npm test -w @scutoons/content
import './load-core.ts';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { dialogFit, entities, entityKeyFor, estimatedWidth, parseEntityKey, stageProblems, validateFile, validateLocales } from '../src/index.ts';
import { storyOf } from './story-of.ts';

const season = (extra: object) => ({ title: 'S', description: 'D', language: 'de', number: 1, sequence: [], ...extra });
const problems = (kind: string, data: object) => validateFile(kind, data, 'de', { file: 'x' } as never).map((p) => `${p.level} ${p.path.join('.')}`);
/**
 * A group's problems, checked inside a chapter (one document per chapter since 2026-10-19): its paths relative to the
 * group, the chapter-wide ones (path []) kept, the chapter's own fields left out
 */
const groupFile = (group: object) =>
	validateFile('chapter', { title: 'x', scenes: storyOf([group]) }, 'de', { file: 'x' } as never)
		.filter((p) => p.path.length === 0 || (p.path[0] === 'scenes' && p.path[1] === 0 && p.path[3] === 0))
		.map((p) => ({ ...p, path: p.path.slice(4) }));

test('season.download: optional, music is a path, complete a path or null', () => {
	assert.deepEqual(problems('season', season({})), []);
	assert.deepEqual(problems('season', season({ download: { music: 'audio/a.zip' } })), []);
	assert.deepEqual(problems('season', season({ download: { music: 'audio/a.zip', complete: null } })), []);
	assert.deepEqual(problems('season', season({ download: { music: 3 } })), ['error download.music']);
	assert.deepEqual(problems('season', season({ download: {} })), [], 'an emptied download field shows nothing');
	assert.deepEqual(problems('season', season({ download: 'x' })), ['error download']);
});

test('season.supporters: ordered { name, logo?, url? }', () => {
	assert.deepEqual(problems('season', season({ supporters: [] })), []);
	assert.deepEqual(problems('season', season({ supporters: [{ name: 'Stadt Wien', logo: 'images/supporters/wien.svg', url: 'https://wien.gv.at' }, { name: 'Friends' }] })), []);
	assert.deepEqual(problems('season', season({ supporters: [{ name: '' }, { name: 'X', url: 'wien.gv.at' }, { name: 'Y', logo: 3 }] })), ['error supporters.0.name', 'error supporters.1.url', 'error supporters.2.logo']);
	assert.deepEqual(problems('season', season({ supporters: {} })), ['error supporters']);
});

test('entity keys: chapter 0 (a prologue) is a chapter, season 0 is none', () => {
	assert.deepEqual(parseEntityKey('chapter:catpope:0:de'), { kind: 'chapter', toon: 'catpope', number: 0, locale: 'de' });
	for (const key of ['season:catpope:0:de', 'chapter:catpope::de', 'chapter:catpope:01:de', 'chapter:catpope:-1:de', 'chapter:catpope:1.5:de']) {
		assert.equal(parseEntityKey(key), null, key);
	}
	assert.equal(parseEntityKey('season:catpope:1:de')?.number, 1);
});

test('colorations (research/COLLAGE.md §12): a platform-wide, language-neutral key; validateFile checks the presets', () => {
	assert.deepEqual(parseEntityKey(entities.colorations), { kind: 'colorations' });
	assert.equal(entityKeyFor(entities.colorations, 'de'), 'colorations', 'never per locale');
	for (const key of ['colorations:de', 'colorations:x:y']) assert.equal(parseEntityKey(key), null, key);
	assert.deepEqual(problems('colorations', { presets: [{ id: 'night', name: 'Night', fill: '#1a2b6d', blend: 'multiply' }] }), []);
	assert.deepEqual(problems('colorations', { presets: [{ id: 'negative', name: 'N' }, { id: 'night', name: '', fill: '#zzz' }] }), ['error presets.0.id', 'error presets.1.name', 'error presets.1.fill']);
	assert.deepEqual(problems('colorations', {}), ['error ']);
});

test('slice video: player is a boolean', () => {
	const chapter = (video: unknown) => ({
		title: 'P', number: 0, scenes: storyOf([{ slices: [{ image: 'images/p.webp', width: 390, height: 206, video }] }])
	});
	const videoProblems = (video: unknown) => problems('chapter', chapter(video)).filter((p) => p.includes('.video'));
	assert.deepEqual(videoProblems({ src: 'videos/p.mp4', player: true }), []);
	assert.deepEqual(videoProblems({ src: 'videos/p.mp4', player: 'yes' }), ['error scenes.0.representations.0.slices.0.video.player']);
});

test('slice video: variants { low, medium, high }, controls, viewport; sources is gone', () => {
	const chapter = (video: unknown, extra: object = {}) => ({
		title: 'P', number: 0, scenes: storyOf([{ slices: [{ image: 'images/p.webp', width: 390, height: 206, video, ...extra }] }])
	});
	const videoProblems = (video: unknown, extra?: object) => problems('chapter', chapter(video, extra)).filter((p) => p.includes('.video') || p.includes('.dialog'));
	const variants = { low: 'videos/p.480p.mp4', medium: 'videos/p.720p.mp4', high: 'videos/p.1080p.mp4' };
	assert.deepEqual(videoProblems({ src: 'videos/p.720p.mp4', variants, player: true, controls: false, viewport: { position: 'top', fit: 'cover' } }), []);
	assert.deepEqual(videoProblems({ src: 'videos/p.mp4', variants: { low: '', ultra: 'videos/p.4k.mp4' } }), [
		'error scenes.0.representations.0.slices.0.video.variants.low',
		'error scenes.0.representations.0.slices.0.video.variants.ultra'
	]);
	assert.deepEqual(videoProblems({ src: 'videos/p.mp4', variants: ['videos/q.mp4'] }), ['error scenes.0.representations.0.slices.0.video.variants']);
	assert.deepEqual(videoProblems({ src: 'videos/p.mp4', sources: [{ src: 'videos/q.mp4' }] }), ['error scenes.0.representations.0.slices.0.video.sources']);
	assert.deepEqual(videoProblems({ src: 'videos/p.mp4', controls: 'yes', viewport: { position: 'left', fit: 'fill' } }), [
		'error scenes.0.representations.0.slices.0.video.controls',
		'error scenes.0.representations.0.slices.0.video.viewport.position',
		'error scenes.0.representations.0.slices.0.video.viewport.fit'
	]);
	assert.deepEqual(videoProblems({ src: 'videos/p.mp4', viewport: {} }, { dialog: [{ rect: { x: 1, y: 1, width: 10 }, text: 'x' }] }), ['warning scenes.0.representations.0.slices.0.dialog']);
	for (const fit of ['contain', 'width', 'height', 'cover']) assert.deepEqual(videoProblems({ src: 'videos/p.mp4', viewport: { fit, position: 'bottom' } }), []);
});

test('slice.sensitive: a boolean, the same in every language (ITEMS.md "Sensitive slices")', () => {
	const chapter = (slice: object) => ({ title: 'P', number: 0, scenes: storyOf([{ slices: [{ image: 'images/p.webp', width: 390, height: 625, ...slice }] }]) });
	const sliceProblems = (slice: object) => problems('chapter', chapter(slice)).filter((p) => p.includes('slices.0'));
	assert.deepEqual(sliceProblems({ sensitive: true }), []);
	assert.deepEqual(sliceProblems({ sensitive: false }), []);
	assert.deepEqual(sliceProblems({ sensitive: 'yes' }), ['error scenes.0.representations.0.slices.0.sensitive']);
	assert.deepEqual(sliceProblems({ sensitive: 1 }), ['error scenes.0.representations.0.slices.0.sensitive']);
	const locales = validateLocales('chapter', 'x', { de: chapter({ sensitive: true }), en: chapter({}) }, 'de').map((p) => `${p.level} ${p.locale} ${p.path.join('.')}`);
	assert.deepEqual(locales, ['warning en scenes.0.representations.0.slices.0.sensitive']);
	assert.deepEqual(validateLocales('chapter', 'x', { de: chapter({ sensitive: true }), en: chapter({ sensitive: true }) }, 'de'), []);
});

test('slice video frame: a ratio within 4:1 … 1:4, the slice height follows it', () => {
	const chapter = (video: unknown, height: number) => ({
		title: 'P', number: 0, scenes: storyOf([{ slices: [{ image: 'images/p.webp', width: 390, height, video }] }])
	});
	const framed = (frame: unknown, height = 693, extra: object = {}) =>
		problems('chapter', chapter({ src: 'videos/p.mp4', frame, ...extra }, height)).filter((p) => p.includes('.video') || p.endsWith('.height'));
	assert.deepEqual(framed({ ratio: '9:16', fit: 'cover', position: 'top' }), []);
	assert.deepEqual(framed({ ratio: [1, 4] }, 1560), []);
	assert.deepEqual(framed({ ratio: '6:13' }, 845), []);
	assert.deepEqual(framed({ ratio: '1:5' }, 1950), ['error scenes.0.representations.0.slices.0.video.frame.ratio']);
	assert.deepEqual(framed({ ratio: 'tall' }), ['error scenes.0.representations.0.slices.0.video.frame.ratio']);
	assert.deepEqual(framed({ ratio: '9:16', fit: 'stretch' }), ['error scenes.0.representations.0.slices.0.video.frame.fit']);
	assert.deepEqual(framed({ ratio: '9:16' }, 625), ['warning scenes.0.representations.0.slices.0.height']);
	assert.deepEqual(framed({ ratio: '9:16' }, 693, { viewport: {} }), ['warning scenes.0.representations.0.slices.0.video.frame']);
});

test('season.trailer: { loop, poster, variants?, chapter? } (sources: older data)', () => {
	const sequence = [{ number: 0, status: 'published' }, { number: 1, status: 'published' }];
	const trailer = { loop: 'videos/s1-trailer-loop.1280w.mp4', variants: { high: 'videos/s1-trailer-loop.1920w.mp4' }, poster: 'images/s1-trailer-poster.webp' };
	assert.deepEqual(problems('season', season({ sequence, trailer })), []);
	assert.deepEqual(problems('season', season({ sequence, trailer: { ...trailer, chapter: 1 } })), []);
	assert.deepEqual(problems('season', season({ sequence, trailer: { poster: 'images/p.webp', chapter: -1 } })), ['error trailer.loop', 'error trailer.chapter']);
	assert.deepEqual(problems('season', season({ sequence, trailer: { loop: 'videos/l.mp4' } })), ['error trailer.poster']);
	assert.deepEqual(problems('season', season({ sequence: [], trailer })), ['warning trailer.chapter']);
	assert.deepEqual(problems('season', season({ sequence, trailer: 'videos/l.mp4' })), ['error trailer']);
});

test('season.sequence: chapters only – an entry keeps no `type` (BACKLOG 10.42, migration 2026-10-07-sequence-no-type)', () => {
	assert.deepEqual(problems('season', season({ sequence: [{ number: 1, status: 'published' }] })), []);
	assert.deepEqual(problems('season', season({ sequence: [{ type: 'chapter', number: 1, status: 'published' }] })), ['error sequence.0.type']);
	assert.deepEqual(problems('season', season({ sequence: [{ status: 'published' }] })), ['error sequence.0']);
});

test('season.download.image: an image path on the CDN (decorative, beside the music button)', () => {
	const sequence = [{ number: 1, status: 'published' }];
	const download = { music: 'audio/m.zip', image: 'images/s1-music-vinyl.webp' };
	assert.deepEqual(problems('season', season({ sequence, download })), []);
	assert.deepEqual(problems('season', season({ sequence, download: { ...download, image: 'audio/m.zip' } })), ['warning download.image']);
	assert.deepEqual(problems('season', season({ sequence, download: { ...download, image: 3 } })), ['error download.image']);
});

test('toon entry: announce (boolean) and the landing tile { image, color? }', () => {
	const entry = (extra: object) => ({
		id: 't', uri: 't', status: 'draft', avatar: 'avatar.webp', authors: ['A'], chapters: 0, thumbnail: 'images/t.webp',
		map: { center: { x: 0, y: 0 }, zoom: 1.5 },
		...extra
	});
	const tileProblems = (extra: object) => problems('index', entry(extra)).filter((p) => /announce|tile/.test(p));
	assert.deepEqual(problems('index', entry({})), []);
	assert.deepEqual(problems('index', { id: 't', uri: 't', status: 'draft', avatar: 'a.webp' }), [], 'every neutral setting is optional');
	assert.deepEqual(tileProblems({ announce: true, tile: { image: '../characters/y/y_helmet_portrait-neutral.webp' } }), []);
	assert.deepEqual(tileProblems({ announce: false, tile: { image: 'images/tile.webp', color: '#ff0' } }), []);
	assert.deepEqual(tileProblems({ tile: { image: 'images/tile.webp', color: 'darkgreen' } }), []);
	assert.deepEqual(tileProblems({ announce: 'yes' }), ['error announce']);
	assert.deepEqual(tileProblems({ tile: { color: 'blue' } }), ['error tile.image']);
	assert.deepEqual(tileProblems({ tile: {} }), [], 'an emptied tile shows nothing');
	assert.deepEqual(tileProblems({ tile: { image: 'images/t.webp', color: 'url(x)' } }), ['error tile.color']);
	assert.deepEqual(tileProblems({ tile: 'images/t.webp' }), ['error tile']);
	assert.deepEqual(problems('index', entry({ map: { layers: { terrain: '' }, width: 0, height: 0, center: { x: 0 } } })), [
		'warning map.layers',
		'warning map.width',
		'warning map.height',
		'error map.center.y'
	]);
	assert.deepEqual(problems('index', entry({ chapters: 1.5, authors: 'A' })), ['error authors', 'error chapters']);
});

test('toon settings (per language): the neutral settings are warned about, they belong to the toon entry', () => {
	const settings = { id: 't', title: 'T', description: 'D', language: 'de', release: '2026-10-04', status: 'draft' };
	assert.deepEqual(problems('toon', settings), []);
	const neutral = {
		authors: ['A'], chapters: 5, thumbnail: 'images/t.webp', announce: true, tile: { image: 'images/tile.webp' }, cover: { square: 'images/c.webp' },
		map: { layers: { terrain: 'images/m.svg' }, width: 2048, height: 1046, center: { x: 1320, y: 440 } }
	};
	assert.deepEqual(problems('toon', { ...settings, ...neutral }), [
		'warning authors',
		'warning chapters',
		'warning thumbnail',
		'warning map',
		'warning announce',
		'warning tile',
		'warning cover'
	]);
});

test('cover (season; owner 2026-10-02: not the toon): square / portrait images + lettering (boolean or a layout, cover.test.ts)', () => {
	const entry = (cover: unknown) => problems('season', season({ cover }));
	assert.deepEqual(entry({ square: 'images/s1-cover-square.webp', portrait: 'images/s1-cover-portrait.webp' }), []);
	assert.deepEqual(entry({ square: 'images/s1-cover-square-textless.webp', lettering: true }), []);
	assert.deepEqual(entry({ square: 'images/c.webp', lettering: 'yes' }), ['error cover.lettering']);
	assert.deepEqual(entry({ lettering: true }), ['warning cover.lettering'], 'lettering without an image');
	assert.deepEqual(entry('images/c.webp'), ['error cover']);
	// a cover left in the toon entry is a warning: it belongs to the season, the toon is shown with its avatar
	assert.deepEqual(problems('index', { id: 't', uri: 't', status: 'draft', avatar: 'a.webp', cover: { square: 'images/c.webp' } }), ['warning cover']);
	assert.deepEqual(problems('season', season({ cover: { square: 'images/c.webp', lettering: false } })), []);
	assert.deepEqual(problems('season', season({ cover: { square: 'images/c.webp', lettering: 1 } })), ['error cover.lettering']);
});

test('media paths with a locale segment are warnings in every entity (media are language-independent)', async () => {
	const { mediaLocaleSegment, validateLocales } = await import('../src/index.ts');
	for (const [path, locale] of [
		['images/1x/de/s1-cover-square.jpg', 'de'],
		['de/s1.webp', 'de'],
		['images/webtoon/en/S1C1 - Slice 1.jpg', 'en'],
		['images/s1-cover_de.webp', 'de'],
		['audio/intro-en.mp3', 'en'],
		['videos/trailer.en-US.mp4', 'en-us'],
		['images/EN/x.png', 'en']
	] as const) assert.equal(mediaLocaleSegment(path), locale, path);
	for (const path of ['images/s1-cover-square.webp', 'images/webtoon/s1c1/s1c1-slice-1.webp', 'images/dense.webp', 'audio/de.txt', 'de/notes.json', 'images/legend.svg', 'videos/s1-trailer-loop.1280w.mp4'])
		assert.equal(mediaLocaleSegment(path), null, path);
	const chapter = { title: 'C', scenes: storyOf([{ slices: [{ image: 'images/webtoon/de/S1C1 - Slice 1.jpg' }] }]) };
	assert.ok(problems('chapter', chapter).includes('warning scenes.0.representations.0.slices.0.image'));
	assert.deepEqual(problems('season', season({ cover: { square: 'images/1x/en/s1-cover-square.jpg' } })), ['warning cover.square']);
	assert.deepEqual(problems('season', season({ download: { image: 'images/vinyl-de.webp' } })), ['warning download.image']);
	// a season's cover is the same in every language
	const de = season({ cover: { square: 'images/a.webp' } });
	const en = { ...season({ cover: { square: 'images/b.webp' } }), language: 'en', title: 'S en', description: 'D en' };
	assert.deepEqual(validateLocales('season', 'x', { de, en }, 'de').map((p) => `${p.level} ${p.locale} ${p.path.join('.')}`), ['warning en cover']);
});

test('isToonListed + toonTileColor: published or announced; the tile colour from the settings, else the star', async () => {
	const { isToonListed, toonTileColor } = await import('../src/index.ts');
	assert.equal(isToonListed({ status: 'published' as never }), true);
	assert.equal(isToonListed({ status: 'draft' as never }), false);
	assert.equal(isToonListed({ status: 'draft' as never, announced: true }), true);
	const registry = { characters: [{ id: 'yellowmouse', own_toon: 'yellowmouse', color: 'yellow' }, { id: 'boy', color: 'red' }] } as never;
	assert.equal(toonTileColor(registry, 'yellowmouse'), 'yellow');
	assert.equal(toonTileColor(registry, 'yellowmouse', { color: '#000' }), '#000');
	assert.equal(toonTileColor(registry, 'boy'), null);
	assert.equal(toonTileColor(null, 'x'), null);
});

test('slice items: placed catalog items with an action chosen by the creator; text boxes / onomatopoeia scale', () => {
	const chapter = (slice: object) => ({ title: 'P', number: 2, scenes: storyOf([{ slices: [{ image: 's1/c2/a.webp', width: 390, height: 625, ...slice }] }]) });
	const sliceProblems = (slice: object) => problems('chapter', chapter(slice)).filter((p) => p.includes('slices.0.'));
	const rect = { x: 40, y: 50, width: 25 };
	assert.deepEqual(sliceProblems({ items: [{ id: 'repair_coupon-1', item: 'repair_coupon', rect }] }), [], 'action none by default');
	assert.deepEqual(sliceProblems({ items: [{ id: 'a', item: 'repair_coupon', rect, rotation: -12, action: 'pickup', qty: 1 }] }), []);
	assert.deepEqual(
		sliceProblems({ items: [{ id: 'a', item: 'repair_coupon', rect, action: 'events', events: [{ type: 'showMessage', params: { text: 'Hi' } }] }] }),
		[],
		'events without a trigger (the tap is the trigger)'
	);
	assert.deepEqual(sliceProblems({ items: [{ id: 'a', item: 'x', rect, action: 'events' }] }), ['warning scenes.0.representations.0.slices.0.items.0.events']);
	assert.deepEqual(sliceProblems({ items: [{ item: 'x', rect, action: 'take', qty: 0 }] }), [
		'error scenes.0.representations.0.slices.0.items.0.id',
		'error scenes.0.representations.0.slices.0.items.0.action',
		'error scenes.0.representations.0.slices.0.items.0.qty'
	]);
	assert.deepEqual(sliceProblems({ items: [{ id: 'a', item: 'x', rect }, { id: 'a', item: 'y', rect }] }), ['error scenes.0.representations.0.slices.0.items']);
	const withCatalog = validateFile('chapter', chapter({ items: [{ id: 'a', item: 'nope', rect }] }), 'de', { file: 'x', items: ['repair_coupon'] } as never);
	assert.deepEqual(withCatalog.map((p) => `${p.level} ${p.path.join('.')}`).filter((p) => p.includes('slices.0.')), ['warning scenes.0.representations.0.slices.0.items.0.item']);
	// scale + rotation of text boxes; sfx is no variant any more
	assert.deepEqual(sliceProblems({ dialog: [{ rect, text: 'BAM', rotation: 10, scale: 1.5 }] }), []);
	assert.deepEqual(sliceProblems({ dialog: [{ rect, text: 'BAM', scale: 0 }] }), ['error scenes.0.representations.0.slices.0.dialog.0.scale']);
	assert.deepEqual(sliceProblems({ dialog: [{ rect, text: 'BAM', variant: 'sfx' }] }), ['error scenes.0.representations.0.slices.0.dialog.0.variant']);
	// lyrics (owner 2026-10-17): a song line, the caption box with musical notes
	assert.deepEqual(sliceProblems({ dialog: [{ rect, text: 'I want to be a cloud', variant: 'lyrics', font: 'mono' }] }), []);
	// gradient paints (issue #94): color / stroke = a colour or a linear / radial gradient with ascending stops
	const stops = [{ at: 0, color: '#ffc531' }, { at: 100, color: '#00ff94' }];
	assert.deepEqual(sliceProblems({ dialog: [{ rect, text: 'LAUT', color: { type: 'linear', angle: 180, stops }, stroke: { type: 'radial', center: { x: 50, y: 50 }, radius: 80, stops } }] }), []);
	assert.deepEqual(sliceProblems({ dialog: [{ rect, text: 'LAUT', color: { type: 'linear', stops } }] }), ['error scenes.0.representations.0.slices.0.dialog.0.color.angle']);
	assert.deepEqual(sliceProblems({ dialog: [{ rect, text: 'LAUT', color: { type: 'radial', center: { x: 50 }, radius: 0, stops } }] }), ['error scenes.0.representations.0.slices.0.dialog.0.color.center', 'error scenes.0.representations.0.slices.0.dialog.0.color.radius']);
	assert.deepEqual(sliceProblems({ dialog: [{ rect, text: 'LAUT', stroke: { type: 'linear', angle: 0, stops: [stops[1], stops[0]] } }] }), ['error scenes.0.representations.0.slices.0.dialog.0.stroke.stops.1.at']);
	assert.deepEqual(sliceProblems({ dialog: [{ rect, text: 'LAUT', color: { type: 'conic', stops } }] }), ['error scenes.0.representations.0.slices.0.dialog.0.color']);
	assert.deepEqual(sliceProblems({ dialog: [{ rect, text: 'LAUT', color: { type: 'linear', angle: 0, stops: [stops[0]] } }] }), ['error scenes.0.representations.0.slices.0.dialog.0.color.stops']);
	// line height (owner 2026-10-17): × the font size, 0.5–3
	assert.deepEqual(sliceProblems({ dialog: [{ rect, text: 'BAM', lineHeight: 1.2 }] }), []);
	assert.deepEqual(sliceProblems({ dialog: [{ rect, text: 'BAM', lineHeight: 0 }] }), ['error scenes.0.representations.0.slices.0.dialog.0.lineHeight']);
	// box sizing (owner 2026-10-17, dialog-fit.ts): auto width needs no width (it is a max width); fixed needs a height
	assert.deepEqual(sliceProblems({ dialog: [{ rect: { x: 10, y: 10 }, text: 'BAM', fit: 'width' }] }), []);
	assert.deepEqual(sliceProblems({ dialog: [{ rect: { x: 10, y: 10 }, text: 'BAM' }] }), ['error scenes.0.representations.0.slices.0.dialog.0.rect.width']);
	assert.deepEqual(sliceProblems({ dialog: [{ rect, text: 'BAM', fit: 'fixed' }] }), ['error scenes.0.representations.0.slices.0.dialog.0.rect.height']);
	assert.deepEqual(sliceProblems({ dialog: [{ rect, text: 'BAM', fit: 'wide' }] }), ['error scenes.0.representations.0.slices.0.dialog.0.fit']);
	// the side check on the drawn box: a long auto-width line anchored right at 95 % runs off the left side…
	const long = 'Ein sehr langer Satz, der in keiner Sprache von selbst umbricht';
	assert.deepEqual(sliceProblems({ dialog: [{ rect: { x: 95, y: 10 }, anchor: 'tr', text: long, fit: 'width' }] }), ['warning scenes.0.representations.0.slices.0.dialog.0.rect']);
	// …a max width keeps it on the slice; a short line needs none
	assert.deepEqual(sliceProblems({ dialog: [{ rect: { x: 95, y: 10, width: 60 }, anchor: 'tr', text: long, fit: 'width' }] }), []);
	assert.deepEqual(sliceProblems({ dialog: [{ rect: { x: 95, y: 10 }, anchor: 'tr', text: 'Hallo!', fit: 'width' }] }), []);
});

test('dialogFit / estimatedWidth: the mode without fit is the old rule; the estimate follows the longest line', () => {
	assert.equal(dialogFit({ rect: { height: 10 } }), 'fixed');
	assert.equal(dialogFit({ rect: {} }), 'height');
	assert.equal(dialogFit({ fit: 'width', rect: { height: 10 } }), 'width');
	// mono, size 4: 10 characters × 0.6em × 4 % = 24 %; a drawn caption frame adds 2em = 8 %
	assert.equal(estimatedWidth({ text: '1234567890', font: 'mono', frame: false }), 24);
	assert.equal(estimatedWidth({ text: ['12345', '1234567890'], variant: 'caption' }), 32);
	assert.equal(estimatedWidth({ text: '1234567890', font: 'mono', rect: { width: 20 } }), 20);
});

test('showTextBox event → text box (params.dialog); bubble frame + tail; outline; pickup mode', () => {
	const rect = { x: 10, y: 10, width: 30 };
	const box = (extra: object = {}) => ({ id: 'b1', rect, text: 'BAM', ...extra });
	const ono = (params: object) => ({ type: 'showTextBox', params, trigger: { type: 'intersect' } });
	const tapEventsOf = (dialog: string) => ({ items: [{ id: 'x-1', item: 'x', rect, action: 'events', events: [{ type: 'showTextBox', params: { dialog } }] }] });
	const chapter = (slice: object, events?: object[]) => ({
		title: 'P',
		number: 2,
		scenes: storyOf([{ id: 'g', renderer: { type: 'vertical' }, slices: [{ image: 's1/c2/a.webp', width: 390, height: 625, ...slice }], ...(events ? { events } : {}) }])
	});
	const list = (data: object) => problems('chapter', data).filter((p) => p.includes('scenes.0.representations.0.'));
	// a slice event revealing a box on its slice; an event without a box is an error (no own onomatopoeia any more)
	assert.deepEqual(list(chapter({ dialog: [box()], events: [ono({ dialog: 'b1', effect: 'shiver', duration: 1500, delay: 200, mode: 'mono', wait: true })] })), []);
	assert.deepEqual(list(chapter({ dialog: [box()], events: [ono({})] })), ['error scenes.0.representations.0.slices.0.events.0.params.dialog']);
	assert.deepEqual(list(chapter({ dialog: [box()], events: [ono({ dialog: 'b1', effect: 'boom', mode: 'x', wait: 1 })] })), [
		'error scenes.0.representations.0.slices.0.events.0.params.effect',
		'error scenes.0.representations.0.slices.0.events.0.params.mode',
		'error scenes.0.representations.0.slices.0.events.0.params.wait'
	]);
	assert.deepEqual(list(chapter({ dialog: [box()], events: [ono({ dialog: 'nope' })] })), ['warning scenes.0.representations.0.slices.0.events.0.params.dialog']);
	assert.deepEqual(list(chapter({ dialog: [box()], events: [ono({ dialog: 3 })] })), ['error scenes.0.representations.0.slices.0.events.0.params.dialog']);
	// a slice's event may reveal a box on another slice of its group (a box re-anchored across a seam keeps its id –
	// TEXT-ACROSS-SLICES.md §5 step 2); a box in another group is not there
	const twoSlices = (first: object, second: object, more: object[] = []) => ({
		title: 'P',
		number: 2,
		scenes: storyOf([{ id: 'g', renderer: { type: 'vertical' }, slices: [{ image: 's1/c2/a.webp', width: 390, height: 625, ...first }, { image: 's1/c2/b.webp', width: 390, height: 625, ...second }] }, ...more])
	});
	assert.deepEqual(list(twoSlices({ events: [ono({ dialog: 'b1' })] }, { dialog: [box()] })), []);
	assert.deepEqual(list(twoSlices({ ...tapEventsOf('b1') }, { dialog: [box()] })), []);
	assert.deepEqual(
		problems('chapter', twoSlices({ events: [ono({ dialog: 'b1' })] }, {}, [{ id: 'h', renderer: { type: 'vertical' }, slices: [{ image: 's1/c2/c.webp', width: 390, height: 625, dialog: [box()] }] }])).filter((p) => p.includes('params.dialog')),
		['warning scenes.0.representations.0.slices.0.events.0.params.dialog']
	);
	// a group script may reveal a box on any of the group's slices
	const groupEvent = { type: 'showTextBox', params: { dialog: 'b1' } };
	assert.deepEqual(list(chapter({ dialog: [box()] }, [groupEvent])), []);
	assert.deepEqual(list(chapter({}, [groupEvent])), ['warning scenes.0.representations.0.events.0.params.dialog']);
	// bubble: frame (a drawn bubble) + tail; outline
	assert.deepEqual(list(chapter({ dialog: [box({ variant: 'bubble', frame: true, tail: 'bottom-right', stroke: '#000', strokeWidth: 0.1, color: '#fff' })] })), []);
	assert.deepEqual(list(chapter({ dialog: [box({ tail: 'left', stroke: 3 })] })), [
		'error scenes.0.representations.0.slices.0.dialog.0.stroke',
		'error scenes.0.representations.0.slices.0.dialog.0.tail',
		'info scenes.0.representations.0.slices.0.dialog.0.tail'
	]);
	// a free tail (owner 2026-10-18): speech / thought, a tip anywhere (off the slice too), a base on a side
	const drawn = (tail: unknown) => list(chapter({ dialog: [box({ variant: 'bubble', frame: true, tail })] }));
	assert.deepEqual(drawn({ kind: 'speech', tip: { x: -20, y: 140 }, base: { side: 'bottom', at: 0.3 } }), []);
	assert.deepEqual(drawn({ kind: 'thought', tip: { x: 50, y: 5 }, base: { side: 'left', at: 1 } }), []);
	assert.deepEqual(drawn({ kind: 'speech', tip: { x: 1, y: 2 }, base: { side: 'bottom', at: 1.5 } }), ['error scenes.0.representations.0.slices.0.dialog.0.tail.base.at']);
	assert.deepEqual(drawn({ kind: 'speech', tip: { x: 5000, y: 2 }, base: { side: 'top', at: 0 } }), ['warning scenes.0.representations.0.slices.0.dialog.0.tail.tip']);
	assert.deepEqual(drawn({ kind: 'shout', tip: { x: 1, y: 2 }, base: { side: 'top', at: 0 } }), ['error scenes.0.representations.0.slices.0.dialog.0.tail']);
	assert.deepEqual(drawn({ kind: 'speech', tip: { x: 1 }, base: { side: 'middle', at: 0 } }), ['error scenes.0.representations.0.slices.0.dialog.0.tail']);
	// placed item pickup mode
	const item = (extra: object) => ({ items: [{ id: 'tuna_can-1', item: 'tuna_can', rect, action: 'pickup', ...extra }] });
	for (const respawn of ['never', 'visit', { minutes: 30 }, { hours: 6 }, { days: 2 }]) assert.deepEqual(list(chapter(item({ respawn }))), [], JSON.stringify(respawn));
	for (const respawn of ['daily', { hours: 0.5 }, { hours: 1, days: 1 }, { weeks: 1 }]) {
		assert.deepEqual(list(chapter(item({ respawn }))), ['error scenes.0.representations.0.slices.0.items.0.respawn'], JSON.stringify(respawn));
	}
	// against the catalog's rule: tuna every 1 … 24 h (default 4 h), weed never
	const withRules = (respawn: unknown, id = 'tuna_can') =>
		validateFile('chapter', chapter({ items: [{ id: 'x-1', item: id, rect, action: 'pickup', respawn }] }), 'de', {
			file: 'x',
			itemRespawn: { tuna_can: { default: { hours: 4 }, min: { hours: 1 }, max: { days: 1 } }, weed: null }
		} as never).map((p) => `${p.level} ${p.path.join('.')}`).filter((p) => p.includes('items.0'));
	assert.deepEqual(withRules({ hours: 2 }), []);
	assert.deepEqual(withRules('never'), []);
	assert.deepEqual(withRules({ minutes: 30 }), ['error scenes.0.representations.0.slices.0.items.0.respawn'], 'shorter than the item allows');
	assert.deepEqual(withRules('visit'), ['error scenes.0.representations.0.slices.0.items.0.respawn'], 'every reload is shorter than 1 h');
	assert.deepEqual(withRules({ days: 2 }), ['error scenes.0.representations.0.slices.0.items.0.respawn'], 'longer than the item allows');
	assert.deepEqual(withRules({ hours: 2 }, 'weed'), ['error scenes.0.representations.0.slices.0.items.0.respawn'], 'the item never reappears');
	// a placed item's tap events may reveal a text box in its group
	const tapEvents = (dialog: string) => ({ items: [{ id: 'x-1', item: 'x', rect, action: 'events', events: [{ type: 'showTextBox', params: { dialog } }] }] });
	assert.deepEqual(list(chapter({ dialog: [box()], ...tapEvents('b1') })), []);
	assert.deepEqual(list(chapter({ dialog: [box()], ...tapEvents('b2') })), ['warning scenes.0.representations.0.slices.0.items.0.events.0.params.dialog']);
	// the box stays or disappears again; the wobbly (shout) bubble
	assert.deepEqual(list(chapter({ dialog: [box()], events: [ono({ dialog: 'b1', stay: false })] })), []);
	assert.deepEqual(list(chapter({ dialog: [box()], events: [ono({ dialog: 'b1', stay: 'no' })] })), ['error scenes.0.representations.0.slices.0.events.0.params.stay']);
	assert.deepEqual(list(chapter({ dialog: [box({ variant: 'bubble', frame: true, shape: 'wobbly' })] })), []);
	assert.deepEqual(list(chapter({ dialog: [box({ variant: 'bubble', frame: true, shape: 'star' })] })), ['error scenes.0.representations.0.slices.0.dialog.0.shape']);
});

test('VN flow in a group: enter before speaking, choices added then shown (owner 2026-10-03)', () => {
	const group = (events: object[], slices: object[] = []) => ({ id: 'g', renderer: { type: 'vertical' }, slices, events });
	const flow = (g: object) => groupFile(g).map((p) => `${p.level} ${p.path.join('.')}`).filter((p) => /^warning (events|slices\.\d+\.events)/.test(p));
	const msg = (character: string) => ({ type: 'showMessage', params: { text: 'Hi', character } });
	const join = (character: string) => ({ type: 'joinScene', params: { characters: [{ character, persona: 'regular', variant: 'avatar' }] } });
	const leave = (character: string) => ({ type: 'leaveScene', params: { characters: [{ character }] } });
	// the narrator (no character) never needs to enter
	assert.deepEqual(flow(group([{ type: 'showMessage', params: { text: 'Once upon a time' } }])), []);
	assert.deepEqual(flow(group([join('catpope'), msg('catpope'), leave('catpope')])), []);
	assert.deepEqual(flow(group([msg('catpope')])), ['warning events.0.params.character']);
	assert.deepEqual(flow(group([join('catpope'), leave('catpope'), msg('catpope')])), ['warning events.2.params.character']);
	// joining again updates the character on stage (another look / view) – no problem
	assert.deepEqual(flow(group([join('catpope'), join('catpope'), msg('catpope')])), []);
	assert.deepEqual(flow(group([leave('boy')])), ['warning events.0.params.characters.0']);
	// slice events continue the group's scene, in reading order
	const slice = (events: object[]) => ({ image: 'a.webp', width: 390, height: 625, events: events.map((e) => ({ ...e, trigger: { type: 'intersect' } })) });
	assert.deepEqual(flow(group([join('catpope')], [slice([msg('catpope')])])), []);
	assert.deepEqual(flow(group([], [slice([msg('catpope')]), slice([join('catpope')])])), ['warning slices.0.events.0.params.character']);
	// choices
	const add = { type: 'addChoice', params: { label: 'A' } };
	assert.deepEqual(flow(group([add, add, { type: 'showChoices' }])), []);
	assert.deepEqual(flow(group([{ type: 'showChoices' }])), ['warning events.0']);
	assert.deepEqual(flow(group([add])), ['warning events.0']);
	// a divert / jump leaves before they are shown (the stroll end's showChoices further down doesn't count)
	assert.deepEqual(flow(group([add, { type: 'divert', params: { to: 'x' } }, { type: 'label', params: { name: 'x' } }, add, { type: 'showChoices' }])), ['warning events.0']);
});

test('audio quality levels: variants on music tracks and samples (96k / 128k / 320k)', () => {
	const chapter = (variants: unknown) => ({
		title: 'C', description: 'D', number: 1, thumbnail: 't.webp', keyvisual: { image: 'k.webp' },
		audio: { music: { tracks: [{ id: 'calm', path: 's1/c1/calm.128.mp3', variants }] }, sampleLibrary: [{ id: 'bell', path: 's1/c1/bell.128.mp3', variants }] },
		scenes: storyOf([{ slices: [{ image: 'a.webp', width: 390, height: 625 }] }])
	});
	const audioProblems = (variants: unknown) => problems('chapter', chapter(variants)).filter((p) => p.includes('variants'));
	assert.deepEqual(audioProblems({ low: 's1/c1/calm.96.mp3', medium: 's1/c1/calm.128.mp3', high: 's1/c1/calm.320.mp3' }), []);
	assert.deepEqual(audioProblems(undefined), []);
	assert.deepEqual(audioProblems({ ultra: 'x.mp3' }), ['error audio.music.tracks.0.variants.ultra', 'error audio.sampleLibrary.0.variants.ultra']);
	assert.deepEqual(audioProblems({ low: 'x.png' }), ['warning audio.music.tracks.0.variants.low', 'warning audio.sampleLibrary.0.variants.low']);
});

test('step 3 (EXPRESSIONS.md §5–6): repeat rules, event ids, askText, conditions as expressions', () => {
	const at = (data: object) =>
		groupFile(data).map((p) => `${p.level} ${p.path.join('.')}${p.code ? ` ${p.code}` : ''}`);
	const slice = (events: object[], items: object[] = []) => ({ image: 'a.webp', width: 390, height: 625, events, items });
	const group = (slices: object[], events: object[] = []) => ({ id: 's', renderer: { type: 'vertical' }, slices, events });
	const msg = (extra: object = {}) => ({ type: 'showMessage', params: { text: 'Hi' }, ...extra });
	// the old boolean once is gone (migration 2026-10-06-repeat)
	assert.deepEqual(at(group([slice([msg({ id: 'e1', trigger: { type: 'click', once: true } })])])), ['error slices.0.events.0.trigger.once']);
	assert.deepEqual(at(group([slice([msg({ id: 'e1', trigger: { type: 'click', repeat: { mode: 'view' } } })])])), []);
	assert.deepEqual(at(group([slice([msg({ id: 'e1', trigger: { type: 'click', repeat: { mode: 'interval' } } })])])), ['error slices.0.events.0.trigger.repeat']);
	// once for good / every n … need the id (the save game remembers the event by it)
	assert.deepEqual(at(group([slice([msg({ trigger: { type: 'click', repeat: { mode: 'once' } } })])])), ['error slices.0.events.0.trigger.repeat', 'warning ']);
	assert.deepEqual(at(group([slice([msg({ trigger: { type: 'click' } })])])), ['warning '], 'no id yet: one warning for the document');
	// placed items: repeat instead of once
	const item = (extra: object) => ({ id: 'coin-1', item: 'coin', rect: { x: 1, y: 1, width: 5 }, action: 'events', events: [msg({ id: 'e9' })], ...extra });
	assert.deepEqual(at(group([slice([], [item({ once: true })])])), ['error slices.0.items.0.once']);
	assert.deepEqual(at(group([slice([], [item({ repeat: { mode: 'once' } })])])), []);
	assert.deepEqual(at(group([slice([], [item({ action: 'pickup', repeat: { mode: 'once' } })])])), ['info slices.0.items.0.repeat']);
	// ids are unique in the document
	assert.deepEqual(at(group([slice([msg({ id: 'e1', trigger: { type: 'click' } })])], [msg({ id: 'e1' })])), ['error slices.0.events.0.id']);
	// askText: the toon scope needs a variable; the reader scope is the reader's name
	const ask = (params: object) => group([], [{ id: 'a1', type: 'askText', params: { text: 'Wie heißt du?', ...params } }]);
	assert.deepEqual(at(ask({ variable: 'hero_name', maxLength: 12, placeholder: 'Name', default: 'Mia' })), []);
	assert.deepEqual(at(ask({})), ['error events.0.params.variable']);
	assert.deepEqual(at(ask({ scope: 'reader' })), []);
	assert.deepEqual(at(ask({ scope: 'world', variable: 'x', maxLength: 500 })), ['error events.0.params.scope', 'error events.0.params.maxLength']);
	// conditions: the simple test or an expression (syntax errors are errors, unknown names warnings)
	assert.deepEqual(at(group([], [msg({ id: 'e1', if: { expr: 'count("e1") < 3 and not has("cucumber")' } })])), []);
	assert.deepEqual(at(group([], [msg({ id: 'e1', if: { expr: 'coins > (' } })])), ['error events.0.if.expr expr:expected-value']);
	assert.deepEqual(at(group([], [msg({ id: 'e1', if: { expr: 'map.totl > 1' } })])), ['warning events.0.if.expr expr:unknown-name']);
});

test('stageProblems: a speaker (showMessage, askText) must have joined; the slices follow the script', () => {
	const say = (character: string, type = 'showMessage') => ({ type, params: { character, text: { de: 'x' } } });
	const join = (character: string) => ({ type: 'joinScene', params: { characters: [{ character }] } });
	const group = {
		events: [join('boy')],
		slices: [{ events: [say('boy'), say('mama'), say('mama', 'askText')] }, { events: [join('mama'), say('mama'), { type: 'leaveScene', params: { characters: [{ character: 'dog' }] } }] }]
	};
	assert.deepEqual(
		stageProblems(group).map((s) => `${s.kind} ${s.id} ${s.event.join('.')}`),
		['speaks mama slices.0.events.1', 'speaks mama slices.0.events.2', 'leaves dog slices.1.events.2']
	);
	assert.deepEqual(stageProblems({ slices: [{ events: [say('')] }] }), [], 'the narrator needs no stage');
});

test('renderer.params: only endless (FEATURES 10.100 §8); off horizontal ignored; too narrow to loop on a phone', () => {
	const slice = (width = 390, height = 844) => ({ image: 'a.webp', width, height });
	const group = (renderer: object, slices = Array.from({ length: 6 }, () => slice())) => ({ label: 'g', renderer, slices });
	const layout = (g: object) => groupFile(g)
		.filter((p) => p.path.includes('renderer'))
		.map((p) => `${p.level} ${p.path.join('.')}`);
	// the pinned strip and the ch3–5 band (6 × 390 × 844: 2.77 − 0.46 = 2.31 screens) are fine
	assert.deepEqual(layout(group({ type: 'horizontal' })), []);
	assert.deepEqual(layout(group({ type: 'horizontal', params: {} })), []);
	assert.deepEqual(layout(group({ type: 'horizontal', params: { endless: true } })), []);
	assert.deepEqual(layout(group({ type: 'horizontal', params: { endless: false } })), []);
	// the Swiper's keys and fullWidth are gone (no aliases) – each one an error
	assert.deepEqual(layout(group({ type: 'horizontal', params: { loop: true, freeMode: true, fullWidth: true, autoPlay: { enabled: true } } })), [
		'error renderer.params.loop',
		'error renderer.params.freeMode',
		'error renderer.params.fullWidth',
		'error renderer.params.autoPlay'
	]);
	assert.deepEqual(layout(group({ type: 'horizontal', params: { endless: 'yes' } })), ['error renderer.params.endless']);
	assert.deepEqual(layout(group({ type: 'horizontal', params: [] })), ['error renderer.params']);
	// endless on a vertical group: ignored (a warning)
	assert.deepEqual(layout(group({ type: 'vertical', params: { endless: true } })), ['warning renderer.params.endless']);
	// too narrow to loop on a portrait phone: Σ ratio − the widest < 0.62
	const narrow = groupFile(group({ type: 'horizontal', params: { endless: true } }, [slice(), slice()]))
		.filter((p) => p.path.includes('renderer'));
	assert.deepEqual(narrow.map((p) => `${p.level} ${p.path.join('.')}`), ['warning renderer.params.endless']);
	assert.match(narrow[0].message, /too narrow to loop on a portrait phone.*0\.46 screen heights/);
	assert.deepEqual(layout(group({ type: 'horizontal', params: { endless: true } }, [slice(), slice(2000, 844)])), ['warning renderer.params.endless'], 'a wide slice: 2.83 − 2.37 = 0.46 (it must leave the screen to wrap)');
	assert.deepEqual(layout(group({ type: 'horizontal', params: { endless: true } }, [slice(), slice(), slice()])), [], '3 × 0.46 − 0.46 = 0.92: loops');
	assert.deepEqual(layout(group({ type: 'horizontal', params: { endless: true } }, [slice(390, 625), slice(390, 625)])), [], '2 × 0.624 − 0.624 = 0.624: loops');
	assert.deepEqual(layout(group({ type: 'horizontal', params: { endless: true } }, [])), [], 'no slices: nothing to measure');
});

test('slice pieces (research/COLLAGE.md §3, §12.5): checked on the slice host; limits and unknown presets (against ctx.presets) warn', () => {
	const chapter = (slice: object) => ({ title: 'P', number: 1, scenes: storyOf([{ slices: [{ image: 'images/p.webp', width: 390, height: 625, ...slice }] }]) });
	const pieceProblems = (slice: object, presets?: object[]) =>
		validateFile('chapter', chapter(slice), 'de', { file: 'x', presets } as never)
			.map((p) => `${p.level} ${p.path.join('.')}`)
			.filter((p) => p.includes('.pieces'));
	const piece = (i: number, extra: object = {}) => ({ id: `piece-${i}`, src: 'vectors/wreath.svg', ratio: 1, rect: { x: 10, y: 10, width: 30 }, ...extra });
	assert.deepEqual(pieceProblems({ pieces: [piece(0, { preset: 'sticker', style: { blend: 'multiply' } })] }), []);
	assert.deepEqual(
		pieceProblems({
			pieces: [
				piece(0, { rect: { x: 0, y: 0, width: 10, height: 10 } }),
				piece(1, { style: { blend: 'plus-lighter', opacity: 1.2 } }),
				piece(2, { style: { blur: { amount: 4, from: { x: 50, y: 0 } } } }),
				piece(3, { at: { bar: '1' } })
			]
		}),
		[
			'error scenes.0.representations.0.slices.0.pieces.0.rect.height',
			'error scenes.0.representations.0.slices.0.pieces.1.style.blend',
			'error scenes.0.representations.0.slices.0.pieces.1.style.opacity',
			'error scenes.0.representations.0.slices.0.pieces.2.style.blur',
			'error scenes.0.representations.0.slices.0.pieces.3.at'
		]
	);
	const many = Array.from({ length: 13 }, (_, i) => piece(i));
	assert.deepEqual(pieceProblems({ pieces: [...many.slice(1), piece(0, { preset: 'mystery' })] }, []), [
		'warning scenes.0.representations.0.slices.0.pieces.12.preset',
		'warning scenes.0.representations.0.slices.0.pieces'
	]);
	// without ctx.presets an id that is not a code look is not judged; with them a custom preset is fine, a deleted one warns
	assert.deepEqual(pieceProblems({ pieces: [piece(0, { preset: 'mystery' })] }), []);
	const presets = [{ id: 'night', name: 'Night', fill: '#1a2b6d' }, { id: 'old', name: 'Old', removed: true }];
	assert.deepEqual(pieceProblems({ pieces: [piece(0, { preset: 'night' }), piece(1, { preset: 'old' }), piece(2, { preset: 'ink' })] }, presets), ['warning scenes.0.representations.0.slices.0.pieces.1.preset']);
	assert.deepEqual(pieceProblems({ pieces: 'x' }), ['error scenes.0.representations.0.slices.0.pieces']);
	// picture slices only
	assert.deepEqual(pieceProblems({ video: { src: 'videos/p.mp4' }, pieces: [piece(0)] }), ['warning scenes.0.representations.0.slices.0.pieces']);
});

test('slice.shot: an optional storyboard shot id (Scene · Shot · Slice, research/TEXT-ACROSS-SLICES.md §10)', () => {
	const slice = (shot?: unknown) => ({ image: 'a.webp', width: 390, height: 625, ...(shot === undefined ? {} : { shot }) });
	const shotErrors = (shot?: unknown) => groupFile({ id: 'g', renderer: { type: 'vertical' }, slices: [slice(shot)] }).filter((p) => p.path.at(-1) === 'shot').map((p) => p.level);
	assert.deepEqual(shotErrors(), []);
	assert.deepEqual(shotErrors('sb-25-4'), []);
	assert.deepEqual(shotErrors('Shot 4'), ['error']);
	assert.deepEqual(shotErrors(4), ['error']);
});

test('placement ids are unique in the chapter (a pickup is remembered by its placement id alone)', () => {
	const slice = (ids: string[]) => ({ image: 'a.webp', width: 390, height: 625, items: ids.map((id) => ({ id, item: 'cucumber', rect: { x: 1, y: 1, width: 10 } })) });
	const chapter = (groups: object[]) => ({ title: 'x', author: 'a', description: '', thumbnail: '', scenes: storyOf(groups) });
	const dup = (groups: object[]) => validateFile('chapter', chapter(groups), 'de', { file: 'x' } as never).filter((p) => p.path.at(-1) === 'id' && p.path.includes('items')).map((p) => p.path.join('.'));
	assert.deepEqual(dup([{ id: 'a', renderer: { type: 'vertical' }, slices: [slice(['c-1']), slice(['c-2'])] }]), []);
	assert.deepEqual(dup([{ id: 'a', renderer: { type: 'vertical' }, slices: [slice(['c-1'])] }, { id: 'b', renderer: { type: 'vertical' }, slices: [slice(['c-1'])] }]), ['scenes.1.representations.0.slices.0.items.0.id']);
});
