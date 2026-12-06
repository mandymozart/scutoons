// One-off generator for server/schema/tables/flow.vectors.json (#1169 C10): the expected column of every case is
// computed by the real TS `chapterFlow` (shared/content/src/flow.ts) so the deck-story port (deck/story/src/flow.rs)
// is checked against it, byte-exact. Re-run after a change to flow.ts's chapter level (or its leaf deps):
// `node --experimental-transform-types scripts/gen-flow-vectors.ts`.
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { chapterFlow } from '../shared/content/src/flow.ts';
import { chapterReach, type ToonFacts } from '../shared/content/src/reach.ts';
import { resolveChapter } from '../shared/content/src/neutral.ts';
import { webtoonScenes } from '../shared/content/src/webtoon.ts';

const here = (p: string) => fileURLToPath(new URL(p, import.meta.url));

// a ToonFacts as plain data (variables / labels as lists – a Set cannot live in JSON); same form reach.vectors uses
const factsJson = (f: ToonFacts) => ({
	...(f.toon !== undefined ? { toon: f.toon } : {}),
	variables: [...f.variables],
	...(f.reads !== undefined ? { reads: [...f.reads] } : {}),
	labels: [...f.labels]
});

const g = (o: object = {}) => ({ slices: [{}, {}], ...o });
const msg = { type: 'showMessage', params: { text: 'x' } };
const jump = (value: string, label?: string) => ({ type: 'jumpTo', params: { target: { type: 'chapter', value, ...(label ? { label } : {}) } } });

// the options as JSON (facts' Sets as lists; the callbacks `name` / `text` are never passed – the core getter always
// uses the defaults, so no case may rely on them)
type OptionsJson = { chapter?: number; toon?: string; facts?: ReturnType<typeof factsJson>; reach?: unknown; nextChapter?: number };
const run = (groups: unknown[], options: { chapter?: number; toon?: string; facts?: ToonFacts; nextChapter?: number }, withReach = false) => {
	const o = { ...options, ...(withReach ? { reach: chapterReach(groups as never[], options.facts) } : {}) };
	const expect = JSON.parse(JSON.stringify(chapterFlow(groups as never[], o)));
	const out: OptionsJson = { ...(options.chapter !== undefined ? { chapter: options.chapter } : {}), ...(options.toon !== undefined ? { toon: options.toon } : {}), ...(options.facts ? { facts: factsJson(options.facts) } : {}), ...(options.nextChapter !== undefined ? { nextChapter: options.nextChapter } : {}) };
	if (withReach) out.reach = expect.reach;
	return { groups, options: out, expect };
};

// a ToonFacts literal (same helper as gen-reach-vectors.ts `facts`)
const F = (v: { toon?: string; variables: string[]; reads?: string[]; labels: string[] }): ToonFacts => ({
	...(v.toon !== undefined ? { toon: v.toon } : {}),
	variables: new Set(v.variables),
	labels: new Set(v.labels),
	...(v.reads !== undefined ? { reads: new Set(v.reads) } : {})
});
const facts = F({ toon: 't', variables: [], labels: [] });

// a real resolved chapter: the neutral fixture's story scenes resolved to webtoon groups
const fixture = JSON.parse(readFileSync(here('../shared/content/test/fixtures/neutral/chapter.json'), 'utf8'));
const resolved = resolveChapter(fixture.doc, 'de', { source: 'de', languages: fixture.languages.languages }, fixture.status);
const fixtureGroups = webtoonScenes(resolved);

const chapterFlowCases: unknown[] = [
	run([g({ id: 'a', continues: true }), g(), g({ id: 'c', end: { target: { type: 'chapter', value: '5', label: 'x' }, auto: true } }), g({ id: 'd' })], { chapter: 2 }),
	run([g(), g()], { chapter: 2, facts }),
	// a script: named points, a question (divert back / jump out / plain choice), a conditional jump inside the chapter
	run(
		[
			g({
				id: 'a',
				continues: true,
				events: [
					msg,
					{ type: 'label', params: { name: 'menu' } },
					{ type: 'addChoice', params: { label: { de: 'Nochmal', en: 'Again' }, onSelect: { divert: { to: 'menu' } } } },
					{ type: 'addChoice', params: { label: 'Leave', onSelect: [{ set: { variable: 'left', value: 1 } }, { jumpTo: { target: { type: 'chapter', value: '3' } } }] } },
					{ type: 'addChoice', params: { label: 'Stay' }, if: { variable: 'coins', op: '>=', value: 2 } },
					{ type: 'showChoices' },
					{ ...jump('2', 'b'), if: { variable: 'left', op: 'set' } },
					msg
				]
			}),
			g({ id: 'b' })
		],
		{ chapter: 2 }
	),
	// statuses: a never-true divert, an unreachable group, a reachable loop, dead slices inside a reached group
	run(
		[
			g({ events: [{ type: 'divert', params: { to: 'p' }, if: { variable: 'v', op: 'set' } }, jump('3'), { type: 'label', params: { name: 'p' } }, msg], continues: true }),
			g({ events: [{ type: 'label', params: { name: 'a' } }, msg, { type: 'divert', params: { to: 'a' } }] })
		],
		{ chapter: 2, facts },
		true // the caller's precomputed reach: passed through as is
	),
	run([g({ slices: [{}, { events: [{ ...jump('3'), trigger: { type: 'intersect' } }] }, {}] })], { chapter: 2 }),
	// slice triggers and item taps: a lone divert into the script, a random list, an item tap, a once-repeat
	run(
		[
			g({
				id: 'a',
				events: [msg, { type: 'label', params: { name: 'p' } }, msg],
				slices: [
					{
						events: [{ type: 'divert', params: { to: 'p' }, trigger: { type: 'click' } }],
						items: [{ item: 'key', events: [{ type: 'jumpTo', params: { target: { type: 'chapter', value: '2', anyOf: ['b', 'zz'] } } }] }],
						image: 's1/c2/panel.png',
						imageVariants: { low: 's1/c2/panel-low.png' }
					}
				]
			}),
			g({ id: 'b' })
		],
		{ chapter: 2 }
	),
	run(
		[
			g({
				id: 'a',
				slices: [
					{ events: [{ type: 'text' }, { type: 'jumpTo', params: { target: { type: 'toon', value: 'catpope' } }, trigger: { type: 'click' }, repeat: { mode: 'once' } }] },
					{ items: [{ id: 'i1', events: [{ type: 'showChoices' }], repeat: { mode: 'once' } }] }
				]
			})
		],
		{ chapter: 1, toon: 't', nextChapter: 2 }
	),
	// a jump into another toon (exit with the toon badge), a season target, a stuck question (every choice conditional)
	run(
		[
			g({
				id: 'a',
				events: [
					{ type: 'jumpTo', params: { target: { type: 'chapter', value: '7', toon: 'catpope', label: 'there' } } },
					{ type: 'jumpTo', params: { target: { type: 'season', value: '2' } } },
					{ type: 'addChoice', if: { variable: 'x', op: 'set' }, params: { label: 'c1' } },
					{ type: 'addChoice', if: { variable: 'y', op: 'set' }, params: { label: 'c2' } },
					{ type: 'showChoices' },
					msg
				]
			})
		],
		{ chapter: 1, toon: 't', facts: F({ toon: 't', variables: ['t/x', 't/y'], labels: [] }) }
	),
	// faces: who joins / speaks / asks (legacy id resolved, persona kept)
	run(
		[
			g({
				id: 'a',
				events: [
					{ type: 'joinScene', params: { characters: [{ character: 'catpope' }, { character: 'plf' }, { character: 'boy', persona: 'kid', look: 'winter', mood: 'sad' }] } },
					{ type: 'showMessage', params: { character: 'catpope', text: 'Hi' } },
					{ type: 'askText', params: { character: 'plf', variable: 'name' } },
					{ type: 'addChoice', params: { label: 'x' } },
					{ type: 'showChoices' }
				]
			})
		],
		{ chapter: 1, toon: 't' }
	),
	// layouts + entry points (facts' labels) + an unnamed group
	run([g({ renderer: { type: 'horizontal' } }), g({ id: 'mid', renderer: { type: 'horizontal', params: { endless: true } } }), g({ id: 'end' })], {
		chapter: 1,
		toon: 't',
		facts: F({ toon: 't', variables: [], labels: ['mid', 'end'] })
	}),
	// the real fixture's resolved groups
	{ name: 'fixture chapter.json (resolved, de)', groups: fixtureGroups, options: { chapter: 1 }, expect: JSON.parse(JSON.stringify(chapterFlow(fixtureGroups, { chapter: 1 }))) },
	// empty + malformed
	run([], {}),
	run([{}], {}),
	run([{ id: 'a', slices: 'x', events: 'x' }, 'not a group'], { chapter: 1 })
];

const vectors = {
	description:
		"The chapter story-flow port (#1169 C10): flow.ts's chapterFlow over representative chapters – reading order, script key points, choices, diverts, jumps / exits, slice triggers and item taps, statuses from chapterReach, faces and pictures. The callbacks FlowOptions.name / .text are dropped in the port (the defaults – a group's id, the first text – always apply). Run by deck-story's flow tests and shared/content's flow-vectors test.",
	chapterFlow: chapterFlowCases
};

const file = join(here('.'), '../server/schema/tables/flow.vectors.json');
writeFileSync(file, JSON.stringify(vectors, null, '\t') + '\n');
console.log('wrote', file);
