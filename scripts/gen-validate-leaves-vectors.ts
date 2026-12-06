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
import { textOf, checkCover } from '../shared/content/src/validate.ts';
import { frozenSequenceProblems } from '../shared/content/src/seasons.ts';
import { webtoonSpots } from '../shared/content/src/webtoon.ts';
import { stuckPoints, stuckMessage } from '../shared/content/src/stuck.ts';
import { parseKanonSubject, kanonRole, kanonProblems } from '../shared/content/src/kanon.ts';
import { checkWorldMap } from '../shared/content/src/map.ts';
import { checkRelatedItems } from '../shared/content/src/albums.ts';
import { collageProblems, gradientProblems, colorationProblems } from '../shared/content/src/collage.ts';
import { coverLetteringOn } from '../shared/content/src/cover.ts';
import { groupAxis, sliceEdges, dialogBox, rectBox, crossedEdges, edgeReason, dialogCollisions } from '../shared/content/src/slice-edges.ts';
import { estimatedWidth } from '../shared/content/src/dialog-fit.ts';

const EVENT_ID = /^[A-Za-z0-9_-]{1,64}$/;
const DATE = /^\d{4}-\d{2}-\d{2}$/;

const U = undefined;

// `undefined` cannot live in JSON: cases that need it carry `"undefined": true` instead of `value`
const cases = <T>(values: unknown[], run: (v: any) => T) =>
	values.map((v) => (v === U ? { undefined: true, expect: run(v) } : { value: v, expect: run(v) }));

const tuna = { default: { hours: 4 }, min: { hours: 1 }, max: { days: 1 } };

// the `add(level, path, message)` checkers (checkRelatedItems, collageProblems, gradientProblems, colorationProblems)
// collected into plain rows
const collectProblems = (run: (add: (level: string, path: (string | number)[], message: string) => void) => void) => {
	const problems: { level: string; path: (string | number)[]; message: string }[] = [];
	run((level, path, message) => problems.push({ level, path, message }));
	return problems;
};

const vectors = {
	description:
		'The pure leaf helpers of the validator port (#1168): textOf, the DATE / EVENT_ID checks, recurrence (repeatOf / repeatProblem / intervalMinutes / isTimedInterval), parseEntityKey, the anchor / dialog-fit / dialog-tail / frame-ratio checks, the media locale-segment scan, isMediaQuality, placementRespawnProblem and resolveCharacterId. Run by deck-story\'s tests and shared/content\'s validate-leaves-vectors test; `undefined` marks inputs that are absent (JS undefined, not JSON).',
	textOf: cases(['x', ['a', 'b'], 5, null, U, [1, null, 'x'], [], ['a', ['b', 'c']], { a: 1 }], textOf),
	eventId: cases(['abc-1_X', '', 'a'.repeat(65), 'with space', 'umläut', 'a'.repeat(64), '.dot'], (v) => typeof v === 'string' && EVENT_ID.test(v)),
	date: cases(['2025-10-04', '2025-1-4', 'abcd-ef-gh', '2025-13-45', '', '2025-10-04x'], (v) => typeof v === 'string' && DATE.test(v)),
	intervalMinutes: cases(
		['visit', { minutes: 5 }, { hours: 2 }, { days: 365 }, { days: 366 }, { minutes: 0 }, { minutes: 1.5 }, { minutes: 1, extra: 2 }, 'x', null, [], {}, { minutes: '5' }, { hours: 1e18 }, { days: 1e30 }],
		intervalMinutes
	),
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
	],
	// ── cut 2 (mandymozart/scutoons#1169): the mid-size leaf batch ─────────────────────────────────────────────
	frozenSequence: (() => {
		const run = (published: any, edited: any, season: any) => frozenSequenceProblems(published, edited, season ?? '');
		return [
			{
				published: [{ number: 1 }, { number: 2 }],
				edited: [{ number: 1 }, { number: 2 }, { number: 3 }],
				season: 2,
				expect: run([{ number: 1 }, { number: 2 }], [{ number: 1 }, { number: 2 }, { number: 3 }], 2)
			},
			{
				published: [{ number: 1 }, { number: 2 }],
				edited: [{ number: 2 }, { number: 1 }],
				season: 2,
				expect: run([{ number: 1 }, { number: 2 }], [{ number: 2 }, { number: 1 }], 2)
			},
			{
				published: [{ number: 1 }, { number: 2 }],
				edited: [{ number: 1 }],
				expect: run([{ number: 1 }, { number: 2 }], [{ number: 1 }], '')
			},
			{
				published: [{ number: 1 }, { number: 2, status: 'draft' }],
				edited: [{ number: 2 }, { number: 1 }],
				season: 'x',
				expect: run([{ number: 1 }, { number: 2, status: 'draft' }], [{ number: 2 }, { number: 1 }], 'x')
			},
			{
				published: [{ number: 0 }, { number: 1 }],
				edited: [{ number: 1 }, { number: 0 }],
				expect: run([{ number: 0 }, { number: 1 }], [{ number: 1 }, { number: 0 }], 1)
			},
			{
				published: [{ number: 1 }, { number: 2, status: { de: 'draft', en: 'published' } }],
				edited: [{ number: 2 }, { number: 1 }],
				season: 3,
				expect: run([{ number: 1 }, { number: 2, status: { de: 'draft', en: 'published' } }], [{ number: 2 }, { number: 1 }], 3)
			},
			{
				published: [{ number: '3' }, { number: 4 }],
				edited: [{ number: 4 }, { number: '3' }],
				expect: run([{ number: '3' }, { number: 4 }], [{ number: 4 }, { number: '3' }], '')
			},
			{ published: null, edited: [], expect: run(null, [], '') },
			{ published: 'x', edited: 'y', expect: run('x', 'y', 1) },
			{
				published: [{ number: 1 }, { number: 2 }],
				edited: [{ number: 3 }, { number: 1 }, { number: 2 }],
				season: 'ozeanis',
				expect: run([{ number: 1 }, { number: 2 }], [{ number: 3 }, { number: 1 }, { number: 2 }], 'ozeanis')
			}
		];
	})(),
	webtoonSpots: [
		{
			chapter: { scenes: [{ representations: [{ kind: 'story' }, { kind: 'webtoon', id: 'w1' }] }, { representations: 'x' }, { representations: [{ kind: 'webtoon', id: 'w2' }] }] },
			expect: webtoonSpots({
				scenes: [{ representations: [{ kind: 'story' }, { kind: 'webtoon', id: 'w1' }] }, { representations: 'x' }, { representations: [{ kind: 'webtoon', id: 'w2' }] }]
			}).map((s) => ({ story: s.story, rep: s.rep, path: s.path, scene: s.scene }))
		},
		{ chapter: { scenes: [] }, expect: webtoonSpots({ scenes: [] }).map((s) => ({ story: s.story, rep: s.rep, path: s.path, scene: s.scene })) },
		{ chapter: null, expect: webtoonSpots(null).map((s) => ({ story: s.story, rep: s.rep, path: s.path, scene: s.scene })) },
		{ chapter: { scenes: ['x', { representations: [{ kind: 'webtoon' }] }] }, expect: webtoonSpots({ scenes: ['x', { representations: [{ kind: 'webtoon' }] }] }).map((s) => ({ story: s.story, rep: s.rep, path: s.path, scene: s.scene })) }
	],
	stuck: (() => {
		const groups1 = [
			{ events: [{ type: 'addChoice' }, { type: 'addChoice', if: { variable: 'x' } }, { type: 'showChoices' }] },
			{ slices: [{ events: [{ type: 'addChoice', if: { expr: 'a' } }, { type: 'addChoice', if: { variable: 'b' } }, { type: 'showChoices' }], items: [{ events: [{ type: 'addChoice' }, { type: 'showChoices' }] }] }] },
			{ events: [{ type: 'addChoice', if: { variable: 'x' } }, { type: 'divert' }, { type: 'addChoice' }, { type: 'showChoices' }] },
			{ events: [{ type: 'addChoice', if: { variable: 'x' } }, { type: 'divert', if: { variable: 'y' } }, { type: 'addChoice', if: { variable: 'z' } }, { type: 'showChoices' }] }
		];
		return [{ groups: groups1, expect: stuckPoints(groups1).map((p) => ({ ...p, message: stuckMessage(p) })) }, { groups: [{ events: [] }], expect: stuckPoints([{ events: [] }]).map((p) => ({ ...p, message: stuckMessage(p) })) }];
	})(),
	kanonRole: cases(
		['toon.catpope', 'place.cathedral', 'character.catpope', 'character.catpope.human', 'character.catpope.human.visor', 'bad', 'toon.scutoons'],
		(s: any) => {
			const subject = parseKanonSubject(s);
			return subject ? kanonRole(subject) : null;
		}
	),
	kanonProblems: [
		{ text: 'intro\n## Backstory\nx\n## Who\ny', role: 'character', expect: kanonProblems('intro\n## Backstory\nx\n## Who\ny', 'character') },
		{ text: '## Who\n## Backstory', role: 'character', expect: kanonProblems('## Who\n## Backstory', 'character') },
		{ text: '## Backstory\n## Backstory', role: 'character', expect: kanonProblems('## Backstory\n## Backstory', 'character') },
		{ text: '## Nonsense\n## Wer', role: 'character', expect: kanonProblems('## Nonsense\n## Wer', 'character') },
		{ text: '## Vorgeschichte\n## Regeln', role: 'character', expect: kanonProblems('## Vorgeschichte\n## Regeln', 'character') },
		{ text: '## Look\n## When\n## What', role: 'look', expect: kanonProblems('## Look\n## When\n## What', 'look') },
		{ text: 'no headings at all', role: 'toon', expect: kanonProblems('no headings at all', 'toon') },
		{ text: '##Premise\n##  Tone  \n', role: 'toon', expect: kanonProblems('##Premise\n##  Tone  \n', 'toon') }
	],
	checkWorldMap: [
		{
			map: { width: 2048, height: 1046, layers: [{ id: 'terrain', image: 'map/t.svg' }], locations: [{ id: 'well', name: { de: 'Brunnen' }, x: 1, y: 2, toons: ['catpope'] }], routes: [] },
			expect: checkWorldMap({ width: 2048, height: 1046, layers: [{ id: 'terrain', image: 'map/t.svg' }], locations: [{ id: 'well', name: { de: 'Brunnen' }, x: 1, y: 2, toons: ['catpope'] }], routes: [] })
		},
		{ map: 5, expect: checkWorldMap(5) },
		{ map: { layers: 'x', locations: 'x', routes: 'x' }, expect: checkWorldMap({ layers: 'x', locations: 'x', routes: 'x' }) },
		{
			map: { width: 100, height: 50, layers: [{ id: 'a', image: 'x.bmp', tiles: { path: 't', levels: 3, px: 5 }, fog: { radius: 0 } }, { id: 'a' }, { id: 'UPPER', image: 'i.svg' }], locations: [{ id: 'p1', name: 'x', x: -1, y: 2, toons: ['nope'], unlock: true, size: 99, view: { zoom: 99, offset: 'x' }, cells: [{ q: 0, r: 0 }, { q: 2, r: 2 }], gates: { entry: { x: 'a' }, exit: { x: 1, y: 2, handle: 5 } }, image: { src: 'i.png', anchor: { x: 200, y: 0 }, variants: { ultra: 'x' } } }, { name: { de: 'y' }, x: 0, y: 0 }], routes: [{ id: 'r', name: { en: 'R' }, toons: ['catpope'], style: 'magic', network: 'subway', waypoints: [{ id: 'f1', x: 5, y: 5 }, { location: 'nowhere' }, { location: 'p1' }] }], regions: [{ id: 'g', name: { de: 'G' }, cells: [[0, 0, 2], [1, 5, 1]], colour: '#fff', sign: {}, representative: 5, vegetation: 3 }] },
			toons: ['catpope'],
			languages: ['de', 'en'],
			expect: checkWorldMap(
				{
					width: 100,
					height: 50,
					layers: [
						{ id: 'a', image: 'x.bmp', tiles: { path: 't', levels: 3, px: 5 }, fog: { radius: 0 } },
						{ id: 'a' },
						{ id: 'UPPER', image: 'i.svg' }
					],
					locations: [
						{
							id: 'p1',
							name: 'x',
							x: -1,
							y: 2,
							toons: ['nope'],
							unlock: true,
							size: 99,
							view: { zoom: 99, offset: 'x' },
							cells: [
								{ q: 0, r: 0 },
								{ q: 2, r: 2 }
							],
							gates: { entry: { x: 'a' }, exit: { x: 1, y: 2, handle: 5 } },
							image: { src: 'i.png', anchor: { x: 200, y: 0 }, variants: { ultra: 'x' } }
						},
						{ name: { de: 'y' }, x: 0, y: 0 }
					],
					routes: [{ id: 'r', name: { en: 'R' }, toons: ['catpope'], style: 'magic', network: 'subway', waypoints: [{ id: 'f1', x: 5, y: 5 }, { location: 'nowhere' }, { location: 'p1' }] }],
					regions: [{ id: 'g', name: { de: 'G' }, cells: [[0, 0, 2], [1, 5, 1]], colour: '#fff', sign: {}, representative: 5, vegetation: 3 }]
				},
				{ toons: ['catpope'], languages: ['de', 'en'] }
			)
		},
		{
			map: { width: 2048, height: 1046, layers: [], locations: [{ id: 'a', name: { de: 'A' }, x: 0, y: 0, toons: ['t'], cells: [{ q: 0, r: 0 }, { q: 1, r: 0 }] }], routes: [{ id: 'r', name: { de: 'R' }, toons: ['t'], waypoints: [{ location: 'a' }, { id: 'w', x: 1, y: 1 }, { location: 'b' }] }], regions: [{ id: 'g', name: { de: 'G' }, cells: [] }] },
			expect: checkWorldMap({
				width: 2048,
				height: 1046,
				layers: [],
				locations: [{ id: 'a', name: { de: 'A' }, x: 0, y: 0, toons: ['t'], cells: [{ q: 0, r: 0 }, { q: 1, r: 0 }] }],
				routes: [{ id: 'r', name: { de: 'R' }, toons: ['t'], waypoints: [{ location: 'a' }, { id: 'w', x: 1, y: 1 }, { location: 'b' }] }],
				regions: [{ id: 'g', name: { de: 'G' }, cells: [] }]
			})
		}
	],
	checkRelatedItems: [
		{ value: ['a', 'b'], known: ['a', 'b', 'c'], expect: collectProblems((add) => checkRelatedItems(['a', 'b'], ['a', 'b', 'c'], add)) },
		{ value: ['a', 'a', 'x'], known: ['a'], expect: collectProblems((add) => checkRelatedItems(['a', 'a', 'x'], ['a'], add)) },
		{ value: 'x', expect: collectProblems((add) => checkRelatedItems('x', ['a'], add)) },
		{ value: [1], expect: collectProblems((add) => checkRelatedItems([1], ['a'], add)) },
		{ value: ['a', 'b'], expect: collectProblems((add) => checkRelatedItems(['a', 'b'], undefined, add)) },
		{ undefined: true, expect: collectProblems((add) => checkRelatedItems(undefined, ['a'], add)) }
	],
	collageProblems: [
		{ pieces: 'x', host: 'slice', expect: collectProblems((add) => collageProblems('x', 'slice', add)) },
		{
			pieces: [{ id: 'p1', src: 'a.webp', ratio: 2, rect: { x: 10, y: 10, width: 50 } }],
			host: 'slice',
			expect: collectProblems((add) => collageProblems([{ id: 'p1', src: 'a.webp', ratio: 2, rect: { x: 10, y: 10, width: 50 } }], 'slice', add))
		},
		{
			pieces: [
				{ id: 'p1', src: 'a.txt', ratio: -1, rect: { x: 'x', width: 0, height: 5 }, anchor: 'zz', rotation: 'r', at: { bar: 1 }, behind: true, style: 'x', preset: 5 },
				{ id: 'p1', src: 'b.svg', ratio: 1, rect: { x: 0, y: 0, width: 1 }, figure: { id: 5, view: 'nope' }, preset: 'ghost' }
			],
			host: 'slice',
			expect: collectProblems((add) =>
				collageProblems(
					[
						{ id: 'p1', src: 'a.txt', ratio: -1, rect: { x: 'x', width: 0, height: 5 }, anchor: 'zz', rotation: 'r', at: { bar: 1 }, behind: true, style: 'x', preset: 5 },
						{ id: 'p1', src: 'b.svg', ratio: 1, rect: { x: 0, y: 0, width: 1 }, figure: { id: 5, view: 'nope' }, preset: 'ghost' }
					],
					'slice',
					add
				)
			)
		},
		{
			pieces: [
				{ id: 's1', src: 'a.png', ratio: 1, rect: { x: 0, y: 0, width: 2 }, preset: 'mypreset', style: { blur: { amount: 30, from: { x: 0, y: 0 } }, outline: { color: 'red', width: 9 }, shadow: { color: '#fff', x: 'a', blur: 30, opacity: 2 } } },
				{ id: 's2', src: 'b.svg', ratio: 1, rect: { x: 0, y: 0, width: 2 }, at: { bar: '6a', nth: 0, staff: '2', page: 'yes' }, preset: 'gone' }
			],
			host: 'score',
			presets: [
				{ id: 'mypreset', name: 'My Preset', blur: { amount: 5 } },
				{ id: 'gone', name: 'Gone', removed: true },
				{ id: 'ink', name: 'Shadow' }
			],
			expect: collectProblems((add) =>
				collageProblems(
					[
						{ id: 's1', src: 'a.png', ratio: 1, rect: { x: 0, y: 0, width: 2 }, preset: 'mypreset', style: { blur: { amount: 30, from: { x: 0, y: 0 } }, outline: { color: 'red', width: 9 }, shadow: { color: '#fff', x: 'a', blur: 30, opacity: 2 } } },
						{ id: 's2', src: 'b.svg', ratio: 1, rect: { x: 0, y: 0, width: 2 }, at: { bar: '6a', nth: 0, staff: '2', page: 'yes' }, preset: 'gone' }
					],
					'score',
					add,
					[
						{ id: 'mypreset', name: 'My Preset', blur: { amount: 5 } },
						{ id: 'gone', name: 'Gone', removed: true },
						{ id: 'ink', name: 'Shadow' }
					]
				)
			)
		},
		{
			pieces: Array.from({ length: 13 }, (_, i) => ({ id: `p${i}`, src: 'a.webp', ratio: 1, rect: { x: 0, y: 0, width: 1 }, style: { shadow: { color: '#fff', x: 1, y: 1, blur: 1 } } })),
			host: 'slice',
			expect: collectProblems((add) =>
				collageProblems(
					Array.from({ length: 13 }, (_, i) => ({ id: `p${i}`, src: 'a.webp', ratio: 1, rect: { x: 0, y: 0, width: 1 }, style: { shadow: { color: '#fff', x: 1, y: 1, blur: 1 } } })),
					'slice',
					add
				)
			)
		}
	],
	gradientProblems: [
		{ fill: { angle: 'x', stops: [{ at: 0, color: '#fff' }] }, expect: collectProblems((add) => gradientProblems({ angle: 'x', stops: [{ at: 0, color: '#fff' }] }, [], add)) },
		{ fill: { stops: 'x' }, expect: collectProblems((add) => gradientProblems({ stops: 'x' }, [], add)) },
		{
			fill: { stops: [{ at: 50, color: '#fff' }, { at: 20, color: 'red', opacity: 2 }, 'x', { at: 200, color: '#000000' }] },
			expect: collectProblems((add) => gradientProblems({ stops: [{ at: 50, color: '#fff' }, { at: 20, color: 'red', opacity: 2 }, 'x', { at: 200, color: '#000000' }] }, [], add))
		}
	],
	colorationProblems: [
		{ doc: { presets: 'x' }, expect: collectProblems((add) => colorationProblems({ presets: 'x' }, add)) },
		{ doc: 5, expect: collectProblems((add) => colorationProblems(5, add)) },
		{
			doc: {
				presets: [
					{ id: 'mypreset', name: 'My Preset', blend: 'nope', fill: 'red', outline: 'x', shadow: 5, opacity: 2 },
					{ id: 'ink', name: 'Ink' },
					{ id: 'BAD ID', name: 'Bad' },
					{ id: 'mypreset', name: 'Dup' },
					'x',
					{ id: 'other', name: 'my preset', removed: 'yes' },
					{ id: 'third', name: 'My Preset' }
				]
			},
			expect: collectProblems((add) =>
				colorationProblems(
					{
						presets: [
							{ id: 'mypreset', name: 'My Preset', blend: 'nope', fill: 'red', outline: 'x', shadow: 5, opacity: 2 },
							{ id: 'ink', name: 'Ink' },
							{ id: 'BAD ID', name: 'Bad' },
							{ id: 'mypreset', name: 'Dup' },
							'x',
							{ id: 'other', name: 'my preset', removed: 'yes' },
							{ id: 'third', name: 'My Preset' }
						]
					},
					add
				)
			)
		}
	],
	coverLetteringOn: cases([true, false, {}, { square: [] }, [], 'x', null, U, 5], coverLetteringOn),
	checkCover: (() => {
		const collect = (cover: any, languages?: string[]) => {
			const problems: { level: string; path: (string | number)[]; message: string }[] = [];
			checkCover(
				{
					error: (path: any, message: string) => problems.push({ level: 'error', path, message }),
					warn: (path: any, message: string) => problems.push({ level: 'warning', path, message })
				} as any,
				cover,
				languages
			);
			return problems;
		};
		return [
			{ cover: 'x', expect: collect('x') },
			{ cover: { square: 'a.webp', portrait: 'b.txt' }, expect: collect({ square: 'a.webp', portrait: 'b.txt' }) },
			{ cover: { lettering: 5 }, expect: collect({ lettering: 5 }) },
			{ cover: { lettering: true }, expect: collect({ lettering: true }) },
			{ cover: { square: 'a.webp', lettering: { square: 'x', weird: [], portrait: [{ text: 'nope' }, { text: 'custom', custom: { de: 'Hallo' } }, { text: 'season', x: 200, size: 0, quotes: 'y', align: 'mid', color: 'neon' }, { text: 'toon', custom: { de: 'x' } }, 'x'] } }, languages: ['de', 'en'], expect: collect({ square: 'a.webp', lettering: { square: 'x', weird: [], portrait: [{ text: 'nope' }, { text: 'custom', custom: { de: 'Hallo' } }, { text: 'season', x: 200, size: 0, quotes: 'y', align: 'mid', color: 'neon' }, { text: 'toon', custom: { de: 'x' } }, 'x'] } }, ['de', 'en']) }
		];
	})(),
	groupAxis: cases([{ renderer: { type: 'horizontal' } }, { renderer: { type: 'horizontal', params: { endless: true } } }, { renderer: { type: 'vertical' } }, {}, null], groupAxis),
	sliceEdges: [
		{ group: { slices: [{}, {}, {}] }, index: 0, expect: sliceEdges({ slices: [{}, {}, {}] }, 0) },
		{ group: { slices: [{}, {}, {}] }, index: 1, expect: sliceEdges({ slices: [{}, {}, {}] }, 1) },
		{ group: { slices: [{}, {}, {}] }, index: 2, expect: sliceEdges({ slices: [{}, {}, {}] }, 2) },
		{ group: { renderer: { type: 'horizontal' }, slices: [{}] }, index: 0, expect: sliceEdges({ renderer: { type: 'horizontal' }, slices: [{}] }, 0) },
		{ group: { renderer: { type: 'horizontal' }, slices: [{}, {}, {}] }, index: 1, expect: sliceEdges({ renderer: { type: 'horizontal' }, slices: [{}, {}, {}] }, 1) },
		{ group: { renderer: { type: 'horizontal', params: { endless: true } }, slices: [{}] }, index: 0, expect: sliceEdges({ renderer: { type: 'horizontal', params: { endless: true } }, slices: [{}] }, 0) }
	],
	dialogBox: cases(
		[
			{ rect: { x: 50, y: 50, width: 30, height: 10 } },
			{ rect: { x: 50, y: 50, width: 30 }, anchor: 'c' },
			{ rect: { x: 50, y: 50 }, fit: 'width', text: 'hello world' },
			{ rect: { x: 'x', y: 5, width: 5 } },
			{ rect: null },
			{ fit: 'width', text: 'a longer text box here', size: 4, rect: {} }
		],
		dialogBox
	),
	rectBox: [
		{ rect: { x: 50, y: 50, width: 30, height: 10 }, expect: rectBox({ x: 50, y: 50, width: 30, height: 10 }) },
		{ rect: { x: 50, y: 50, width: 30 }, anchor: 'br', expect: rectBox({ x: 50, y: 50, width: 30 }, 'br') },
		{ rect: { x: 50, y: 50 }, expect: rectBox({ x: 50, y: 50 }) },
		{ rect: 'x', expect: rectBox('x') }
	],
	crossedEdges: [
		{ box: { left: 50, top: 50, width: 30, height: 10 }, edges: { top: 'open', right: 'column', bottom: 'group-end', left: 'column' }, expect: crossedEdges({ left: 50, top: 50, width: 30, height: 10 }, { top: 'open', right: 'column', bottom: 'group-end', left: 'column' }) },
		{ box: { left: -5, top: -5, width: 120, height: 120 }, edges: { top: 'group-end', right: 'column', bottom: 'open', left: 'column' }, expect: crossedEdges({ left: -5, top: -5, width: 120, height: 120 }, { top: 'group-end', right: 'column', bottom: 'open', left: 'column' }) },
		{ box: { left: 10, top: 95, width: 30 }, edges: { top: 'open', right: 'open', bottom: 'screen', left: 'open' }, expect: crossedEdges({ left: 10, top: 95, width: 30, height: null }, { top: 'open', right: 'open', bottom: 'screen', left: 'open' }) }
	],
	edgeReason: [
		{ edge: 'column', side: 'left', expect: edgeReason('column', 'left') },
		{ edge: 'screen', side: 'top', expect: edgeReason('screen', 'top') },
		{ edge: 'strip-end', side: 'left', expect: edgeReason('strip-end', 'left') },
		{ edge: 'strip-end', side: 'right', expect: edgeReason('strip-end', 'right') },
		{ edge: 'group-end', side: 'top', expect: edgeReason('group-end', 'top') },
		{ edge: 'group-end', side: 'bottom', expect: edgeReason('group-end', 'bottom') },
		{ edge: 'open', side: 'left', expect: edgeReason('open', 'left') }
	],
	dialogCollisions: [
		{
			group: {
				slices: [
					{ width: 390, height: 624, dialog: [{ rect: { x: 50, y: 95, width: 40, height: 20 }, text: 'first box' }] },
					{ width: 390, height: 624, dialog: [{ rect: { x: 50, y: 0, width: 40, height: 20 }, text: 'second box' }] }
				]
			},
			expect: dialogCollisions({
				slices: [
					{ width: 390, height: 624, dialog: [{ rect: { x: 50, y: 95, width: 40, height: 20 }, text: 'first box' }] },
					{ width: 390, height: 624, dialog: [{ rect: { x: 50, y: 0, width: 40, height: 20 }, text: 'second box' }] }
				]
			})
		},
		{
			group: { renderer: { type: 'horizontal' }, slices: [{ width: 390, height: 624, dialog: [{ rect: { x: 95, y: 10, width: 20, height: 30 }, text: 'a' }] }, { width: 390, height: 624, dialog: [{ rect: { x: 0, y: 10, width: 30, height: 30 }, text: 'b' }] }] },
			expect: dialogCollisions({ renderer: { type: 'horizontal' }, slices: [{ width: 390, height: 624, dialog: [{ rect: { x: 95, y: 10, width: 20, height: 30 }, text: 'a' }] }, { width: 390, height: 624, dialog: [{ rect: { x: 0, y: 10, width: 30, height: 30 }, text: 'b' }] }] })
		},
		{ group: { slices: [{ dialog: [{ rect: { x: 1, y: 1, width: 5 }, text: 'auto height' }] }] }, expect: dialogCollisions({ slices: [{ dialog: [{ rect: { x: 1, y: 1, width: 5 }, text: 'auto height' }] }] }) },
		{ group: 'x', expect: dialogCollisions('x') }
	],
	estimatedWidth: cases(
		[
			{ text: 'hello' },
			{ text: 'hello', size: 8 },
			{ text: 'hello', font: 'mono', letterSpacing: 0.1 },
			{ text: ['line one', 'line two is longer'], variant: 'caption', frame: true },
			{ text: 'a very long text that should be capped', rect: { width: 30 } },
			{ text: 5 },
			{ text: null },
			{}
		],
		estimatedWidth
	)
};

const file = join(fileURLToPath(new URL('.', import.meta.url)), '../server/schema/tables/validate-leaves.vectors.json');
writeFileSync(file, JSON.stringify(vectors, null, '\t') + '\n');
console.log('wrote', file);
