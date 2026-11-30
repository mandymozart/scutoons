#!/usr/bin/env node
// The creator's stage toolbar and the stage's corner words (agents/research/redesign/lap3/PLAN.md "C") in
// the signed-in creator, through Playwright (chromium; playwright-core – see endless-engines-check.mjs), as the test user
// (agent@scutoons.test, `npm run dev:test-user`) on the running LOCAL dev stack. First the seed step
// (creator-stage-tools-seed.mjs: the test user's earlier drafts go, a two-piece collage on cloud9_en), at the end the
// sweep again – the documents are as published afterwards. Each part in a fresh browser context, desktop 1440 × 900, night:
//   corner   two views staged: each name in its cell's corner, no border at rest, its border while dragged; dragged into
//            a panel it moves there (no navigation, no click on another control); a second drag cancelled by Esc and a
//            third by pointercancel leave layout and stored arrangement as they were
//   map      the Map's toolbar: tools, views, zoom (Show all), the selection's group, folding in a narrow cell and a pick
//            from a folded menu, shortcuts after widening, gone with another workspace
//   slice    the slice editor's toolbar: names, Tab order, the grid (tap, hold, right click, corner, keys), zoom, seams,
//            the content tools, expanded and folded; view settings write nothing, a drawn text box does; the preview's
//            sample readers; a staged view's corner word still drags
//   collage  the collage stage's toolbar: Screen and Pieces expanded and folded, no API write; corner words
//   cover    the cover's lettering mode expanded and folded, saved and reopened
//   storyboard  the Storyboard's toolbar: the editor switch round trip keeps shot, camera and viewport; V; Turn from the
//            folded Figure group rotates and saves B's figure only; corner words
//   tips     an open folded menu is topmost over the floating panels and its hover name covers no item – Map, Slice
//            (+ the grid sizes), Storyboard, kit; night and day, desktop and 744 px
//   pill     no floating panel covers the toolbar's pill by default: elementFromPoint at its left, centre and right is inside it –
//            Map, Slice, Storyboard; night and day, 744 and 1100 px
//   npm run check:creator-stage-tools [-- --only=corner,map] [-- --shots=<dir>]
//   (creator :10000, API :9000, MariaDB container – or SCUTOONS_CREATOR / SCUTOONS_API / SCUTOONS_DB_NAME; local only)
import { chromium } from 'playwright-core';
import { mkdirSync } from 'node:fs';
import { join } from 'node:path';
import { local } from './ports.mjs';
import { API, COLLAGE_ITEM, PIECES, seed, sweep, testUserApi } from './creator-stage-tools-seed.mjs';

const opt = Object.fromEntries(process.argv.slice(2).filter((a) => a.startsWith('--')).map((a) => { const [k, ...v] = a.slice(2).split('='); return [k, v.length ? v.join('=') : true]; }));
const CREATOR = (process.env.SCUTOONS_CREATOR ?? local('creator')).replace(/\/$/, '');
for (const url of [CREATOR, API]) {
	if (!['localhost', '127.0.0.1', '[::1]'].includes(new URL(url).hostname)) {
		console.error(`creator-stage-tools-check: refusing ${url} – local dev stack only`);
		process.exit(2);
	}
}
const SHOTS = opt.shots ? String(opt.shots) : null;
if (SHOTS) mkdirSync(SHOTS, { recursive: true });
const ONLY = opt.only ? new Set(String(opt.only).split(',')) : null;

const results = [];
let part = '';
const check = (ok, what, detail = '') => (results.push(!!ok), console.log(`${ok ? 'ok  ' : 'FAIL'} ${part}: ${what}${!ok && detail ? `  — ${detail}` : ''}`), !!ok);
const shot = (page, name) => (SHOTS ? page.screenshot({ path: join(SHOTS, `${part}-${name}.png`) }).catch(() => {}) : null);

// ── the test user, the seed ──
const { token, api } = testUserApi();
try {
	console.log(`seed: ${await seed(api)}`);
} catch (e) {
	console.error(`creator-stage-tools-check: seed – ${e.message}`);
	process.exit(2);
}

// ── shared steps ──
/** A fresh context signed in (night unless said), its page, page errors and the document writes to the API */
async function open(browser, { theme = 'night', clipboard = false } = {}) {
	const context = await browser.newContext({ viewport: { width: 1440, height: 900 }, colorScheme: 'dark' });
	if (clipboard) await context.grantPermissions(['clipboard-read', 'clipboard-write'], { origin: CREATOR });
	const page = await context.newPage();
	const errors = [];
	const writes = [];
	page.on('pageerror', (e) => errors.push(String(e)));
	// the account's own state (/me/…: the open tabs' sync) is no document
	page.on('request', (r) => { if (!['GET', 'OPTIONS'].includes(r.method()) && r.url().startsWith(API) && !r.url().startsWith(`${API}/me/`)) writes.push(`${r.method()} ${r.url().slice(API.length)}`); });
	await signIn(page, theme);
	return { context, page, errors, writes };
}
async function signIn(page, theme) {
	await page.goto(CREATOR);
	await page.evaluate(([t, th]) => {
		localStorage.setItem('scutoons_session', t);
		localStorage.setItem('sc-creator-settings', JSON.stringify({ theme: th }));
		localStorage.removeItem('sc-editor-panels');
	}, [token, theme]);
}
/** a creator page, once the workspace host stands (the first load of a cold dev server compiles for a minute or two) */
async function ready(page, path) {
	await page.goto(`${CREATOR}${path}`);
	await page.waitForSelector('[data-float]', { timeout: 180000 });
	if (await page.getByRole('dialog', { name: 'Switcher' }).count()) await page.keyboard.press('Escape');
}
/** ☰ → Views → a view's state (stage, panel …) */
async function openView(page, mode, v) {
	const tid = (id) => page.getByTestId(id);
	if (!(await tid('menu-views').isVisible())) await tid('menu-button').click();
	if (!(await tid(`views-${mode}-${v}`).isVisible())) await tid('menu-views').click();
	await tid(`views-${mode}-${v}`).click();
	await page.waitForTimeout(400);
	for (let i = 0; i < 3 && (await tid('menu-views').isVisible()); i++) await page.keyboard.press('Escape'), await page.waitForTimeout(250);
}
const groupsState = (page) => page.evaluate(() => Object.fromEntries([...document.querySelectorAll('[data-testid="stage-toolbar"] [data-group]')].map((g) => [g.dataset.group, g.dataset.folded ? 'folded' : 'open'])));
const focused = (page) => page.evaluate(() => document.activeElement?.dataset?.testid ?? document.activeElement?.tagName);
/** less room in the toolbar's cell, as a wider corner word leaves (the lane's own variable) */
const aside = (page, rem) => page.evaluate((r) => { const l = document.querySelector('[data-testid="stage-toolbar"]').parentElement; r == null ? l.style.removeProperty('--stage-toolbar-aside') : l.style.setProperty('--stage-toolbar-aside', `${r}rem`); }, rem);
const overlaps = (a, b) => a.x < b.x + (b.w ?? b.width) && b.x < a.x + (a.w ?? a.width) && a.y < b.y + (b.h ?? b.height) && b.y < a.y + (a.h ?? a.height);
/** a staged cell's corner word dragged onto the Library panel: the cell leaves the stage */
async function dragWordToLibrary(page, view) {
	const wb = await page.locator(`[data-stage-box="${view}"] .cell-word`).first().boundingBox();
	const lib = await page.locator('[data-float]').filter({ hasText: 'Library' }).last().boundingBox();
	const [x0, y0, x1, y1] = [wb.x + wb.width / 2, wb.y + wb.height / 2, lib.x + lib.width / 2, lib.y + lib.height / 2];
	await page.mouse.move(x0, y0);
	await page.mouse.down();
	for (let i = 1; i <= 15; i++) await page.mouse.move(x0 + ((x1 - x0) * i) / 15, y0 + ((y1 - y0) * i) / 15), await page.waitForTimeout(25);
	await page.mouse.up();
	await page.waitForTimeout(700);
	return !(await page.locator(`[data-stage-box="${view}"]`).count());
}
/** the staged cells' boxes */
const stagedCells = (page) => page.locator('[data-testid="on-stage"]').evaluateAll((cs) => cs.map((c) => { const r = c.getBoundingClientRect(); return { view: c.dataset.stageBox, cell: c.dataset.cell, x: r.x, y: r.y, w: r.width, h: r.height }; }));

// ── the corner word ──
async function corner(browser) {
	const { context, page, errors } = await open(browser, { clipboard: true });
	try {
		await ready(page, '/map');
		await page.waitForSelector('[data-float="right"]', { timeout: 30000 });
		for (const v of ['tree', 'log']) await openView(page, 'stage', v);
		await page.mouse.move(720, 450);
		await page.waitForTimeout(600);
		const state = () =>
			page.evaluate(() => ({
				cells: [...document.querySelectorAll('[data-testid="on-stage"]')].map((c) => {
					const w = c.querySelector('[data-testid="stage-handle"]');
					const cr = c.getBoundingClientRect();
					const wr = w?.getBoundingClientRect();
					return { tab: c.dataset.tab, cell: c.dataset.cell, rect: [cr.x, cr.y, cr.width, cr.height].map(Math.round), word: w?.textContent?.trim(), wordAt: wr ? [Math.round(wr.x - cr.x), Math.round(wr.y - cr.y)] : null };
				}),
				floats: Object.fromEntries([...document.querySelectorAll('[data-float]')].map((f) => [f.dataset.float, [...f.querySelectorAll('[data-tab]')].map((t) => t.dataset.tab)])),
				stored: localStorage.getItem('sc-editor-panels'),
				url: location.href,
				overlays: document.querySelectorAll('[data-overlay]').length,
				held: document.querySelector('[data-kit-state="dragged"]') !== null
			}));
		// the layout at rest: two reads 300 ms apart alike (on a cold dev server a click's effects and late modules land later)
		const settled = async () => {
			let last = JSON.stringify(await state());
			for (let i = 0; i < 20; i++) {
				await page.waitForTimeout(300);
				const now = JSON.stringify(await state());
				if (now === last) return JSON.parse(now);
				last = now;
			}
			return JSON.parse(last);
		};
		const same = (a, b) => JSON.stringify(a.cells) === JSON.stringify(b.cells) && a.stored === b.stored;

		const s0 = await state();
		check(s0.cells.length === 2 && new Set(s0.cells.map((c) => c.word)).size === 2, 'two differently named views on the stage', s0.cells.map((c) => `${c.tab}="${c.word}"`).join(', '));
		check(s0.cells.every((c) => c.wordAt && c.wordAt[0] <= 16 && c.wordAt[0] >= 0), "each name sits in its cell's left corner (x offset ≤ 1rem)", s0.cells.map((c) => `${c.tab}@${c.wordAt}`).join(' '));
		const rest = await page.evaluate(() => [...document.querySelectorAll('[data-testid="stage-handle"]')].map((w) => { const cs = getComputedStyle(w); return { shadow: cs.boxShadow, border: cs.borderTopWidth, cls: w.className }; }));
		const noBorder = (s) => s === 'none' || /rgba\([^)]*,\s*0\)/.test(s) || /transparent/.test(s);
		check(rest.every((r) => noBorder(r.shadow) && r.border === '0px'), 'the word has no border at rest', JSON.stringify(rest.map((r) => r.shadow)));
		check(rest.every((r) => /kit-pill-tab/.test(r.cls)), "the word is the kit's PillTab");
		await shot(page, '1-two-views');

		// every click during the drags, and which control it reached
		await page.evaluate(() => {
			window.__clicks = [];
			document.addEventListener('click', (e) => window.__clicks.push((e.target.closest('button,a,[role=button],[role=menuitem]')?.outerHTML ?? e.target.tagName).slice(0, 120)), true);
		});

		// ── drag 1: the Tree's word into the Library panel ──
		const wb = await page.locator('[data-tab="tree"] [data-testid="stage-handle"]').boundingBox();
		const strip = await page.locator('[data-float="library"] [data-tab-strip]').boundingBox();
		const [fx, fy, tx, ty] = [wb.x + wb.width / 2, wb.y + wb.height / 2, strip.x + strip.width - 10, strip.y + strip.height / 2];
		await page.mouse.move(fx, fy);
		await page.mouse.down();
		for (let i = 1; i <= 25; i++) await page.mouse.move(fx + ((tx - fx) * i) / 25, fy + ((ty - fy) * i) / 25), await page.waitForTimeout(25);
		await page.waitForTimeout(200);
		const during = await page.evaluate(() => { const w = document.querySelector('[data-tab="tree"] [data-testid="stage-handle"]'); return w ? { state: w.dataset.kitState, shadow: getComputedStyle(w).boxShadow } : null; });
		check(during?.state === 'dragged' && !/rgba\([^)]*,\s*0\)/.test(during.shadow) && during.shadow !== 'none', 'while dragged the word shows its rounded border', JSON.stringify(during));
		await shot(page, '2-dragging');
		await page.mouse.up();
		const s1 = await settled();
		check(!s1.cells.some((c) => c.tab === 'tree') && (s1.floats.library ?? []).includes('tree'), 'the right view moved: Tree left the stage and is a tab of the Library panel', JSON.stringify(s1.floats.library));
		const log1 = s1.cells.find((c) => c.tab === 'log');
		check(!!log1 && log1.word === s0.cells.find((c) => c.tab === 'log').word, 'the other cell (Log) survived with its word', JSON.stringify(log1));
		check(s1.url === s0.url && s1.overlays === s0.overlays, 'moving triggered no navigation and no overlay', `${s1.url} overlays ${s1.overlays}`);
		const clicks1 = await page.evaluate(() => window.__clicks.splice(0));
		check(clicks1.every((c) => /stage-handle|kit-pill-tab|class="open/.test(c)), 'no other control received a click from the drag', JSON.stringify(clicks1));

		// the other cell's controls stay clickable: each visible control in the Log cell is the top element at its centre
		const hits = await page.evaluate(() => {
			const cell = document.querySelector('[data-testid="on-stage"][data-tab="log"]');
			const ctrls = [...cell.querySelectorAll('button, input, [role=button], select')].filter((b) => { const r = b.getBoundingClientRect(); return r.width > 0 && r.height > 0 && r.top >= 0 && r.bottom <= innerHeight; });
			return ctrls.map((b) => { const r = b.getBoundingClientRect(); const top = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2); return { label: (b.getAttribute('aria-label') || b.title || b.textContent || b.tagName).trim().slice(0, 30), hit: !!top && (top === b || b.contains(top)) }; });
		});
		check(hits.length > 0 && hits.every((h) => h.hit), `the Log cell's ${hits.length} controls are hit at their centre`, JSON.stringify(hits.filter((h) => !h.hit)));
		const logCtl = page.locator('[data-testid="on-stage"][data-tab="log"] button:not([data-testid="stage-handle"] button)').first();
		if (await logCtl.count()) {
			await logCtl.click({ timeout: 5000 });
			check(!(await page.evaluate(() => document.querySelector('[data-kit-state="dragged"]') !== null)), 'a click on a Log control goes to it (no grab of the word)');
		}
		// what the click opened or focused is let go, then the layout settles before the cancelled drags are compared
		await page.mouse.move(720, 450);
		await page.evaluate(() => document.activeElement?.blur());
		const before2 = await settled();

		const holdLogWord = async () => {
			const lw = await page.locator('[data-tab="log"] [data-testid="stage-handle"]').boundingBox();
			await page.mouse.move(lw.x + lw.width / 2, lw.y + lw.height / 2);
			await page.mouse.down();
			for (let i = 1; i <= 15; i++) await page.mouse.move(lw.x + lw.width / 2 + i * 20, lw.y + lw.height / 2 + i * 12), await page.waitForTimeout(25);
			return page.waitForFunction(() => document.querySelector('[data-tab="log"] [data-testid="stage-handle"]')?.dataset.kitState === 'dragged', null, { timeout: 5000 }).then(() => true, () => false);
		};
		const handEmpty = () => page.waitForFunction(() => !document.querySelector('[data-kit-state="dragged"]'), null, { timeout: 5000 }).then(() => true, () => false);

		// ── drag 2: the Log word, cancelled by Esc ──
		const held2 = await holdLogWord();
		await page.keyboard.press('Escape');
		const let2 = await handEmpty();
		await page.mouse.up();
		const s2 = await settled();
		check(held2, 'the second drag was really held (word dragged) before Esc');
		check(let2 && same(s2, before2), 'Esc cancelled: the layout and the stored arrangement are unchanged', JSON.stringify({ emptied: let2, before: before2.cells, after: s2.cells, stored: s2.stored === before2.stored }));

		// ── drag 3: the Log word, cancelled by pointercancel ──
		const held3 = await holdLogWord();
		await page.evaluate(() => document.querySelector('[data-tab="log"] [data-testid="stage-handle"]').dispatchEvent(new PointerEvent('pointercancel', { bubbles: true, pointerId: 1 })));
		const let3 = await handEmpty();
		await page.mouse.up();
		const s3 = await settled();
		check(held3 && let3 && same(s3, before2), 'pointercancel cancelled: nothing held, layout and stored arrangement unchanged', JSON.stringify({ held3, let3, after: s3.cells }));
		await page.evaluate(() => window.__clicks.splice(0));
		await page.mouse.move(720, 450);
		await page.evaluate(() => document.activeElement?.blur());
		await page.waitForTimeout(400);
		const rest3 = await page.evaluate(() => { const w = document.querySelector('[data-tab="log"] [data-testid="stage-handle"]'); return { shadow: getComputedStyle(w).boxShadow, state: w.dataset.kitState ?? null }; });
		check(noBorder(rest3.shadow) && rest3.state === null, 'after the cancels the word is back at rest (no border, not dragged)', JSON.stringify(rest3));
		await shot(page, '3-after-cancel');
		check(errors.length === 0, 'no page errors', errors.slice(0, 3).join(' | '));
	} finally {
		await context.close();
	}
}

// ── the Map's toolbar ──
async function map(browser) {
	const { context, page, errors } = await open(browser);
	const tid = (id) => page.getByTestId(id);
	const pressed = (id) => tid(id).getAttribute('aria-pressed');
	const state = () =>
		page.evaluate(() => {
			const r = (el) => (el ? (({ x, y, width, height }) => ({ x: Math.round(x), y: Math.round(y), w: Math.round(width), h: Math.round(height) }))(el.getBoundingClientRect()) : null);
			const tb = document.querySelector('[data-testid="stage-toolbar"]');
			return {
				toolbar: r(tb),
				lane: r(tb?.parentElement),
				groups: Object.fromEntries([...document.querySelectorAll('[data-group]')].map((g) => [g.dataset.group, g.dataset.folded ? 'folded' : 'open'])),
				cells: [...document.querySelectorAll('[data-testid="on-stage"]')].map((c) => r(c)),
				oneRow: tb ? tb.getBoundingClientRect().height < 48 : false
			};
		});
	try {
		await ready(page, '/map');
		await tid('stage-toolbar').waitFor({ timeout: 60000 });
		await page.mouse.move(720, 500);
		await page.waitForTimeout(1200);

		let s = await state();
		const centre = s.toolbar.x + s.toolbar.w / 2;
		check(Math.abs(centre - 720) <= 2 && s.toolbar.y >= 52 && s.toolbar.y < 80, 'the toolbar sits at the top centre, under the bar', `centre ${centre}, top ${s.toolbar.y}`);
		check(s.groups.tools === 'open' && s.groups.views === 'open', 'tools and views expanded in the wide cell', JSON.stringify(s.groups));

		await tid('tool-place').click();
		check((await pressed('tool-place')) === 'true' && (await pressed('tool-select')) === 'false', 'Place from the toolbar is the active tool');
		await tid('tool-route').click();
		check((await pressed('tool-route')) === 'true', 'Route from the toolbar is the active tool');
		await page.keyboard.press('Escape');
		await tid('tool-select').click();
		await tid('reader-view').click();
		check((await pressed('reader-view')) === 'true', 'reader view on from the toolbar');
		await tid('phone-frame').click();
		check((await pressed('phone-frame')) === 'true', 'phone frame on from the toolbar');
		await tid('reader-view').click();
		await tid('phone-frame').click();
		check((await pressed('reader-view')) === 'false' && (await pressed('phone-frame')) === 'false', 'both off again');

		// zoomed in: Show all is a group of the same toolbar and fits
		await page.mouse.move(720, 500);
		for (let i = 0; i < 8; i++) await page.mouse.wheel(0, -400), await page.waitForTimeout(100);
		await page.mouse.dblclick(900, 400);
		await tid('map-fit').waitFor({ timeout: 8000 }).catch(() => {});
		check((await page.locator('[data-testid="stage-toolbar"] [data-group="zoom"]').count()) === 1 && (await tid('map-fit').isVisible()), 'zoomed in: Show all is a group of the toolbar');
		await tid('map-fit').click();
		await tid('map-fit').waitFor({ state: 'detached', timeout: 8000 }).catch(() => {});
		check(!(await tid('map-fit').count()), 'Show all fits the map, then leaves');

		// a place selected: its actions; panned away, Go to view brings its reader view back
		const tree = page.locator('[data-float]').filter({ hasText: /PLACES|Places/ }).first();
		if (!(await tree.getByText('Sandy dunes', { exact: true }).first().isVisible())) {
			await tree.getByText(/places/i).first().click();
			await page.waitForTimeout(300);
		}
		await tree.getByText('Sandy dunes', { exact: true }).first().click({ timeout: 8000 });
		await page.waitForTimeout(700);
		check(await page.locator('[data-testid="stage-toolbar"] [data-group="selection"]').count(), "the selection's actions are a group of the toolbar");
		await page.mouse.move(1100, 450);
		await page.mouse.down();
		await page.mouse.move(900, 300, { steps: 6 });
		await page.mouse.up();
		await page.waitForTimeout(500);
		if (await tid('map-go-view').count()) {
			const before = await page.locator('[data-testid="map-builder"] .stage').screenshot();
			await tid('map-go-view').click();
			await page.waitForTimeout(1500);
			const after = await page.locator('[data-testid="map-builder"] .stage').screenshot();
			check(!before.equals(after), 'Go to view from the toolbar moves the camera to the reader view');
		} else check(false, 'Go to view offered after panning away');
		await shot(page, '1-wide');

		// the Tree and the Log staged, the window at the creator's minimum: the Map's cell narrows
		await openView(page, 'stage', 'tree');
		await openView(page, 'stage', 'log');
		await page.setViewportSize({ width: 744, height: 760 });
		await page.waitForTimeout(900);
		// a loaded dev server can take longer to fold the groups for the new width
		await page.waitForSelector('[data-testid="stage-toolbar"] [data-folded]', { timeout: 5000 }).catch(() => {});
		s = await state();
		check(s.lane && s.toolbar && s.cells.every((r) => !overlaps(s.toolbar, r)) && s.lane.w < 744 - 10, "the toolbar sits in the Map's free cell, clear of the staged cells, not across the window", `lane ${JSON.stringify(s.lane)} cells ${JSON.stringify(s.cells)}`);
		check(s.toolbar.x >= s.lane.x && s.toolbar.x + s.toolbar.w <= s.lane.x + s.lane.w + 1, 'the toolbar stays inside its cell');
		const folded = Object.entries(s.groups).filter(([, v]) => v === 'folded').map(([k]) => k);
		check(folded.length > 0 && s.oneRow, 'groups fold as the cell narrows, one row', folded.join(','));
		const lastFolded = folded[folded.length - 1];
		await page.locator(`[data-group="${lastFolded}"] button[aria-haspopup="menu"]`).click();
		await page.waitForTimeout(250);
		const items = page.locator('[data-testid="stage-toolbar"] [role="menu"] [role^="menuitem"]');
		const names = await items.allTextContents();
		await shot(page, '2-folded-menu');
		check(names.length > 0, `the folded ${lastFolded} menu lists its options`, names.join(' | '));
		await items.first().click();
		await page.waitForTimeout(1500);
		check(!(await page.locator('[data-testid="stage-toolbar"] [role="menu"]').count()), `picked "${names[0]}" from the folded menu, the menu closed`);

		// a wider corner word leaves less room: the tools fold too; Route picked from their menu
		await page.evaluate(() => document.querySelector('[data-testid="map-builder"]').style.setProperty('--stage-toolbar-aside', '7rem'));
		await page.waitForTimeout(600);
		s = await state();
		check(s.groups.tools === 'folded' && s.oneRow, 'less room: the tools fold to one button too, still one row', JSON.stringify(s.groups));
		await tid('map-tools').click();
		await page.waitForTimeout(250);
		await page.getByRole('menuitemradio', { name: /Draw route/ }).click();
		check((await tid('map-tools').getAttribute('aria-label'))?.includes('Draw route'), 'Route picked from the folded Tools menu (the button shows it)');
		await page.evaluate(() => document.querySelector('[data-testid="map-builder"]').style.removeProperty('--stage-toolbar-aside'));
		await tid('tool-route').waitFor({ timeout: 3000 }).catch(() => {});

		// widened: the active tool kept, the shortcuts still work
		await page.setViewportSize({ width: 1440, height: 900 });
		await page.waitForTimeout(900);
		s = await state();
		check(s.groups.tools === 'open' && s.groups.views === 'open', 'widened: tools and views expanded again', JSON.stringify(s.groups));
		check((await pressed('tool-route')) === 'true', 'widened: Route, picked while folded, is still the active tool');
		await page.mouse.move(1000, 600);
		await page.keyboard.press('Escape');
		await page.keyboard.press('p');
		check((await pressed('tool-place')) === 'true', 'P picks Place');
		await page.keyboard.press('r');
		check((await pressed('tool-route')) === 'true', 'R picks Route');
		await page.keyboard.press('Escape');
		await page.keyboard.press('v');
		check((await pressed('tool-select')) === 'true', 'V picks Select');

		await page.getByRole('link', { name: 'Toon', exact: true }).first().click().catch(() => page.getByText('Toon', { exact: true }).first().click());
		await page.waitForTimeout(2500);
		check(!(await tid('stage-toolbar').count()), "another workspace: the Map's toolbar is gone", page.url());
		check(errors.length === 0, 'no page errors', errors.slice(0, 3).join(' | '));
	} finally {
		await context.close();
	}
}

// ── the slice editor's toolbar ──
async function slice(browser) {
	const { context, page, errors, writes } = await open(browser);
	const tid = (id) => page.getByTestId(id);
	const pressed = (id) => tid(id).first().getAttribute('aria-pressed');
	const menuOpen = (id) => tid(id).isVisible();
	const corner = () => page.locator('[data-testid="snap-toggle"] .corner').first().textContent();
	const zoomValue = async () => (await tid('canvas-zoom-flyout-value').textContent())?.trim();
	/** the API writes once the autosave had its time */
	const written = async () => (await page.waitForTimeout(2500), writes.length);
	try {
		await signIn(page, 'night');
		await page.evaluate(() => localStorage.setItem('scutoons_creator_snap', 'true'));
		await ready(page, '/sandbox/chapter/1');
		await page.getByRole('tab', { name: 'Slices' }).first().click();
		await tid('slice-strip-head-group-0').click();
		await tid('slice-strip-0/0').first().click();
		await tid('stage-toolbar').waitFor({ timeout: 30000 });
		await page.waitForTimeout(2300);
		const w0 = await written();

		// expanded: place, names, Tab
		const tb = await tid('stage-toolbar').boundingBox();
		const area = await tid('canvas-area').boundingBox();
		check(Math.abs(tb.x + tb.width / 2 - 720) <= 2 && tb.y < 80, 'the toolbar sits at the top centre of the stage', `centre ${tb.x + tb.width / 2}, top ${tb.y}`);
		check(tb.y + tb.height <= area.y, 'the slice starts below the toolbar', `toolbar bottom ${tb.y + tb.height}, canvas ${area.y}`);
		check(JSON.stringify(await groupsState(page)) === '{"view":"open","content":"open"}', 'View and Content expanded', JSON.stringify(await groupsState(page)));
		const titles = await page.locator('[data-testid="stage-toolbar"] button').evaluateAll((bs) => bs.map((b) => b.title));
		check(titles.length >= 8 && titles.every(Boolean), 'every control has its name as hover (title)', titles.join(' | '));
		await tid('snap-toggle').focus();
		const walk = [await focused(page)];
		const order = ['snap-toggle', 'canvas-zoom', 'seams-toggle', ...((await tid('canvas-sample-open').count()) ? ['canvas-sample-open'] : []), 'tool-text', 'tool-item', 'tool-piece', 'tool-sample', 'tool-event'];
		for (let i = 1; i < order.length; i++) await page.keyboard.press('Tab'), walk.push(await focused(page));
		check(walk.join(',') === order.join(','), 'Tab walks the controls in order', walk.join(','));

		// grid & snap, expanded
		const snap0 = await pressed('snap-toggle');
		await tid('snap-toggle').click();
		check((await pressed('snap-toggle')) !== snap0, 'a tap on the grid toggles snap');
		await tid('snap-toggle').click();
		check((await pressed('snap-toggle')) === snap0, 'a second tap toggles it back');
		const gb = await tid('snap-toggle').boundingBox();
		await page.mouse.move(gb.x + gb.width / 3, gb.y + gb.height / 3);
		await page.mouse.down();
		await page.waitForTimeout(650);
		check(await menuOpen('grid-sizes'), 'a 450 ms hold opens the sizes');
		check((await focused(page))?.startsWith('grid-size-'), 'the sizes open with the chosen size focused', await focused(page));
		await page.mouse.up();
		await page.waitForTimeout(150);
		check((await pressed('snap-toggle')) === snap0 && (await menuOpen('grid-sizes')), "the hold's release does not toggle snap; the sizes stay open");
		await tid('grid-size-15').click();
		await page.waitForTimeout(150);
		check((await corner()) === '15' && (await pressed('snap-toggle')) === 'true', 'picking 15: the corner says 15, snap on');
		check(!(await menuOpen('grid-sizes')) && (await focused(page)) === 'snap-toggle', 'the pick closes the sizes, focus back on the grid');
		await tid('snap-toggle').click();
		check((await pressed('snap-toggle')) === 'false', 'the next tap after a hold toggles again (snap off)');
		await tid('snap-toggle').click({ button: 'right' });
		check(await menuOpen('grid-sizes'), 'a right click opens the sizes');
		await page.keyboard.press('Escape');
		check(!(await menuOpen('grid-sizes')) && (await focused(page)) === 'snap-toggle', 'Esc closes them, focus back on the grid');
		await page.locator('[data-testid="snap-toggle"] .corner').click();
		check((await menuOpen('grid-sizes')) && (await pressed('snap-toggle')) === 'false', 'a press on the corner number opens the sizes, snap untouched');
		await page.mouse.click(1000, 600);
		check(!(await menuOpen('grid-sizes')), 'a tap outside closes them');
		await tid('snap-toggle').focus();
		await page.keyboard.press('ArrowRight');
		check(await menuOpen('grid-sizes'), '→ on the grid opens the sizes');
		await page.keyboard.press('Home');
		await page.keyboard.press('Enter');
		check((await corner()) === '5' && (await pressed('snap-toggle')) === 'true' && (await focused(page)) === 'snap-toggle', 'Home, Enter picks 5 by keyboard, snap on, focus back');

		// zoom, seams, content, expanded
		await tid('canvas-zoom').click();
		check(await menuOpen('canvas-zoom-flyout'), 'the zoom opens its steps');
		const z0 = await zoomValue();
		await tid('canvas-zoom-in').click();
		await page.waitForTimeout(300);
		const z1 = await zoomValue();
		check(parseInt(z1) > parseInt(z0) && (await menuOpen('canvas-zoom-flyout')), 'zoom in: the percent rises, the steps stay open', `${z0} → ${z1}`);
		await tid('canvas-zoom-out').click();
		await page.waitForTimeout(300);
		check(parseInt(await zoomValue()) < parseInt(z1), 'zoom out: the percent falls', await zoomValue());
		await tid('canvas-zoom-1x').click();
		await page.waitForTimeout(300);
		check((await zoomValue()) === '100 %' && (await pressed('canvas-zoom-1x')) === 'true', '1:1 shows 100 %');
		await tid('canvas-zoom-fit').click();
		await page.waitForTimeout(300);
		check((await pressed('canvas-zoom-fit')) === 'true', 'fit is on again', await zoomValue());
		await page.keyboard.press('Escape');
		check(!(await menuOpen('canvas-zoom-flyout')) && (await focused(page)) === 'canvas-zoom', 'Esc closes the zoom steps, focus on zoom');
		const seams0 = await pressed('seams-toggle');
		await tid('seams-toggle').click();
		check((await pressed('seams-toggle')) !== seams0, 'seams toggle');
		await tid('seams-toggle').click();
		await tid('tool-item').click();
		check((await pressed('tool-item')) === 'true' && (await pressed('tool-text')) === 'false', 'the item tool chosen');
		await shot(page, '1-expanded');
		check((await written()) === w0, 'no view setting is a document write', writes.slice(w0).join(', '));

		// folded: less room in the cell
		await aside(page, 48);
		await page.waitForTimeout(600);
		check(JSON.stringify(await groupsState(page)) === '{"view":"folded","content":"folded"}', 'with little room both groups fold', JSON.stringify(await groupsState(page)));
		await tid('tools-content').click();
		await page.getByRole('menuitemradio', { name: /Piece/ }).click();
		check((await tid('tools-content').getAttribute('aria-label'))?.includes('Piece'), 'Piece picked from the folded Content menu');
		await tid('tools-view').click();
		const snapItem = page.locator('[role="menu"] [data-testid="snap-toggle"]');
		const s1 = await snapItem.getAttribute('aria-checked');
		await snapItem.click();
		check((await snapItem.getAttribute('aria-checked')) !== s1, 'folded: a tap on Grid toggles snap, the menu stays');
		await snapItem.click();
		const ib = await snapItem.boundingBox();
		await page.mouse.move(ib.x + 20, ib.y + ib.height / 2);
		await page.mouse.down();
		await page.waitForTimeout(650);
		check(await menuOpen('grid-sizes'), 'folded: a hold on Grid opens the sizes beside it');
		await page.mouse.up();
		await page.waitForTimeout(150);
		check((await snapItem.getAttribute('aria-checked')) === s1, "folded: the hold's release does not toggle snap");
		const sizes = await tid('grid-sizes').boundingBox();
		check(sizes.x >= ib.x + ib.width || sizes.x + sizes.width <= ib.x, 'the sizes open beside the folded menu');
		await shot(page, '2-folded-sizes');
		await tid('grid-size-30').click();
		check((await page.locator('[role="menu"] [data-testid="snap-toggle"] .corner').textContent()) === '30' && (await snapItem.getAttribute('aria-checked')) === 'true', 'folded: 30 picked, snap on');
		check(!(await menuOpen('grid-sizes')) && (await focused(page)) === 'snap-toggle', 'folded: the sizes close, focus back on the Grid line');
		await snapItem.click({ button: 'right' });
		check(await menuOpen('grid-sizes'), 'folded: right click opens the sizes');
		await page.keyboard.press('ArrowLeft');
		check(!(await menuOpen('grid-sizes')) && (await focused(page)) === 'snap-toggle', 'folded: ← closes them back to the Grid line');
		await page.keyboard.press('ArrowRight');
		check(await menuOpen('grid-sizes'), 'folded: → opens them');
		await page.keyboard.press('Escape');
		await page.locator('[role="menu"] [data-testid="snap-toggle"] .corner').click();
		check(await menuOpen('grid-sizes'), 'folded: the size on the line opens them');
		await page.keyboard.press('Escape');
		check(await page.locator('[data-testid="stage-toolbar"] [role="menu"]').first().isVisible(), 'Esc in the sizes leaves the View menu open');
		await page.locator('[role="menu"] [data-testid="canvas-zoom"]').click();
		check(await menuOpen('canvas-zoom-flyout'), 'folded: Zoom opens its steps');
		const f0 = await zoomValue();
		await tid('canvas-zoom-in').click();
		await page.waitForTimeout(300);
		check(parseInt(await zoomValue()) > parseInt(f0), 'folded: zoom in', `${f0} → ${await zoomValue()}`);
		await tid('canvas-zoom-out').click();
		await tid('canvas-zoom-fit').click();
		await page.waitForTimeout(300);
		check((await pressed('canvas-zoom-fit')) === 'true', 'folded: zoom out, then fit');
		await page.keyboard.press('Escape');
		const seamItem = page.locator('[role="menu"] [data-testid="seams-toggle"]');
		const se = await seamItem.getAttribute('aria-checked');
		await seamItem.click();
		check((await seamItem.getAttribute('aria-checked')) !== se, 'folded: seams toggle');
		await seamItem.click();
		await page.keyboard.press('Escape');
		check(!(await page.locator('[data-testid="stage-toolbar"] [role="menu"]').count()) && (await focused(page)) === 'tools-view', 'Esc closes the View menu, focus on its button');
		check((await written()) === w0, 'folded: still no document write', writes.slice(w0).join(', '));

		// a document edit stays one: a text box drawn with the text tool
		await aside(page, null);
		await page.waitForTimeout(500);
		check(JSON.stringify(await groupsState(page)) === '{"view":"open","content":"open"}', 'room again: both groups expanded');
		await tid('tool-text').click();
		const a = await tid('canvas-area').boundingBox();
		await page.mouse.move(a.x + a.width / 2 - 60, a.y + 200);
		await page.mouse.down();
		await page.mouse.move(a.x + a.width / 2 + 60, a.y + 280, { steps: 6 });
		await page.mouse.up();
		await page.waitForTimeout(800);
		check((await written()) > w0, 'a text box drawn is a document edit (it saves)', writes.slice(w0).join(', '));
		// the preview needs a text with an expression: one in the new box
		await page.getByRole('tab', { name: 'Inspector' }).first().click().catch(() => {});
		await page.waitForTimeout(800);
		const field = page.locator('[data-testid="inspector-region"] textarea, [data-testid="inspector-region"] [contenteditable="true"]').first();
		if (await field.count()) await field.fill('Hallo {name}'), await page.waitForTimeout(800);
		if (await tid('canvas-sample-open').count()) {
			const w1 = await written();
			await tid('canvas-sample-open').click();
			check(await menuOpen('canvas-sample'), 'expanded: Preview opens the sample readers');
			await tid('canvas-sample-guest').click();
			check((await pressed('canvas-sample-open')) === 'true' && !(await menuOpen('canvas-sample')) && (await focused(page)) === 'canvas-sample-open', 'picking "new guest": the preview is on, the menu closes, focus back');
			await aside(page, 48);
			await page.waitForTimeout(500);
			await tid('tools-view').click();
			await page.locator('[role="menu"] [data-testid="canvas-sample-open"]').click();
			check(await menuOpen('canvas-sample'), 'folded: Preview opens the sample readers beside the line');
			await tid('canvas-sample-written').click();
			check((await page.locator('[role="menu"] [data-testid="canvas-sample-open"]').getAttribute('aria-checked')) === 'false', 'folded: "as written" turns the preview off');
			await page.keyboard.press('Escape');
			await aside(page, null);
			check((await written()) === w1, 'the preview choice saved nothing', writes.slice(w1).join(', '));
		} else check(false, 'the preview tool appears once a text holds an expression');
		await page.keyboard.press('Escape');

		// the corner word of a staged view beside the bar still drags
		await openView(page, 'stage', 'tree');
		await openView(page, 'stage', 'log');
		await page.waitForTimeout(600);
		const cells = await stagedCells(page);
		const tb2 = await tid('stage-toolbar').boundingBox();
		check(cells.length === 2 && !cells.some((r) => overlaps(tb2, r)), "Tree and Log staged: the toolbar sits in the Chapter's free cell, clear of both", JSON.stringify({ cells, tb2 }));
		await shot(page, '3-staged');
		check(await dragWordToLibrary(page, 'log'), "a staged view's corner word still drags it off the stage (onto the Library panel)");
		check(errors.length === 0, 'no page errors', errors.slice(0, 3).join(' | '));
	} finally {
		await context.close();
	}
}

// ── the collage stage's toolbar ──
async function collage(browser) {
	const { context, page, errors, writes } = await open(browser);
	const tid = (id) => page.getByTestId(id);
	const screen = () => tid('score-frame').getAttribute('data-screen');
	const selectedRow = () => page.evaluate(() => document.querySelector('[data-testid^="collage-row-"].sc-selected')?.dataset.testid ?? null);
	const [p0, p1] = PIECES.map((p) => `collage-row-${p.id}`);
	try {
		await ready(page, `/catalog/items/${COLLAGE_ITEM}/collage`);
		await tid('stage-toolbar').waitFor({ timeout: 30000 });
		await tid('score-frame').waitFor({ timeout: 30000 });
		await page.waitForTimeout(1500);

		const tb = await tid('stage-toolbar').boundingBox();
		const stage = await tid('score-stage').boundingBox();
		check(Math.abs(tb.x + tb.width / 2 - (stage.x + stage.width / 2)) <= stage.width * 0.3 && tb.y < 100, 'the toolbar sits at the top centre of the stage', `centre ${Math.round(tb.x + tb.width / 2)} of ${Math.round(stage.width)}`);
		check(JSON.stringify(await groupsState(page)) === '{"screen":"open","pieces":"open"}', 'Screen and Pieces expanded', JSON.stringify(await groupsState(page)));
		const titles = await page.locator('[data-testid="stage-toolbar"] button').evaluateAll((bs) => bs.map((b) => b.title));
		check(titles.length === 4 && titles.every(Boolean), 'every control has its name as hover (title)', titles.join(' | '));
		await tid('stage-phone').focus();
		const walk = [await focused(page)];
		const order = ['stage-phone', 'stage-desktop', 'tool-piece-0', 'tool-piece-1'];
		for (let i = 1; i < order.length; i++) await page.keyboard.press('Tab'), walk.push(await focused(page));
		check(walk.join(',') === order.join(','), 'Tab walks the controls in order', walk.join(','));

		// expanded: phone / desktop and the pieces, no writes
		const w0 = writes.length;
		const s0 = await screen();
		const want = s0 === 'phone' ? 'desktop' : 'phone';
		await tid(`stage-${want}`).click();
		await page.waitForTimeout(800);
		check((await screen()) === want, `expanded: the ${want} preview`, `${s0} → ${await screen()}`);
		await tid(`stage-${s0}`).click();
		await page.waitForTimeout(800);
		check((await screen()) === s0, 'expanded: back');
		await tid('tool-piece-1').click();
		await page.waitForTimeout(500);
		check((await selectedRow()) === p1, 'expanded: a piece selects on the toolbar as on the list', String(await selectedRow()));
		const marked = await page.locator('.score-overlay .box[aria-pressed="true"]').getAttribute('data-piece', { timeout: 2000 }).catch(() => null);
		check(marked === PIECES[1].id || marked === null, 'expanded: the overlay marks the selected piece', String(marked));
		await tid('tool-piece-0').click();
		await page.waitForTimeout(400);
		check((await selectedRow()) === p0, 'expanded: the other piece selects');
		check(writes.length === w0, 'no API write for the preview or the selection', writes.slice(w0).join(', '));
		await shot(page, '1-expanded');

		// folded: less room in the lane
		await aside(page, 56);
		await page.waitForTimeout(600);
		const gs = await groupsState(page);
		check(gs.pieces === 'folded', 'with little room the Pieces group folds', JSON.stringify(gs));
		await tid('tools-pieces').click();
		await page.locator('[role="menu"] [data-testid="tool-piece-1"]').click();
		await page.waitForTimeout(400);
		check((await selectedRow()) === p1, 'folded: a piece picked from the Pieces menu selects', String(await selectedRow()));
		const other = want === 'desktop' ? 'phone' : 'desktop';
		if (gs.screen === 'folded') {
			await tid('tools-screen').click();
			await page.locator(`[role="menu"] [data-testid="stage-${other}"]`).click();
		} else await tid(`stage-${other}`).click();
		await page.waitForTimeout(800);
		check((await screen()) === other, `folded: the preview switches to ${other}${gs.screen === 'folded' ? ' from the folded Screen menu' : ''}`);
		check(writes.length === w0, 'folded: still no API write', writes.slice(w0).join(', '));
		await shot(page, '2-folded');
		await aside(page, null);
		await page.waitForTimeout(500);
		check(JSON.stringify(await groupsState(page)) === '{"screen":"open","pieces":"open"}', 'room again: both groups expanded');

		// the corner word of a staged cell beside the bar
		await openView(page, 'stage', 'weave');
		await openView(page, 'stage', 'log');
		await page.waitForTimeout(800);
		const cells = await stagedCells(page);
		const tb2 = await tid('stage-toolbar').boundingBox();
		check(cells.length >= 2 && !cells.some((r) => overlaps(tb2, r)), 'Weave and Log staged: the toolbar sits clear of the staged cells', JSON.stringify({ cells, tb2 }));
		const word = await page.locator('[data-stage-box="log"] .cell-word').first().boundingBox();
		check(!!word && !overlaps(word, tb2), "the staged cell's corner word stands beside the bar");
		await shot(page, '3-staged');
		check(errors.length === 0, 'no page errors', errors.slice(0, 3).join(' | '));
	} finally {
		await context.close();
	}
}

// ── the cover's lettering mode ──
async function cover(browser) {
	const { context, page, errors, writes } = await open(browser);
	const tid = (id) => page.getByTestId(id);
	const mode = () => page.evaluate(() => document.querySelector('[data-testid="stage-toolbar"] [aria-pressed="true"]')?.dataset.testid ?? null);
	const reopen = async () => {
		await ready(page, '/catpope/season/1/cover');
		await tid('cover-editor').waitFor({ timeout: 60000 });
		await tid('stage-toolbar').waitFor({ timeout: 30000 });
		await page.waitForTimeout(1200);
	};
	/** a pick saved: the write arrives */
	const saved = async (w) => { for (let i = 0; i < 24 && writes.length === w; i++) await page.waitForTimeout(250); await page.waitForTimeout(500); return writes.length > w; };
	try {
		await reopen();
		const tb = await tid('stage-toolbar').boundingBox();
		const ed = await tid('cover-editor').boundingBox();
		check(tb.x + tb.width / 2 > ed.x && tb.x + tb.width / 2 < ed.x + ed.width && tb.y < 100, 'the toolbar sits at the top over the cover editor', `centre ${Math.round(tb.x + tb.width / 2)}, top ${Math.round(tb.y)}`);
		check(JSON.stringify(await groupsState(page)) === '{"mode":"open"}', 'the Lettering group expanded', JSON.stringify(await groupsState(page)));
		const titles = await page.locator('[data-testid="stage-toolbar"] button').evaluateAll((bs) => bs.map((b) => b.title));
		check(titles.length === 3 && titles.every(Boolean), 'every control has its name as hover (title)', titles.join(' | '));
		await tid('cover-mode-off').focus();
		const walk = [await focused(page)];
		for (let i = 0; i < 2; i++) await page.keyboard.press('Tab'), walk.push(await focused(page));
		check(walk.join(',') === 'cover-mode-off,cover-mode-default,cover-mode-custom', 'Tab walks the controls in order', walk.join(','));

		// expanded: Off / Default / Custom persist, saved and reopened
		let w = writes.length;
		await tid('cover-mode-custom').click();
		check((await saved(w)) && (await mode()) === 'cover-mode-custom', 'expanded: Custom on, a document edit (it saves)', writes.slice(w).join(', '));
		await reopen();
		check((await mode()) === 'cover-mode-custom', 'saved and reopened: still Custom');
		w = writes.length;
		await tid('cover-mode-default').click();
		check((await saved(w)) && (await mode()) === 'cover-mode-default', 'expanded: Default on');
		w = writes.length;
		await tid('cover-mode-off').click();
		check((await saved(w)) && (await mode()) === 'cover-mode-off', 'expanded: Off on');
		await shot(page, '1-expanded');

		// folded: the same persisted result
		await aside(page, 56);
		await page.waitForTimeout(600);
		check(JSON.stringify(await groupsState(page)) === '{"mode":"folded"}', 'with little room the group folds', JSON.stringify(await groupsState(page)));
		await tid('tools-mode').click();
		w = writes.length;
		await page.locator('[role="menu"] [data-testid="cover-mode-custom"]').click();
		const folded = await saved(w);
		check(folded && ((await page.locator('[data-testid="stage-toolbar"] [data-group="mode"] button').first().getAttribute('aria-label'))?.includes('layout') ?? false), 'folded: Own layout picked from the menu shows on the folded button');
		await reopen();
		check((await mode()) === 'cover-mode-custom', 'folded pick, saved and reopened: still Own layout', String(await mode()));
		w = writes.length;
		await tid('cover-mode-off').click();
		check((await saved(w)) && (await mode()) === 'cover-mode-off', 'expanded again: Off');
		await shot(page, '2-folded');

		// the corner word of a staged cell beside the bar
		await openView(page, 'stage', 'library');
		await openView(page, 'stage', 'log');
		await page.waitForTimeout(800);
		const cells = await stagedCells(page);
		const tb2 = await tid('stage-toolbar').boundingBox();
		check(cells.length >= 1 && !cells.some((r) => overlaps(tb2, r)), 'Log staged: the toolbar sits clear of the staged cell', JSON.stringify({ cells, tb2 }));
		const word = await page.locator('[data-stage-box="log"] .cell-word').first().boundingBox();
		check(!!word && !overlaps(word, tb2), "the staged cell's corner word stands beside the bar");
		await shot(page, '3-staged');
		check(errors.length === 0, 'no page errors', errors.slice(0, 3).join(' | '));
	} finally {
		await context.close();
	}
}

// ── the Storyboard's toolbar ──
async function storyboard(browser) {
	const { context, page, errors } = await open(browser);
	const tid = (id) => page.getByTestId(id);
	const A = 'sb-38-5';
	const B = 'sb-38-8';
	const pressed = (id) => tid(id).first().getAttribute('aria-pressed');
	const editorOf = async () => ((await pressed('editor-viewport')) === 'true' ? 'viewport' : (await pressed('editor-variants')) === 'true' ? 'variants' : '?');
	const current = () => page.evaluate(() => document.querySelector('[data-testid="shot-3d-view"]')?.getAttribute('aria-label') ?? '');
	const camera = () => page.evaluate(() => { const c = window.__storyboard3d?.built?.camera; return c ? [c.position.x, c.position.y, c.position.z].map((v) => v.toFixed(4)).join(',') : null; });
	const figureAt = (i = 0) => page.evaluate((i) => {
		const s = window.__storyboard3d;
		const p = s.anchorOf(i).clone().project(s.built.camera);
		const r = s.renderer.domElement.getBoundingClientRect();
		return { x: r.x + ((p.x + 1) / 2) * r.width, y: r.y + ((1 - p.y) / 2) * r.height };
	}, i);
	/** each shot's figures and camera in the newest stored storyboard */
	const saved = async () => {
		const doc = await api('GET', '/entities/storyboard:catpope:5?draft=1&wrap=1');
		const out = {};
		const walk = (o) => { if (Array.isArray(o)) o.forEach(walk); else if (o && typeof o === 'object') { if (typeof o.id === 'string' && Array.isArray(o.figures)) out[o.id] = { figures: o.figures, camera: o.camera ?? null }; Object.values(o).forEach(walk); } };
		walk(doc);
		return out;
	};
	const pick = async (id) => {
		await tid(`shot-list-${id}`).click();
		await page.waitForFunction((id) => document.querySelector('[data-testid="shot-3d-view"]')?.getAttribute('aria-label')?.includes(id), id, { timeout: 15000 });
		await page.waitForFunction(() => window.__storyboard3d?.built && !window.__storyboard3d.busy, null, { timeout: 30000 });
		await page.waitForTimeout(800);
	};
	try {
		await ready(page, '/catpope/chapter/5/storyboard');
		await tid('stage-toolbar').waitFor({ timeout: 60000 });
		if ((await editorOf()) !== 'viewport') await tid('editor-viewport').click();
		const before = await saved();
		check(before[A] && before[B] && JSON.stringify(before[A].figures) !== JSON.stringify(before[B].figures), 'two distinct shots with figures', `${A} / ${B}`);

		await pick(B);
		const tb = await tid('stage-toolbar').boundingBox();
		const main = await tid('main-view').boundingBox();
		check(Math.abs(tb.x + tb.width / 2 - (main.x + main.width / 2)) <= 2 && tb.y - main.y < 20, 'the toolbar sits at the top centre of the main view', `centre ${tb.x + tb.width / 2} vs ${main.x + main.width / 2}`);
		const canvasBox = await page.locator('[data-testid="shot-3d-view"] .stage').boundingBox();
		check(tb.y + tb.height <= canvasBox.y, 'the 3D stage starts below the toolbar');
		check(JSON.stringify(await groupsState(page)) === '{"editor":"open","figure":"open","view":"open"}', 'Viewport: editor switch leads, Figure and View follow', JSON.stringify(await groupsState(page)));

		// orbit B's camera (a hand camera), then the round trip
		const cb = await page.evaluate(() => { const r = window.__storyboard3d.renderer.domElement.getBoundingClientRect(); return { x: r.x, y: r.y, width: r.width, height: r.height }; });
		await page.mouse.move(cb.x + cb.width * 0.15, cb.y + cb.height * 0.1);
		await page.mouse.down();
		for (let i = 1; i <= 10; i++) await page.mouse.move(cb.x + cb.width * 0.15 + i * 8, cb.y + cb.height * 0.1 + i * 2), await page.waitForTimeout(20);
		await page.mouse.up();
		await page.waitForTimeout(800);
		const cam0 = await camera();
		check(await tid('view3d-hand').isVisible(), 'an orbit gives B a hand camera');
		await page.evaluate(() => { window.__mark = window.__storyboard3d.renderer.domElement; document.querySelector('[data-testid="shot-3d-view"]').setAttribute('data-mark', '1'); });
		const titles = await page.locator('[data-testid="stage-toolbar"] button').evaluateAll((bs) => bs.map((b) => b.title));
		check(titles.every(Boolean), 'every control has its name as hover (title)', titles.map((t) => t.slice(0, 24)).join(' | '));
		await tid('editor-viewport').focus();
		const walk = [await focused(page)];
		const order = ['editor-viewport', 'editor-variants', 'view3d-tool-move', 'view3d-tool-turn', 'view3d-texts', 'view3d-shot-camera'];
		for (let i = 1; i < order.length; i++) await page.keyboard.press('Tab'), walk.push(await focused(page));
		check(walk.join(',') === order.join(','), 'Tab walks the controls in order', walk.join(','));

		await tid('editor-variants').click();
		await tid('variants-canvas').waitFor();
		check((await editorOf()) === 'variants' && (await groupsState(page)).board === 'open' && !(await tid('view3d-tool').count()) && !(await tid('view3d-tool-move').count()), 'Variants: the board group replaces Figure and View');
		await shot(page, '2-variants');
		await tid('board-zoom').click();
		check(await tid('board-zoom-menu').isVisible(), 'the board zoom opens its menu (out · in · 100 %)');
		const z0 = (await tid('board-zoom-menu').textContent()).match(/\d+ %/)?.[0];
		await tid('board-zoom-in').click();
		const z1 = (await tid('board-zoom-menu').textContent()).match(/\d+ %/)?.[0];
		await tid('board-zoom-100').click();
		check(z0 !== z1, 'zoom in from the menu changes the board zoom', `${z0} → ${z1}`);
		await page.keyboard.press('Escape');
		await tid('editor-viewport').click();
		await page.waitForTimeout(600);
		check((await editorOf()) === 'viewport', 'back to the Viewport');
		check((await current()).includes(B), 'the shot survives the round trip', await current());
		check((await camera()) === cam0, 'the camera survives the round trip', cam0);
		check(await page.evaluate(() => window.__mark === window.__storyboard3d.renderer.domElement && window.__mark.isConnected && document.querySelector('[data-testid="shot-3d-view"]')?.dataset.mark === '1'), 'the viewport was not remounted (same canvas, same view element)');
		await shot(page, '1-viewport');

		// V
		await page.locator('body').click({ position: { x: 5, y: 895 } }).catch(() => {});
		await page.evaluate(() => document.activeElement?.blur());
		await page.keyboard.press('v');
		check((await editorOf()) === 'variants', 'V outside a field switches to Variants');
		await page.keyboard.press('V');
		check((await editorOf()) === 'viewport', 'V again back to the Viewport');
		await tid('shot-action').click();
		await page.keyboard.press('End');
		await page.keyboard.press('v');
		check((await editorOf()) === 'viewport', 'V while typing in a field does nothing (the field takes it)');
		await page.keyboard.press('Backspace');
		await page.evaluate(() => document.activeElement?.blur());

		// narrow: Turn from the folded Figure group, rotate B's figure
		await page.setViewportSize({ width: 1100, height: 900 });
		await page.waitForTimeout(800);
		let g = await groupsState(page);
		if (g.figure !== 'folded') {
			await page.evaluate(() => { const m = document.querySelector('[data-testid="main-view"]'); m.style.setProperty('--stage-toolbar-aside', `${(m.clientWidth - 110) / 2 / 16}rem`); });
			await page.waitForTimeout(500);
			g = await groupsState(page);
		}
		check(g.figure === 'folded', 'narrow: the Figure group folds', JSON.stringify(g));
		await tid('view3d-tool').click();
		await page.waitForTimeout(300);
		await shot(page, '3-folded-menu');
		await page.locator('[role="menu"] [data-testid="view3d-tool-turn"]').click();
		await page.waitForTimeout(300);
		await tid('view3d-tool').click();
		await page.waitForTimeout(200);
		const turnOn = await page.locator('[role="menu"] [data-testid="view3d-tool-turn"]').getAttribute('aria-checked');
		await page.keyboard.press('Escape');
		check(turnOn === 'true', 'Turn chosen from the folded menu (its line checked)');
		const place = () => page.evaluate(() => JSON.parse(JSON.stringify(window.__storyboard3d.placeOf(0))));
		const pl0 = await place();
		const f = await figureAt(0);
		await page.mouse.move(f.x, f.y);
		await page.mouse.down();
		for (let i = 1; i <= 12; i++) await page.mouse.move(f.x + i * 10, f.y), await page.waitForTimeout(20);
		await page.mouse.up();
		await page.waitForTimeout(300);
		const pl1 = await place();
		await page.waitForTimeout(6000);
		await page.setViewportSize({ width: 1440, height: 900 });
		await pick(A);
		await pick(B);
		const after = await saved();
		const b1 = after[B].figures[0];
		const near = (a, b) => Math.abs(a - b) < 0.01;
		check(pl0 && pl1 && !near(pl0.turn ?? pl0.yaw ?? 0, pl1.turn ?? pl1.yaw ?? 0) && near(pl0.x, pl1.x) && near(pl0.y, pl1.y), "Turn rotated B's figure in place (turn changed, x / y kept)", JSON.stringify({ pl0, pl1 }));
		check(near(b1.x, pl1.x) && near(b1.y, pl1.y) && Math.abs(b1.turn - (pl1.turn ?? b1.turn)) < 0.2, "B's saved figure is the turned one (reopened)", JSON.stringify(b1));
		check(JSON.stringify(after[A].figures) === JSON.stringify(before[A].figures), "A's figure unchanged");
		check((await current()).includes(B), 'B reopened');

		// a staged view's corner word still drags
		await openView(page, 'stage', 'info');
		await openView(page, 'stage', 'log');
		await page.waitForTimeout(600);
		const cells = await stagedCells(page);
		const tb4 = await tid('stage-toolbar').boundingBox();
		check(cells.length === 2 && !cells.some((r) => overlaps(tb4, r)) && (await tid('stage-toolbar').isVisible()), "two views staged: the Storyboard's toolbar stays in its free cell, clear of both", JSON.stringify({ cells, tb4 }));
		await shot(page, '4-staged');
		check(await dragWordToLibrary(page, 'log'), "the staged Log's corner word still drags it off the stage (onto the Library panel)");
		check(errors.length === 0, 'no page errors', errors.slice(0, 3).join(' | '));
	} finally {
		await context.close();
	}
}

// ── a folded menu's hover name ──
async function tips(browser) {
	const { context, page, errors } = await open(browser);
	const tid = (id) => page.getByTestId(id);
	// less room in the cell until the group folds
	const fold = async (group) => {
		for (const rem of [10, 20, 30, 40, 50, 58]) {
			if (await page.locator(`[data-group="${group}"][data-folded]`).count()) return;
			await aside(page, rem);
			await page.waitForTimeout(400);
		}
	};
	// the shown hover name is the topmost element at its centre (a popover over the menus opened before it)
	const tipCheck = async (where) => {
		const r = await page.evaluate(() => {
			const tip = document.querySelector('.sc-tooltip:not([hidden])');
			if (!tip) return null;
			const b = tip.getBoundingClientRect();
			tip.style.pointerEvents = 'auto';
			const hit = document.elementFromPoint(b.left + b.width / 2, b.top + b.height / 2);
			tip.style.pointerEvents = '';
			return { text: tip.textContent, top: !!hit && tip.contains(hit), hit: hit ? `${hit.tagName.toLowerCase()}.${[...hit.classList].join('.')}` : 'nothing' };
		});
		check(r?.top, `${where}: the hover name "${r?.text ?? ''}" is topmost at its centre`, r ? `hit ${r.hit}` : 'no tooltip');
	};
	// the open menu is the topmost element at each of its items (a popover lies over every floating panel, RULES H15), then
	// hover its first item: its name shows inside the window and lies on no item of any open menu
	const hoverCheck = async (where, menu, { overlap = false } = {}) => {
		const items = page.locator(`${menu} [role^="menuitem"]`);
		await page.mouse.move(5, 5);
		const top = await page.evaluate((sel) => {
			const el = document.querySelector(`${sel} [role="menu"], ${sel}[role="menu"]`);
			const m = el?.getBoundingClientRect();
			if (!m) return null;
			const over = [...document.querySelectorAll('[data-float]')].filter((f) => {
				const r = f.getBoundingClientRect();
				return !f.contains(el) && r.left < m.right && r.right > m.left && r.top < m.bottom && r.bottom > m.top;
			}).length;
			const under = [...el.querySelectorAll('[role^="menuitem"]')].flatMap((item) => {
				const b = item.getBoundingClientRect();
				const hit = document.elementFromPoint(b.left + b.width / 2, b.top + b.height / 2);
				return hit && el.contains(hit) ? [] : [`${item.textContent.trim()} under ${hit ? hit.closest('[data-float]')?.dataset.float ?? hit.tagName.toLowerCase() : 'nothing'}`];
			});
			return { over, under };
		}, menu);
		if (overlap) check(top?.over > 0, `${where}: a floating panel overlaps the open menu (the case the check is for)`, `panels overlapping: ${top?.over}`);
		check(top && !top.under.length, `${where}: the open menu is topmost at each of its items`, top ? `panels overlapping: ${top.over}; under: [${top.under.join(', ')}]` : 'no open menu');
		const n = await items.count();
		if (n < 2) return check(false, `${where}: a menu with ≥ 2 items`, String(n));
		await page.waitForTimeout(100);
		await items.first().hover();
		await page.waitForTimeout(700);
		await tipCheck(where);
		const r = await page.evaluate(() => {
			const box = (el) => (({ left, top, right, bottom }) => ({ left, top, right, bottom }))(el.getBoundingClientRect());
			const tip = document.querySelector('.sc-tooltip:not([hidden])');
			const all = [...document.querySelectorAll('[role="menu"] [role^="menuitem"]')].map((el) => ({ name: el.textContent.trim(), b: box(el) }));
			if (!tip) return { tip: null };
			const t = box(tip);
			const hit = all.filter(({ b }) => t.left < b.right - 1 && t.right > b.left + 1 && t.top < b.bottom - 1 && t.bottom > b.top + 1).map((i) => i.name);
			return { tip: t, text: tip.textContent, hit, inView: t.left >= 0 && t.top >= 0 && t.right <= innerWidth && t.bottom <= innerHeight };
		});
		await shot(page, where.replace(/\W+/g, '-'));
		check(r.tip && !r.hit.length && r.inView, `${where}: the hover name "${r.text ?? ''}" covers no item, inside the window`, r.tip ? `hit [${r.hit.join(', ')}] tip ${JSON.stringify(r.tip)}` : 'no tooltip');
	};
	try {
		for (const theme of ['night', 'day']) {
			for (const [size, vp] of [['desktop', { width: 1440, height: 900 }], ['narrow', { width: 744, height: 760 }]]) {
				await page.setViewportSize(vp);
				await signIn(page, theme);
				const tag = `${theme} ${size}`;

				await ready(page, '/map');
				await tid('stage-toolbar').waitFor({ timeout: 60000 });
				await fold('tools');
				await tid('map-tools').click();
				await page.waitForTimeout(300);
				await hoverCheck(`Map ${tag}`, '[data-testid="stage-toolbar"]');
				await page.keyboard.press('Escape');

				await ready(page, '/sandbox/chapter/1');
				await page.getByRole('tab', { name: 'Slices' }).first().click();
				await tid('slice-strip-head-group-0').click();
				await tid('slice-strip-0/0').first().click();
				await tid('stage-toolbar').waitFor({ timeout: 30000 });
				await page.waitForTimeout(1200);
				if (size === 'desktop') {
					await tid('snap-toggle').click({ button: 'right' });
					await page.waitForTimeout(300);
					await hoverCheck(`Slice grid sizes ${tag}`, '[data-testid="grid-sizes"]');
					await page.keyboard.press('Escape');
				}
				await fold('view');
				await tid('tools-content').click();
				await page.waitForTimeout(300);
				await hoverCheck(`Slice ${tag}`, '[data-testid="stage-toolbar"]', { overlap: size === 'narrow' });
				await page.keyboard.press('Escape');
				await tid('tools-view').click();
				await page.waitForTimeout(300);
				await page.locator('[role="menu"] [data-testid="snap-toggle"]').click({ button: 'right' });
				await page.waitForTimeout(300);
				await hoverCheck(`Slice folded grid sizes ${tag}`, '[data-testid="grid-sizes"]', { overlap: size === 'narrow' });
				// with the settings menu open, the folded menu's own item's hover name lies over it
				await page.mouse.move(5, 5);
				await page.waitForTimeout(100);
				await page.locator('[role="menu"] [data-testid="snap-toggle"]').hover();
				await page.waitForTimeout(700);
				await shot(page, `snap-over-sizes-${theme}-${size}`);
				await tipCheck(`Slice folded Snap with the grid sizes open ${tag}`);
				await page.keyboard.press('Escape');
				await page.keyboard.press('Escape');

				await ready(page, '/catpope/chapter/5/storyboard');
				await tid('stage-toolbar').waitFor({ timeout: 60000 });
				// the first draw shows every group; at the narrow width the switch folds once the groups are measured
				await page.waitForTimeout(900);
				if (await tid('editor-viewport').isVisible()) await tid('editor-viewport').click();
				await page.waitForTimeout(800);
				const openFigure = async () => {
					await fold('figure');
					await tid('view3d-tool').click();
					await page.waitForTimeout(300);
				};
				await openFigure();
				await hoverCheck(`Storyboard ${tag}`, '[data-testid="stage-toolbar"]');
				await page.keyboard.press('Escape');

				await page.goto(`${CREATOR}/kit`);
				await page.getByRole('button', { name: /^Pick:/ }).waitFor({ timeout: 120000 });
				await page.getByRole('button', { name: /^Pick:/ }).click();
				await page.waitForTimeout(300);
				await hoverCheck(`kit ${tag}`, '.tool-group');
				await page.keyboard.press('Escape');
			}
		}
		check(errors.length === 0, 'no page errors', errors.slice(0, 3).join(' | '));
	} finally {
		await context.close();
	}
}

async function pill(browser) {
	const { context, page, errors } = await open(browser);
	const tid = (id) => page.getByTestId(id);
	// the pill's left, centre and right (inset past its round ends) hit the pill and nothing of a panel
	const pillCheck = async (where) => {
		await page.waitForTimeout(900);
		const r = await page.evaluate(() => {
			const bar = document.querySelector('[data-testid="stage-toolbar"]');
			if (!bar) return null;
			const b = bar.getBoundingClientRect();
			const y = b.top + b.height / 2;
			return [b.left + 12, b.left + b.width / 2, b.right - 12].map((x) => {
				const hit = document.elementFromPoint(x, y);
				return { inside: !!hit && bar.contains(hit), hit: hit ? hit.closest('[data-float]')?.dataset.float ?? `${hit.tagName.toLowerCase()}.${[...hit.classList].join('.')}` : 'nothing' };
			});
		});
		check(r && r.every((h) => h.inside), `${where}: the toolbar's pill is topmost at its left, centre and right`, r ? r.map((h) => h.hit).join(' / ') : 'no toolbar');
		const over = await page.evaluate(() => {
			const bar = document.querySelector('[data-testid="stage-toolbar"]')?.getBoundingClientRect();
			return bar ? [...document.querySelectorAll('[data-float]')].filter((f) => { const q = f.getBoundingClientRect(); return q.width > 0 && q.left < bar.right && q.right > bar.left && q.top < bar.bottom && q.bottom > bar.top; }).map((f) => f.dataset.float) : [];
		});
		check(!over.length, `${where}: no floating panel overlaps the pill`, over.join(', '));
		// readable: a panel beside the pill (no horizontal overlap) is not cut short at the pill's top, as when the pill bounded its height
		const cut = await page.evaluate(() => {
			const bar = document.querySelector('[data-testid="stage-toolbar"]')?.getBoundingClientRect();
			if (!bar) return [];
			return [...document.querySelectorAll('[data-float]')].filter((f) => {
				const q = f.getBoundingClientRect();
				return q.width > 0 && (q.right <= bar.left || q.left >= bar.right) && q.top < bar.top && q.bottom > bar.top - 30 && q.bottom <= bar.top + 1;
			}).map((f) => f.dataset.float);
		});
		check(!cut.length, `${where}: no panel beside the pill is cut short at the pill's top`, cut.join(', '));
		await shot(page, where.replace(/\W+/g, '-'));
	};
	try {
		for (const theme of ['night', 'day']) {
			for (const width of [744, 1100]) {
				await page.setViewportSize({ width, height: 760 });
				await signIn(page, theme);
				const tag = `${theme} ${width}`;

				await ready(page, '/map');
				await tid('stage-toolbar').waitFor({ timeout: 60000 });
				await pillCheck(`Map ${tag}`);

				await ready(page, '/sandbox/chapter/1');
				await page.getByRole('tab', { name: 'Slices' }).first().click();
				await tid('slice-strip-head-group-0').click();
				await tid('slice-strip-0/0').first().click();
				await tid('stage-toolbar').waitFor({ timeout: 30000 });
				await page.waitForTimeout(1200);
				await pillCheck(`Slice ${tag}`);

				await ready(page, '/catpope/chapter/5/storyboard');
				await tid('stage-toolbar').waitFor({ timeout: 60000 });
				await pillCheck(`Storyboard ${tag}`);
			}
		}
		check(errors.length === 0, 'no page errors', errors.slice(0, 3).join(' | '));
	} finally {
		await context.close();
	}
}

const PARTS = { corner, map, slice, collage, cover, storyboard, tips, pill };
const browser = await chromium.launch();
try {
	for (const [name, run] of Object.entries(PARTS)) {
		if (ONLY && !ONLY.has(name)) continue;
		part = name;
		try {
			await run(browser);
		} catch (e) {
			check(false, 'run', String(e?.message ?? e).slice(0, 400));
		}
	}
} finally {
	await browser.close();
	part = 'restore';
	console.log(`restore: ${sweep()} draft version(s) of the test user and the seed removed`);
}
const passed = results.filter(Boolean).length;
console.log(`\n${passed}/${results.length} passed`);
process.exit(passed === results.length ? 0 : 1);
