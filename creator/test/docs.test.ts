// The creators' docs (lib/docs): the list of use cases holds together and the tutorials keep the format.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { allCases, findCase, nextCase, prevCase, RESERVED, written } from '../src/lib/docs/catalog.ts';
import { parseCase, parseGlossary, parseGroups, parseStart } from '../src/lib/docs/markdown.ts';

// the same files the pages read (lib/docs/tutorials.ts globs them at build time)
const dir = fileURLToPath(new URL('../src/docs/tutorials/', import.meta.url));
const files = Object.fromEntries(
	readdirSync(dir, { withFileTypes: true })
		.filter((d) => d.isDirectory())
		.flatMap((d) => readdirSync(join(dir, d.name)).map((f) => [`${d.name}/${f}`, readFileSync(join(dir, d.name, f), 'utf8')]))
);
const GROUPS = parseGroups(files);

// the start pages and the glossary, read the same way (tutorials.ts globs them at build time)
const startDir = fileURLToPath(new URL('../src/docs/start/', import.meta.url));
const STARTS = Object.fromEntries(
	readdirSync(startDir)
		.filter((f) => f.endsWith('.md'))
		.map((f) => {
			const page = parseStart(readFileSync(join(startDir, f), 'utf8'));
			return [page.role, page];
		})
);
const GLOSSARY = parseGlossary(readFileSync(new URL('../src/docs/glossary.md', import.meta.url), 'utf8'));

test('every use case has a unique slug, a title, a summary, who and where', () => {
	const slugs = new Set<string>();
	for (const c of allCases(GROUPS)) {
		assert.match(c.slug, /^[a-z0-9-]+$/, c.slug);
		assert.ok(!slugs.has(c.slug), `twice: ${c.slug}`);
		slugs.add(c.slug);
		assert.ok(c.title && c.summary, c.slug);
		assert.ok(!c.summary.endsWith('.'), `the page adds the full stop: ${c.slug}`);
		assert.ok(c.who.length > 0 && c.where.length > 0, c.slug);
	}
	assert.equal(new Set(GROUPS.map((g) => g.key)).size, GROUPS.length);
});

test('a written tutorial has three to six steps of at most two sentences', () => {
	for (const c of allCases(GROUPS).filter(written)) {
		const n = c.steps?.length ?? 0;
		assert.ok(n >= 3 && n <= 6, `${c.slug}: ${n} steps`);
		for (const s of c.steps ?? []) assert.ok((s.text.match(/[.!?](\s|$)/g) ?? []).length <= 2, `${c.slug}: ${s.text}`);
	}
});

test('next and prev stay inside their phase and skip the ones not written yet', () => {
	for (const g of GROUPS) {
		const list = g.cases.filter(written);
		for (let i = 0; i < list.length; i++) {
			assert.equal(nextCase(GROUPS, list[i].slug)?.slug, list[i + 1]?.slug, `${list[i].slug} →`);
			assert.equal(prevCase(GROUPS, list[i].slug)?.slug, list[i - 1]?.slug, `← ${list[i].slug}`);
		}
	}
	// no crossing into the next phase: the last written one of every phase has no next
	for (const g of GROUPS) {
		const last = g.cases.filter(written).at(-1);
		if (last) assert.equal(nextCase(GROUPS, last.slug), undefined, last.slug);
	}
	assert.equal(findCase(GROUPS, 'no-such-case'), undefined);
});

test('a use case reads from its Markdown: front matter, facts, steps, note; a template has no steps', () => {
	const c = parseCase(`---
slug: x
title: X
summary: S
who: writer, lead
where: creator
often: 2
partly: true
---

## Facts

- Size: big: very

## Steps

1. One.
2. Two.

## Note

Mind it.
`);
	assert.deepEqual(c, {
		slug: 'x',
		title: 'X',
		summary: 'S',
		who: ['writer', 'lead'],
		where: ['creator'],
		often: 2,
		status: 'baseline',
		partly: true,
		facts: [{ label: 'Size', text: 'big: very' }],
		steps: [{ text: 'One.' }, { text: 'Two.' }],
		note: 'Mind it.'
	});
	const t = parseCase(`---
slug: y
title: Y
summary: S
who: all
where: deck
often: 1
---

## Steps

<!-- to write -->
`);
	assert.equal(t.steps, undefined);
	assert.equal(written(t), false);
	assert.equal(t.status, 'baseline');
});

test('a task can carry status, checked and the recovery sections', () => {
	const c = parseCase(`---
slug: x
title: X
summary: S
who: sound
where: editor
often: 3
status: current
checked: 2026-12-20
---

## Before you begin

- The deck editor is installed
- Headphones are connected

## Steps

1. One.
2. Two.

## Done when

You hear it.

## If it doesn't work

- Check the volume
- Check the pairing
`);
	assert.equal(c.status, 'current');
	assert.equal(c.checked, '2026-12-20');
	assert.deepEqual(c.before, ['The deck editor is installed', 'Headphones are connected']);
	assert.equal(c.doneWhen, 'You hear it.');
	assert.deepEqual(c.recovery, ['Check the volume', 'Check the pairing']);
});

test('no task slug is a reserved word', () => {
	for (const c of allCases(GROUPS)) assert.ok(!RESERVED.includes(c.slug), `reserved: ${c.slug}`);
});

test('start pages: every listed slug resolves to a written task', () => {
	for (const start of Object.values(STARTS)) {
		for (const slug of [...start.first, ...start.next]) {
			const found = findCase(GROUPS, slug);
			assert.ok(found, `${start.role}: unknown slug ${slug}`);
			assert.ok(written(found.item), `${start.role}: ${slug} is not written yet`);
		}
	}
	const s = parseStart(`---
role: sound
title: T
summary: S
---

## First 15 minutes

1. open-rig

## Next

- wire-rig
`);
	assert.deepEqual(s.first, ['open-rig']);
	assert.deepEqual(s.next, ['wire-rig']);
});

test('the glossary terms anchor as #<lowercased-hyphenated>', () => {
	const terms = parseGlossary(`## Rig
a rig\n## Deck editor\nthe editor\n## Show
live\n`);
	assert.deepEqual(terms.map((t) => t.anchor), ['rig', 'deck-editor', 'show']);
	for (const t of GLOSSARY) {
		assert.ok(t.term && t.text, t.term);
		assert.equal(t.anchor, t.term.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, ''));
	}
});

test('the phases and their order come from the folders: 10 phases, 57 use cases, 34 written', () => {
	assert.equal(GROUPS.length, 10);
	assert.equal(GROUPS[0].key, 'start');
	assert.equal(GROUPS[0].cases[0].slug, 'sign-in');
	assert.equal(allCases(GROUPS).length, 57);
	assert.equal(allCases(GROUPS).filter(written).length, 34);
});
