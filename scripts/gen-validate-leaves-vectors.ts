// One-off generator for server/schema/tables/validate-leaves.vectors.json (#1168): the expected column of every case
// is computed by the real TS functions so the deck-story port is checked against them, byte-exact. Re-run after a
// change to the leaf helpers: `node --experimental-transform-types scripts/gen-validate-leaves-vectors.ts`.
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { parseEntityKey } from '../shared/content/src/entities.ts';
import { isAnchor, anchorFactors, anchoredRect } from '../shared/content/src/anchor.ts';
import { isDialogFit, dialogFit } from '../shared/content/src/dialog-fit.ts';
import { isFreeTail } from '../shared/content/src/dialog-tail.ts';
import { parseFrameRatio, isFrameRatioAllowed, frameSliceSize } from '../shared/content/src/content.ts';
import { mediaLocaleSegment, mediaPathsWithLocale, mediaLocaleMessage } from '../shared/content/src/media.ts';
import { isMediaQuality } from '../shared/content/src/media-quality.ts';
import { intervalMinutes, isTimedInterval, repeatOf, repeatProblem } from '../shared/content/src/recurrence.ts';
import { placementRespawnProblem } from '../shared/content/src/respawn.ts';
import { resolveCharacterId } from '../shared/content/src/characters.ts';
import { textOf } from '../shared/content/src/validate.ts';

const EVENT_ID = /^[A-Za-z0-9_-]{1,64}$/;
const DATE = /^\d{4}-\d{2}-\d{2}$/;

const U = undefined;

// `undefined` cannot live in JSON: cases that need it carry `"undefined": true` instead of `value`
const cases = <T>(values: unknown[], run: (v: any) => T) =>
	values.map((v) => (v === U ? { undefined: true, expect: run(v) } : { value: v, expect: run(v) }));

const tuna = { default: { hours: 4 }, min: { hours: 1 }, max: { days: 1 } };

const vectors = {
	description:
		'The pure leaf helpers of the validator port (#1168): textOf, the DATE / EVENT_ID checks, recurrence (repeatOf / repeatProblem / intervalMinutes / isTimedInterval), parseEntityKey, the anchor / dialog-fit / dialog-tail / frame-ratio checks, the media locale-segment scan, isMediaQuality, placementRespawnProblem and resolveCharacterId. Run by deck-story\'s tests and shared/content\'s validate-leaves-vectors test; `undefined` marks inputs that are absent (JS undefined, not JSON).',
	textOf: cases(['x', ['a', 'b'], 5, null, U, [1, null, 'x'], [], ['a', ['b', 'c']], { a: 1 }], textOf),
	eventId: cases(['abc-1_X', '', 'a'.repeat(65), 'with space', 'umläut', 'a'.repeat(64), '.dot'], (v) => typeof v === 'string' && EVENT_ID.test(v)),
	date: cases(['2025-10-04', '2025-1-4', 'abcd-ef-gh', '2025-13-45', '', '2025-10-04x'], (v) => typeof v === 'string' && DATE.test(v)),
	intervalMinutes: cases(['visit', { minutes: 5 }, { hours: 2 }, { days: 365 }, { days: 366 }, { minutes: 0 }, { minutes: 1.5 }, { minutes: 1, extra: 2 }, 'x', null, [], {}, { minutes: '5' }], intervalMinutes),
	isTimedInterval: cases(['visit', { minutes: 5 }, { hours: 0 }, null, []], isTimedInterval),
	repeat: cases([U, null, 'every', [], 5, { mode: 'every' }, { mode: 'view' }, { mode: 'once' }, { mode: 'interval', every: { minutes: 5 } }, { mode: 'interval' }, { mode: 'every', every: { hours: 1 } }, { mode: 'x' }, { mode: 'every', extra: 1 }, { every: { minutes: 5 } }], (v) => ({ problem: repeatProblem(v), repeat: repeatOf(v) })),
	parseEntityKey: cases(
		[
			'chapter:catpope:2',
			'chapter:catpope:2:de',
			'chapter:catpope:0:en',
			'chapter:catpope:01',
			'chapter:catpope',
			'chapter:catpope:2:de:x',
			'season:catpope:1',
			'season:catpope:0',
			'toon:catpope',
			'toon-settings:catpope:de',
			'cast:x',
			'credits:x',
			'season-script:x:1:en',
			'chapter-script:x:0:de',
			'kanon:toon.catpope',
			'kanon:toon.catpope:de',
			'kanon:toon.catpope:DE',
			'kanon:character.catpope.human',
			'kanon:character.catpope.human.visor',
			'kanon:place.cathedral:en',
			'kanon:bad',
			'kanon:toon.scutoons',
			'storyboard:x:2',
			'storyboard:x:2:de',
			'characters',
			'characters:x',
			'events',
			'map',
			'colorations',
			'place:cathedral',
			'place:Cathedral',
			'route:r-1',
			'character:catpope',
			'scene:s1',
			'item:camera',
			'item:CAME-RA_1.x',
			'item:x:y',
			'nope:x',
			'',
			'chapter:x:9999999'
		],
		parseEntityKey
	),
	isAnchor: cases(['tl', 'br', 'c', 'xx', '', 5, null], isAnchor),
	anchorFactors: cases(['tl', 't', 'tr', 'l', 'c', 'r', 'bl', 'b', 'br', 'nope', null, U], anchorFactors),
	anchoredRect: [
		{ rect: { x: 90, y: 50, width: 40, height: 20 }, anchor: null, expect: anchoredRect({ x: 90, y: 50, width: 40, height: 20 }, undefined) },
		{ rect: { x: 90, y: 50, width: 40, height: 20 }, anchor: 'tr', expect: anchoredRect({ x: 90, y: 50, width: 40, height: 20 }, 'tr') },
		{ rect: { x: 90, y: 50, width: 40, height: 20 }, anchor: 'c', expect: anchoredRect({ x: 90, y: 50, width: 40, height: 20 }, 'c') },
		{ rect: { x: 90, y: 50, width: 40, height: 20 }, anchor: 'br', expect: anchoredRect({ x: 90, y: 50, width: 40, height: 20 }, 'br') },
		{ rect: { x: 50, y: 80, width: 20 }, anchor: 'b', height: 10, expect: anchoredRect({ x: 50, y: 80, width: 20 }, 'b', 10) },
		{ rect: { x: 50, y: 80, width: 20 }, anchor: 'b', expect: anchoredRect({ x: 50, y: 80, width: 20 }, 'b') }
	],
	isDialogFit: cases(['width', 'height', 'fixed', 'x', 5, null], isDialogFit),
	dialogFit: cases(
		[{ fit: 'width' }, { fit: 'x', rect: { height: 5 } }, { rect: { height: 5 } }, { rect: {} }, {}, { rect: null }, { fit: 'fixed' }, { fit: 3, rect: { height: 2 } }],
		dialogFit
	),
	isFreeTail: cases(
		[
			{ kind: 'speech', tip: { x: 1, y: 2 }, base: { side: 'bottom', at: 0.5 } },
			{ kind: 'thought', tip: { x: -10, y: 120 }, base: { side: 'left', at: 0 } },
			{ kind: 'x', tip: { x: 1, y: 2 }, base: { side: 'bottom', at: 0.5 } },
			{ kind: 'speech', base: { side: 'bottom', at: 0.5 } },
			{ kind: 'speech', tip: { x: 'a', y: 2 }, base: { side: 'bottom', at: 0.5 } },
			{ kind: 'speech', tip: { x: 1, y: 2 }, base: { side: 'down', at: 0.5 } },
			{ kind: 'speech', tip: { x: 1, y: 2 }, base: { side: 'bottom', at: '0.5' } },
			'bottom-left',
			null,
			[]
		],
		isFreeTail
	),
	parseFrameRatio: cases(['9:16', '4:1', '1:4', '5:8', '9,16', '4 : 1', [9, 16], [9, '16'], 'abc', '0:16', [1, 2, 3], '16:9:1', null, '0,5:1'], parseFrameRatio),
	isFrameRatioAllowed: cases(['4:1', '4.1:1', '1:4', '1:4.1', '1:5', '9:16', 'x', null], isFrameRatioAllowed),
	frameSliceSize: [
		{ ratio: '9:16', expect: frameSliceSize('9:16') },
		{ ratio: '5:8', expect: frameSliceSize('5:8') },
		{ ratio: '1:1', expect: frameSliceSize('1:1') },
		{ ratio: '4:1', width: 100, expect: frameSliceSize('4:1', 100) },
		{ ratio: 'x', expect: frameSliceSize('x') }
	],
	mediaLocaleSegment: cases(
		['images/1x/de/x.webp', 'x_en.webp', 'x-de.mp3', 'x.de.png', 'en/x.webp', 'x.webp', 'deen/x.webp', 'x_eng.webp', 'x-en-US.webp', 'a/b_en.JPEG', 'de.txt', 'x.99.webp', 'x_de', 'a/EN/x.webp'],
		mediaLocaleSegment
	),
	mediaPathsWithLocale: [
		{
			data: { image: 'a.webp', s: { src: 'b_en.webp', list: ['c.webp', 'd/de/e.mp3'] }, n: 5, ok: null },
			expect: mediaPathsWithLocale({ image: 'a.webp', s: { src: 'b_en.webp', list: ['c.webp', 'd/de/e.mp3'] }, n: 5, ok: null })
		},
		{ data: ['x.webp', { y: 'en/f.webp' }], expect: mediaPathsWithLocale(['x.webp', { y: 'en/f.webp' }]) },
		{ data: 'de/x.webp', expect: mediaPathsWithLocale('de/x.webp') },
		{ data: { clean: 'x.webp' }, expect: mediaPathsWithLocale({ clean: 'x.webp' }) }
	],
	mediaLocaleMessage: [
		{ value: 'b_en.webp', locale: 'en', expect: mediaLocaleMessage('b_en.webp', 'en') },
		{ value: 'd/de/e.mp3', locale: 'de', expect: mediaLocaleMessage('d/de/e.mp3', 'de') }
	],
	isMediaQuality: cases(['low', 'medium', 'high', 'auto', 'x', 5, null], isMediaQuality),
	placementRespawnProblem: [
		{ choice: { minutes: 5 }, rule: tuna, expect: placementRespawnProblem({ minutes: 5 }, tuna) },
		{ choice: { hours: 30 }, rule: tuna, expect: placementRespawnProblem({ hours: 30 }, tuna) },
		{ choice: { hours: 2 }, rule: tuna, expect: placementRespawnProblem({ hours: 2 }, tuna) },
		{ choice: 'never', rule: tuna, expect: placementRespawnProblem('never', tuna) },
		{ choice: 'x', rule: tuna, expect: placementRespawnProblem('x', tuna) },
		{ choice: 5, rule: tuna, expect: placementRespawnProblem(5, tuna) },
		{ choice: { hours: 2 }, rule: null, expect: placementRespawnProblem({ hours: 2 }, null) },
		{ choice: { hours: 2 }, undefined: true, rule: tuna, expect: placementRespawnProblem(undefined, tuna) },
		{ choice: { minutes: 5 }, ruleUndefined: true, expect: placementRespawnProblem({ minutes: 5 }, undefined) }
	],
	resolveCharacterId: [
		{ id: 'plf', expect: resolveCharacterId('plf') },
		{ id: 'plf', persona: 'x', expect: resolveCharacterId('plf', 'x') },
		{ id: 'plf', persona: 'regular', expect: resolveCharacterId('plf', 'regular') },
		{ id: 'cat', expect: resolveCharacterId('cat') },
		{ id: 'cat', persona: 'human', expect: resolveCharacterId('cat', 'human') },
		{ id: 'mountain-tiger', persona: 'dog', expect: resolveCharacterId('mountain-tiger', 'dog') },
		{ id: 'unknown', expect: resolveCharacterId('unknown') },
		{ id: 'unknown', persona: 'ghost', expect: resolveCharacterId('unknown', 'ghost') },
		{ id: 'unknown', persona: '', expect: resolveCharacterId('unknown', '') }
	]
};

const file = join(fileURLToPath(new URL('.', import.meta.url)), '../server/schema/tables/validate-leaves.vectors.json');
writeFileSync(file, JSON.stringify(vectors, null, '\t') + '\n');
console.log('wrote', file);
