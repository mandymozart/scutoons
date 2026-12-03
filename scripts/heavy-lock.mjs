#!/usr/bin/env node
// The heavy lock with a queue: one heavy job on this PC at a time, first come first served
// (agents/research/redesign/unification/LINES.md, "The heavy lock").
//
//   node scripts/heavy-lock.mjs run <name> -- <command…>   wait for the turn, run, release (also on failure)
//   node scripts/heavy-lock.mjs acquire <name>             wait for the turn, take the lock, exit 0
//   node scripts/heavy-lock.mjs release <name>             delete the lock if it names <name>
//   node scripts/heavy-lock.mjs status                     who holds it, who waits, in order
//
// The lock is <main checkout>/.git/heavy-check.lock holding <name>, as before; the queue is
// .git/heavy-queue/<time>-<name>, one ticket per waiter. The oldest live ticket goes next. A waiter
// touches its ticket while it waits; a ticket not touched for two minutes is dropped (its waiter died).
import { execFileSync, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';

const common = path.resolve(execFileSync('git', ['rev-parse', '--git-common-dir'], { encoding: 'utf8' }).trim());
const LOCK = path.join(common, 'heavy-check.lock');
const QUEUE = path.join(common, 'heavy-queue');
const STALE_MS = 120_000;
const POLL_MS = 5_000;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const safe = (s) => String(s).replace(/[^\w.-]+/g, '_');

function tickets() {
	fs.mkdirSync(QUEUE, { recursive: true });
	const live = [];
	for (const f of fs.readdirSync(QUEUE).sort()) {
		const p = path.join(QUEUE, f);
		try {
			if (Date.now() - fs.statSync(p).mtimeMs > STALE_MS) fs.rmSync(p, { force: true });
			else live.push(f);
		} catch {}
	}
	return live;
}

async function acquire(name) {
	fs.mkdirSync(QUEUE, { recursive: true });
	const ticket = `${String(Date.now()).padStart(15, '0')}-${safe(name)}`;
	const mine = path.join(QUEUE, ticket);
	fs.writeFileSync(mine, name);
	const drop = () => fs.rmSync(mine, { force: true });
	process.on('SIGINT', () => { drop(); process.exit(130); });
	process.on('SIGTERM', () => { drop(); process.exit(143); });
	for (;;) {
		const now = new Date();
		try { fs.utimesSync(mine, now, now); } catch { fs.writeFileSync(mine, name); }
		if (tickets()[0] === ticket && !fs.existsSync(LOCK)) {
			try {
				fs.writeFileSync(LOCK, name, { flag: 'wx' }); // atomic: fails if someone took it
				drop();
				return;
			} catch {}
		}
		await sleep(POLL_MS);
	}
}

function release(name) {
	try {
		if (fs.readFileSync(LOCK, 'utf8').trim() === name) fs.rmSync(LOCK, { force: true });
		else console.error(`heavy-lock: the lock names "${fs.readFileSync(LOCK, 'utf8').trim()}", not "${name}"; left alone`);
	} catch {}
}

const [cmd, name, ...rest] = process.argv.slice(2);
if (cmd === 'status') {
	const holder = fs.existsSync(LOCK) ? fs.readFileSync(LOCK, 'utf8').trim() : null;
	console.log(holder ? `held by ${holder} since ${fs.statSync(LOCK).mtime.toTimeString().slice(0, 5)}` : 'free');
	const q = tickets();
	console.log(q.length ? 'waiting, in order:\n' + q.map((t, i) => `  ${i + 1}. ${t.replace(/^\d+-/, '')}`).join('\n') : 'nobody waits');
} else if (cmd === 'acquire' && name) {
	await acquire(name);
	console.log(`heavy-lock: ${name} holds the lock`);
} else if (cmd === 'release' && name) {
	release(name);
} else if (cmd === 'run' && name && rest[0] === '--' && rest.length > 1) {
	await acquire(name);
	let code = 1;
	try {
		const r = spawnSync(rest[1], rest.slice(2), { stdio: 'inherit', shell: true });
		code = r.status ?? 1;
	} finally {
		release(name);
	}
	process.exit(code);
} else {
	console.error('usage: heavy-lock.mjs run <name> -- <command…> | acquire <name> | release <name> | status');
	process.exit(2);
}
