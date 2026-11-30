#!/usr/bin/env node
// The seed of `npm run check:creator-stage-tools` on the LOCAL dev database (SCUTOONS_DB_NAME, scripts/dev/db-env.mjs):
//   - removes the test user's (agent@scutoons.test) draft versions of the documents the check edits – a text box drawn
//     in the slice editor, the cover mode, the storyboard figure – and this seed's own, so every run starts from the
//     published documents;
//   - saves a draft of the score item cloud9_en whose collage holds two pieces (the collage toolbar's Pieces group needs
//     at least two), through the API as the test user.
// Refuses when one of these documents has someone else's unpublished draft (work in progress). The check runs `seed()`
// first and `sweep()` at its end. Alone (API SCUTOONS_API, else shared/dev-ports.json):
//   node --experimental-transform-types --no-warnings scripts/dev/creator-stage-tools-seed.mjs [--clean]   (--clean: sweep only)
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { readerPart } from '../../shared/content/src/containers.ts';
import { localSql } from './db-env.mjs';
import { local } from './ports.mjs';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
export const API = (process.env.SCUTOONS_API ?? local('api', '/api')).replace(/\/$/, '');
// The sweep deletes in SCUTOONS_DB_NAME while the seed saves through SCUTOONS_API: an own stack names both, so a
// set API with the default DB would sweep the main dev DB and leave the seed's draft in the other one (review 82).
if (process.env.SCUTOONS_API && !process.env.SCUTOONS_DB_NAME) {
	console.error('creator-stage-tools: SCUTOONS_API is set but SCUTOONS_DB_NAME is not – name the DB of that stack too.');
	process.exit(2);
}
export const SEED_NOTE = 'stage-tools seed (removed again)';
export const COLLAGE_ITEM = 'cloud9_en';
/** the documents the check writes to (autosave) plus the seeded item */
export const KEYS = ['chapter:sandbox:1', 'season:catpope:1', 'storyboard:catpope:5', 'map', `item:${COLLAGE_ITEM}`];
/** the two collage pieces: a character and a vector from the sandbox media, on two bars and staves */
export const PIECES = [
	{ id: 'pcat', src: 'catpope/characters/cat/cat_full.svg', ratio: 1, rect: { x: 50, y: 40, width: 4 }, anchor: 'c', at: { bar: '2', staff: 1 } },
	{ id: 'parc', src: 'catpope/vectors/arc-blue.svg', ratio: 1, rect: { x: 60, y: 70, width: 4 }, anchor: 'c', at: { bar: '6', staff: 2 } }
];
const EMAIL = 'agent@scutoons.test';

/** The test user signed in (scripts/dev/test-user.mjs): its token and `api(method, path, body)` */
export function testUserApi() {
	execFileSync(process.execPath, [resolve(ROOT, 'scripts/dev/test-user.mjs')], { stdio: ['ignore', 'ignore', 'inherit'], env: { ...process.env, SCUTOONS_API: API } });
	const { token } = JSON.parse(readFileSync(resolve(ROOT, 'logs/dev/test-user.json'), 'utf8'));
	const api = async (method, path, body) => {
		const res = await fetch(API + path, { method, headers: { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' }, body: body === undefined ? undefined : JSON.stringify(body) });
		const json = await res.json().catch(() => null);
		if (!res.ok) throw new Error(`${method} ${path} → ${res.status} ${JSON.stringify(json)?.slice(0, 200)}`);
		return json;
	};
	return { token, api };
}

const keyParams = Object.fromEntries(KEYS.map((k, i) => [`k${i}`, k]));
const keyList = KEYS.map((_, i) => `:k${i}`).join(', ');

/** Deletes the test user's and the seed's draft versions of KEYS; returns how many */
export function sweep() {
	const [removed] = localSql(
		[`DELETE FROM entity_versions WHERE entity_key IN (${keyList}) AND status = 'draft' AND (author = (SELECT id FROM users WHERE email = :email) OR message = :note)`],
		{ ...keyParams, email: EMAIL, note: SEED_NOTE }
	);
	return removed;
}

/** KEYS whose newest version is an unpublished draft (after a sweep: someone else's) */
function openDrafts() {
	const [rows] = localSql(
		[`SELECT v.entity_key AS k, v.status AS s FROM entity_versions v JOIN (SELECT entity_key, MAX(id) AS id FROM entity_versions WHERE entity_key IN (${keyList}) GROUP BY entity_key) n ON n.id = v.id`],
		keyParams
	);
	return rows.filter((r) => r.s !== 'published').map((r) => r.k);
}

/** Sweeps, refuses on someone else's drafts, saves the two-piece collage draft (as the test user) */
export async function seed(api) {
	const removed = sweep();
	const open = openDrafts();
	if (open.length) throw new Error(`unpublished drafts of someone else on ${open.join(', ')} – publish or restore them first`);
	const key = `item:${COLLAGE_ITEM}`;
	const latest = await api('GET', `/entities/${key}?draft=1&wrap=1`);
	const item = structuredClone(latest.content);
	const part = readerPart(item.score);
	const host = part ? item.score.parts[part] : item.score;
	if (!host?.musicxml) throw new Error(`${key} has no MusicXML for the collage`);
	host.collage = { file: host.musicxml, pieces: PIECES };
	await api('PUT', `/entities/${key}`, { content: item, message: SEED_NOTE, base: latest.version.id });
	return `${removed} earlier draft version(s) removed; ${key}${part ? ` (part ${part})` : ''} has the pieces ${PIECES.map((p) => p.id).join(', ')}`;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
	if (process.argv.includes('--clean')) console.log(`removed ${sweep()} draft version(s)`);
	else console.log(await seed(testUserApi().api));
}
