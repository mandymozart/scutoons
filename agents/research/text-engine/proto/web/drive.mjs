// #775 test driver (a throwaway research helper): headed Chrome with WebGPU opens the prototype, types Korean through
// Chrome's IME pipeline (CDP Input.imeSetComposition / insertText: compositionstart, update, end and input reach the
// page as a real IME's would; the OS IME's own key handling is not part of it), checks the fields, takes the shots.
// Usage: node drive.mjs <url of index.html> <shots folder>   (playwright-core from the repo's node_modules)
import { createRequire } from 'node:module';
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT_CORE ?? 'playwright-core');
const [url, shots] = process.argv.slice(2);
const chrome = process.env.CHROME ?? 'C:/Program Files (x86)/Google/Chrome/Application/chrome.exe';

const browser = await chromium.launch({ executablePath: chrome, headless: false, args: ['--enable-unsafe-webgpu', '--window-size=1000,640'] });
const results = {};
try {
	const page = await browser.newPage({ viewport: { width: 900, height: 520 }, deviceScaleFactor: 1 });
	const cdp = await page.context().newCDPSession(page);
	const errors = [];
	page.on('pageerror', (e) => errors.push(String(e)));
	page.on('console', (m) => m.type() === 'error' && errors.push(m.text()));
	const open = async (q) => {
		await page.goto(url + q);
		await page.waitForFunction(() => window.ready, null, { timeout: 30000 });
		await page.waitForTimeout(300);
		results.backend = await page.evaluate(() => window.ready);
	};
	const box = async (which) => page.evaluate((w) => {
		const c = document.getElementById('c').getBoundingClientRect();
		const [x, y, wd, h] = window.proto.rect(w);
		return { x: c.left + x, y: c.top + y, w: wd, h };
	}, which);
	const compose = async (steps, commit) => {
		for (const s of steps) {
			await cdp.send('Input.imeSetComposition', { text: s, selectionStart: s.length, selectionEnd: s.length });
			await page.waitForTimeout(60);
		}
		if (commit != null) await cdp.send('Input.insertText', { text: commit });
		await page.waitForTimeout(80);
	};
	const field = (w) => page.evaluate((w) => window.proto.field(w), w);

	// 1 · canvas mode, night: the balloon gets 한글 at its end, the label is retitled
	await open('?theme=night');
	let b = await box(1);
	await page.mouse.click(b.x + b.w - 6, b.y + b.h - 8);
	await page.keyboard.press('End');
	await compose(['ㅎ', '하', '한'], '한');
	await compose(['ㄱ', '그', '글'], null);
	await page.waitForTimeout(150);
	if (shots) await page.screenshot({ path: `${shots}/01-canvas-night-composing.png` });
	await cdp.send('Input.insertText', { text: '글' });
	await page.waitForTimeout(100);
	results.balloon = await field(1);
	let l = await box(0);
	await page.mouse.click(l.x + 4, l.y + l.h / 2);
	await page.keyboard.press('Control+a');
	await compose(['ㅇ', '오', '옥'], '옥');
	await compose(['ㅅ', '사', '상'], '상');
	await page.keyboard.press('Backspace');
	await compose(['ㅅ', '상'], '상');
	await page.keyboard.type(' 3');
	results.label = await field(0);
	results.events = await page.evaluate(() => window.log.slice(0, 12));
	await page.keyboard.press('Escape');

	// 2 · canvas mode, day, the label in edit with a selection
	await open('?theme=day');
	l = await box(0);
	await page.mouse.click(l.x + 4, l.y + l.h / 2);
	await page.keyboard.press('Home');
	await page.keyboard.press('Shift+ArrowRight');
	await page.keyboard.press('Shift+ArrowRight');
	await page.waitForTimeout(150);
	if (shots) await page.screenshot({ path: `${shots}/02-canvas-day-selection.png` });

	// 3 · the hybrid, day: the balloon edited in the page's visible textarea
	await open('?theme=day&mode=overlay');
	b = await box(1);
	await page.mouse.click(b.x + b.w / 2, b.y + b.h / 2);
	await page.waitForTimeout(150);
	await page.keyboard.press('Control+End');
	await compose(['ㅎ', '하', '한'], null);
	await page.waitForTimeout(150);
	if (shots) await page.screenshot({ path: `${shots}/03-overlay-day-composing.png` });
	await cdp.send('Input.insertText', { text: '한' });
	await page.waitForTimeout(100);
	results.overlayBalloon = await field(1);
	results.errors = errors;
} finally {
	await browser.close();
}
console.log(JSON.stringify(results, null, 1));
