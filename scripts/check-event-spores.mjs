// Driver-side capture with the Rust widget, graph and audio engine.
import assert from 'node:assert/strict';
import { readFile, writeFile } from 'node:fs/promises';
import { basename, resolve } from 'node:path';
import { chromium } from 'playwright-core';

const [exe, assets, enginePath, shots] = process.argv.slice(2);
if (!shots) throw Error('Expected CHROME WASM_ASSET_DIR LIVE_CORE_WASM SCREENSHOT_DIR');
const fixture = JSON.parse(await readFile(new URL('../deck/live-core/tests/fixtures/event-spores.json', import.meta.url)));
const lifecycle = JSON.parse(await readFile(new URL('../deck/live-core/tests/fixtures/canvas-lifecycle.json', import.meta.url)));
const browser = await chromium.launch({ executablePath: resolve(exe), headless: true, args: ['--enable-unsafe-swiftshader', '--disable-background-networking'] });
try {
    const page = await browser.newPage({ viewport: { width: 1100, height: 700 } });
    const names = new Set(['space_web.js', 'spores_web.js', 'space_web_bg.wasm', 'spores_web_bg.wasm', 'live_core.wasm']);
    await page.route('**/*', async route => {
        const url = new URL(route.request().url());
        if (url.origin !== 'http://localhost') return route.abort();
        if (url.pathname === '/') return route.fulfill({ contentType: 'text/html', body: '<style>body{margin:0}</style><canvas width="1100" height="700"></canvas>' });
        const name = basename(url.pathname);
        if (!names.has(name)) return route.abort();
        await route.fulfill({ path: name === 'live_core.wasm' ? resolve(enginePath) : resolve(assets, name),
            contentType: name.endsWith('.js') ? 'text/javascript' : 'application/wasm' });
    });
    await page.goto('http://localhost/');
    const result = await page.evaluate(async ({ bundle, lifecycle }) => {
        const space = await import('/space_web.js');
        const spores = await import('/spores_web.js');
        await space.default({ module_or_path: '/space_web_bg.wasm' });
        await spores.default({ module_or_path: '/spores_web_bg.wasm' });
        const widget = await spores.Spores.create(document.querySelector('canvas'), 'webgl2');
        widget.resize(1100, 700, 1);
        const frame = () => JSON.parse(widget.frame(performance.now() / 1000));
        const doc = () => JSON.stringify(bundle);
        const project = () => space.rig_spores(doc(), 'lead', 'en');
        const options = request => space.rig_spores_wire_options(doc(), 'lead', request, 'en');
        const startup = JSON.stringify({ on: 'lead', requires: [], home: { doc: 'rig:character.test', path: '' }, who: { edit: true } });
        const apply = operation => {
            const change = JSON.parse(space.rig_spores_edit(doc(), 'lead', JSON.stringify(operation)));
            if (change.key !== 'instrument:lead') throw Error(change.key);
            bundle.instrument = [change.content];
            widget.set_weave(project(), startup);
            frame();
        };
        widget.set_weave(project(), startup);
        widget.set_wire_provider(options);
        frame();
        function open() {
            for (const x of [30, 1060, 140, 400]) {
                for (const y of [650, 100, 400]) {
                    widget.context(x, y);
                    const menu = frame().find(g => g.kind === 'addMenu');
                    if (menu) return menu;
                }
            }
            throw Error('No editable blank area');
        }
        function choose(menu, label, kind) {
            const action = menu.actions.find(row => row.label === label);
            if (!action || !widget.run_add(menu.menu, action.id)) throw Error('Missing choice ' + label);
            const next = frame().find(g => g.kind === kind);
            if (!next) throw Error('Missing gesture ' + kind);
            return next;
        }
        for (const label of ['By hand', 'By hand', 'events']) apply(choose(open(), label, 'add_spore'));
        const scopes = choose(open(), 'Listen to an event…', 'addMenu');
        const denied = scopes.actions.find(row => row.label === 'Universe');
        if (!denied?.reason || widget.run_add(scopes.menu, denied.id)) throw Error('Unavailable scope was selectable');
        apply(choose(choose(scopes, 'Here', 'addMenu'), 'MIDI note · channel 7', 'add_spore'));
        if (bundle.instrument[0].node.find(n => n.id === 'midi')?.channel !== 7) throw Error('MIDI filter was lost');
        const end = (spore, port) => ({ spore, port });
        const start = end('events', 'start');
        const reasons = JSON.parse(options(JSON.stringify({ kind: 'preview', from: end('midi', 'events'), targets: [start] })));
        if (reasons[0]) throw Error(reasons[0]);
        apply({ kind: 'weave', from: end('midi', 'events'), to: start });
        apply({ kind: 'weave', from: end('hand', 'events'), to: start });
        apply({ kind: 'weave', from: end('events', 'cv'), to: end('voice', 'cv') });
        const engine = (await WebAssembly.instantiateStreaming(fetch('/live_core.wasm'), {})).instance.exports;
        engine.lc_init(48000, 2);
        function call(fn, string) {
            const bytes = new TextEncoder().encode(string);
            const ptr = engine.lc_inbox(bytes.length);
            new Uint8Array(engine.memory.buffer, ptr, bytes.length).set(bytes);
            return fn(bytes.length);
        }
        const loaded = call(engine.lc_load, JSON.parse(space.rig_play(doc(), '', '')).engine.scene);
        if (loaded <= 0) throw Error(new TextDecoder().decode(new Uint8Array(engine.memory.buffer, engine.lc_outbox(), -loaded)));
        function sounds() {
            for (let i = 0; i < 100; ++i) {
                const ptr = engine.lc_render(128);
                if (new Float32Array(engine.memory.buffer, ptr, 256).some(x => Math.abs(x) > 0.001)) return true;
            }
            return false;
        }
        const source = doc();
        const press = id => {
            widget.pick(id);
            frame();
            const point = widget.event_button_point(id);
            if (point.length !== 2) throw Error('No painted event button for ' + id);
            widget.pointer_down(...point, 0, false);
            widget.pointer_up(...point);
            const event = frame().find(g => g.kind === 'fire' && g.spore === id);
            if (!event) throw Error('Missing fire gesture');
            return call(engine.lc_fire_spore, options(JSON.stringify(event)));
        };
        const before = sounds();
        const disconnected = press('hand2');
        const receivers = press('hand');
        const after = sounds();
        if (press('midi') !== 1) throw Error('The addressed spore did not play its local cable');
        const cases = [];
        for (const [phase, slot, accepted, heard] of [
            ['canvas.started', 'pulse_hand.events', true, true],
            ['canvas.started', 'pulse_hand2.events', false, false],
            ['canvas.refused', 'pulse_hand2.events', false, true],
            ['canvas.refused', 'pulse_hand.events', true, false],
            ['canvas.refused', 'missing.events', false, false],
        ]) {
            lifecycle.instrument[1].node.find(node => node.source === 'canvas').listen = [phase];
            const scene = JSON.parse(space.rig_play(JSON.stringify(lifecycle), '', '')).engine.scene;
            engine.lc_init(48000, 2);
            if (call(engine.lc_load, scene) <= 0 || sounds()) throw Error('Expected a freshly loaded, silent listener');
            const receipt = call(engine.lc_fire_spore, slot);
            const sounded = sounds();
            if ((receipt === 1) !== accepted || sounded !== heard) throw Error(JSON.stringify({ phase, slot, receipt, sounded }));
            cases.push({ phase, slot, receipt, sounded });
        }
        // A proven local press cannot be converted into a foreign subscription by an edited command.
        for (const spore_kind of ['event:toon:other', 'event:universe:other', 'event:canvas:absent:canvas.started', 'event:canvas:lead:canvas.picked']) {
            let refused = false;
            try { space.rig_spores_edit(doc(), 'lead', JSON.stringify({ kind: 'add_spore', spore_kind })); }
            catch { refused = true; }
            if (!refused) throw Error('Unexpected subscription ' + spore_kind);
        }
        frame();
        return { cases, before, disconnected: disconnected < 0, receivers, after, unchanged: doc() === source };
    }, { bundle: fixture, lifecycle });
    const { cases, ...button } = result;
    assert.equal(cases.length, 5);
    assert.deepEqual(button, { before: false, disconnected: true, receivers: 1, after: true, unchanged: true });
    await page.locator('canvas').screenshot({ path: resolve(shots, 'wasm-event-play.png') });
    await writeFile(resolve(shots, 'wasm-lifecycle.json'), JSON.stringify(result, null, 2));
    console.log(JSON.stringify(result));
} finally {
    await browser.close();
}
