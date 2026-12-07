// vectors frozen — generated from TS pre-flag-day
// Historical generator: expected problems came from the complete TS validator, including expression analysis.
import { readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
// the TS twins these names came from are deleted (#1169 flag day); they resolve to the core-backed adapters of
// @scutoons/content now – `expected` / `context` are the live helpers the vector tests and the MCP tests share;
// regenerating the vectors from the core under test stays forbidden (the vectors are frozen).
import { validateNeutral, validateFile, validateLocales, sceneCastSuggestions, type ValidateContext } from '../shared/content/src/index.ts';
import type { NeutralLanguages } from '../shared/content/src/neutral.ts';
import { storyOf } from '../shared/content/test/story-of.ts';

export function context(ctx: any): ValidateContext {
	// the core boundary takes the vectors' plain data as is (facts' lists, data targets) – no callback adapters left
	return { ...ctx };
}
export function expected(kind: string, doc: any, languages: NeutralLanguages, ctx: any) {
	// the core-backed validateNeutral already answers `{ problems }` (the frozen vector's shape)
	return validateNeutral(kind, doc, languages, context(ctx));
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
	const L = { source: 'de', languages: ['de', 'en'] };
	const cases: any[] = [];
	const add = (name: string, kind: string, doc: any, ctx: any = { file: 'c' }, languages = L) => cases.push({ name, kind, doc, languages, ctx, expect: expected(kind, doc, languages, ctx) });
	const dir = new URL('../shared/content/test/fixtures/neutral/', import.meta.url);
	for (const name of readdirSync(dir)) {
		const f = JSON.parse(readFileSync(new URL(name, dir), 'utf8'));
		add(`fixture ${name}`, f.kind === 'toon' ? 'index' : f.kind, f.doc, { file: name }, f.languages);
	}
	const chapter = () => ({ title: { de: 'Eins', en: 'One' }, author: 'M', number: 1, release: { de: '2025-10-04', en: '2025-10-04' }, description: { de: 'Beschreibung', en: 'Description' }, thumbnail: 't.webp', scenes: storyOf([{ id: 'g', renderer: { type: 'vertical' }, slices: [{ image: 'a.webp', width: 390, height: 625, dialog: [{ id: 'd1', rect: { x: 10, y: 10, width: 50 }, text: { de: 'Hallo', en: 'Hello' } }] }], events: [{ id: 'e1', type: 'showMessage', params: { text: { de: 'Na, du?', en: 'Well?' } } }, { id: 'e2', type: 'addChoice', params: { label: { de: 'Klar', en: 'Yes' } } }, { id: 'e3', type: 'showChoices' }] }]) });
	add('complete', 'chapter', chapter(), { file: 'chapter:x:1', seasonStatus: 'published' });
	for (const status of [undefined, null, 'draft', 'published']) add(`seasonStatus ${String(status)}`, 'chapter', chapter(), { file: 'chapter:x:1', ...(status === undefined ? {} : { seasonStatus: status }) });
	let d: any = chapter(); let g = d.scenes[0].representations[0];
	d.title.en = ''; g.slices[0].dialog[0].text.en = 'Hello there, this is far too long'; g.events[0].params.text = { de: 'Na, du?' }; g.events[1].params.label = { de: 'Ja', en: 'Ja' }; delete g.slices[0].image;
	add('missing untranslated long', 'chapter', d, { file: 'chapter:x:1', seasonStatus: 'published' });
	d = chapter(); d.title = 'Eins'; d.release.en = 'soon'; d.description.de = ''; add('locale shapes and fallback', 'chapter', d, { file: 'c', seasonStatus: null });
	d = chapter(); g = d.scenes[0].representations[0]; g.events[0].params.text = {}; g.events[1].params.label = { en: 'Only English' }; g.slices[0].dialog[0].text = { de: false, en: ['x', 3] }; add('empty source invalid texts', 'chapter', d);
	d = chapter(); g = d.scenes[0].representations[0]; g.slices[0].dialog[0].text = { de: ['Noch {map.total - map.unlocked} Orte', '{map.totl}'], en: ['{coins == 1: coin|coins}', 'ok'] }; g.events[0].params.text = { de: 'Es ist {time:clock} Uhr', en: 'It is {clock(time)}' }; g.events[1].params.label = { de: 'Ja {coins', en: 'Yes {coinz}' }; g.events[0].if = { expr: 'coins > 0' }; add('expression seam including lines and conditions', 'chapter', d, { file: 'chapter:x:1', seasonStatus: 'published', facts: { variables: ['coins', 'time'], labels: [] } });
	d = chapter(); g = d.scenes[0].representations[0];
	g.events[0].if = { expr: 'clok("x") + coinz > map.totl' }; delete g.events[0].params.text;
	g.events[1].if = { expr: 'clock(true)' }; g.events[1].params.label = { en: '{inventory.cucumbr}' };
	g.slices[0].events = [{ id: 'bad', type: 'showMessage', if: { expr: '(' }, params: { text: { de: '{coin} {!x}', en: '{x||y}' } } }];
	g.slices[0].dialog[0].text = { en: ['😀 {map.totl}', '{time:clock}'], de: ['{clock("x")}', '{coinz}'] };
	add('analyser ordering shapes source fallback and suggestions', 'chapter', d, { file: 'c', facts: { toon: 'x', variables: ['coins', 'time'], labels: [] }, items: ['coin', 'cucumber'] });
	d = chapter(); g = d.scenes[0].representations[0]; g.events[0].type = 'unknown'; g.events[0].if = { expr: 'clok(1)' };
	add('unknown event does not analyse condition', 'chapter', d);
	d = chapter(); g = d.scenes[0].representations[0]; g.slices[0].dialog[0].text = { de: 'é😀', en: '😀😀' }; add('UTF16 ratio', 'chapter', d);
	d = chapter(); g = d.scenes[0].representations[0]; g.events.push({ id: 'e4', type: 'jumpTo', params: { target: { type: 'chapter', value: 2, label: 'missing' } } });
	add('data-ified targets known missing label', 'chapter', d, { file: 'chapter:x:1', targets: { toon: 'x', toons: ['x'], chapters: { x: [1, 2] }, labels: { 'x/2': ['known'] } } });
	add('data-ified targets unknown maps', 'chapter', d, { file: 'chapter:x:1', targets: { toon: 'x' } });
	const season = { title: { de: 'S', en: 'S1' }, description: { de: 'P', en: 'Plot' }, number: 1, sequence: [{ number: 1, status: { de: 'published', en: 'later' } }] };
	add('season status map', 'season', season);
	for (const publishedSequence of [undefined, null, [], [{ number: 2, status: 'published' }]]) add(`published ${JSON.stringify(publishedSequence)}`, 'season', season, { file: 'season:x:1', ...(publishedSequence === undefined ? {} : { publishedSequence }) });
	const entry = { id: 't', title: { de: 'Katzenpapst', en: 'Cat Pope' }, description: { de: 'Geschichten' }, release: { de: '2025-10-04', en: '1.12.2025' }, languageStatus: { de: 'published', en: 'later' } };
	add('index texts', 'index', entry); add('index bare texts', 'index', { id: 't', title: entry.title }); add('index unconverted', 'index', { id: 't' }); add('index old name', 'index', { ...entry, i18n: { de: { name: 'Old' } } }); add('index malformed title', 'index', { id: 't', title: 'T' });
	add('no document', 'chapter', null); add('scalar document', 'chapter', 3); add('array document', 'chapter', []);
	add('group unsupported resolution matches TS', 'group', { slices: [] });
	const fileCases = ['chapter','season','toon','index','season-script','chapter-script','kanon','map','colorations','unknown'].flatMap(kind => [null, {}].map(doc => ({ kind, doc, locale: 'de', ctx: { file: 'f' }, expect: validateFile(kind, doc, 'de', { file: 'f' }) })));
	const localeCases = [
		{ kind: 'chapter', files: { de: { groups: [{ slices: [] }] }, en: { groups: [] } } },
		{ kind: 'group', files: { de: { slices: [{ image: 'a.webp', dialog: [{ id: 'a', text: 'Hi' }] }] }, en: { slices: [{ image: 'b.webp', sensitive: true, dialog: [{ id: 'b', text: 'Hi' }] }] } } },
		{ kind: 'season', files: { de: { title: 'S', description: 'D', sequence: [{ number: 2 }], cover: { a: 1 } }, en: { title: 'S', description: '', related_items: ['x'], sequence: [{ number: 1 }] } } },
		{ kind: 'season', files: { de: { related_items: null, sequence: [] }, en: { related_items: [], sequence: [] } } },
		{ kind: 'chapter-script', files: { de: { text: 'Script' }, en: { text: '' } } },
		{ kind: 'kanon', files: { de: { text: 'Kanon' }, en: { text: '' } } }
	].map(c => ({ ...c, file: 'f', primary: 'de', expect: validateLocales(c.kind, 'f', c.files, 'de') }));
	const sceneCast = [{ scene: ['a','b'], cast: { a: [] } }, { scene: ['a'], cast: null }].map(c => ({ ...c, file: 'f', expect: sceneCastSuggestions(c.scene, c.cast, 'f') }));
	writeFileSync(new URL('../server/schema/tables/validate.vectors.json', import.meta.url), JSON.stringify({ neutral: cases, file: fileCases, locales: localeCases, sceneCast }, null, '\t') + '\n');
	console.log(`Generated ${cases.length} neutral, ${fileCases.length} file, ${localeCases.length} locale and ${sceneCast.length} cast cases from TS`);
}
