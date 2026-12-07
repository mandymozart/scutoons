// #1134 browser measurement driver. Build pkg-spores/pkg-text first, then:
//   node agents/research/text-engine/egui-cost/drive.mjs
import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import { writeFile, mkdir } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright-core';

const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(here, '../../../..');
const chrome = 'C:/Program Files (x86)/Google/Chrome/Application/chrome.exe';
const mime = { '.html': 'text/html', '.js': 'text/javascript', '.mjs': 'text/javascript', '.wasm': 'application/wasm', '.ttf': 'font/ttf' };
const server = createServer(async (req, res) => {
	try {
		const p = path.normalize(path.join(root, decodeURIComponent(new URL(req.url, 'http://x').pathname)));
		if (!p.startsWith(root)) throw new Error('path');
		const body = await readFile(p);
		res.writeHead(200, { 'content-type': mime[path.extname(p)] || 'application/octet-stream' });
		res.end(body);
	} catch {
		res.writeHead(404);
		res.end('missing');
	}
});
await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
const port = server.address().port;
const base = `http://127.0.0.1:${port}/agents/research/text-engine/egui-cost`;

async function metricMap(cdp) {
	await cdp.send('Performance.enable');
	const r = await cdp.send('Performance.getMetrics');
	return Object.fromEntries(r.metrics.map((m) => [m.name, m.value]));
}
function diff(a, b, seconds) {
	const keys = ['TaskDuration', 'ScriptDuration', 'LayoutDuration', 'RecalcStyleDuration'];
	return Object.fromEntries(keys.map((k) => [k, ((b[k] || 0) - (a[k] || 0)) * 1000 / seconds]));
}

const browser = await chromium.launch({
	executablePath: chrome,
	headless: false,
	args: ['--enable-unsafe-webgpu', '--enable-features=Vulkan', '--window-size=1400,980', '--disable-background-timer-throttling'],
});
const results = {};
try {
	const page = await browser.newPage({ viewport: { width: 1400, height: 980 } });
	page.on('console', (m) => console.log('[page]', m.text()));
	page.on('pageerror', (e) => console.log('[pageerror]', e.message));
	const cdp = await page.context().newCDPSession(page);

	async function measure(name, url, drag) {
		await page.goto(url, { waitUntil: 'load' });
		await page.waitForFunction('window.ready', null, { timeout: 30000 });
		await page.waitForTimeout(1500);
		await page.evaluate('window.resetStats()');
		const before = await metricMap(cdp);
		const started = Date.now();
		if (drag) {
			await page.evaluate(async () => {
				const layout = JSON.parse(window.widget.layout());
				if (layout.cards.length !== 300) throw new Error(`expected 300 cards, got ${layout.cards.length}`);
				const visible = layout.cards.filter((c) => c.x > 0 && c.y > 0 && c.x + c.w < 1280 && c.y + c.h < 800);
				const card = visible.sort((a, b) => (a.x + a.w / 2 - 640) ** 2 + (a.y + a.h / 2 - 400) ** 2 - ((b.x + b.w / 2 - 640) ** 2 + (b.y + b.h / 2 - 400) ** 2))[0] || layout.cards[0];
				// one card is 14 rem wide at BASE 14 (196 canvas units); screen width / 196 is the camera zoom.
				const scale = Math.max(0.1, card.w / 196);
				const x = card.x + card.w * 0.5, y = card.y + card.h * 0.5;
				window.widget.timing_reset();
				window.widget.pointer_down(x, y, 0, false);
				let lx = x, ly = y;
				for (let i = 0; i < 240; i++) {
					const nx = x + i * 1.6, ny = y + Math.sin(i / 15) * 50;
					window.widget.pointer_move(nx, ny, 1, false);
					if (i) window.widget.bench_drag(card.id, (nx - lx) / scale, (ny - ly) / scale);
					[lx, ly] = [nx, ny];
					await new Promise(requestAnimationFrame);
				}
				window.widget.pointer_up(x + 380, y, 0, false);
			});
		} else {
			await page.waitForTimeout(4000);
		}
		const seconds = (Date.now() - started) / 1000;
		const after = await metricMap(cdp);
		const s = await page.evaluate('window.pageStats()');
		if (s.backend !== 'webgpu') throw new Error(`${name}: expected webgpu, got ${s.backend}`);
		if (drag && !s.gestures?.takeSpore) throw new Error(`${name}: the press did not take a spore`);
		results[name] = { ...s, seconds, cdpMsPerSecond: diff(before, after, seconds), url };
		console.log(name, JSON.stringify(results[name]));
	}

	await measure('spores-300-drag', `${base}/spores.html`, true);
	for (const mode of ['egui', 'parley-cache', 'parley-fresh']) {
		await measure(`text-${mode}`, `${base}/text.html?mode=${mode}`, false);
	}
	await mkdir(here, { recursive: true });
	await writeFile(path.join(here, 'results.json'), JSON.stringify(results, null, 2));
} finally {
	await browser.close().catch(() => {});
	server.close();
}
