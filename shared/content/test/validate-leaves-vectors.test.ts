// The validator's pure leaf helpers' cases every language runs (server/schema/tables/validate-leaves.vectors.json),
// run here against the real TS functions – the same cases deck-story's `validate` tests run on the Rust port (#1168).
// `{"undefined": true}` marks an absent (JS undefined) input; the expectations were produced by these functions
// (scripts/gen-validate-leaves-vectors.ts), so a drift in either language fails.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { parseEntityKey } from '../src/entities.ts';
import { isAnchor, anchorFactors, anchoredRect } from '../src/anchor.ts';
import { isDialogFit, dialogFit } from '../src/dialog-fit.ts';
import { isFreeTail } from '../src/dialog-tail.ts';
import { parseFrameRatio, isFrameRatioAllowed, frameSliceSize, DEFAULT_SLICE } from '../src/content.ts';
import { mediaLocaleSegment, mediaPathsWithLocale, mediaLocaleMessage } from '../src/media.ts';
import { isMediaQuality } from '../src/media-quality.ts';
import { intervalMinutes, isTimedInterval, repeatOf, repeatProblem } from '../src/recurrence.ts';
import { placementRespawnProblem } from '../src/respawn.ts';
import { resolveCharacterId } from '../src/characters.ts';
import { textOf, checkCover, checkDialog, checkEvent, checkSlice, checkGroup, stageProblems, checkChapter, checkSeason, checkToon, checkToonIndex, checkScript, checkKanon, checkMediaLocale } from '../src/validate.ts';
import { frozenSequenceProblems } from '../src/seasons.ts';
import { webtoonSpots } from '../src/webtoon.ts';
import { stuckPoints, stuckMessage } from '../src/stuck.ts';
import { parseKanonSubject, kanonRole, kanonProblems } from '../src/kanon.ts';
import { checkWorldMap } from '../src/map.ts';
import { checkRelatedItems } from '../src/albums.ts';
import { collageProblems, gradientProblems, colorationProblems } from '../src/collage.ts';
import { coverLetteringOn } from '../src/cover.ts';
import { groupAxis, sliceEdges, dialogBox, rectBox, crossedEdges, edgeReason, dialogCollisions } from '../src/slice-edges.ts';
import { estimatedWidth } from '../src/dialog-fit.ts';

const table = (name: string) => JSON.parse(readFileSync(join(fileURLToPath(new URL('.', import.meta.url)), '../../../server/schema/tables', name), 'utf8'));
const v = table('validate-leaves.vectors.json');
const input = (c: { value?: unknown; undefined?: boolean }) => (c.undefined ? undefined : c.value);

test('textOf', () => {
	for (const c of v.textOf) assert.equal(textOf(input(c)), c.expect, JSON.stringify(c));
});
test('the EVENT_ID check', () => {
	const EVENT_ID = /^[A-Za-z0-9_-]{1,64}$/;
	for (const c of v.eventId) assert.equal(typeof input(c) === 'string' && EVENT_ID.test(input(c)), c.expect, JSON.stringify(c));
});
test('the DATE check', () => {
	const DATE = /^\d{4}-\d{2}-\d{2}$/;
	for (const c of v.date) assert.equal(typeof input(c) === 'string' && DATE.test(input(c)), c.expect, JSON.stringify(c));
});
test('intervalMinutes / isTimedInterval', () => {
	for (const c of v.intervalMinutes) assert.equal(intervalMinutes(input(c)), c.expect, JSON.stringify(c));
	for (const c of v.isTimedInterval) assert.equal(isTimedInterval(input(c)), c.expect, JSON.stringify(c));
});
test('repeatOf / repeatProblem', () => {
	for (const c of v.repeat) {
		assert.equal(repeatProblem(input(c)), c.expect.problem, `problem ${JSON.stringify(c)}`);
		assert.deepEqual(repeatOf(input(c)), c.expect.repeat, `repeat ${JSON.stringify(c)}`);
	}
});
test('parseEntityKey', () => {
	for (const c of v.parseEntityKey) assert.deepEqual(parseEntityKey(input(c)), c.expect, JSON.stringify(c));
});
test('isAnchor / anchorFactors / anchoredRect', () => {
	for (const c of v.isAnchor) assert.equal(isAnchor(input(c)), c.expect, JSON.stringify(c));
	for (const c of v.anchorFactors) assert.deepEqual(anchorFactors(input(c)), c.expect, JSON.stringify(c));
	for (const c of v.anchoredRect) assert.deepEqual(anchoredRect(c.rect, c.anchor ?? undefined, c.height), c.expect, JSON.stringify(c));
});
test('isDialogFit / dialogFit', () => {
	for (const c of v.isDialogFit) assert.equal(isDialogFit(input(c)), c.expect, JSON.stringify(c));
	for (const c of v.dialogFit) assert.equal(dialogFit(input(c)), c.expect, JSON.stringify(c));
});
test('isFreeTail', () => {
	for (const c of v.isFreeTail) assert.equal(isFreeTail(input(c)), c.expect, JSON.stringify(c));
});
test('parseFrameRatio / isFrameRatioAllowed / frameSliceSize', () => {
	for (const c of v.parseFrameRatio) assert.deepEqual(parseFrameRatio(input(c)), c.expect, JSON.stringify(c));
	for (const c of v.isFrameRatioAllowed) assert.equal(isFrameRatioAllowed(input(c)), c.expect, JSON.stringify(c));
	for (const c of v.frameSliceSize) assert.deepEqual(frameSliceSize(c.ratio, c.width ?? DEFAULT_SLICE.width), c.expect, JSON.stringify(c));
});
test('mediaLocaleSegment / mediaPathsWithLocale / mediaLocaleMessage', () => {
	for (const c of v.mediaLocaleSegment) assert.equal(mediaLocaleSegment(input(c)), c.expect, JSON.stringify(c));
	for (const c of v.mediaPathsWithLocale) assert.deepEqual(mediaPathsWithLocale(c.data), c.expect, JSON.stringify(c));
	for (const c of v.mediaLocaleMessage) assert.equal(mediaLocaleMessage(c.value, c.locale), c.expect, JSON.stringify(c));
});
test('isMediaQuality', () => {
	for (const c of v.isMediaQuality) assert.equal(isMediaQuality(input(c)), c.expect, JSON.stringify(c));
});
test('placementRespawnProblem', () => {
	for (const c of v.placementRespawnProblem) assert.equal(placementRespawnProblem(c.undefined ? undefined : c.choice, c.ruleUndefined ? undefined : (c.rule ?? null)), c.expect, JSON.stringify(c));
});
test('resolveCharacterId', () => {
	for (const c of v.resolveCharacterId) assert.deepEqual(resolveCharacterId(c.id, c.persona), c.expect, JSON.stringify(c));
});

// ── cut 2 (#1169): the mid-size leaf batch ──────────────────────────────────────────────────────────────────────
const collect = (run: (add: (level: string, path: (string | number)[], message: string) => void) => void) => {
	const problems: { level: string; path: (string | number)[]; message: string }[] = [];
	run((level, path, message) => problems.push({ level, path, message }));
	return problems;
};

test('frozenSequenceProblems', () => {
	for (const c of v.frozenSequence) assert.deepEqual(frozenSequenceProblems(c.published, c.edited, c.season === undefined ? '' : c.season), c.expect, JSON.stringify(c));
});
test('webtoonSpots', () => {
	for (const c of v.webtoonSpots) assert.deepEqual(webtoonSpots(c.chapter).map((s) => ({ story: s.story, rep: s.rep, path: s.path, scene: s.scene })), c.expect, JSON.stringify(c));
});
test('stuckPoints / stuckMessage', () => {
	for (const c of v.stuck) assert.deepEqual(stuckPoints(c.groups).map((p) => ({ ...p, message: stuckMessage(p) })), c.expect, JSON.stringify(c));
});
test('kanonRole', () => {
	for (const c of v.kanonRole) {
		const subject = parseKanonSubject(input(c));
		assert.deepEqual(subject ? kanonRole(subject) : null, c.expect, JSON.stringify(c));
	}
});
test('kanonProblems', () => {
	for (const c of v.kanonProblems) assert.deepEqual(kanonProblems(c.text, c.role), c.expect, JSON.stringify(c));
});
test('checkWorldMap', () => {
	for (const c of v.checkWorldMap) assert.deepEqual(checkWorldMap(c.map, { toons: c.toons, languages: c.languages }), c.expect, JSON.stringify(c));
});
test('checkRelatedItems', () => {
	for (const c of v.checkRelatedItems) assert.deepEqual(collect((add) => checkRelatedItems(input(c), c.known, add)), c.expect, JSON.stringify(c));
});
test('collageProblems / gradientProblems / colorationProblems', () => {
	for (const c of v.collageProblems) assert.deepEqual(collect((add) => collageProblems(c.pieces, c.host, add, c.presets)), c.expect, JSON.stringify(c));
	for (const c of v.gradientProblems) assert.deepEqual(collect((add) => gradientProblems(c.fill, [], add)), c.expect, JSON.stringify(c));
	for (const c of v.colorationProblems) assert.deepEqual(collect((add) => colorationProblems(c.doc, add)), c.expect, JSON.stringify(c));
});
test('coverLetteringOn / checkCover', () => {
	for (const c of v.coverLetteringOn) assert.equal(coverLetteringOn(input(c)), c.expect, JSON.stringify(c));
	for (const c of v.checkCover) {
		const problems: { level: string; path: (string | number)[]; message: string }[] = [];
		checkCover({ error: (p: any, m: string) => problems.push({ level: 'error', path: p, message: m }), warn: (p: any, m: string) => problems.push({ level: 'warning', path: p, message: m }) } as any, c.cover, c.languages);
		assert.deepEqual(problems, c.expect, JSON.stringify(c));
	}
});
test('the sliceEdges family', () => {
	for (const c of v.groupAxis) assert.equal(groupAxis(input(c)), c.expect, JSON.stringify(c));
	for (const c of v.sliceEdges) assert.deepEqual(sliceEdges(c.group, c.index), c.expect, JSON.stringify(c));
	for (const c of v.dialogBox) assert.deepEqual(dialogBox(input(c)), c.expect, JSON.stringify(c));
	for (const c of v.rectBox) assert.deepEqual(rectBox(c.rect, c.anchor), c.expect, JSON.stringify(c));
	for (const c of v.crossedEdges) assert.deepEqual(crossedEdges(c.box, c.edges), c.expect, JSON.stringify(c));
	for (const c of v.edgeReason) assert.equal(edgeReason(c.edge, c.side), c.expect, JSON.stringify(c));
	for (const c of v.dialogCollisions) assert.deepEqual(dialogCollisions(c.group), c.expect, JSON.stringify(c));
});
test('estimatedWidth', () => {
	for (const c of v.estimatedWidth) assert.equal(estimatedWidth(input(c)), c.expect, JSON.stringify(c));
});

// ── cut 4 (#1169): the slice/dialog/event/group check family ─────────────────────────────────────────────────
// the vector `ctx` → ValidateContext (targets' maps → the TS functions, like the generator's ctxOf)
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
const checker = (problems: { level: string; path: (string | number)[]; message: string }[]) => ({
	error: (p: any, m: string) => problems.push({ level: 'error', path: p, message: m }),
	warn: (p: any, m: string) => problems.push({ level: 'warning', path: p, message: m }),
	info: (p: any, m: string) => problems.push({ level: 'info', path: p, message: m }),
	add: (l: any, p: any, m: string) => problems.push({ level: l, path: p, message: m })
});

test('checkDialog', () => {
	for (const c of v.checkDialog) {
		const problems: any[] = [];
		checkDialog(checker(problems) as any, c.d, ['dialog', 0]);
		assert.deepEqual(problems, c.expect, JSON.stringify(c));
	}
});
test('checkEvent', () => {
	for (const c of v.checkEvent) {
		const problems: any[] = [];
		checkEvent(checker(problems) as any, c.e, ['events', 0], ctxOf(c.ctx), c.sliceEvent === true);
		assert.deepEqual(problems, c.expect, JSON.stringify(c));
	}
});
test('checkSlice', () => {
	for (const c of v.checkSlice) {
		const problems: any[] = [];
		checkSlice(checker(problems) as any, c.s, ['slices', 0], ctxOf(c.ctx));
		assert.deepEqual(problems, c.expect, JSON.stringify(c));
	}
});
test('checkGroup', () => {
	for (const c of v.checkGroup) {
		const problems: any[] = [];
		checkGroup(checker(problems) as any, c.g, ['scenes', 2, 'representations', 1], ctxOf(c.ctx));
		assert.deepEqual(problems, c.expect, JSON.stringify(c));
	}
});
for (const kind of ['checkChapter', 'checkSeason', 'checkToon', 'checkToonIndex']) test(kind, () => {
	for (const row of v[kind]) {
		const problems: any[] = [];
		const c = checker(problems) as any;
		if (kind === 'checkChapter') checkChapter(c, row.doc, row.locale, ctxOf(row.ctx));
		if (kind === 'checkSeason') checkSeason(c, row.doc, row.locale, ctxOf(row.ctx));
		if (kind === 'checkToon') checkToon(c, row.doc, row.locale);
		if (kind === 'checkToonIndex') checkToonIndex(c, row.doc);
		assert.deepEqual(problems, row.expect, JSON.stringify(row));
	}
});
test('checkPublishedSequence (neutral gate)', () => {
	for (const row of v.checkPublishedSequence) assert.deepEqual(frozenSequenceProblems(row.published, row.doc.sequence, row.doc.number ?? '').map((p) => ({ level: 'error', ...p })), row.expect, JSON.stringify(row));
});

test('stageProblems', () => {
	for (const c of v.stageProblems) assert.deepEqual(stageProblems(c.g), c.expect, JSON.stringify(c));
});

// ── cut 6 (#1169): the remaining kinds (script / kanon) + the media-locale sweep ─────────────────────────────
test('checkScript', () => {
	for (const c of v.checkScript) {
		const problems: any[] = [];
		checkScript(checker(problems) as any, c.s);
		assert.deepEqual(problems, c.expect, JSON.stringify(c));
	}
});
test('checkKanon', () => {
	for (const c of v.checkKanon) {
		const problems: any[] = [];
		checkKanon(checker(problems) as any, c.k, c.file);
		assert.deepEqual(problems, c.expect, JSON.stringify(c));
	}
});
test('checkMediaLocale', () => {
	for (const c of v.checkMediaLocale) {
		const problems: any[] = [];
		checkMediaLocale(checker(problems) as any, c.data);
		assert.deepEqual(problems, c.expect, JSON.stringify(c));
	}
});
