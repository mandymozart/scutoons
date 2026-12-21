import { copyFileSync, cpSync, existsSync, mkdirSync, readFileSync, readdirSync, statSync, writeFileSync } from 'node:fs';
import { dirname, join, normalize, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

export const KINDS = ['visual design', 'concept', 'architecture', 'prototype', 'research', 'reference'];
export const DECISIONS = ['unreviewed', 'candidate', 'chosen', 'parked', 'rejected', 'superseded'];
export const BUILT = ['not established', 'not built', 'prototype', 'partial', 'integrated', 'removed'];
const REQUIRED = ['id', 'title', 'kind', 'area', 'decision', 'built', 'as_of'];
const KNOWN = [...REQUIRED, 'rank', 'work', 'next', 'preview'];
const IMAGE = /\.(png|jpe?g|webp)$/i;
export const PUBLISHED = ['agents/research/', 'atlas/previews/', 'deck/kit/assets/', 'deck/outlet/assets/', 'shared/tokens/'];

export type Rec = {
	path: string;
	id: string;
	title: string;
	kind: string;
	area: string;
	decision: string;
	built: string;
	asOf: string;
	rank: number | null;
	work: string;
	next: string;
	preview: string;
	schemas: Schema[];
	summary: string;
	notes: string[];
};

export type Schema = { from: string; text: string };
const DRAWN = /[│┌└┐┘├┤┬┴┼─═║╔╗╚╝▼▲►◄→↓↑←]|-->|<--|->|<-|\+-{2,}/;
const SCHEMAS = 6;

export type Site = { base: string; tokens: string; published: string[] };
export const LOCAL: Site = { base: '', tokens: '../shared/tokens/editor.css', published: [] };

export type Parsed = { fields: Record<string, string>; body: string };

function unquote(value: string): string {
	const first = value[0];
	if (value.length >= 2 && (first === '"' || first === "'") && value.endsWith(first)) return value.slice(1, -1);
	return value;
}

export function parse(text: string): Parsed | null {
	const lines = text.replaceAll('\r\n', '\n').split('\n');
	if (lines[0] !== '---') return null;
	const end = lines.indexOf('---', 1);
	if (end < 0) return null;
	const fields: Record<string, string> = {};
	for (const line of lines.slice(1, end)) {
		const colon = line.indexOf(':');
		if (colon < 1) return null;
		fields[line.slice(0, colon).trim()] = unquote(line.slice(colon + 1).trim());
	}
	return { fields, body: lines.slice(end + 1).join('\n') };
}

export function links(body: string): string[] {
	return [...body.matchAll(/\]\(([^)\s]+)\)/g)].map((m) => m[1]);
}

export function schemas(text: string): string[] {
	const found: string[] = [];
	let block: string[] | null = null;
	let plain = false;
	for (const line of text.replaceAll('\r\n', '\n').split('\n')) {
		const fence = /^\s*```(.*)$/.exec(line);
		if (!fence) {
			block?.push(line);
			continue;
		}
		if (block === null) {
			block = [];
			plain = fence[1].trim() === '' || fence[1].trim() === 'text';
			continue;
		}
		const drawn = block.filter((row) => DRAWN.test(row)).length;
		if (plain && block.length >= 4 && drawn >= 3) found.push(block.join('\n'));
		block = null;
	}
	return found;
}

export function sources(rec: Rec): string[] {
	const from = dirname(rec.path);
	return [...new Set(links([rec.summary, ...rec.notes].join('\n')))]
		.filter((link) => !/^[a-z]+:/i.test(link))
		.map((link) => normalize(join(from, link.split('#')[0])).replaceAll('\\', '/'))
		.filter((path) => path.endsWith('.md') && !path.startsWith('agents/decisions/') && path !== 'agents/RULES.md');
}

export function record(path: string, text: string): { rec: Rec | null; problems: string[] } {
	const parsed = parse(text);
	if (!parsed) return { rec: null, problems: [`${path}: no front matter`] };
	const f = parsed.fields;
	const problems: string[] = [];
	const say = (what: string) => problems.push(`${path}: ${what}`);
	for (const key of REQUIRED) if (!f[key]) say(`${key} is missing`);
	for (const key of Object.keys(f)) if (!KNOWN.includes(key)) say(`unknown field ${key}`);
	if (f.kind && !KINDS.includes(f.kind)) say(`kind "${f.kind}" is not one of: ${KINDS.join(', ')}`);
	if (f.decision && !DECISIONS.includes(f.decision)) say(`decision "${f.decision}" is not one of: ${DECISIONS.join(', ')}`);
	if (f.built && !BUILT.includes(f.built)) say(`built "${f.built}" is not one of: ${BUILT.join(', ')}`);
	if (f.as_of && !/^\d{4}-\d{2}-\d{2}$/.test(f.as_of)) say(`as_of "${f.as_of}" is not a date like 2026-12-20`);
	if (f.rank && !/^[1-9]\d*$/.test(f.rank)) say(`rank "${f.rank}" is not a whole number from 1`);
	if (f.preview && !IMAGE.test(f.preview)) say(`preview "${f.preview}" is not a picture (png, jpg, webp)`);
	const parts = path.split('/');
	const file = parts.at(-1) ?? '';
	const folder = parts.at(-2) ?? '';
	if (f.id && file !== `${f.id}.md`) say(`the file name is not the id "${f.id}"`);
	if (f.id && f.area && f.id.split('.')[0] !== f.area) say(`the id does not start with the area "${f.area}"`);
	if (f.area && folder !== f.area) say(`the folder is not the area "${f.area}"`);
	const body = parsed.body.split('\n');
	const notes = body.filter((line) => line.startsWith('- ')).map((line) => line.slice(2));
	const summary = body.filter((line) => line.trim() && !line.startsWith('#') && !line.startsWith('- ')).join(' ');
	const rec: Rec = {
		path,
		id: f.id ?? '',
		title: f.title ?? '',
		kind: f.kind ?? '',
		area: f.area ?? '',
		decision: f.decision ?? '',
		built: f.built ?? '',
		asOf: f.as_of ?? '',
		rank: f.rank && /^[1-9]\d*$/.test(f.rank) ? Number(f.rank) : null,
		work: f.work ?? '',
		next: f.next ?? '',
		preview: f.preview ?? '',
		schemas: [],
		summary,
		notes,
	};
	return { rec, problems };
}

export function across(recs: Rec[], bodies: Map<string, string>, exists: (path: string) => boolean): string[] {
	const problems: string[] = [];
	const seen = new Map<string, string>();
	for (const rec of recs) {
		const other = seen.get(rec.id);
		if (other) problems.push(`${rec.path}: the id "${rec.id}" is also in ${other}`);
		else seen.set(rec.id, rec.path);
	}
	for (const rec of recs) {
		if (rec.preview && !exists(rec.preview)) problems.push(`${rec.path}: the preview ${rec.preview} leads nowhere`);
		if (rec.next && !seen.has(rec.next)) problems.push(`${rec.path}: next "${rec.next}" is not a record`);
		for (const link of links(bodies.get(rec.path) ?? '')) {
			if (/^[a-z]+:/i.test(link) || link.startsWith('#')) continue;
			const target = normalize(join(dirname(rec.path), link.split('#')[0])).replaceAll('\\', '/');
			if (!exists(target)) problems.push(`${rec.path}: the link ${link} leads nowhere`);
		}
	}
	return problems;
}

export function ordered(recs: Rec[]): Rec[] {
	return [...recs].sort((a, b) => {
		if (a.rank !== null && b.rank !== null && a.rank !== b.rank) return a.rank - b.rank;
		if ((a.rank === null) !== (b.rank === null)) return a.rank === null ? 1 : -1;
		return a.id < b.id ? -1 : a.id > b.id ? 1 : 0;
	});
}

export function escape(text: string): string {
	return text.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;').replaceAll('"', '&quot;');
}

export function place(path: string, site: Site): string {
	if (!site.base) return path.startsWith('atlas/') ? path.slice(6) : `../${path}`;
	const file = path.split('#')[0];
	const served = /\.[a-z0-9]+$/i.test(file) && !file.endsWith('.md') && site.published.some((root) => file.startsWith(root));
	return served ? path : site.base + path;
}

export function href(link: string, from: string, site: Site): string {
	if (/^[a-z]+:/i.test(link)) return link;
	return place(normalize(join('atlas', from, link)).replaceAll('\\', '/'), site);
}

export function inline(text: string, from: string, site: Site = LOCAL): string {
	let out = '';
	let rest = text;
	for (;;) {
		const m = /\[([^\]]+)\]\(([^)\s]+)\)/.exec(rest);
		if (!m) break;
		out += `${code(rest.slice(0, m.index))}<a href="${escape(href(m[2], from, site))}">${code(m[1])}</a>`;
		rest = rest.slice(m.index + m[0].length);
	}
	return out + code(rest);
}

function code(text: string): string {
	return escape(text).replace(/`([^`]+)`/g, '<code>$1</code>');
}

function slug(value: string): string {
	return value.replaceAll(' ', '-');
}

function tally(recs: Rec[], order: string[], pick: (rec: Rec) => string): string {
	return order
		.map((name) => [name, recs.filter((rec) => pick(rec) === name).length] as const)
		.filter(([, n]) => n > 0)
		.map(([name, n]) => `<span class="state ${slug(name)}">${escape(name)} <b>${n}</b></span>`)
		.join('');
}

function options(label: string, values: string[]): string {
	const list = values.map((v) => `<option value="${escape(v)}">${escape(v)}</option>`).join('');
	return `<label>${label}<select data-filter="${label.toLowerCase()}"><option value="">all</option>${list}</select></label>`;
}

function fit(text: string): string {
	const rows = text.split('\n');
	const cols = Math.max(...rows.map((row) => [...row].length), 1);
	return `--cols:${cols};--rows:${rows.length}`;
}

function side(recs: Rec[], areas: string[]): string {
	const one = (area: string, label: string, n: number) => `<button type="button" data-area="${escape(area)}"${area ? '' : ' class="on"'}>${escape(label)} <b>${n}</b></button>`;
	return `<nav class="side">${one('', 'All', recs.length)}${areas.map((area) => one(area, area, recs.filter((rec) => rec.area === area).length)).join('')}</nav>`;
}

function row(rec: Rec, ids: Set<string>, site: Site): string {
	const from = dirname(rec.path).split('/').slice(1).join('/');
	const next = rec.next && ids.has(rec.next) ? `<li>Next: <a href="#${escape(rec.next)}">${escape(rec.next)}</a></li>` : '';
	const work = rec.work ? `<li>Work: ${escape(rec.work)}</li>` : '';
	const notes = rec.notes.map((note) => `<li>${inline(note, from, site)}</li>`).join('');
	const summary = rec.summary ? `<p>${inline(rec.summary, from, site)}</p>` : '';
	const file = rec.path.split('/').slice(1).join('/');
	const linked = [...new Set(links([rec.summary, ...rec.notes].join('\n')))].filter((link) => !/^[a-z]+:/i.test(link));
	const designs = linked.filter((link) => /\.html?$/i.test(link.split('#')[0]));
	const pictures = linked.filter((link) => IMAGE.test(link));
	const preview = rec.preview ? place(rec.preview, site) : '';
	const first = designs[0] ? href(designs[0], from, site) : preview;
	const drawn = rec.schemas[0];
	const shot = preview
		? `<a class="shot" href="${escape(first)}"><img loading="lazy" alt="" src="${escape(preview)}"></a>`
		: drawn
			? `<div class="shot drawn" style="${fit(drawn.text)}"><pre>${escape(drawn.text)}</pre></div>`
			: `<div class="shot none">${escape(rec.kind)}</div>`;
	const figures = rec.schemas
		.map((schema) => `<figure><pre>${escape(schema.text)}</pre><figcaption>${escape(schema.from)}</figcaption></figure>`)
		.join('');
	const open = designs
		.map((link) => `<a class="open" href="${escape(href(link, from, site))}">Open ${escape(link.split('/').at(-1) ?? link)}</a>`)
		.join('');
	const strip = pictures
		.map((link) => `<a href="${escape(href(link, from, site))}"><img loading="lazy" alt="${escape(link.split('/').at(-1) ?? '')}" src="${escape(href(link, from, site))}"></a>`)
		.join('');
	const rank = rec.rank === null ? '' : `<span class="rank">rank ${rec.rank}</span>`;
	return [
		`<article id="${escape(rec.id)}" data-area="${escape(rec.area)}" data-kind="${escape(rec.kind)}" data-decision="${escape(rec.decision)}" data-built="${escape(rec.built)}" data-date="${escape(rec.asOf)}" data-rank="${rec.rank ?? ''}" data-picture="${preview || drawn ? 'yes' : ''}" data-design="${designs.length ? 'yes' : ''}">`,
		shot,
		`<h2>${escape(rec.title)}</h2>`,
		`<p class="id">${escape(rec.id)} · ${escape(rec.asOf)}${rank}</p>`,
		`<p class="chips"><span class="kind">${escape(rec.kind)}</span><span class="state ${slug(rec.decision)}">${escape(rec.decision)}</span><span class="state ${slug(rec.built)}">${escape(rec.built)}</span></p>`,
		open ? `<p class="opens">${open}</p>` : '',
		`<details><summary>Details</summary>${summary}<ul>${notes}${work}${next}</ul>${figures}${strip ? `<div class="strip">${strip}</div>` : ''}<p><a href="${escape(href(file, '', site))}">${escape(rec.id)}.md</a></p></details>`,
		'</article>',
	].join('');
}

const STYLE = `
html{font-size:var(--editor-base,14px)}
body{margin:0;padding:var(--editor-gap,1rem);display:grid;grid-template-columns:11rem minmax(0,1fr);gap:calc(var(--editor-gap,1rem)*1.5);align-items:start;background:var(--editor-stage,#000);color:var(--editor-text,#f3f3f0);font-family:var(--editor-sans,system-ui,sans-serif);font-size:var(--editor-font,1rem);line-height:1.45}
h1{font-size:var(--editor-title,1.15rem);margin:0 0 .3rem}
a{color:inherit}
p{margin:.4rem 0;max-width:46rem}
.lead,.id,label,.kind,.none{color:var(--editor-muted,#a7af9b)}
.tally{display:flex;flex-wrap:wrap;gap:.4rem;margin:.6rem 0}
.bar{display:flex;flex-wrap:wrap;gap:var(--editor-gap,1rem);align-items:end;margin:1rem 0;position:sticky;top:0;padding:var(--editor-pad,.57rem) 0;background:var(--editor-stage,#000)}
label{display:grid;gap:.2rem;font-size:var(--editor-label,.72rem);letter-spacing:var(--editor-label-spacing,.15em);text-transform:uppercase}
select,input{font:inherit;font-size:var(--editor-small,.86rem);letter-spacing:0;text-transform:none;color:var(--editor-text,#f3f3f0);background:var(--editor-control,#f3f3f00f);border:0;border-radius:var(--editor-radius,.36rem);height:var(--editor-row,2.15rem);padding:0 var(--editor-pad,.57rem)}
select option{color:#171916;background:#fff}
input{min-width:14rem}
.cards{display:grid;grid-template-columns:repeat(auto-fill,minmax(21rem,1fr));gap:var(--editor-gap,1rem)}
article{display:flex;flex-direction:column;gap:.35rem;min-width:0;padding:var(--editor-pad,.57rem);border:var(--editor-edge,1px) solid var(--editor-line,#3a4034);border-radius:var(--editor-radius,.36rem)}
article:has(details[open]){grid-column:1/-1}
article:has(details[open]) .shot{width:24rem;max-width:100%}
.side{position:sticky;top:var(--editor-gap,1rem);display:grid;gap:.15rem}
.side button{display:flex;justify-content:space-between;gap:.5rem;font:inherit;text-align:left;text-transform:capitalize;color:var(--editor-muted,#a7af9b);background:none;border:0;border-radius:var(--editor-radius,.36rem);height:var(--editor-row,2.15rem);padding:0 var(--editor-pad,.57rem);cursor:pointer}
.side button:hover{background:var(--editor-hover,#f3f3f01a)}
.side button.on{color:var(--editor-text,#f3f3f0);background:var(--editor-selected,#f3f3f029)}
.side b{font-weight:400}
pre{margin:0;font-family:ui-monospace,Consolas,monospace;line-height:1.25}
.drawn{container-type:inline-size;display:grid;place-items:center}
.drawn pre{font-size:min(calc(100cqw / (var(--cols) * .62)),calc(62.5cqw / (var(--rows) * 1.25)));color:var(--editor-muted,#a7af9b)}
figure{margin:.6rem 0;padding:var(--editor-pad,.57rem);overflow-x:auto;border-radius:var(--editor-radius,.36rem);background:var(--editor-control,#f3f3f00f)}
figure pre{font-size:var(--editor-small,.86rem)}
figcaption{margin-top:.4rem;font-size:var(--editor-label,.72rem);color:var(--editor-muted,#a7af9b)}
@media (max-width:52rem){body{grid-template-columns:minmax(0,1fr)}.side{position:static;display:flex;flex-wrap:wrap}}
article:target{background:var(--editor-selected,#f3f3f029)}
article p{margin:0}
h2{font-size:var(--editor-font,1rem);font-weight:400;margin:.2rem 0 0}
.shot{display:block;aspect-ratio:16/10;overflow:hidden;border-radius:var(--editor-radius,.36rem);background:var(--editor-control,#f3f3f00f)}
.shot img{display:block;width:100%;height:100%;object-fit:cover;object-position:top left}
.none{display:grid;place-items:center;aspect-ratio:auto;height:2.6rem;font-size:var(--editor-label,.72rem);letter-spacing:var(--editor-label-spacing,.15em);text-transform:uppercase}
.chips,.opens{display:flex;flex-wrap:wrap;gap:.4rem;align-items:center}
.kind{font-size:var(--editor-small,.86rem)}
.open{display:inline-flex;align-items:center;height:var(--editor-tree-row,1.8rem);padding:0 var(--editor-pad,.57rem);border-radius:var(--editor-radius,.36rem);background:var(--editor-pressed,#f3f3f0);color:var(--editor-pressed-text,#171916);font-size:var(--editor-small,.86rem);text-decoration:none}
.strip{display:grid;grid-template-columns:repeat(auto-fill,minmax(8rem,1fr));gap:.4rem;margin:.4rem 0}
.strip img{display:block;width:100%;aspect-ratio:16/10;object-fit:cover;object-position:top left;border-radius:var(--editor-radius,.36rem)}
.pager{display:flex;justify-content:center;align-items:center;gap:var(--editor-gap,1rem);margin:calc(var(--editor-gap,1rem)*1.5) 0}
.pager button{font:inherit;color:var(--editor-text,#f3f3f0);background:var(--editor-control,#f3f3f00f);border:0;border-radius:var(--editor-radius,.36rem);height:var(--editor-row,2.15rem);padding:0 var(--editor-gap,1rem);cursor:pointer}
.pager button:disabled{opacity:.4;cursor:default}
label.tick{display:flex;align-items:center;gap:.4rem;height:var(--editor-row,2.15rem)}
label.tick input{min-width:0;height:auto}
summary{cursor:pointer}
details ul{margin:.4rem 0;padding-left:1.1rem;max-width:46rem}
.id{font-size:var(--editor-small,.86rem);overflow-wrap:anywhere}
.rank::before{content:' · '}
code{font-size:.92em}
.state{display:inline-block;white-space:nowrap;font-size:var(--editor-small,.86rem);padding:.1rem .5rem;border-radius:var(--editor-radius,.36rem);background:var(--editor-control,#f3f3f00f)}
.state::before{content:'';display:inline-block;width:.5rem;height:.5rem;border-radius:50%;margin-right:.4rem;background:var(--editor-muted,#a7af9b)}
.chosen::before,.integrated::before{background:var(--editor-go,#4cc35a)}
.candidate::before,.partial::before,.prototype::before{background:var(--editor-warn,#f0a030)}
.rejected::before,.removed::before{background:var(--editor-stop,#e5483b)}
.unreviewed::before,.not-established::before{background:none;box-shadow:inset 0 0 0 1px var(--editor-muted,#a7af9b)}
[hidden]{display:none}
`;

const SCRIPT = `
if (matchMedia('(prefers-color-scheme: light)').matches) document.documentElement.dataset.theme = 'day';
const rows = [...document.querySelectorAll('.cards article')];
const ticks = [...document.querySelectorAll('[data-tick]')];
const sides = [...document.querySelectorAll('.side button')];
let area = '';
const filters = [...document.querySelectorAll('[data-filter]')];
const search = document.querySelector('[type=search]');
const order = document.querySelector('[data-order]');
const shown = document.querySelector('[data-shown]');
const size = document.querySelector('[data-size]');
const pager = document.querySelector('.pager');
const where = document.querySelector('[data-where]');
let at = 0;
function apply(keep) {
	const words = search.value.toLowerCase().split(' ').filter(Boolean);
	const found = [...document.querySelectorAll('.cards article')].filter((row) => {
		const text = row.textContent.toLowerCase();
		return (!area || row.dataset.area === area) && filters.every((f) => !f.value || row.dataset[f.dataset.filter] === f.value) && words.every((w) => text.includes(w)) && ticks.every((t) => !t.checked || row.dataset[t.dataset.tick] === 'yes');
	});
	const per = Number(size.value) || found.length || 1;
	const pages = Math.max(1, Math.ceil(found.length / per));
	at = keep === true ? Math.min(at, pages - 1) : 0;
	const from = at * per;
	const on = new Set(found.slice(from, from + per));
	for (const row of rows) row.hidden = !on.has(row);
	shown.textContent = found.length + ' of ' + rows.length;
	where.textContent = found.length ? (from + 1) + '–' + Math.min(from + per, found.length) + ' · page ' + (at + 1) + ' of ' + pages : 'nothing found';
	pager.querySelector('[data-step="-1"]').disabled = at === 0;
	pager.querySelector('[data-step="1"]').disabled = at >= pages - 1;
}
function sort() {
	const by = order.value;
	const key = (row) => (by === 'date' ? row.dataset.date : row.id);
	const sorted = [...rows].sort((a, b) => {
		if (by === 'date') return key(a) < key(b) ? 1 : key(a) > key(b) ? -1 : 0;
		if (by === 'rank') {
			const x = Number(a.dataset.rank) || Infinity;
			const y = Number(b.dataset.rank) || Infinity;
			if (x !== y) return x - y;
		}
		return a.id < b.id ? -1 : 1;
	});
	document.querySelector('.cards').append(...sorted);
	apply();
}
for (const f of [...filters, ...ticks]) f.addEventListener('change', apply);
search.addEventListener('input', apply);
for (const b of sides) b.addEventListener('click', () => {
	area = b.dataset.area;
	for (const o of sides) o.classList.toggle('on', o === b);
	apply();
});
order.addEventListener('change', sort);
size.addEventListener('change', apply);
for (const b of pager.querySelectorAll('[data-step]')) b.addEventListener('click', () => {
	at += Number(b.dataset.step);
	apply(true);
	scrollTo(0, 0);
});
apply();
`;

export function page(recs: Rec[], site: Site = LOCAL): string {
	const list = ordered(recs);
	const ids = new Set(list.map((rec) => rec.id));
	const areas = [...new Set(list.map((rec) => rec.area))].sort();
	return [
		'<!doctype html>',
		'<html lang="en" data-theme="night">',
		'<head>',
		'<meta charset="utf-8">',
		'<meta name="viewport" content="width=device-width, initial-scale=1">',
		'<title>Atlas</title>',
		`<link rel="stylesheet" href="${escape(site.tokens)}">`,
		`<style>${STYLE}</style>`,
		'</head>',
		'<body>',
		side(list, areas),
		'<main>',
		'<h1>Atlas</h1>',
		`<p class="lead">Designs, concepts, architectures and prototypes, and what became of each. ${list.length} records. Written by scripts/atlas.ts from the records beside this file: change a record, not this page. <a href="${escape(href('README.md', '', site))}">How it works</a></p>`,
		`<div class="tally">${tally(list, DECISIONS, (rec) => rec.decision)}</div>`,
		`<div class="tally">${tally(list, BUILT, (rec) => rec.built)}</div>`,
		'<div class="bar">',
		options('Kind', KINDS),
		options('Decision', DECISIONS),
		options('Built', BUILT),
		'<label>Order<select data-order><option value="rank">rank, then id</option><option value="date">newest evidence</option><option value="id">id</option></select></label>',
		'<label>Search<input type="search"></label>',
		'<label class="tick"><input type="checkbox" data-tick="picture">With a picture</label>',
		'<label class="tick"><input type="checkbox" data-tick="design">Opens as a page</label>',
		'<label>Per page<select data-size><option>12</option><option selected>24</option><option>48</option><option>96</option><option value="0">all</option></select></label>',
		'<span class="lead" data-shown></span>',
		'</div>',
		'<div class="cards">',
		...list.map((rec) => row(rec, ids, site)),
		'</div>',
		'<div class="pager"><button type="button" data-step="-1">Back</button><span class="lead" data-where></span><button type="button" data-step="1">Next</button></div>',
		'</main>',
		`<script>${SCRIPT}</script>`,
		'</body>',
		'</html>',
		'',
	].join('\n');
}

export function read(root: string): { recs: Rec[]; problems: string[] } {
	const recs: Rec[] = [];
	const problems: string[] = [];
	const bodies = new Map<string, string>();
	const atlas = join(root, 'atlas');
	for (const area of readdirSync(atlas).sort()) {
		if (!statSync(join(atlas, area)).isDirectory()) continue;
		for (const file of readdirSync(join(atlas, area)).sort()) {
			if (!file.endsWith('.md')) continue;
			const path = `atlas/${area}/${file}`;
			const text = readFileSync(join(root, path), 'utf8');
			const got = record(path, text);
			problems.push(...got.problems);
			if (got.rec) {
				for (const from of sources(got.rec)) {
					if (!existsSync(join(root, from)) || !statSync(join(root, from)).isFile()) continue;
					for (const drawn of schemas(readFileSync(join(root, from), 'utf8'))) {
						if (got.rec.schemas.length < SCHEMAS) got.rec.schemas.push({ from, text: drawn });
					}
				}
				recs.push(got.rec);
				bodies.set(path, parse(text)?.body ?? '');
			}
		}
	}
	problems.push(...across(recs, bodies, (path) => existsSync(join(root, path))));
	return { recs, problems };
}

export function run(root: string, check: boolean): { problems: string[]; count: number } {
	const { recs, problems } = read(root);
	const out = join(root, 'atlas', 'index.html');
	const html = page(recs);
	if (!check) {
		if (problems.length === 0) writeFileSync(out, html);
		return { problems, count: recs.length };
	}
	const now = existsSync(out) ? readFileSync(out, 'utf8').replaceAll('\r\n', '\n') : '';
	if (now !== html) problems.push('atlas/index.html is not what the records say: run npm run atlas');
	return { problems, count: recs.length };
}

export function publish(root: string, out: string, base: string): { problems: string[]; count: number } {
	const { recs, problems } = read(root);
	if (problems.length) return { problems, count: recs.length };
	mkdirSync(out, { recursive: true });
	copyFileSync(join(root, 'shared', 'tokens', 'editor.css'), join(out, 'editor.css'));
	for (const folder of PUBLISHED) if (existsSync(join(root, folder))) cpSync(join(root, folder), join(out, folder), { recursive: true });
	writeFileSync(join(out, 'index.html'), page(recs, { base, tokens: 'editor.css', published: PUBLISHED }));
	return { problems, count: recs.length };
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
	const args = process.argv.slice(2);
	const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
	const check = args.includes('--check');
	const site = args.indexOf('--site');
	const out = site < 0 ? '' : args[site + 1];
	const base = site < 0 ? '' : args[site + 2];
	if (site >= 0 && (!out || !base)) {
		console.error('usage: atlas.ts --site <folder> <address of the repository files, ending in />');
		process.exit(2);
	}
	const { problems, count } = site < 0 ? run(root, check) : publish(root, resolve(out), base);
	for (const problem of problems) console.error(problem);
	if (problems.length) process.exit(1);
	const done = site >= 0 ? `the site written to ${out}` : check ? 'the page is current' : 'atlas/index.html written';
	console.log(`atlas: ${count} records, ${done}`);
}
