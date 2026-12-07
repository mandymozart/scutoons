// vectors frozen — generated from TS pre-flag-day
// Historical generator for server/schema/tables/validate-leaves.vectors.json; do not regenerate from the core under test.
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
// the leaf checkers this generated from lived in shared/content/src/validate.ts – deleted on the #1169 flag day;
// their port is deck-story's validate::* and its tests run the frozen vectors. `textOf` / `stageProblems` resolve
// to the core-backed adapters; the Collector entry points have no replacement – the stubs keep the file honest:
// it never runs (the header forbids regenerating from the core under test).
import { textOf, stageProblems } from '../shared/content/src/index.ts';
const frozenOracle = (name: string) => () => {
	throw new Error(`frozen oracle (#1169): ${name} was shared/content/src/validate.ts`);
};
const checkCover: any = frozenOracle('checkCover');
const checkDialog: any = frozenOracle('checkDialog');
const checkEvent: any = frozenOracle('checkEvent');
const checkSlice: any = frozenOracle('checkSlice');
const checkGroup: any = frozenOracle('checkGroup');
const checkChapter: any = frozenOracle('checkChapter');
const checkSeason: any = frozenOracle('checkSeason');
const checkToon: any = frozenOracle('checkToon');
const checkToonIndex: any = frozenOracle('checkToonIndex');
const checkScript: any = frozenOracle('checkScript');
const checkKanon: any = frozenOracle('checkKanon');
const checkMediaLocale: any = frozenOracle('checkMediaLocale');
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
// the vector `ctx` → the ValidateContext the checks take (targets' maps become the TS functions; a missing
// toon/`{toon}/{n}` key = unknown, never checked – deck-story builds the maps directly)
const ctxOf = (c: any): any =>
	c === undefined || c === null
		? {}
		: {
				audio: c.audio,
				seasonStatus: c.seasonStatus,
				facts: c.facts && { ...c.facts, labels: new Set(c.facts.labels ?? []), variables: new Set(c.facts.variables ?? []), reads: c.facts.reads && new Set(c.facts.reads) },
				characters: c.characters,
				cast: c.cast,
				expressions: c.expressions,
				moods: c.moods,
				presets: c.presets,
				items: c.items,
				places: c.places,
				toonPlaces: c.toonPlaces,
				regions: c.regions,
				itemVariants: c.itemVariants,
				itemRespawn: c.itemRespawn,
				targets: c.targets && {
					toon: c.targets.toon,
					toons: c.targets.toons,
					chapters: c.targets.chapters && ((toon: string) => c.targets.chapters[toon]),
					labels: c.targets.labels && ((toon: string, n: number) => c.targets.labels[`${toon}/${n}`])
				}
			};

const collectProblems = (run: (add: (level: string, path: (string | number)[], message: string) => void) => void) => {
	const problems: { level: string; path: (string | number)[]; message: string }[] = [];
	run((level, path, message) => problems.push({ level, path, message }));
	return problems;
};

// a Collector-shaped object for the `checkX(c, …)` entry points (checkScript / checkKanon / checkMediaLocale)
const problemsOf = (run: (c: any) => void) => {
	const problems: { level: string; path: (string | number)[]; message: string }[] = [];
	run({
		error: (p: any, m: string) => problems.push({ level: 'error', path: p, message: m }),
		warn: (p: any, m: string) => problems.push({ level: 'warning', path: p, message: m }),
		info: (p: any, m: string) => problems.push({ level: 'info', path: p, message: m }),
		add: (l: any, p: any, m: string) => problems.push({ level: l, path: p, message: m })
	});
	return problems;
};

const kindProblems = (kind: string, doc: any, locale: string, ctx?: any) => {
	const problems: { level: string; path: (string | number)[]; message: string }[] = [];
	const c = { error: (path: any, message: string) => problems.push({ level: 'error', path, message }), warn: (path: any, message: string) => problems.push({ level: 'warning', path, message }), info: (path: any, message: string) => problems.push({ level: 'info', path, message }), add: (level: any, path: any, message: string) => problems.push({ level, path, message }) } as any;
	if (kind === 'chapter') checkChapter(c, doc, locale, ctxOf(ctx));
	if (kind === 'season') checkSeason(c, doc, locale, ctxOf(ctx));
	if (kind === 'toon') checkToon(c, doc, locale);
	if (kind === 'index') checkToonIndex(c, doc);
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
		const run = (published: any, edited: any, season: any) => frozenSequenceProblems(published, edited, season === undefined ? '' : season);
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
			},
			// `season ${season}`: a null season interpolates as "season null"
			{ published: [{ number: 1 }, { number: 2 }], edited: [{ number: 2 }, { number: 1 }], season: null, expect: run([{ number: 1 }, { number: 2 }], [{ number: 2 }, { number: 1 }], null) }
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
		// a null layer id interpolates raw (`layer null: …`), the `??` fallback only where TS uses it
		{
			map: { layers: [{ id: null, image: 'x.bmp', minZoom: -1, tiles: { path: 't', levels: 99 }, fog: {} }] },
			expect: checkWorldMap({ layers: [{ id: null, image: 'x.bmp', minZoom: -1, tiles: { path: 't', levels: 99 }, fog: {} }] })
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
			// falsy images count as no image (TS `!cover.square`): the lettering-on warning still fires
			{ cover: { square: '', portrait: false, lettering: true }, expect: collect({ square: '', portrait: false, lettering: true }) },
			{ cover: { square: 0, portrait: null, lettering: true }, expect: collect({ square: 0, portrait: null, lettering: true }) },
			{ cover: { square: '', lettering: { square: [{ text: 'toon', x: 1, y: 2, size: 3, maxWidth: 50 }] } }, expect: collect({ square: '', lettering: { square: [{ text: 'toon', x: 1, y: 2, size: 3, maxWidth: 50 }] } }) },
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
	),
	// ── cut 4 (mandymozart/scutoons#1169): the slice/dialog/event/group check family ──────────────────────────
	// `ctx` is the data-ified ValidateContext subset the family reads (targets' functions as maps: a missing
	// toon/`{toon}/{n}` key = unknown, never checked). The Collector collects {level, path, message}.
	checkDialog: (() => {
		const run = (d: any, path: any[] = ['dialog', 0]) => {
			const problems: { level: string; path: (string | number)[]; message: string }[] = [];
			checkDialog(
				{
					error: (p: any, m: string) => problems.push({ level: 'error', path: p, message: m }),
					warn: (p: any, m: string) => problems.push({ level: 'warning', path: p, message: m }),
					info: (p: any, m: string) => problems.push({ level: 'info', path: p, message: m }),
					add: (l: any, p: any, m: string) => problems.push({ level: l, path: p, message: m })
				} as any,
				d,
				path
			);
			return problems;
		};
		return [
			{ d: 'x', expect: run('x') },
			{ d: {}, expect: run({}) },
			{
				d: {
					rect: { x: 'a', y: 5, width: 0, height: 'x' },
					anchor: 'zz',
					fit: 'nope',
					text: 5,
					id: 5,
					variant: 'x',
					frame: 'y',
					size: -1,
					align: 'x',
					valign: 'x',
					font: 'x',
					weight: 100,
					uppercase: 1,
					color: { type: 'x' },
					stroke: 'ok',
					strokeWidth: -1,
					letterSpacing: 5,
					lineHeight: 9,
					tail: 'nope',
					shape: 'x',
					rotation: 'r',
					scale: 0,
					layer: -1,
					mask: 5,
					maskShape: 'x',
					pad: 'x'
				},
				expect: run({
					rect: { x: 'a', y: 5, width: 0, height: 'x' },
					anchor: 'zz',
					fit: 'nope',
					text: 5,
					id: 5,
					variant: 'x',
					frame: 'y',
					size: -1,
					align: 'x',
					valign: 'x',
					font: 'x',
					weight: 100,
					uppercase: 1,
					color: { type: 'x' },
					stroke: 'ok',
					strokeWidth: -1,
					letterSpacing: 5,
					lineHeight: 9,
					tail: 'nope',
					shape: 'x',
					rotation: 'r',
					scale: 0,
					layer: -1,
					mask: 5,
					maskShape: 'x',
					pad: 'x'
				})
			},
			{
				d: {
					rect: { x: 50, y: 50, width: 20, height: 10 },
					text: 'hi',
					tail: { kind: 'speech', tip: { x: 2000, y: 0 }, base: { side: 'bottom', at: 2 } },
					valign: 'top',
					scale: 50,
					color: { type: 'radial', center: { x: 'a' }, radius: -1, stops: [{ at: 150, color: '#fff' }] }
				},
				expect: run({
					rect: { x: 50, y: 50, width: 20, height: 10 },
					text: 'hi',
					tail: { kind: 'speech', tip: { x: 2000, y: 0 }, base: { side: 'bottom', at: 2 } },
					valign: 'top',
					scale: 50,
					color: { type: 'radial', center: { x: 'a' }, radius: -1, stops: [{ at: 150, color: '#fff' }] }
				})
			},
			{
				d: { fit: 'width', rect: { x: 5, y: 5 }, shape: 'oval', variant: 'caption', frame: false, text: ['a', 'b'], tail: { kind: 'speech', tip: { x: 0, y: 0 }, base: { side: 'top', at: 0.5 } }, mask: 'red', maskShape: 'ellipse', font: 'mono', weight: 700, letterSpacing: 0.1 },
				expect: run({ fit: 'width', rect: { x: 5, y: 5 }, shape: 'oval', variant: 'caption', frame: false, text: ['a', 'b'], tail: { kind: 'speech', tip: { x: 0, y: 0 }, base: { side: 'top', at: 0.5 } }, mask: 'red', maskShape: 'ellipse', font: 'mono', weight: 700, letterSpacing: 0.1 })
			},
			{ d: { fit: 'fixed', rect: { x: 1, y: 2, width: 3 }, text: 'x' }, expect: run({ fit: 'fixed', rect: { x: 1, y: 2, width: 3 }, text: 'x' }) },
			{ d: { fit: 'height', rect: { x: 1, y: 2, width: 3, height: 9 }, text: 'x', shape: 'wobbly', frame: true, tail: 'none' }, expect: run({ fit: 'height', rect: { x: 1, y: 2, width: 3, height: 9 }, text: 'x', shape: 'wobbly', frame: true, tail: 'none' }) },
			{ d: { rect: { x: -250, y: 50, width: 40, height: 10 }, anchor: 'br', text: 'x' }, expect: run({ rect: { x: -250, y: 50, width: 40, height: 10 }, anchor: 'br', text: 'x' }) }
		];
	})(),
	checkEvent: (() => {
		const run = (e: any, ctx?: any, sliceEvent = false, path: any[] = ['events', 0]) => {
			const problems: { level: string; path: (string | number)[]; message: string }[] = [];
			checkEvent({ error: (p: any, m: string) => problems.push({ level: 'error', path: p, message: m }), warn: (p: any, m: string) => problems.push({ level: 'warning', path: p, message: m }), info: (p: any, m: string) => problems.push({ level: 'info', path: p, message: m }), add: (l: any, p: any, m: string) => problems.push({ level: l, path: p, message: m }) } as any, e, path, ctxOf(ctx), sliceEvent);
			return problems;
		};
		const ctx = { items: ['cucumber', 'coin'], itemVariants: { cucumber: ['fresh', 'dried'] }, itemRespawn: { coin: { minutes: 30 }, cucumber: null }, places: ['well', 'gate'], toonPlaces: ['well'], regions: ['marsh'], characters: ['catpope'], expressions: { catpope: { regular: { defaultLook: 'robe', looks: { robe: ['neutral', 'happy'] } } }, plfless: {} }, moods: ['neutral', 'happy'], cast: { catpope: ['regular'] } };
		return [
			{ e: 'x', expect: run('x') },
			{ e: { type: 'nope' }, expect: run({ type: 'nope' }) },
			{ e: { type: 5 }, expect: run({ type: 5 }) },
			{ e: { type: 'showMessage' }, expect: run({ type: 'showMessage' }) },
			{ e: { type: 'showMessage', params: { text: 'hi', character: 'ghost' } }, ctx: { characters: ctx.characters, expressions: ctx.expressions }, expect: run({ type: 'showMessage', params: { text: 'hi', character: 'ghost' } }, { characters: ctx.characters, expressions: ctx.expressions }) },
			{ e: { type: 'showMessage', params: { text: 'hi', character: 'catpope', persona: 'ghost', look: 'nope', mood: 'sad' } }, ctx, expect: run({ type: 'showMessage', params: { text: 'hi', character: 'catpope', persona: 'ghost', look: 'nope', mood: 'sad' } }, ctx) },
			{ e: { type: 'showMessage', params: { text: 'hi', character: 'catpope', look: 'robe', mood: 'happy' } }, ctx, expect: run({ type: 'showMessage', params: { text: 'hi', character: 'catpope', look: 'robe', mood: 'happy' } }, ctx) },
			{ e: { type: 'showMessage', params: { text: 'hi', character: 'plf' } }, ctx, expect: run({ type: 'showMessage', params: { text: 'hi', character: 'plf' } }, ctx) },
			{
				e: { type: 'setVariable', params: { variable: 'BAD NAME', op: 'x', value: 1 } },
				expect: run({ type: 'setVariable', params: { variable: 'BAD NAME', op: 'x', value: 1 } })
			},
			{ e: { type: 'setVariable', params: { variable: 'cucumber', op: 'add', value: 'x' } }, ctx, expect: run({ type: 'setVariable', params: { variable: 'cucumber', op: 'add', value: 'x' } }, ctx) },
			{ e: { type: 'setVariable', params: { variable: 'global.coins', op: 'set' } }, expect: run({ type: 'setVariable', params: { variable: 'global.coins', op: 'set' } }) },
			{
				e: { type: 'addChoice', params: { label: 'Go', onSelect: [{ set: { variable: 'cucumber', value: 1 } }, { add: { variable: 'x' } }, { give: { item: 'nope', qty: 99, variant: 'x' } }, { take: { item: 'coin', repeat: 'x' } }, { divert: {} }, { jumpTo: {} }, 5] } },
				ctx,
				expect: run({ type: 'addChoice', params: { label: 'Go', onSelect: [{ set: { variable: 'cucumber', value: 1 } }, { add: { variable: 'x' } }, { give: { item: 'nope', qty: 99, variant: 'x' } }, { take: { item: 'coin', repeat: 'x' } }, { divert: {} }, { jumpTo: {} }, 5] } }, ctx)
			},
			{ e: { type: 'addChoice', params: { label: 'Go', onSelect: { give: { item: 'cucumber', variant: 'dried' } } } }, ctx, expect: run({ type: 'addChoice', params: { label: 'Go', onSelect: { give: { item: 'cucumber', variant: 'dried' } } } }, ctx) },
			{ e: { type: 'label', params: { name: 'BAD NAME!' } }, expect: run({ type: 'label', params: { name: 'BAD NAME!' } }) },
			{ e: { type: 'divert', params: {} }, expect: run({ type: 'divert', params: {} }) },
			{
				e: { type: 'jumpTo', params: { target: { type: 'chapter', value: '9', toon: 'other', label: 'gone' } } },
				ctx: { targets: { toon: 'catpope', toons: ['catpope', 'other'], chapters: { catpope: [1, 2], other: [2] }, labels: { 'catpope/2': ['start'], 'other/2': ['start'] } } },
				expect: run({ type: 'jumpTo', params: { target: { type: 'chapter', value: '9', toon: 'other', label: 'gone' } } }, { targets: { toon: 'catpope', toons: ['catpope', 'other'], chapters: { catpope: [1, 2], other: [2] }, labels: { 'catpope/2': ['start'], 'other/2': ['start'] } } })
			},
			{
				e: { type: 'jumpTo', params: { target: { type: 'chapter', value: '2', anyOf: ['start', 'missing'], toon: 'other' } } },
				ctx: { targets: { toon: 'catpope', toons: ['catpope', 'other'], chapters: { other: [2] }, labels: {} } },
				expect: run({ type: 'jumpTo', params: { target: { type: 'chapter', value: '2', anyOf: ['start', 'missing'], toon: 'other' } } }, { targets: { toon: 'catpope', toons: ['catpope', 'other'], chapters: { other: [2] }, labels: {} } })
			},
			{ e: { type: 'jumpTo', params: { target: { type: 'toon', value: 'ghost' } } }, ctx: { targets: { toon: 'catpope', toons: ['catpope'] } }, expect: run({ type: 'jumpTo', params: { target: { type: 'toon', value: 'ghost' } } }, { targets: { toon: 'catpope', toons: ['catpope'] } }) },
			// a null chapters entry = the callback returning null/undefined = unknown → the jump is never checked;
			// a known-empty list is still an error; a missing toon key is likewise unknown
			{
				e: { type: 'jumpTo', params: { target: { type: 'chapter', value: '3' } } },
				ctx: { targets: { toon: 'catpope', chapters: { catpope: null } } },
				expect: run({ type: 'jumpTo', params: { target: { type: 'chapter', value: '3' } } }, { targets: { toon: 'catpope', chapters: { catpope: null } } })
			},
			{
				e: { type: 'jumpTo', params: { target: { type: 'chapter', value: '3' } } },
				ctx: { targets: { toon: 'catpope', chapters: { catpope: [] } } },
				expect: run({ type: 'jumpTo', params: { target: { type: 'chapter', value: '3' } } }, { targets: { toon: 'catpope', chapters: { catpope: [] } } })
			},
			{
				e: { type: 'jumpTo', params: { target: { type: 'chapter', value: '3' } } },
				ctx: { targets: { toon: 'catpope', chapters: {} } },
				expect: run({ type: 'jumpTo', params: { target: { type: 'chapter', value: '3' } } }, { targets: { toon: 'catpope', chapters: {} } })
			},
			// a null `{toon}/{n}` labels entry = unknown: own toon → silently unchecked, other toon → the can't-check warning
			{
				e: { type: 'jumpTo', params: { target: { type: 'chapter', value: '2', label: 'x' } } },
				ctx: { targets: { toon: 'catpope', chapters: { catpope: [2] }, labels: { 'catpope/2': null } } },
				expect: run({ type: 'jumpTo', params: { target: { type: 'chapter', value: '2', label: 'x' } } }, { targets: { toon: 'catpope', chapters: { catpope: [2] }, labels: { 'catpope/2': null } } })
			},
			{
				e: { type: 'jumpTo', params: { target: { type: 'chapter', value: '2', label: 'x', toon: 'other' } } },
				ctx: { targets: { toon: 'catpope', toons: ['catpope', 'other'], chapters: { other: [2] }, labels: { 'other/2': null } } },
				expect: run({ type: 'jumpTo', params: { target: { type: 'chapter', value: '2', label: 'x', toon: 'other' } } }, { targets: { toon: 'catpope', toons: ['catpope', 'other'], chapters: { other: [2] }, labels: { 'other/2': null } } })
			},
			{ e: { type: 'jumpTo', params: { target: { type: 'page', toon: 'x' } } }, expect: run({ type: 'jumpTo', params: { target: { type: 'page', toon: 'x' } } }) },
			{ e: { type: 'unlockLocation', params: { location: 'gate', silent: 'x', map: 'x' } }, ctx: { places: ['well'], toonPlaces: ['well'] }, expect: run({ type: 'unlockLocation', params: { location: 'gate', silent: 'x', map: 'x' } }, { places: ['well'], toonPlaces: ['well'] }) },
			{ e: { type: 'unlockLocation', params: { location: 'gate' } }, ctx: { places: ['well', 'gate'], toonPlaces: ['well'] }, expect: run({ type: 'unlockLocation', params: { location: 'gate' } }, { places: ['well', 'gate'], toonPlaces: ['well'] }) },
			{ e: { type: 'migrate', params: { region: 'nowhere', who: 5, silent: 'x' } }, ctx: { regions: ['marsh'] }, expect: run({ type: 'migrate', params: { region: 'nowhere', who: 5, silent: 'x' } }, { regions: ['marsh'] }) },
			{ e: { type: 'setAvatarLocation', params: { location: 'gate' } }, ctx: { places: ['well'] }, expect: run({ type: 'setAvatarLocation', params: { location: 'gate' } }, { places: ['well'] }) },
			{
				e: { type: 'joinScene', params: { characters: [{ character: 'catpope', variant: 'x' }, { name: 'ghost' }, 5, { character: 'catpope', position: { variant: 'full' } }] } },
				ctx,
				expect: run({ type: 'joinScene', params: { characters: [{ character: 'catpope', variant: 'x' }, { name: 'ghost' }, 5, { character: 'catpope', position: { variant: 'full' } }] } }, ctx)
			},
			{ e: { type: 'leaveScene', params: { characters: [{ name: 'catpope' }] } }, ctx, expect: run({ type: 'leaveScene', params: { characters: [{ name: 'catpope' }] } }, ctx) },
			{
				e: { type: 'askText', params: { text: 'Name?', scope: 'x', variable: 'cucumber', maxLength: 999, placeholder: 5, default: 'a much too long default answer here' } },
				ctx,
				expect: run({ type: 'askText', params: { text: 'Name?', scope: 'x', variable: 'cucumber', maxLength: 999, placeholder: 5, default: 'a much too long default answer here' } }, ctx)
			},
			{ e: { type: 'askText', params: { text: 'Name?', scope: 'reader', variable: 'x' } }, expect: run({ type: 'askText', params: { text: 'Name?', scope: 'reader', variable: 'x' } }) },
			// cut 6 review fix: a present non-number maxLength is invalid AND still coerces in the `>` (JS ToNumber)
			{ e: { type: 'askText', params: { text: 'Q?', variable: 'v', maxLength: '1', default: 'ab' } }, expect: run({ type: 'askText', params: { text: 'Q?', variable: 'v', maxLength: '1', default: 'ab' } }) },
			{ e: { type: 'askText', params: { text: 'Q?', variable: 'v', maxLength: true, default: 'ab' } }, expect: run({ type: 'askText', params: { text: 'Q?', variable: 'v', maxLength: true, default: 'ab' } }) },
			{ e: { type: 'askText', params: { text: 'Q?', variable: 'v', maxLength: false, default: 'x' } }, expect: run({ type: 'askText', params: { text: 'Q?', variable: 'v', maxLength: false, default: 'x' } }) },
			{ e: { type: 'askText', params: { text: 'Q?', variable: 'v', maxLength: 'abc', default: 'ab' } }, expect: run({ type: 'askText', params: { text: 'Q?', variable: 'v', maxLength: 'abc', default: 'ab' } }) },
			// `.length` counts UTF-16 units: 'é' is 1 (BMP), '😀' is 2 (a surrogate pair); FEFF trims like JS
			{ e: { type: 'askText', params: { text: 'Q?', variable: 'v', maxLength: 1, default: 'é' } }, expect: run({ type: 'askText', params: { text: 'Q?', variable: 'v', maxLength: 1, default: 'é' } }) },
			{ e: { type: 'askText', params: { text: 'Q?', variable: 'v', maxLength: 1, default: '😀' } }, expect: run({ type: 'askText', params: { text: 'Q?', variable: 'v', maxLength: 1, default: '😀' } }) },
			{ e: { type: 'askText', params: { text: 'Q?', variable: 'v', maxLength: 1, default: '﻿x ' } }, expect: run({ type: 'askText', params: { text: 'Q?', variable: 'v', maxLength: 1, default: '﻿x ' } }) },
			{
				e: { type: 'showTextBox', params: { effect: 'x', duration: 99999, delay: -1, mode: 'x', wait: 'x', stay: 'x', sound: 'x', shake: 'screen' } },
				expect: run({ type: 'showTextBox', params: { effect: 'x', duration: 99999, delay: -1, mode: 'x', wait: 'x', stay: 'x', sound: 'x', shake: 'screen' } })
			},
			{ e: { type: 'showTextBox', params: { dialog: 'b1', shake: 'slice', effect: 'slam', sound: 'none' } }, expect: run({ type: 'showTextBox', params: { dialog: 'b1', shake: 'slice', effect: 'slam', sound: 'none' } }) },
			{ e: { type: 'fx', params: { effect: 'x', target: 'x', duration: 99999, sound: 'x', wait: 'x' } }, expect: run({ type: 'fx', params: { effect: 'x', target: 'x', duration: 99999, sound: 'x', wait: 'x' } }) },
			{ e: { type: 'fx', params: { effect: 'shake', duration: 1000, target: 'screen', sound: 'thud', wait: true } }, expect: run({ type: 'fx', params: { effect: 'shake', duration: 1000, target: 'screen', sound: 'thud', wait: true } }) },
			{ e: { type: 'giveItem', params: { item: 'cucumber', qty: 2 } }, ctx, expect: run({ type: 'giveItem', params: { item: 'cucumber', qty: 2 } }, ctx) },
			{ e: { type: 'takeItem', params: {} }, expect: run({ type: 'takeItem', params: {} }) },
			{ e: { type: 'label', params: { name: 'p' }, id: 'BAD ID!', if: { variable: 'x', op: 'in' } }, expect: run({ type: 'label', params: { name: 'p' }, id: 'BAD ID!', if: { variable: 'x', op: 'in' } }) },
			{ e: { type: 'label', params: { name: 'p' }, if: { variable: 'picked:slot#1', op: 'set' } }, expect: run({ type: 'label', params: { name: 'p' }, if: { variable: 'picked:slot#1', op: 'set' } }) },
			{ e: { type: 'label', params: { name: 'p' }, if: { expr: '' } }, expect: run({ type: 'label', params: { name: 'p' }, if: { expr: '' } }) },
			{ e: { type: 'label', params: { name: 'p' }, if: { expr: 'x', variable: 'y' } }, expect: run({ type: 'label', params: { name: 'p' }, if: { expr: 'x', variable: 'y' } }) },
			{ e: { type: 'showMessage', params: { text: 'x' }, if: { variable: 'coins', op: '>=', value: 5 } }, expect: run({ type: 'showMessage', params: { text: 'x' }, if: { variable: 'coins', op: '>=', value: 5 } }) },
			{ e: { type: 'showMessage', params: { text: 'x' }, if: { variable: 'coins', op: '==' } }, expect: run({ type: 'showMessage', params: { text: 'x' }, if: { variable: 'coins', op: '==' } }) },
			{
				e: { type: 'showMessage', params: { text: 'x' }, trigger: { type: 'click', rect: { x: 0, y: 0, width: 10 }, once: true, mode: 'x' }, layer: -2 },
				sliceEvent: true,
				expect: run({ type: 'showMessage', params: { text: 'x' }, trigger: { type: 'click', rect: { x: 0, y: 0, width: 10 }, once: true, mode: 'x' }, layer: -2 }, undefined, true)
			},
			{
				e: { type: 'showMessage', params: { text: 'x' }, trigger: { type: 'intersect', repeat: { mode: 'once' } } },
				sliceEvent: true,
				expect: run({ type: 'showMessage', params: { text: 'x' }, trigger: { type: 'intersect', repeat: { mode: 'once' } } }, undefined, true)
			},
			{
				e: { type: 'showMessage', params: { text: 'x' }, id: 'e1', trigger: { type: 'intersect', repeat: { mode: 'once' } } },
				sliceEvent: true,
				expect: run({ type: 'showMessage', params: { text: 'x' }, id: 'e1', trigger: { type: 'intersect', repeat: { mode: 'once' } } }, undefined, true)
			}
		];
	})(),
	checkSlice: (() => {
		const run = (s: any, ctx?: any, path: any[] = ['slices', 0]) => {
			const problems: { level: string; path: (string | number)[]; message: string }[] = [];
			checkSlice({ error: (p: any, m: string) => problems.push({ level: 'error', path: p, message: m }), warn: (p: any, m: string) => problems.push({ level: 'warning', path: p, message: m }), info: (p: any, m: string) => problems.push({ level: 'info', path: p, message: m }), add: (l: any, p: any, m: string) => problems.push({ level: l, path: p, message: m }) } as any, s, path, ctxOf(ctx));
			return problems;
		};
		return [
			{ s: 'x', expect: run('x') },
			{ s: {}, expect: run({}) },
			{ s: { image: 'a.webp', width: 500, height: 624, sensitive: 'x', shot: 'BAD ID!' }, expect: run({ image: 'a.webp', width: 500, height: 624, sensitive: 'x', shot: 'BAD ID!' }) },
			{ s: { image: 'a.webp', width: 390, height: 624, shot: 'sb-25-4', sensitive: true }, expect: run({ image: 'a.webp', width: 390, height: 624, shot: 'sb-25-4', sensitive: true }) },
			{
				s: { image: 'a.webp', width: 390, height: 624, imageVariants: { low: 'a.webp', ultra: 'x', high: 5 }, video: { src: 'a.txt', sources: {}, variants: { ultra: 'x', high: 'b.png' }, loop: 1, autoplay: true, viewport: { position: 'x', fit: 'x' }, frame: { ratio: '9:1' } }, dialog: [{ rect: { x: 0, y: 0, width: 10, height: 10 }, text: 'x' }] },
				expect: run({ image: 'a.webp', width: 390, height: 624, imageVariants: { low: 'a.webp', ultra: 'x', high: 5 }, video: { src: 'a.txt', sources: {}, variants: { ultra: 'x', high: 'b.png' }, loop: 1, autoplay: true, viewport: { position: 'x', fit: 'x' }, frame: { ratio: '9:1' } }, dialog: [{ rect: { x: 0, y: 0, width: 10, height: 10 }, text: 'x' }] })
			},
			{
				s: { image: 'a.webp', width: 390, height: 500, video: { src: 'v.mp4', frame: { ratio: '4:1', fit: 'x', position: 'x' }, viewport: {} }, pieces: 'x' },
				expect: run({ image: 'a.webp', width: 390, height: 500, video: { src: 'v.mp4', frame: { ratio: '4:1', fit: 'x', position: 'x' }, viewport: {} }, pieces: 'x' })
			},
			{
				s: { image: 'a.webp', width: 390, height: 624, items: [{ item: 'cucumber', rect: { x: 0, y: 0, width: 10 }, action: 'x', qty: 0, once: true }, { id: 'p1', item: 'nope', variant: 'x', respawn: 'x', sound: 'x', events: 'x', action: 'pickup' }, { id: 'p1', item: 'coin', action: 'events', repeat: { mode: 'once' }, events: [{ type: 'label' }] }] },
				ctx: { items: ['cucumber', 'coin'], itemVariants: { cucumber: ['fresh'] }, itemRespawn: { coin: { minutes: 30 }, cucumber: null } },
				expect: run(
					{ image: 'a.webp', width: 390, height: 624, items: [{ item: 'cucumber', rect: { x: 0, y: 0, width: 10 }, action: 'x', qty: 0, once: true }, { id: 'p1', item: 'nope', variant: 'x', respawn: 'x', sound: 'x', events: 'x', action: 'pickup' }, { id: 'p1', item: 'coin', action: 'events', repeat: { mode: 'once' }, events: [{ type: 'label' }] }] },
					{ items: ['cucumber', 'coin'], itemVariants: { cucumber: ['fresh'] }, itemRespawn: { coin: { minutes: 30 }, cucumber: null } }
				)
			},
			{
				s: { image: 'a.webp', width: 390, height: 624, items: [{ id: 'i1', item: 'coin', action: 'events', repeat: { mode: 'once' }, events: [{ type: 'label', params: { name: 'p' } }] }] },
				ctx: { items: ['coin'] },
				expect: run({ image: 'a.webp', width: 390, height: 624, items: [{ id: 'i1', item: 'coin', action: 'events', repeat: { mode: 'once' }, events: [{ type: 'label', params: { name: 'p' } }] }] }, { items: ['coin'] })
			},
			{
				s: {
					image: 'a.webp',
					width: 390,
					height: 624,
					audio: { music: { tracks: [{ id: 'gone', volume: 2 }] }, audio: { samples: [{ id: 'gone', volume: 2, trigger: { type: 'click', rect: {} } }] }, samples: [{ id: 'x' }] }
				},
				ctx: { audio: { music: { tracks: [{ id: 'theme' }] }, sampleLibrary: [{ id: 'thud' }] } },
				expect: run(
					{ image: 'a.webp', width: 390, height: 624, audio: { music: { tracks: [{ id: 'gone', volume: 2 }] }, audio: { samples: [{ id: 'gone', volume: 2, trigger: { type: 'click', rect: {} } }] }, samples: [{ id: 'x' }] } },
					{ audio: { music: { tracks: [{ id: 'theme' }] }, sampleLibrary: [{ id: 'thud' }] } }
				)
			},
			{ s: { image: 'a.webp', width: 390, height: 624, dialog: 'x', items: 'x', events: 'x', audio: 'x' }, expect: run({ image: 'a.webp', width: 390, height: 624, dialog: 'x', items: 'x', events: 'x', audio: 'x' }) },
			{
				s: { image: 'a.webp', width: 390, height: 624, events: [{ type: 'showMessage', params: { text: 'hi' }, trigger: { type: 'click', rect: { x: 0, y: 0, width: 10, height: 10 } } }] },
				expect: run({ image: 'a.webp', width: 390, height: 624, events: [{ type: 'showMessage', params: { text: 'hi' }, trigger: { type: 'click', rect: { x: 0, y: 0, width: 10, height: 10 } } }] })
			}
		];
	})(),
	checkGroup: (() => {
		const run = (g: any, ctx?: any, path: any[] = ['scenes', 2, 'representations', 1]) => {
			const problems: { level: string; path: (string | number)[]; message: string }[] = [];
			checkGroup({ error: (p: any, m: string) => problems.push({ level: 'error', path: p, message: m }), warn: (p: any, m: string) => problems.push({ level: 'warning', path: p, message: m }), info: (p: any, m: string) => problems.push({ level: 'info', path: p, message: m }), add: (l: any, p: any, m: string) => problems.push({ level: l, path: p, message: m }) } as any, g, path, ctxOf(ctx));
			return problems;
		};
		return [
			{ g: 'x', expect: run('x') },
			{ g: {}, expect: run({}) },
			{ g: { id: 'BAD ID!', renderer: { type: 'x' } }, expect: run({ id: 'BAD ID!', renderer: { type: 'x' } }) },
			{ g: { id: 'g1', renderer: { type: 'vertical', params: { wide: true, endless: 'x' } }, slices: [] }, expect: run({ id: 'g1', renderer: { type: 'vertical', params: { wide: true, endless: 'x' } }, slices: [] }) },
			{
				g: { id: 'band', renderer: { type: 'horizontal', params: { endless: true } }, slices: [{ image: 'a.webp', width: 390, height: 624 }] },
				expect: run({ id: 'band', renderer: { type: 'horizontal', params: { endless: true } }, slices: [{ image: 'a.webp', width: 390, height: 624 }] })
			},
			{ g: { id: 'band2', renderer: { type: 'vertical', params: { endless: true } }, events: [] }, expect: run({ id: 'band2', renderer: { type: 'vertical', params: { endless: true } }, events: [] }) },
			{
				g: {
					id: 'g1',
					renderer: { type: 'vertical' },
					slices: [
						{ image: 'a.webp', width: 390, height: 624, dialog: [{ id: 'b1', rect: { x: -10, y: 10, width: 50, height: 20 }, text: 'crossing' }], events: [{ type: 'showTextBox', params: { dialog: 'nope' }, trigger: { type: 'click', rect: { x: 0, y: 0, width: 200, height: 50 } } }] },
						{ image: 'b.webp', width: 390, height: 624, dialog: [{ id: 'b2', rect: { x: 0, y: 95, width: 50, height: 20 }, text: 'cover me' }] }
					],
					events: [
						{ type: 'label', params: { name: 'p1' } },
						{ type: 'label', params: { name: 'p1' } },
						{ type: 'showMessage', params: { text: 'hi', character: 'catpope' } },
						{ type: 'addChoice', params: { label: 'go', onSelect: { divert: { to: 'nowhere' } } } },
						{ type: 'addChoice', params: { label: 'c', if: { variable: 'x' } } },
						{ type: 'showChoices' },
						{ type: 'showTextBox', params: { dialog: 'b2' } },
						{ type: 'showTextBox', params: { dialog: 'b2' } }
					],
					continues: 'x',
					end: { target: { type: 'toon', value: 'ghost' }, auto: 'x' }
				},
				ctx: { targets: { toon: 'catpope', toons: ['catpope'] } },
				expect: run(
					{
						id: 'g1',
						renderer: { type: 'vertical' },
						slices: [
							{ image: 'a.webp', width: 390, height: 624, dialog: [{ id: 'b1', rect: { x: -10, y: 10, width: 50, height: 20 }, text: 'crossing' }], events: [{ type: 'showTextBox', params: { dialog: 'nope' }, trigger: { type: 'click', rect: { x: 0, y: 0, width: 200, height: 50 } } }] },
							{ image: 'b.webp', width: 390, height: 624, dialog: [{ id: 'b2', rect: { x: 0, y: 95, width: 50, height: 20 }, text: 'cover me' }] }
						],
						events: [
							{ type: 'label', params: { name: 'p1' } },
							{ type: 'label', params: { name: 'p1' } },
							{ type: 'showMessage', params: { text: 'hi', character: 'catpope' } },
							{ type: 'addChoice', params: { label: 'go', onSelect: { divert: { to: 'nowhere' } } } },
							{ type: 'addChoice', params: { label: 'c', if: { variable: 'x' } } },
							{ type: 'showChoices' },
							{ type: 'showTextBox', params: { dialog: 'b2' } },
							{ type: 'showTextBox', params: { dialog: 'b2' } }
						],
						continues: 'x',
						end: { target: { type: 'toon', value: 'ghost' }, auto: 'x' }
					},
					{ targets: { toon: 'catpope', toons: ['catpope'] } }
				)
			},
			{ g: { id: 'g1', renderer: { type: 'vertical' }, continues: true, end: { target: { type: 'toon', value: 'catpope' } } }, expect: run({ id: 'g1', renderer: { type: 'vertical' }, continues: true, end: { target: { type: 'toon', value: 'catpope' } } }) },
			{ g: { id: 'g1', renderer: { type: 'vertical' }, events: [{ type: 'addChoice', params: { label: 'x' } }] }, expect: run({ id: 'g1', renderer: { type: 'vertical' }, events: [{ type: 'addChoice', params: { label: 'x' } }] }) }
		];
	})(),
	checkChapter: (() => {
		const slice = (extra: any = {}) => ({ image: 'a.webp', width: 390, height: 624, ...extra });
		const scene = (id: string, extra: any = {}) => ({ kind: 'webtoon', id, renderer: { type: 'vertical' }, slices: [slice()], ...extra });
		const chapter = (groups: any[], extra: any = {}) => ({ title: 'Chapter', author: 'A', description: 'Plot', thumbnail: 'a.webp', number: 1, language: 'en', release: '2026-01-01', scenes: [{ representations: [{ kind: 'other' }, ...groups] }], ...extra });
		const jump = { id: 'jump', type: 'jumpTo', params: { type: 'chapter', value: 2 } };
		const rows: any[] = [
			{ doc: null }, { doc: [] }, { doc: {} },
			{ doc: chapter([scene('a')]) },
			{ doc: chapter([scene('a')], { title: ' ', highlight: null, number: 1.5, language: 'de', release: 'bad', status: 'draft', published: false, keyvisual: 'x' }), ctx: { seasonStatus: 'published' } },
			{ doc: chapter([scene('a')], { status: null, keyvisual: {} }), ctx: { seasonStatus: null } },
			{ doc: chapter([], { scenes: [{ representations: [{ kind: 'xr' }] }] }) },
			{ doc: chapter([scene('a'), scene('a', { continues: true })]) },
			{ doc: chapter([scene('a')], { audio: { music: { tracks: [{ id: 'x', path: 'a.mp3', variants: { low: '', weird: 'a.mp3', high: 'a.webp', medium: 'A.WAV' } }, { id: 'x' }, null], defaultTrack: 'z' }, sampleLibrary: [{ id: 'a', variants: null }, { id: 'a', variants: { high: 'a.OPUS' } }] } }) },
			{ doc: chapter([scene('a', { slices: [slice({ audio: { music: 'yes', samples: ['sample'] } })] })], { audio: { music: { tracks: [{ id: 'yes', path: 'a.mp3' }] }, sampleLibrary: [{ id: 'sample', path: 'a.mp3' }] } }) },
			{ doc: chapter([scene('a', { events: [jump, { type: 'showMessage', params: { text: 'dead' } }] }), scene('b')]), ctx: { facts: { toon: 'cat', variables: [], labels: [] } } },
			{ doc: chapter([scene('a', { events: [{ id: 'a1', type: 'showMessage', if: { variable: 'never', op: '==' }, params: { text: 'x' } }, { id: 'l', type: 'label', params: { name: 'loop' } }, { id: 'd', type: 'divert', params: { to: 'loop' } }] })]), ctx: { facts: { variables: [], labels: [] } } },
			{ doc: chapter([scene('a', { events: [{ type: 'setVariable', params: { variable: 'visits_harbor', value: 1 } }, { type: 'showMessage', if: { variable: 'visits_harbour', op: '==' }, params: { text: 'x' } }] })]), ctx: { facts: { toon: 'cat', variables: ['cat/visits_harbour'], labels: [], reads: ['cat/visits_harbor'] } } },
			{ doc: chapter([scene('a'), scene('b', { continues: true })], { scenes: [{ representations: [] }, { representations: [scene('a', { events: [jump] })] }, { representations: [{ kind: 'xr' }, scene('b')] }] }), ctx: { facts: { variables: [], labels: ['b'] } } },
			{ doc: chapter([scene('a', { slices: [slice({ events: [{ ...jump, trigger: { type: 'intersect' } }] }), slice()] }), scene('b')]), ctx: { facts: { variables: [], labels: [] } } },
			{ doc: chapter([scene('a', { events: [{ type: 'setVariable', params: { variable: 'harbor', value: 1 } }, { type: 'askText', params: { variable: 'harbour', text: '?' } }, { type: 'addChoice', params: { label: 'go', onSelect: { set: { variable: 'visits_harbor', value: 1 }, add: { variable: 'visits_harbour', value: 1 } } } }] })]), ctx: { facts: { variables: [], labels: [] } } },
			{ doc: chapter([scene('a')], { audio: { music: { tracks: [{ id: {} }, { id: {} }, { id: null }, {}], defaultTrack: {} } }, status: {} }), ctx: { seasonStatus: {} } },
			{ doc: chapter([scene('a', { slices: [slice({ dialog: [{ id: 'box', text: 'x', rect: { x: 10, y: 10, width: 20 } }], items: [{ id: 'pick', item: 'coin', rect: { x: 50, y: 50, width: 10, height: 10 } }], events: [{ id: 'same', type: 'showMessage', params: { text: 'x' } }] }), slice({ dialog: [{ id: 'box', text: 'y', rect: { x: 10, y: 10, width: 20 } }], items: [{ id: 'pick', item: 'coin', rect: { x: 50, y: 50, width: 10, height: 10 }, events: [{ id: 'same', type: 'showMessage', params: { text: 'x' } }, { type: 'showMessage', params: { text: 'missing' } }] }] })], events: [{ id: 'same', type: 'showMessage', params: { text: 'x' } }, { id: '', type: 'showMessage', params: { text: 'missing' } }] })]) }
		];
		return rows.map((row) => ({ ...row, locale: 'en', expect: kindProblems('chapter', row.doc, 'en', row.ctx) }));
	})(),
	checkPublishedSequence: [
		{ doc: { number: 2, sequence: [{ number: 0, status: 'published' }, { number: 2, status: 'draft' }, { number: 1, status: 'published' }] }, published: [{ number: 0, status: 'published' }, { number: 1, status: 'published' }, { number: 2, status: 'draft' }] },
		{ doc: { number: null, sequence: [] }, published: [{ number: 1, status: 'published' }] },
		{ doc: { sequence: [] }, published: null },
		{ doc: { sequence: [{ number: 0, status: 'draft' }, { number: 1, status: 'published' }] }, published: [{ number: 1, status: 'published' }] }
	].map((row) => ({ ...row, expect: frozenSequenceProblems(row.published as any, row.doc.sequence, row.doc.number ?? '').map((p) => ({ level: 'error', ...p })) })),
	checkSeason: (() => {
		const rows: any[] = [
			{ doc: null }, { doc: [] }, { doc: {} },
			{ doc: { title: 'Season', description: 'Plot', sequence: [{ number: 0, status: 'published' }, { number: 1, status: 'draft' }] } },
			{ doc: { title: 1, description: null, number: null, release: 'x', language: 'de', authors: [''], cover: { square: 'a.webp', lettering: true }, download: { music: null, complete: false, image: 'x' }, credits: { artist: [1], music: [''], sound: null, writer: [] }, supporters: [null, {}, { name: ' x ', logo: 1, url: 'ftp://a' }] } },
			{ doc: { description: '', language: null, authors: null, cover: null, download: null, trailer: null, related_items: 'x', supporters: 'x', credits: null, sequence: [null, {}, { type: 'chapter', number: 1, status: 'draft' }, { number: 1, status: 'x' }, { number: '2', status: 'published' }] } },
			{ doc: { trailer: { loop: 'a.jpg', poster: null, variants: { low: 'A.WEBM', medium: null, weird: 'a.mp4' }, sources: [null, {}, { src: '', media: 1 }, { src: 'a.mp4', media: 'screen' }], chapter: 2 }, related_items: ['a', 'a', 'unknown'], sequence: [] }, ctx: { items: ['a'] } },
			{ doc: { trailer: { loop: '', poster: '', variants: [], sources: 'x', chapter: -1 }, sequence: [] } },
			{ doc: { trailer: { loop: 'a.MP4', poster: 'a.webp' }, sequence: [{ number: 0, status: 'published' }], download: { complete: null }, supporters: [{ name: 'A', url: 'https://a', logo: 'a.png' }] } },
			{ doc: { trailer: { loop: null, poster: 1, chapter: null }, sequence: [] } }
		];
		return rows.map((row) => ({ ...row, locale: 'en', expect: kindProblems('season', row.doc, 'en', row.ctx) }));
	})(),
	checkToon: [null, [], {}, { id: 'cat', title: 'Cat', description: 'Plot', language: 'de', release: '2026-99-99', status: 'published' }, { id: '', title: ' ', description: null, language: null, release: null, status: null, download: null, authors: [], chapters: 0, thumbnail: '', map: null, announce: false, tile: null, cover: {} }].map((doc) => ({ doc, locale: 'en', expect: kindProblems('toon', doc, 'en') })),
	checkToonIndex: [null, [], {}, { id: 'cat' }, { id: 'cat', authors: [''], chapters: 1.2, thumbnail: 'x', cover: {}, i18n: {}, title: {}, map: { layers: [], width: 0, height: 0, center: null, zoom: 0 }, announce: null, tile: { color: '#fff' } }, { id: 1, authors: null, i18n: null, map: null, tile: null }, ...['#abc', '#ABCDEF', '#12345678', ' blue ', 'bad color', null, 3, ''].map((color) => ({ id: 'cat', tile: { image: 'a.webp', color } })), { id: 'cat', tile: { image: null, color: null }, map: { center: { x: 1, y: 2 }, zoom: 1 } }].map((doc) => ({ doc, expect: kindProblems('index', doc, 'en') })),
	stageProblems: [
		{ g: { events: [{ type: 'showMessage', params: { text: 'x', character: 'catpope' } }] }, expect: stageProblems({ events: [{ type: 'showMessage', params: { text: 'x', character: 'catpope' } }] }) },
		{
			g: { events: [{ type: 'joinScene', params: { characters: [{ character: 'catpope' }] } }, { type: 'showMessage', params: { text: 'x', character: 'catpope' } }, { type: 'leaveScene', params: { characters: [{ name: 'ghost' }] } }] },
			expect: stageProblems({ events: [{ type: 'joinScene', params: { characters: [{ character: 'catpope' }] } }, { type: 'showMessage', params: { text: 'x', character: 'catpope' } }, { type: 'leaveScene', params: { characters: [{ name: 'ghost' }] } }] })
		},
		{
			g: { slices: [{ events: [{ type: 'askText', params: { text: '?', character: 'catpope' } }] }] },
			expect: stageProblems({ slices: [{ events: [{ type: 'askText', params: { text: '?', character: 'catpope' } }] }] })
		},
		{ g: 5, expect: stageProblems(5) }
	],
	// ── cut 6 (mandymozart/scutoons#1169): the remaining kinds (script / kanon) + the media-locale sweep ─────────
	checkScript: (() => {
		const run = (s: any) => problemsOf((c) => checkScript(c, s));
		return [
			{ s: null, expect: run(null) },
			{ s: 'x', expect: run('x') },
			{ s: {}, expect: run({}) },
			{ s: { text: 5 }, expect: run({ text: 5 }) },
			{ s: { text: '# 1. Kapitel\n# Titel\n1  INT. KÜCHE - NACHT\n' }, expect: run({ text: '# 1. Kapitel\n# Titel\n1  INT. KÜCHE - NACHT\n' }) },
			{ s: { text: 'ok', meta: 'x' }, expect: run({ text: 'ok', meta: 'x' }) },
			{ s: { text: 'ok', meta: { title: 'T', author: 5, bogus: 'x', date: null, basedOnFrom: 'a' } }, expect: run({ text: 'ok', meta: { title: 'T', author: 5, bogus: 'x', date: null, basedOnFrom: 'a' } }) },
			{ s: { text: 'ok', meta: {} }, expect: run({ text: 'ok', meta: {} }) },
			{ s: { text: 'ok', meta: [] }, expect: run({ text: 'ok', meta: [] }) }
		];
	})(),
	checkKanon: (() => {
		const run = (k: any, file: string) => problemsOf((c) => checkKanon(c, k, file));
		return [
			{ k: 'x', file: 'kanon:toon.catpope', expect: run('x', 'kanon:toon.catpope') },
			{ k: {}, file: 'kanon:toon.catpope', expect: run({}, 'kanon:toon.catpope') },
			{ k: { text: 5 }, file: 'kanon:toon.catpope', expect: run({ text: 5 }, 'kanon:toon.catpope') },
			{ k: { text: '## Who\n## Backstory' }, file: 'kanon:character.catpope', expect: run({ text: '## Who\n## Backstory' }, 'kanon:character.catpope') },
			{ k: { text: '## Premise\n## Nonsense\n## Ton' }, file: 'kanon:toon.catpope:de', expect: run({ text: '## Premise\n## Nonsense\n## Ton' }, 'kanon:toon.catpope:de') },
			{ k: { text: '## Nonsense' }, file: 'kanon:bad', expect: run({ text: '## Nonsense' }, 'kanon:bad') },
			{ k: { text: '## Nonsense' }, file: 'chapter:catpope:1', expect: run({ text: '## Nonsense' }, 'chapter:catpope:1') }
		];
	})(),
	checkMediaLocale: [
		{ data: { image: 'a.webp', nested: { list: ['x.png', 'img_de.webp'] } }, expect: problemsOf((c) => checkMediaLocale(c, { image: 'a.webp', nested: { list: ['x.png', 'img_de.webp'] } })) },
		{ data: 'de/x.mp3', expect: problemsOf((c) => checkMediaLocale(c, 'de/x.mp3')) },
		{ data: { clean: 'x.webp', n: 5, ok: null }, expect: problemsOf((c) => checkMediaLocale(c, { clean: 'x.webp', n: 5, ok: null })) }
	]
};

const file = join(fileURLToPath(new URL('.', import.meta.url)), '../server/schema/tables/validate-leaves.vectors.json');
writeFileSync(file, JSON.stringify(vectors, null, '\t') + '\n');
console.log('wrote', file);
