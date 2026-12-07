// The format rules an agent reads before editing (MCP resources `scutoons://rules/*`). Generated from the source files
// at start-up – the doc comments, types and constants the apps use – so they never drift from the code. Short on
// purpose: the agent reads the full types where it needs them.
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import {
	BLEND_MODES,
	COLLAGE_LOOKS,
	DEFAULT_SLICE,
	FRAME_PRESETS,
	FRAME_RATIO_MAX,
	FRAME_RATIO_MIN,
	IMAGE_QUALITY_DENSITIES,
	KANON_SECTIONS,
	KANON_VISUAL_SECTION,
	type KanonRole,
	PRESET_ID,
	VIDEO_QUALITY_LABELS
} from '@scutoons/content';
import { TEXT_PRESETS } from '../../../creator/src/lib/editor/text-presets.ts';
import { ROOT } from './config.ts';

const source = (file: string) => readFileSync(resolve(ROOT, file), 'utf8');

/** The leading `//` comment block of a file */
function headerComment(file: string): string {
	const lines: string[] = [];
	for (const line of source(file).split(/\r?\n/)) {
		if (!line.startsWith('//')) break;
		lines.push(line.replace(/^\/\/ ?/, ''));
	}
	return lines.join('\n').trim();
}

/** The `/** … *\/` comment right before `<declaration>` (e.g. `function checkVnFlow`), without the stars */
function docComment(file: string, declaration: string): string {
	const text = source(file);
	const at = text.indexOf(declaration);
	if (at < 0) return '';
	const end = text.lastIndexOf('*/', at);
	const start = text.lastIndexOf('/**', end);
	if (start < 0 || text.slice(end + 2, at).trim().replace(/^(export\s+|(?:pub(?:\(\w+\))?\s+)?fn\s+)/, '') !== '') return '';
	return text
		.slice(start + 3, end)
		.split(/\r?\n/)
		.map((l) => l.replace(/^\s*\* ?/, ''))
		.join('\n')
		.trim();
}

/** A balanced `{ … }` block starting at `<declaration>` (an interface / type / function), verbatim */
function block(file: string, declaration: string): string {
	const text = source(file);
	const at = text.indexOf(declaration);
	if (at < 0) return '';
	let depth = 0;
	for (let i = text.indexOf('{', at); i < text.length; i++) {
		if (text[i] === '{') depth++;
		else if (text[i] === '}' && --depth === 0) return text.slice(at, i + 1);
	}
	return '';
}

/** A markdown section (from `## <title>` to the next `## `) */
function section(file: string, title: string): string {
	const text = source(file);
	const at = text.indexOf(`## ${title}`);
	if (at < 0) return '';
	const next = text.indexOf('\n## ', at + 3);
	return text.slice(at, next < 0 ? undefined : next).trim();
}

const code = (lang: string, text: string) => '```' + lang + '\n' + text.trim() + '\n```';

export interface RuleResource {
	name: string;
	uri: string;
	title: string;
	description: string;
	text: () => string;
}

export const RULES: RuleResource[] = [
	{
		name: 'workflow',
		uri: 'scutoons://rules/workflow',
		title: 'How to edit SCUTOONS content (read first)',
		description: 'The editing loop, the safety model and where the other rules are',
		text: () =>
			[
				'# Editing SCUTOONS content',
				'',
				'You act with the rights of the signed-in creator; the API checks every call.',
				'',
				'## Finding things (the whole universe)',
				'',
				'- `list_toons`: every toon, its languages and its SOURCE language (the first, e.g. catpope: de).',
				'- `list_entities`: every stored document of a toon (or toon "" for the platform-wide ones: characters,',
				'  moods, the world map, people, roles, events, the collage presets `colorations`) – the screenplays are',
				'  `season-script:<toon>:<n>:<locale>` and `chapter-script:<toon>:<n>:<locale>`, the Kanon texts `kanon:<subject>:<locale>`.',
				'- The world map is many documents: `map` (its size and layers), one `place:<id>` per place and one',
				'  `route:<id>` per route (the entry without its id). Change a place by saving its `place:<id>` only;',
				'  removing one = saving it with `removed: true` (its id stays taken – events reference it). read_map_places',
				'  lists them; validate on a place checks it against the others (routes through it, positions).',
				'- The character registry the same way: `characters` (the registry\'s own fields) and one `character:<id>`',
				'  per character (the character without its id). read_characters shows them composed.',
				'- `search_content`: full-text search in a toon\'s documents – story, song titles, lyrics, names, dialog.',
				'  When the creator mentions something ("the song X in the script", "the scene where …"), SEARCH before',
				'  saying it does not exist; search without a locale filter.',
				'- The SOURCE language holds the complete content. Translations can be older or incomplete – read and',
				'  search the source language first, then compare the translations.',
				'- Long texts (the screenplay ~70k characters): search, then read_entity with path ["text"] and `lines`.',
				'',
				'## Editing',
				'',
				'1. Find the document: `list_chapters` (webtoon scenes, their ids, paths and script points), `list_entities`, `search_content`.',
				'2. `read_entity` (draft) → note `version.id`: it is the `base` of your save.',
				'3. Change it: `save_draft` with `ops` (set / insert / remove at a path) or the full `content`.',
				'   It validates first (same checks as the creator) and refuses errors; warnings are returned.',
				'4. A 409 conflict = someone saved a newer version: read again, reapply, save with the new base.',
				'5. Every save is a NEW draft version (append-only). Nothing is overwritten; `list_versions` +',
				'   `restore_version` bring any older version back as a new draft.',
				'6. Readers see only published versions. You never publish: give the member the `open` link of each save –',
				'   they check the draft and press Publish in the creator.',
				'',
				'Deck scenes (`scene:<id>`) have their own tools – list_scenes, read_scene, list_scene_versions, save_scene_draft –',
				'and their own rules: scutoons://rules/scenes.',
				'',
				'## Languages',
				'',
				'Chapters and seasons are ONE language-neutral document each (`chapter:catpope:2`, `season:catpope:1` – no',
				'locale); a chapter holds its story scenes inline, each with its representations (a webtoon scene is one). Structure, media paths and geometry exist once;',
				'every TEXT is a locale map `{ "de": "…", "en": "…" }`: chapter / season `title`, `description`, `release` (a date',
				'per language), a text box `text` (string or string[]), showMessage `params.text`, addChoice `params.label`, and',
				'the season `sequence[].status` (visibility per language). Nothing else has a language.',
				'- A new text box / message / choice: give it a text in the source language at least; a missing translation',
				'  shows the source text to readers (and is a warning).',
				'- A translation: set only that language, e.g. `set` at ["scenes", 2, "representations", 0, "slices", 4, "dialog", 0, "text", "en"].',
				'- A blank text counts as missing. Never add a per-language copy of structure.',
				'The toon settings are the toon entry `toon:<toon>` (one document): `title`, `description`, `release` and',
				'`languageStatus` (the visibility per language) are locale maps there, the rest (authors, tile, map …) exists',
				'once. `title` is the ONE name of the toon (lists, menu, toon page) – there is no other name field; an old `i18n`',
				'(`i18n.<locale>.name`) is legacy: never write it, drop it when you save the entry (a warning says so).',
				'The old `toon-settings:<toon>:<locale>` documents are read only (legacy).',
				'Only the screenplays (`season-script:` / `chapter-script:<toon>:<n>:<locale>`) and the Kanon texts (`kanon:<subject>:<locale>`) are stored per language: save each locale on its own key.',
				'',
				'Rules: scutoons://rules/entity-keys, scutoons://rules/vn-events, scutoons://rules/flow,',
				'scutoons://rules/text-presets, scutoons://rules/slices, scutoons://rules/story (scripts and the Kanon),',
				'scutoons://rules/scenes (deck scenes).'
			].join('\n')
	},
	{
		name: 'entity-keys',
		uri: 'scutoons://rules/entity-keys',
		title: 'Entity keys',
		description: 'How every document is addressed (shared/content/src/entities.ts)',
		text: () =>
			[
				'# Entity keys',
				'',
				headerComment('shared/content/src/entities.ts'),
				'',
				'A chapter is ONE document with its story scenes inline (2026-12-03; before, groups) – there are no group documents any more',
				'(inlined 2026-10-19). `scene:<id>` is a deck scene (scutoons://rules/scenes), never a chapter\'s group.'
			].join('\n')
	},
	{
		name: 'scenes',
		uri: 'scutoons://rules/scenes',
		title: 'Deck scenes (format 2)',
		description: 'The scene document `scene:<id>`: location, holders with a fill filter, spawn zones (shared/api/src/scene.ts, research/SCENES.md §9)',
		text: () =>
			[
				'# Deck scenes `scene:<id>`',
				'',
				'A deck scene is one platform-wide document `scene:<id>` (the id: lowercase letters, digits, - and _), stored with',
				'versions like every document but through its own tools: list_scenes, read_scene, list_scene_versions,',
				'save_scene_draft. You save drafts; the member publishes on the scene page in the creator (the `open` link) – that',
				'Publish asks the core whether a deck plays it and shows its problems. `toons` lists the toons whose books list it;',
				'empty = a template (`scene:place`, `scene:solo`, `scene:stage`, `scene:avatar-home`), reachable by id.',
				'',
				'Format 2 in short (research/SCENES.md §9.2–9.3; the full types below):',
				'- `format: 2`, `id` = the key\'s id; `version` is stamped by the server (leave it out or keep it).',
				'- `location`: `"location:<id>"`, or a placeholder `{ id, fill: { kind: ["location"] }, label?, preview? }`; then no',
				'  `set` on the `space` node (a scene without a location keeps the `space` node\'s own `set`).',
				'- `holder[]`: the places on its stage, in the order joinScene tries them. `id` (its name in a use\'s `with`), `spot`,',
				'  a filler `ref` (`character:catpope`) OR a placeholder\'s `fill` `{ kind: [character | persona | look | item], ref?,',
				'  parent? }` (every fact given must hold), `take: one | many` – many = a spawn zone with `arrange { kind: row |',
				'  cluster, spacing }` and `max` –, `rig { ref: "rig:<subject>", version? }`, `values` by address, `label`, `preview`,',
				'  `enter: start | join` (join = waits for the story).',
				'- `stage` (name, render_scale, transition …), `node` (the scene\'s own nodes: the `space`, mixers), `link`, `outputs`.',
				'  The holders\' rigs are flattened in by the core\'s resolve step – never copy a rig\'s nodes into the scene.',
				'',
				code('ts', ['export type SceneDocument', 'export type Holder', 'export type Fill', 'export type LocationPlaceholder'].map((d) => block('shared/api/src/scene.ts', d)).join('\n\n'))
			].join('\n')
	},
	{
		name: 'vn-events',
		uri: 'scutoons://rules/vn-events',
		title: 'Visual novel events',
		description: 'The VN event format: story flow (label / divert / if / setVariable / choices / jumpTo anyOf) and the types',
		text: () =>
			[
				'# Visual novel events',
				'',
				'A group has a script (`group.events`, runs when the group opens); slices have events too (`slice.events`, each',
				'with a `trigger`), and placed items with `action: "events"` run `item.events` on tap. All use the same events.',
				'',
				section('viewer/src/lib/visual-novel/README.md', 'Story flow').replace(/^## /, '### '),
				'',
				'Choice actions (`addChoice.params.onSelect`: one action or a list, run in order): setVariable / variable',
				'actions first, then a `jumpTo` (navigates) or a `divert { to }` (continues the waiting script).',
				'',
				'Jump targets (`JumpToTarget`, shared/content/src/content.ts): `{ type: chapter | season | toon | product | xr,',
				'value, toon?, label?, anyOf? }`. `type: "chapter"` + `toon` = a chapter of ANOTHER toon, landing at its group',
				'`label` (or a random one of `anyOf`); without `toon` = this toon. `type: "toon"` = the toon page. Variables are',
				'per toon: after a jump into another toon its story variables apply. `list_chapters` of that toon gives its labels.',
				'',
				'### Helpers (vn-script.ts – the core-backed wrappers in shared/content/src/core-getters.ts since the #1169 flag day)',
				...['function testCondition', 'function scriptLabels', 'function targetToon', 'function pickJumpLabel', 'function formatClock']
					.map((d) => `- \`${d.replace('function ', '')}\`: ${docComment('shared/content/src/core-getters.ts', d).replace(/\n/g, ' ')}`),
				'',
				'### Types (shared/content/src/visual-novel.ts)',
				code('ts', source('shared/content/src/visual-novel.ts'))
			].join('\n')
	},
	{
		name: 'flow',
		uri: 'scutoons://rules/flow',
		title: 'Flow rules the validator checks',
		description: 'Script points and the VN flow per group (validate.ts checkScriptPoints / checkVnFlow)',
		text: () =>
			[
				'# Flow rules (validate.ts, now deck-story `validate::group` – #1169 flag day)',
				'',
				'## Script points (errors)',
				docComment('deck/story/src/validate/group.rs', 'fn check_script_points'),
				'',
				'## VN flow (warnings)',
				docComment('deck/story/src/validate/group.rs', 'fn check_vn_flow'),
				'',
				'A `divert` / `jumpTo` without `if` leaves the script: choices added before it and not shown are lost.',
				'Use `validate` before saving; `save_draft` refuses errors.'
			].join('\n')
	},
	{
		name: 'text-presets',
		uri: 'scutoons://rules/text-presets',
		title: 'Text presets',
		description: 'The looks of a text on a slice (creator/src/lib/editor/text-presets.ts)',
		text: () =>
			[
				'# Text presets',
				'',
				docComment('creator/src/lib/editor/text-presets.ts', 'export type TextPresetId'),
				'',
				'A text is a `Dialog` in `slice.dialog[]`: `{ id, text, rect: { x, y, width, height? } (% of the slice), …look }`.',
				'Use exactly one preset\'s look fields (below) for a new text. In a language-neutral chapter the text',
				'is a locale map `{ "de": "…", "en": "…" }` (rect and look exist once for every language).',
				'',
				code('json', TEXT_PRESETS.map((p) => JSON.stringify(p)).join('\n')),
				'',
				'A preset with `tail` (speech, thought) is a drawn bubble: give the text `tail: { kind, tip: { x, y }, base: { side, at } }` –',
				'`tip` in % of the slice (may lie outside 0 … 100: an off-panel speaker), `base.side` top | right | bottom | left, `base.at`',
				'0 … 1 along it (shared/content/src/dialog-tail.ts; new texts: base bottom at 0.3, tip a bit below-left).',
				'',
				'Dialog type (shared/content/src/content.ts):',
				code('ts', block('shared/content/src/content.ts', 'export interface Dialog'))
			].join('\n')
	},
	{
		name: 'story',
		uri: 'scutoons://rules/story',
		title: 'Scripts and the Kanon (story texts)',
		description: 'Season / chapter screenplays and the Kanon texts of toons, characters, personas, looks and places – their keys, sections and how to draft them (shared/content/src/kanon.ts, script.ts; agents/research/KANON.md)',
		text: () =>
			[
				'# Scripts and the Kanon',
				'',
				'The story texts behind the documents – what generators, artist briefs and you read to write and draw "according',
				'to the universe". Creator only: readers never see them. One big plain text per document and language (the toon\'s',
				'source language is the master, translations may be partial); versioned like every document.',
				'',
				'## Screenplays',
				'',
				headerComment('shared/content/src/script.ts'),
				'',
				'- `season-script:<toon>:<n>:<locale>` – a season\'s screenplay (Cat Pope is written per season: season 1 = "Das',
				'  Erwachen"); chapters `# <n>. Kapitel|Chapter`, scenes `<n>   INT./EXT. …` at column 0, songs `# <n>. Lied|Song`.',
				'- `chapter-script:<toon>:<n>:<locale>` – a chapter\'s screenplay (Top Toy is written per chapter): no chapter',
				'  markers, its scenes count from the first line.',
				'- For chapter n take its chapter script, else its season\'s. `{ text, meta? }`; keep every space as written.',
				'',
				'## The Kanon',
				'',
				headerComment('shared/content/src/kanon.ts'),
				'',
				'Sections per role (`## <heading>` at column 0, German or English; every section optional, this order):',
				...(Object.entries(KANON_SECTIONS) as [KanonRole, { de: string; en: string }[]][]).map(
					([role, sections]) => `- ${role}: ${sections.map((s) => `## ${s.en} (## ${s.de})`).join(' · ')}`
				),
				'',
				`Generators read the visual section: ${Object.entries(KANON_VISUAL_SECTION).filter(([, s]) => s).map(([r, s]) => `${r} → ${s}`).join(', ')}`,
				'(in English – write or translate the `en` text too when a generator or an artist needs it).',
				'',
				'## Drafting',
				'',
				'- Read first: `read_entity` "kanon:character.catpope" (every language) or a stored key with its locale; `list_entities`',
				'  (toon "" for characters\' and places\' texts, the toon for its own text and scripts).',
				'- Write: `save_draft` on the stored key (`kanon:character.catpope.human:de`) with `{ "text": "…" }` – the whole text,',
				'  its role\'s headings; `validate` warns on an unknown heading, one twice or out of order. A persona\'s text says what',
				'  the persona is and why it differs from the character; a look\'s what changes and when it is worn.',
				'- Never publish: publishing makes a text Kanon – the member does it in the creator. Give the link:',
				'  `<creator>/kanon/<subject>` (a Kanon text), `<creator>/<toon>/season/<n>/script`, `<creator>/<toon>/chapter/<n>/script`.',
				'- Keep the short reader-facing `description` of a character / persona as it is: the Kanon text is the long one behind it.'
			].join('\n')
	},
	{
		name: 'slices',
		uri: 'scutoons://rules/slices',
		title: 'Slices, sizes and media variants',
		description: 'Slice size, frame ratios, image / video quality variants, collage pieces and custom presets (shared/content/src/content.ts, collage.ts)',
		text: () =>
			[
				'# Slices and media',
				'',
				docComment('shared/content/src/content.ts', 'export const DEFAULT_SLICE'),
				'',
				`- standard slice: ${DEFAULT_SLICE.width} × ${DEFAULT_SLICE.height} px (width ${DEFAULT_SLICE.width} always; height may differ)`,
				`- image variants (\`imageVariants\`): ${Object.entries(IMAGE_QUALITY_DENSITIES).map(([l, d]) => `${l} = ${d}x (${DEFAULT_SLICE.width * d} px)`).join(', ')}`,
				`- video variants (\`video.variants\`): ${Object.entries(VIDEO_QUALITY_LABELS).map(([l, v]) => `${l} = ${v}`).join(', ')}`,
				`- video frame presets: ${FRAME_PRESETS.map((p) => `${p.id} ${p.ratio}`).join(', ')} (allowed ${1 / FRAME_RATIO_MIN}:1 … 1:${FRAME_RATIO_MAX})`,
				'- media paths are relative to the toon folder on the CDN and language-independent (no locale in a path);',
				'  find existing files with `search_assets`.',
				'',
				code('ts', block('shared/content/src/content.ts', 'export interface Slice extends')),
				'',
				'## Collage pieces (`slice.pieces[]`, shared/content/src/collage.ts – agents/research/COLLAGE.md)',
				'',
				'Vectors, character pictures and images on a picture slice: under every text box, item and area, clipped to the',
				'picture, back → front in array order (no `layer`). `src` is a media path like the slice image (a shape: `vectors/<slug>.svg`',
				'in catpope, `../catpope/vectors/<slug>.svg` in other toons – `search_assets` with folder "catpope/vectors" finds them);',
				'`ratio` = the file\'s width ÷ height; `rect` = x / y of the `anchor` point and the width, in % of the picture – never a',
				'height (it follows the ratio: never distorted). The look: `preset` = one of the ten built-in looks',
				`${COLLAGE_LOOKS.map((l) => l.id).join(', ')} or a custom preset's id (below); own values in \`style\` (a key replaces`,
				`the look's whole value, null = off), \`style.blend\` one of ${BLEND_MODES.join(', ')}; outline / shadow / blur sizes in %`,
				'of the piece\'s width.',
				'A score item\'s pieces live in its `score.collage` (each on a bar + staff, `at`), edited in the creator\'s score stage.',
				'',
				code('ts', block('shared/content/src/collage.ts', 'export interface CollagePiece')),
				'',
				'## Custom presets (the platform-wide document `colorations`)',
				'',
				'The creator\'s "Save as preset": ONE language-neutral document for every toon and score, `{ presets: [...] }` in the',
				'order the creator shows them – `read_entity` "colorations" (404 = none saved yet). A custom preset is drawn like a',
				'built-in look: a piece names its id in `preset` and may fine-tune it in `style`.',
				'- A new preset = a `save_draft` of `colorations` with one more entry `{ id, name, …the style keys }`. The id is a slug,',
				'  never a built-in look\'s id nor `none`, and stable forever (pieces name it: a rename changes `name` only):',
				`  \`${PRESET_ID.source}\``,
				'- Never remove an entry: a deleted preset is `removed: true` (no longer offered; pieces that name it keep drawing it;',
				'  its id stays taken).',
				'- A change of a preset\'s values restyles every piece that names it – on every toon\'s slices and every score – once',
				'  the presets are published; the member publishes them from a chapter\'s, season\'s, toon\'s or score\'s Publish list.',
				'- Readers never resolve a custom preset: the server bakes it into the piece\'s `style` (the piece as drawn, without',
				'  `preset`) in the chapter and score answers. Stored documents keep `preset` – never bake one into a piece by hand.',
				'- `validate` on a chapter or scene warns on a piece whose `preset` is neither a built-in look nor a stored custom',
				'  preset, or names a deleted one; `validate` "colorations" checks the document itself.',
				'',
				code(
					'ts',
					['export interface PieceStyle', 'export interface CollagePreset', 'export interface Colorations']
						.map((d) => block('shared/content/src/collage.ts', d))
						.join('\n')
				)
			].join('\n')
	}
];
