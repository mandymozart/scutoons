// One-off generator for server/schema/tables/reach.vectors.json (#1169): the expected column of every case is
// computed by the real TS functions so the deck-story port (deck/story/src/reach.rs) is checked against them,
// byte-exact. Re-run after a change to reach.ts (or its leaf deps): `node --experimental-transform-types
// scripts/gen-reach-vectors.ts`.
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { variableKey, writtenVariable } from '../shared/content/src/variables.ts';
import {
	toonFacts,
	factKey,
	factNames,
	similarVariable,
	askVariable,
	isConditional,
	triggerKey,
	runRepeat,
	neverTrue,
	chapterReach,
	type ToonFacts
} from '../shared/content/src/reach.ts';

const U = undefined;

// `undefined` cannot live in JSON: cases that need it carry `"undefined": true` instead of `value`
const cases = <T>(values: unknown[], run: (v: any) => T) =>
	values.map((v) => (v === U ? { undefined: true, expect: run(v) } : { value: v, expect: run(v) }));

// a ToonFacts for the vectors' `facts` field (the TS side rebuilds the Sets, the Rust side keeps the lists)
const facts = (f: { toon?: string; variables: string[]; reads?: string[]; labels: string[] }): ToonFacts => ({
	...(f.toon !== undefined ? { toon: f.toon } : {}),
	variables: new Set(f.variables),
	labels: new Set(f.labels),
	...(f.reads !== undefined ? { reads: new Set(f.reads) } : {})
});

// a ToonFacts as plain data (variables / labels as lists – Set cannot live in JSON)
const factsJson = (f: ToonFacts) => ({
	...(f.toon !== undefined ? { toon: f.toon } : {}),
	variables: [...f.variables],
	...(f.reads !== undefined ? { reads: [...f.reads] } : {}),
	labels: [...f.labels]
});

const docs1 = [
	{
		events: [
			{ type: 'setVariable', params: { variable: 'coins' } },
			{ type: 'askText', params: { variable: 'hero' } },
			{ type: 'askText', params: { variable: 'who', scope: 'reader' } },
			{ type: 'addChoice', params: { onSelect: { set: { variable: 'picked' }, add: { variable: 'score' } } } }
		],
		id: 'intro'
	},
	{ scenes: [{ representations: [{ kind: 'webtoon', id: 'w1' }] }], item: { set: { variable: 'global.shared' } } },
	{ jump: { type: 'jumpTo', value: 'c2', label: 'second', toon: 'other' } },
	{ jump: { type: 'jumpTo', value: 'c3', label: 'third' } },
	{ jump: { type: 'jumpTo', value: 'x', anyOf: ['rand1', 'rand2', ''], toon: '' } },
	{ jump: { type: 'jumpTo', value: null, label: 'novalue' } },
	{ jump: { type: 5, value: 'x', label: 'notatype' } }
];

const vectors = {
	description:
		"The chapter reachability port (#1169): reach.ts's toonFacts / factKey / factNames / similarVariable / askVariable / isConditional / triggerKey / runRepeat / neverTrue / chapterReach plus the variables.ts key helpers it reads (variableKey / writtenVariable). Run by deck-story's reach tests and shared/content's reach-vectors test; `undefined` marks inputs that are absent (JS undefined, not JSON).",
	variableKey: [
		{ written: 'coins', toon: 'catpope', expect: variableKey('coins', 'catpope') },
		{ written: 'global.coins', toon: 'catpope', expect: variableKey('global.coins', 'catpope') },
		{ written: 'toptoy.coins', toon: 'catpope', expect: variableKey('toptoy.coins', 'catpope') },
		{ written: 'catpope.coins', toon: 'catpope', expect: variableKey('catpope.coins', 'catpope') },
		{ written: 'a.b.c', toon: 't', expect: variableKey('a.b.c', 't') },
		{ written: 'bad-name', toon: 't', expect: variableKey('bad-name', 't') },
		{ written: '9lives', toon: 't', expect: variableKey('9lives', 't') },
		{ written: 'Caps.coins', toon: 't', expect: variableKey('Caps.coins', 't') },
		{ written: '', toon: 't', expect: variableKey('', 't') },
		{ written: 'x.y', toon: 'global', expect: variableKey('x.y', 'global') }
	],
	writtenVariable: [
		{ key: 'catpope/coins', toon: 'catpope', expect: writtenVariable('catpope/coins', 'catpope') },
		{ key: 'catpope/coins', toon: 'toptoy', expect: writtenVariable('catpope/coins', 'toptoy') },
		{ key: 'coins', toon: 'catpope', expect: writtenVariable('coins', 'catpope') },
		{ key: 'a/b/c', toon: 't', expect: writtenVariable('a/b/c', 't') },
		{ key: '/x', toon: 't', expect: writtenVariable('/x', 't') }
	],
	toonFacts: [
		{ docs: docs1, toon: 'catpope', expect: factsJson(toonFacts(docs1, { toon: 'catpope' })) },
		{ docs: docs1, expect: factsJson(toonFacts(docs1)) },
		{
			docs: docs1,
			toon: 'catpope',
			incoming: ['in1', 'second', 'in1'],
			elsewhereSets: ['ext/x', 'catpope/seen'],
			elsewhereReads: ['r1', 'r2'],
			expect: factsJson(toonFacts(docs1, { toon: 'catpope', incoming: ['in1', 'second', 'in1'], elsewhere: { sets: ['ext/x', 'catpope/seen'], reads: ['r1', 'r2'] } }))
		},
		{ docs: [], expect: factsJson(toonFacts([])) },
		{
			docs: [[{ type: 'setVariable', params: { variable: 'deep' } }], 'scalar', 5, null, [{ x: 1 }]],
			expect: factsJson(toonFacts([[{ type: 'setVariable', params: { variable: 'deep' } }], 'scalar', 5, null, [{ x: 1 }]]))
		}
	],
	factKey: [
		{ toon: 'catpope', written: 'coins', expect: factKey({ toon: 'catpope' }, 'coins') },
		{ toon: 'catpope', written: 'global.coins', expect: factKey({ toon: 'catpope' }, 'global.coins') },
		{ written: 'coins', expect: factKey(undefined, 'coins') },
		{ written: 'global.coins', expect: factKey(null, 'global.coins') }
	],
	factNames: [
		{ toon: 'catpope', keys: ['catpope/x', 'shared', 'toptoy/y'], expect: factNames({ toon: 'catpope' }, ['catpope/x', 'shared', 'toptoy/y']) },
		{ keys: ['catpope/x', 'shared'], expect: factNames({}, ['catpope/x', 'shared']) }
	],
	similarVariable: [
		{ name: 'visits_harbor', known: ['visits_harbour', 'other'], expect: similarVariable('visits_harbor', ['visits_harbour', 'other']) },
		{ name: 'coins', known: ['coinz', 'Coins', 'x'], expect: similarVariable('coins', ['coinz', 'Coins', 'x']) },
		{ name: 'coins', known: ['Coins'], expect: similarVariable('coins', ['Coins']) },
		{ name: 'abcd', known: ['abcde'], expect: similarVariable('abcd', ['abcde']) },
		{ name: 'abcde', known: ['abcdef', 'xbcde'], expect: similarVariable('abcde', ['abcdef', 'xbcde']) },
		{ name: 'abcdefgh', known: ['abxxefgh', 'abcdefgx'], expect: similarVariable('abcdefgh', ['abxxefgh', 'abcdefgx']) },
		{ name: 'step1_count', known: ['step2_count', 'step1_counx'], expect: similarVariable('step1_count', ['step2_count', 'step1_counx']) },
		{ name: 'picked:a#b', known: ['picked:a#c'], expect: similarVariable('picked:a#b', ['picked:a#c']) },
		{ name: 'abcde', known: ['picked:fghij'], expect: similarVariable('abcde', ['picked:fghij']) },
		{ name: 'coins', known: [], expect: similarVariable('coins', []) }
	],
	askVariable: cases(
		[
			{ type: 'askText', params: { variable: 'hero' } },
			{ type: 'askText', params: { variable: 'hero', scope: 'reader' } },
			{ type: 'askText', params: { variable: '' } },
			{ type: 'askText', params: {} },
			{ type: 'askText' },
			{ type: 'setVariable', params: { variable: 'x' } },
			{ type: 'askText', params: { variable: 5 } },
			null,
			'askText'
		],
		askVariable
	),
	isConditional: cases(
		[
			{ if: { variable: 'x', op: 'set' } },
			{ if: { variable: '' } },
			{ if: { expr: 'a > 1' } },
			{ if: { expr: '   ' } },
			{ if: {} },
			{ if: { variable: 5 } },
			{},
			{ if: 'x' },
			null
		],
		isConditional
	),
	triggerKey: cases(
		[
			{ type: 'click' },
			{ type: 'click', mode: 'mono' },
			{ type: 'click', repeat: { mode: 'once' } },
			{ type: 'click', repeat: { mode: 'interval', every: { minutes: 5 } } },
			{ type: 'click', repeat: { mode: 'x' } },
			{ type: 'click', repeat: 'bogus' },
			{ type: 'click', repeat: null },
			{ type: 'intersect', margin: 5 },
			{},
			null,
			'click'
		],
		triggerKey
	),
	runRepeat: cases([{ repeat: { mode: 'once' } }, { repeat: { mode: 'view' } }, { repeat: { mode: 'interval', every: { hours: 2 } } }, { repeat: { mode: 'x' } }, { repeat: null }, {}, null], runRepeat),
	neverTrue: [
		{ condition: { variable: 'x', op: 'set' }, facts: { toon: 't', variables: [], labels: [] }, expect: neverTrue({ variable: 'x', op: 'set' }, facts({ toon: 't', variables: [], labels: [] })) },
		{ condition: { variable: 'x', op: 'set' }, facts: { toon: 't', variables: ['t/x'], labels: [] }, expect: neverTrue({ variable: 'x', op: 'set' }, facts({ toon: 't', variables: ['t/x'], labels: [] })) },
		{ condition: { variable: 'global.x', op: '==' , value: 1 }, facts: { toon: 't', variables: ['x'], labels: [] }, expect: neverTrue({ variable: 'global.x', op: '==', value: 1 }, facts({ toon: 't', variables: ['x'], labels: [] })) },
		{ condition: { variable: 'x', op: '==', value: '' }, facts: { toon: 't', variables: [], labels: [] }, expect: neverTrue({ variable: 'x', op: '==', value: '' }, facts({ toon: 't', variables: [], labels: [] })) },
		{ condition: { variable: 'x', op: '==', value: null }, facts: { toon: 't', variables: [], labels: [] }, expect: neverTrue({ variable: 'x', op: '==', value: null }, facts({ toon: 't', variables: [], labels: [] })) },
		{ condition: { variable: 'x', op: '==', value: 0 }, facts: { toon: 't', variables: [], labels: [] }, expect: neverTrue({ variable: 'x', op: '==', value: 0 }, facts({ toon: 't', variables: [], labels: [] })) },
		{ condition: { variable: 'x', op: '!=', value: 1 }, facts: { toon: 't', variables: [], labels: [] }, expect: neverTrue({ variable: 'x', op: '!=', value: 1 }, facts({ toon: 't', variables: [], labels: [] })) },
		{ condition: { variable: 'x' }, facts: { toon: 't', variables: [], labels: [] }, expect: neverTrue({ variable: 'x' }, facts({ toon: 't', variables: [], labels: [] })) },
		{ condition: { variable: 'picked:a#b', op: 'set' }, facts: { toon: 't', variables: [], labels: [] }, expect: neverTrue({ variable: 'picked:a#b', op: 'set' }, facts({ toon: 't', variables: [], labels: [] })) },
		{ condition: { expr: 'x > 1' }, facts: { toon: 't', variables: [], labels: [] }, expect: neverTrue({ expr: 'x > 1' }, facts({ toon: 't', variables: [], labels: [] })) },
		{ condition: null, facts: { toon: 't', variables: [], labels: [] }, expect: neverTrue(null, facts({ toon: 't', variables: [], labels: [] })) },
		{ condition: { variable: 'x', op: 'set' }, facts: null, expect: neverTrue({ variable: 'x', op: 'set' }, undefined) },
		{ condition: 'x', facts: { toon: 't', variables: [], labels: [] }, expect: neverTrue('x', facts({ toon: 't', variables: [], labels: [] })) }
	],
	chapterReach: (() => {
		// the chapter cases: each is { groups, facts?, expect } with facts as the vectors' plain-data form
		const F = (v: { toon?: string; variables: string[]; reads?: string[]; labels: string[] }) => facts(v);
		const FJ = (f: ToonFacts | undefined) => (f ? factsJson(f) : null);
		const run = (groups: any[], f?: ToonFacts) => chapterReach(groups, f);
		const cs: { groups: any[]; facts?: ToonFacts }[] = [
			// a plain linear chapter: group → group
			{ groups: [{ id: 'a' }, { id: 'b' }] },
			// a group nothing leads to (no id / jump): unreachable; a labelled one is an entry without facts
			{ groups: [{ id: 'a' }, { id: 'b', end: { target: { type: 'chapter', value: 'c2' } } }, { id: 'c' }] },
			// with facts: only labels in the facts are entries
			{ groups: [{ id: 'a' }, { id: 'b' }, { id: 'c' }], facts: F({ toon: 't', variables: [], labels: ['b'] }) },
			// a chain (continues) flows on even with an authored end
			{ groups: [{ continues: true, end: { target: { type: 'chapter', value: 'x' } } }, { id: 'b' }, { id: 'c' }], facts: F({ toon: 't', variables: [], labels: [] }) },
			// a script with a conditional event: conditional reach; a neverTrue one: unreachable + neverTrue path
			{
				groups: [{ id: 'a', events: [{ type: 'text' }, { type: 'jumpTo', if: { variable: 'x', op: 'set' } }] }, { id: 'b' }],
				facts: F({ toon: 't', variables: ['t/x'], labels: [] })
			},
			{
				groups: [{ id: 'a', events: [{ type: 'jumpTo', if: { variable: 'gone', op: 'set' } }, { type: 'text' }] }, { id: 'b' }],
				facts: F({ toon: 't', variables: [], labels: [] })
			},
			// a divert loop with no way out
			{
				groups: [{ id: 'a', events: [{ type: 'label', params: { name: 'top' } }, { type: 'text' }, { type: 'divert', params: { to: 'top' } }] }],
				facts: F({ toon: 't', variables: [], labels: [] })
			},
			// a divert that skips an event: the skipped event is unreachable
			{
				groups: [{ id: 'a', events: [{ type: 'divert', params: { to: 'later' } }, { type: 'text' }, { type: 'label', params: { name: 'later' } }, { type: 'text' }] }],
				facts: F({ toon: 't', variables: [], labels: [] })
			},
			// a question: one unconditional choice diverts back (a loop through showChoices)
			{
				groups: [
					{
						id: 'a',
						events: [
							{ type: 'label', params: { name: 'q' } },
							{ type: 'addChoice', params: { onSelect: { divert: { to: 'q' } } } },
							{ type: 'showChoices' }
						]
					}
				],
				facts: F({ toon: 't', variables: [], labels: [] })
			},
			// a question whose choices all have conditions + one jumps away
			{
				groups: [
					{
						id: 'a',
						events: [
							{ type: 'addChoice', if: { variable: 'x', op: 'set' }, params: { onSelect: { jumpTo: { type: 'chapter', value: 'c' } } } },
							{ type: 'addChoice', if: { variable: 'y', op: 'set' }, params: { onSelect: [{ divert: { to: 'nope' } }] } },
							{ type: 'showChoices' },
							{ type: 'text' }
						]
					}
				],
				facts: F({ toon: 't', variables: ['t/x', 't/y'], labels: [] })
			},
			// a stuck point: every choice conditional (also a neverTrue choice is skipped in the loop report)
			{
				groups: [{ id: 'a', events: [{ type: 'addChoice', if: { variable: 'x', op: 'set' } }, { type: 'addChoice', if: { expr: 'y > 1' } }, { type: 'showChoices' }] }],
				facts: F({ toon: 't', variables: ['t/x'], labels: [] })
			},
			// slices: a scroll-gated slice, a once-run trigger, a tap on an item, a single divert into the script
			{
				groups: [
					{
						id: 'a',
						slices: [
							{ events: [{ type: 'text', trigger: { type: 'intersect' }, repeat: { mode: 'once' } }] },
							{ items: [{ id: 'i1', events: [{ type: 'setVariable', params: { variable: 'got' } }], repeat: { mode: 'once' } }] }
						],
						events: [{ type: 'label', params: { name: 'p' } }, { type: 'text' }]
					}
				],
				facts: F({ toon: 't', variables: [], labels: [] })
			},
			{
				groups: [
					{
						id: 'a',
						slices: [{ events: [{ type: 'divert', params: { to: 'p' }, trigger: { type: 'click' } }] }],
						events: [{ type: 'text' }, { type: 'label', params: { name: 'p' } }, { type: 'jumpTo' }]
					}
				],
				facts: F({ toon: 't', variables: [], labels: [] })
			},
			// two slice events sharing one trigger = one run; a conditional divert run
			{
				groups: [
					{
						id: 'a',
						slices: [
							{
								events: [
									{ type: 'text', trigger: { type: 'click' } },
									{ type: 'divert', params: { to: 'zz' }, trigger: { type: 'click' } },
									{ type: 'divert', params: { to: 'zz' }, if: { variable: 'x', op: 'set' }, trigger: { type: 'hover' } }
								]
							}
						],
						events: [{ type: 'text' }]
					}
				],
				facts: F({ toon: 't', variables: ['t/x'], labels: [] })
			},
			// no facts: labelled groups are entries, no condition judged
			{ groups: [{ id: 'a', events: [{ type: 'jumpTo', if: { variable: 'gone', op: 'set' } }] }, { id: 'b' }] },
			// empty + malformed
			{ groups: [] },
			{ groups: [{}] },
			{ groups: [{ id: 'a', slices: 'x', events: 'x' }, 'not a group'] }
		];
		return cs.map((c) => ({ groups: c.groups, facts: FJ(c.facts), expect: run(c.groups, c.facts) }));
	})()
};

const file = join(fileURLToPath(new URL('.', import.meta.url)), '../server/schema/tables/reach.vectors.json');
writeFileSync(file, JSON.stringify(vectors, null, '\t') + '\n');
console.log('wrote', file);
