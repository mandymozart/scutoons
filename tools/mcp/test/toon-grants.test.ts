// #1264: `propose_changes` kind `toon_grants` and `read_user`'s grants – the admin tools against a fake admin API: the
// account found by email or id, the whole list checked against the catalog's toons, stored as a proposal with the list it
// read (`base`), nothing written to the grants themselves (the admin's Apply does that).
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { grantDiff, sameGrants, toonGrantsChange } from '@scutoons/api';
import { registerAdminTools } from '../src/admin.ts';

type Tool = { handler: (a: any) => Promise<{ content: { type: string; text: string }[]; isError?: boolean }> };
const links = { creator: 'http://c', admin: 'http://a', embassy: 'http://e', viewer: 'http://v' };
const GIULIA = { id: 'u-giulia', email: 'giulia@example.com' };
const THOMAS = { id: 'u-thomas', email: 'thomas@example.com' };

function rig(grants: Record<string, { toon: string; access: 'use' | 'owner' }[]> = {}) {
	const users = [GIULIA, THOMAS];
	/** addresses that contain the wanted ones, listed before them */
	const decoys = ['agiulia@example.com', 'giulia@example.com.au', 'xthomas@example.com', 'thomas@example.com.br', 'mgiulia@example.com'].map((email, i) => ({ id: `u-decoy-${i}`, email }));
	const proposals: any[] = [];
	const writes: string[] = [];
	const fake = (async (url: string, init: RequestInit) => {
		const u = new URL(String(url));
		const method = init.method ?? 'GET';
		const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } });
		if (method !== 'GET' && u.pathname !== '/api/admin/proposals') writes.push(`${method} ${u.pathname}`);
		if (u.pathname === '/api/admin/users') {
			const q = (u.searchParams.get('q') ?? '').toLowerCase();
			// newest first, the page size capped at 2 (like the server's cap): the exact address is on a later page
			const all = [...decoys, ...users].filter((x) => x.email.includes(q));
			const pageSize = Math.min(Number(u.searchParams.get('page_size') ?? 25), 2);
			const page = Number(u.searchParams.get('page') ?? 1);
			return json({ status: 'success', items: all.slice((page - 1) * pageSize, page * pageSize), pagination: { page, pageSize, total: all.length } });
		}
		const grantPath = /^\/api\/admin\/users\/([^/]+)\/toon-grants$/.exec(u.pathname);
		if (grantPath) return json({ status: 'success', grants: grants[decodeURIComponent(grantPath[1])] ?? [] });
		const userPath = /^\/api\/admin\/users\/([^/]+)$/.exec(u.pathname);
		if (userPath) {
			const found = users.find((x) => x.id === decodeURIComponent(userPath[1]));
			return found ? json({ status: 'success', user: { ...found, roles: ['creator'] } }) : json({ status: 'error', error: 'not_found', message: 'Unknown account.' }, 404);
		}
		if (u.pathname === '/api/admin/catalog') return json({ status: 'success', toons: [{ id: 'catpope', name: 'Cat Pope' }, { id: 'sandbox', name: 'Sandbox' }] });
		if (u.pathname === '/api/admin/proposals' && method === 'POST') {
			const body = JSON.parse(String(init.body));
			proposals.push(body);
			return json({ status: 'success', proposal: { id: `p${proposals.length}`, ...body }, url: '' }, 201);
		}
		return json({ status: 'error', error: 'not_found', message: u.pathname }, 404);
	}) as unknown as typeof fetch;
	const tools: Record<string, Tool> = {};
	const server = { registerTool: (name: string, _def: unknown, handler: Tool['handler']) => (tools[name] = { handler }) };
	registerAdminTools(server as never, { api: 'http://api.test/api', token: 'sct_abc', tokenSource: 'env', local: false } as never, { links, fetch: fake });
	const run = async (name: string, args: unknown) => {
		const r = await tools[name].handler(args);
		const body = r.content[0].text;
		return { error: !!r.isError, text: body, json: (() => { try { return JSON.parse(body); } catch { return null; } })() };
	};
	return { run, proposals, writes };
}

test('toon_grants: Cat Pope (use) for two creators, by email and by id – one proposal, nothing written', async () => {
	const { run, proposals, writes } = rig({ [THOMAS.id]: [{ toon: 'sandbox', access: 'owner' }] });
	const r = await run('propose_changes', {
		title: 'Cat Pope for Giulia and Thomas',
		changes: [
			{ type: 'toon_grants', user: 'Giulia@Example.com', grants: [{ toon: 'catpope', access: 'use' }] },
			{ type: 'toon_grants', user: THOMAS.id, grants: [{ toon: 'sandbox', access: 'owner' }, { toon: 'catpope', access: 'use' }] }
		]
	});
	assert.equal(r.error, false, r.text);
	assert.equal(r.json.open, 'http://a/proposals/p1');
	assert.equal(proposals.length, 1);
	assert.equal(proposals[0].source, 'agent');
	assert.deepEqual(proposals[0].changes, [
		{ type: 'toon_grants', user: GIULIA.id, email: GIULIA.email, base: [], grants: [{ toon: 'catpope', access: 'use' }] },
		{
			type: 'toon_grants',
			user: THOMAS.id,
			email: THOMAS.email,
			base: [{ toon: 'sandbox', access: 'owner' }],
			grants: [{ toon: 'catpope', access: 'use' }, { toon: 'sandbox', access: 'owner' }]
		}
	]);
	assert.deepEqual(writes, [], 'the grants are only changed by the admin\'s Apply');
});

test('toon_grants: problems refuse the whole proposal; the same list is nothing to change', async () => {
	const { run, proposals } = rig({ [GIULIA.id]: [{ toon: 'catpope', access: 'use' }] });
	const bad = await run('propose_changes', {
		title: 'x',
		changes: [
			{ type: 'toon_grants', user: 'nobody@example.com', grants: [] },
			{ type: 'toon_grants', user: 'u-none', grants: [] },
			{ type: 'toon_grants', user: THOMAS.email, grants: [{ toon: 'nope', access: 'use' }] },
			{ type: 'toon_grants', user: GIULIA.email, grants: [{ toon: 'catpope', access: 'use' }, { toon: 'catpope', access: 'owner' }] }
		]
	});
	assert.equal(bad.error, true);
	assert.match(bad.text, /nobody@example\.com: no such account/);
	assert.match(bad.text, /u-none: no such account/);
	assert.match(bad.text, /thomas@example\.com: no toon nope/);
	assert.match(bad.text, /giulia@example\.com: catpope is listed twice/);
	const twice = await run('propose_changes', {
		title: 'x',
		changes: [
			{ type: 'toon_grants', user: THOMAS.email, grants: [] },
			{ type: 'toon_grants', user: THOMAS.id, grants: [{ toon: 'catpope', access: 'use' }] }
		]
	});
	assert.equal(twice.error, false, 'an empty list for an account without grants is nothing; the second is the change');
	const again = await run('propose_changes', { title: 'x', changes: [{ type: 'toon_grants', user: GIULIA.id, grants: [{ toon: 'catpope', access: 'use' }] }] });
	assert.equal(again.error, true);
	assert.match(again.text, /Nothing to change/);
	assert.equal(proposals.length, 1);
	const dup = await run('propose_changes', {
		title: 'x',
		changes: [
			{ type: 'toon_grants', user: THOMAS.email, grants: [{ toon: 'catpope', access: 'use' }] },
			{ type: 'toon_grants', user: THOMAS.id, grants: [{ toon: 'catpope', access: 'owner' }] }
		]
	});
	assert.match(dup.text, /proposed twice/);
});

test('read_user shows the account\'s toon grants', async () => {
	const { run } = rig({ [GIULIA.id]: [{ toon: 'catpope', access: 'use' }] });
	const r = await run('read_user', { id: GIULIA.id });
	assert.equal(r.error, false, r.text);
	assert.deepEqual(r.json.toon_grants, [{ toon: 'catpope', access: 'use' }]);
});

test('the shared helpers: order does not matter, the diff names only what changes', () => {
	assert.equal(sameGrants([{ toon: 'b', access: 'use' }, { toon: 'a', access: 'owner' }], [{ toon: 'a', access: 'owner' }, { toon: 'b', access: 'use' }]), true);
	assert.equal(sameGrants([{ toon: 'a', access: 'use' }], [{ toon: 'a', access: 'owner' }]), false);
	assert.deepEqual(grantDiff([{ toon: 'a', access: 'use' }, { toon: 'b', access: 'use' }], [{ toon: 'b', access: 'owner' }, { toon: 'c', access: 'use' }]), [
		{ toon: 'a', before: 'use', after: null },
		{ toon: 'b', before: 'use', after: 'owner' },
		{ toon: 'c', before: null, after: 'use' }
	]);
	assert.equal(toonGrantsChange(GIULIA, [], [], new Set()), null);
});
