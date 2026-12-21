import { test } from 'node:test';
import assert from 'node:assert/strict';
import { LOCAL, across, href, inline, links, ordered, page, parse, place, record, schemas, sources, type Rec } from './atlas.ts';

const TEXT = [
	'---',
	'id: creator.nav.d',
	'title: "Creator navigation, draft D"',
	'kind: visual design',
	'area: creator',
	'decision: superseded',
	'built: not established',
	'as_of: 2026-10-20',
	'rank:',
	'work: "#92 (still open)"',
	'next: creator.workspace-host',
	'---',
	'',
	'# Creator navigation, draft D',
	'',
	'One sentence with `code`.',
	'',
	'- Decision: where the words are',
	'- Source: [NAV.md](../../agents/research/NAV.md)',
	'',
].join('\n');

const PATH = 'atlas/creator/creator.nav.d.md';

function rec(over: Partial<Rec>): Rec {
	return { ...(record(PATH, TEXT).rec as Rec), ...over };
}

test('front matter is read as fields, quotes taken off, an empty value kept empty', () => {
	const parsed = parse(TEXT);
	assert.equal(parsed?.fields.title, 'Creator navigation, draft D');
	assert.equal(parsed?.fields.work, '#92 (still open)');
	assert.equal(parsed?.fields.rank, '');
	assert.equal(parse('# no front matter'), null);
	assert.equal(parse('---\nid: a\n'), null);
});

test('a good record has no problems and carries its summary and notes', () => {
	const got = record(PATH, TEXT);
	assert.deepEqual(got.problems, []);
	assert.equal(got.rec?.rank, null);
	assert.equal(got.rec?.summary, 'One sentence with `code`.');
	assert.equal(got.rec?.notes.length, 2);
	assert.equal(got.rec?.next, 'creator.workspace-host');
});

test('a record says what is wrong with it', () => {
	const bad = TEXT.replace('decision: superseded', 'decision: done')
		.replace('built: not established', 'built: shipped')
		.replace('kind: visual design', 'kind: sketch')
		.replace('as_of: 2026-10-20', 'as_of: October')
		.replace('rank:', 'rank: high')
		.replace('title: "Creator navigation, draft D"\n', 'owner: me\n');
	const problems = record(PATH, bad).problems.join('\n');
	for (const part of ['title is missing', 'unknown field owner', 'kind "sketch"', 'decision "done"', 'built "shipped"', 'as_of "October"', 'rank "high"']) {
		assert.match(problems, new RegExp(part));
	}
});

test('the id, the area and the place of the file agree', () => {
	assert.match(record('atlas/creator/other.md', TEXT).problems.join('\n'), /file name is not the id/);
	assert.match(record('atlas/deck/creator.nav.d.md', TEXT).problems.join('\n'), /folder is not the area/);
	assert.match(record(PATH, TEXT.replace('area: creator', 'area: deck')).problems.join('\n'), /id does not start with the area/);
});

test('a rank is a whole number from 1', () => {
	assert.equal(record(PATH, TEXT.replace('rank:', 'rank: 3')).rec?.rank, 3);
	assert.match(record(PATH, TEXT.replace('rank:', 'rank: 0')).problems.join('\n'), /rank "0"/);
});

test('links are found in the body, with and without an anchor', () => {
	assert.deepEqual(links('a [x](../y.md) b [z](https://e.org/a#b) c [q](w.md#s)'), ['../y.md', 'https://e.org/a#b', 'w.md#s']);
});

test('across the records: one id once, next names a record, links lead somewhere', () => {
	const a = rec({});
	const twin = rec({ path: 'atlas/creator/copy.md' });
	const host = rec({ id: 'creator.workspace-host', path: 'atlas/creator/creator.workspace-host.md', next: '' });
	const bodies = new Map([[a.path, 'see [NAV.md](../../agents/research/NAV.md#top) and [web](https://e.org)']]);
	const there = (path: string) => path === 'agents/research/NAV.md';
	assert.deepEqual(across([a, host], bodies, there), []);
	assert.match(across([a, host], bodies, () => false).join('\n'), /the link \.\.\/\.\.\/agents\/research\/NAV\.md#top leads nowhere/);
	assert.match(across([a], bodies, there).join('\n'), /next "creator.workspace-host" is not a record/);
	assert.match(across([a, twin, host], bodies, there).join('\n'), /the id "creator.nav.d" is also in/);
});

test('ranked records come first by rank, the rest by id', () => {
	const list = ordered([rec({ id: 'b', rank: null }), rec({ id: 'a', rank: null }), rec({ id: 'z', rank: 2 }), rec({ id: 'y', rank: 1 })]);
	assert.deepEqual(
		list.map((r) => r.id),
		['y', 'z', 'a', 'b'],
	);
});

test('a note becomes safe html with links that work from the page', () => {
	assert.equal(
		inline('a <b> [NAV.md](../../agents/research/NAV.md) and `x`', 'creator'),
		'a &lt;b&gt; <a href="../agents/research/NAV.md">NAV.md</a> and <code>x</code>',
	);
	assert.equal(inline('[web](https://e.org/a)', 'creator'), '<a href="https://e.org/a">web</a>');
	assert.equal(inline('**bold** *soft* ~~gone~~ `a<b`', 'creator'), '<strong>bold</strong> <em>soft</em> <del>gone</del> <code>a&lt;b</code>');
});

test('the page lists every record with its states and is the same on every run', () => {
	const host = rec({ id: 'creator.workspace-host', title: 'One <host>', decision: 'chosen', built: 'integrated', next: '', rank: 1 });
	const html = page([rec({}), host]);
	assert.equal(html, page([host, rec({})]));
	assert.match(html, /2 records/);
	assert.match(html, /<article id="creator\.nav\.d" data-area="creator" data-kind="visual design" data-decision="superseded" data-built="not established"/);
	assert.match(html, /One &lt;host&gt;/);
	assert.match(html, /<a href="#creator\.workspace-host">/);
	assert.match(html, /<a href="creator\/creator\.nav\.d\.md">/);
	assert.ok(html.indexOf('id="creator.workspace-host"') < html.indexOf('id="creator.nav.d"'));
	assert.doesNotMatch(html, /\d{4}-\d{2}-\d{2}T/);
});

test('on the public site every repository link goes to the repository, the tokens sit beside the page', () => {
	const site = { base: 'https://example.org/repo/blob/main/', tokens: 'editor.css', published: ['agents/research/', 'atlas/previews/'] };
	assert.equal(href('../../agents/research/NAV.md', 'creator', site), 'https://example.org/repo/blob/main/agents/research/NAV.md');
	assert.equal(href('creator/creator.nav.d.md', '', site), 'https://example.org/repo/blob/main/atlas/creator/creator.nav.d.md');
	assert.equal(href('https://e.org/a', 'creator', site), 'https://e.org/a');
	const html = page([rec({ next: '' })], site);
	assert.match(html, /<link rel="stylesheet" href="editor\.css">/);
	assert.match(html, /href="https:\/\/example\.org\/repo\/blob\/main\/atlas\/README\.md"/);
	assert.match(html, /href="https:\/\/example\.org\/repo\/blob\/main\/agents\/research\/NAV\.md"/);
	assert.doesNotMatch(html, /href="\.\.\//);
});

test('a preview is a picture that exists; the card shows it and opens the first design', () => {
	assert.match(record(PATH, TEXT.replace('rank:', 'rank:\npreview: agents/research/nav/d.txt')).problems.join('\n'), /preview "agents\/research\/nav\/d\.txt" is not a picture/);
	const text = TEXT.replace('rank:', 'rank:\npreview: agents/research/nav/d.png').replace('- Source:', '- Material: [d.html](../../agents/research/nav/d.html), [a.png](../../agents/research/nav/a.png)\n- Source:');
	const got = record(PATH, text);
	assert.deepEqual(got.problems, []);
	const one = { ...(got.rec as Rec), next: '' };
	assert.match(across([one], new Map(), () => false).join('\n'), /the preview agents\/research\/nav\/d\.png leads nowhere/);
	const html = page([one]);
	assert.match(html, /<a class="shot" href="\.\.\/agents\/research\/nav\/d\.html"><img loading="lazy" alt="" src="\.\.\/agents\/research\/nav\/d\.png"><\/a>/);
	assert.match(html, /<a class="open" href="\.\.\/agents\/research\/nav\/d\.html">Open d\.html<\/a>/);
	assert.match(html, /data-picture="yes" data-design="yes"/);
	assert.match(html, /<div class="strip"><a href="\.\.\/agents\/research\/nav\/a\.png">/);
	assert.match(page([rec({ next: '' })]), /<div class="shot none">visual design<\/div>/);
});

test('on the public site drafts and pictures are served by the site, documents stay in the repository', () => {
	const site = { base: 'https://example.org/repo/blob/main/', tokens: 'editor.css', published: ['agents/research/', 'atlas/previews/'] };
	assert.equal(href('../../agents/research/nav/d.html#top', 'creator', site), 'agents/research/nav/d.html#top');
	assert.equal(place('atlas/previews/creator.nav.d.jpg', site), 'atlas/previews/creator.nav.d.jpg');
	assert.equal(place('agents/research/nav/', site), 'https://example.org/repo/blob/main/agents/research/nav/');
	assert.equal(place('deck/lab/README.md', site), 'https://example.org/repo/blob/main/deck/lab/README.md');
	assert.equal(place('atlas/previews/creator.nav.d.jpg', LOCAL), 'previews/creator.nav.d.jpg');
});

test('a schema is a plain fenced block that is drawn with lines or arrows', () => {
	const drawn = ['┌────┐', '│ a  │ --> b', '└────┘', 'core'].join('\n');
	const text = ['intro', '```', drawn, '```', '```ts', 'const a = () => 1;', 'a -> b', 'c -> d', 'e -> f', '```', '```', 'npm run atlas', 'npm run check', 'one', 'two', '```'].join('\n');
	assert.deepEqual(schemas(text), [drawn]);
	assert.deepEqual(sources(rec({})), ['agents/research/NAV.md']);
	assert.deepEqual(sources(rec({ notes: ['[d](../../agents/decisions/creator.md)', '[x](../../agents/research/x.html)'] })), []);
});

test('the card draws the first schema when there is no picture, the details show every one, the areas stand at the side', () => {
	const drawn = 'a <b>\n│\n└─ c\n   └─ d';
	const html = page([rec({ next: '', schemas: [{ from: 'agents/research/NAV.md', text: drawn }] })]);
	assert.match(html, /<div class="shot drawn" style="--cols:7;--rows:4"><pre>a &lt;b&gt;/);
	assert.match(html, /<figure><pre>a &lt;b&gt;[^<]*<\/pre><figcaption>agents\/research\/NAV\.md<\/figcaption><\/figure>/);
	assert.match(html, /<select data-size><option>12<\/option><option selected>24<\/option>/);
	assert.match(html, /<div class="pager"><button type="button" data-step="-1">Back<\/button>/);
	assert.match(html, /data-picture="yes"/);
	assert.match(html, /<nav class="side"><button type="button" data-area="" class="on">All <b>1<\/b><\/button><button type="button" data-area="creator">creator <b>1<\/b><\/button><\/nav>/);
});
