// The Spores widget's adapter in the page (#763): loads spores-web (deck-spores in wasm, served from /live/ beside the
// deck's modules), sizes its canvas to the panel, runs its frames and hands it the pointer, the wheel and the keys. Every
// decision is the widget's; this only moves events in and the gestures out.

import type { Spores } from '@scutoons/api';
import { getLocale } from '$lib/paraglide/runtime.js';

/** the wasm module's widget (deck/spores-web) */
interface SporesWidget {
	backend(): string;
	set_theme(night: boolean): void;
	set_language(language: string): void;
	resize(w: number, h: number, scale: number): void;
	set_weave(json: string): void;
	set_rig_wire_provider(provider?: WireOptions): void;
	set_story_pictures(keys: string[], rgba: Uint8Array): void;
	pointer_move(x: number, y: number): void;
	pointer_down(x: number, y: number, button: number, shift: boolean): void;
	pointer_up(x: number, y: number): void;
	pointer_cancel(): void;
	pointer_double(x: number, y: number): boolean;
	context(x: number, y: number): boolean;
	run_action(spore: string, action: string): boolean;
	run_add(menu: number, action: number): boolean;
	cancel_add(menu: number): void;
	unfold(spore: string, json: string): void;
	connections(spore: string): string;
	follow(address: string): void;
	pick(spore: string): void;
	set_can_unfold(can: boolean): void;
	revision(): number;
	wheel(x: number, y: number, dx: number, dy: number, fingers: boolean, pinch: boolean): boolean;
	key(key: string, down: boolean, shift: boolean, ctrl: boolean): boolean;
	selection(): string;
	frame(secs: number): string;
	free(): void;
}

interface SporesModule {
	default(init: { module_or_path: string }): Promise<unknown>;
	Spores: { create(canvas: HTMLCanvasElement, prefer: string): Promise<SporesWidget> };
}

/** what the widget hands back: a gesture of deck-spores input.rs, as JSON */
export type SporeGesture =
	| { kind: 'level' | 'enter' | 'follow' | 'openEditor'; address: string }
	| { kind: 'set'; spore: string; item: string; value: number }
	| { kind: 'weave'; from: Spores.End; to: Spores.End }
	| { kind: 'cut'; thread: string }
	| { kind: 'reconnect'; thread: string; to: Spores.End }
	| { kind: 'fire'; spore: string; item: string }
	| { kind: 'fold'; spore: string }
	| { kind: 'group'; spores: string[] }
	| { kind: 'note'; near: string | null }
	| { kind: 'renameGroup' | 'recolourGroup' | 'foldGroup'; group: number }
	| { kind: 'editNote'; note: number }
	| { kind: 'takePort'; spore: number; outlet: boolean; port: number }
	| { kind: 'takeSpore'; spore: string; at: [number, number] }
	| { kind: 'menu'; spore: string; at: [number, number]; actions: SporeAction[] }
	| { kind: 'addMenu'; menu: number; at: [number, number]; actions: SporeAddAction[] }
	| { kind: 'add_spore'; spore_kind: string; wire?: { from: Spores.End; inlet: string } | null }
	| { kind: 'unfold'; spore: string; address: string }
	| { kind: 'refused'; spore?: string; text: string };

export type WireOptions = (request: string) => string;

export interface SporeAddAction {
	id: number;
	label: string;
	detail: string;
	family: string;
}

/** a connection of a spore as the core reads the weave (deck-spores weave.rs `connections`): in or out, the spore's port,
 * the far end's name; where it goes: a spore of this level, or a far address to follow */
export interface SporeConnection {
	dir: 'in' | 'out';
	port: string;
	far: string;
	spore?: string;
	address?: string;
}

/** a line of a spore's menu as the core lists it (deck-spores menu.rs): its id, its words, whether it can be done now */
export interface SporeAction {
	id: string;
	label: string;
	enabled: boolean;
}

const modules = new Map<string, Promise<SporesModule>>();

function sporesModule(base: string): Promise<SporesModule> {
	let m = modules.get(base);
	if (!m) {
		m = (async () => {
			const mod = (await import(/* @vite-ignore */ `${base}spores_web.js`)) as SporesModule;
			await mod.default({ module_or_path: `${base}spores_web_bg.wasm` });
			return mod;
		})();
		modules.set(base, m);
		m.catch(() => modules.delete(base));
	}
	return m;
}

/** The widget on `canvas` inside `host` (sized to it), until `stop`. */
export class SporesView {
	private widget: SporesWidget | null = null;
	private stopped = false;
	private raf = 0;
	private observer: ResizeObserver | null = null;
	private weave: string | null = null;
	private wireOptions?: WireOptions;
	private night = true;
	private pictures: string[] = [];
	private imageRequest?: AbortController;

	constructor(
		private host: HTMLElement,
		private canvas: HTMLCanvasElement,
		private ongesture: (g: SporeGesture) => void,
		private base = '/live/',
		private onselection?: (ids: string[]) => void,
		private onchange?: () => void
	) {}

	private drawn = -1;
	private unfolds = false;

	/** loads and starts; WebGPU where the browser has an adapter, else WebGL2. The backend's name. */
	async start(): Promise<string> {
		const mod = await sporesModule(this.base);
		let widget: SporesWidget;
		try {
			widget = await mod.Spores.create(this.canvas, 'auto');
		} catch {
			widget = await mod.Spores.create(this.canvas, 'webgl2');
		}
		if (this.stopped) {
			widget.free();
			return '';
		}
		this.widget = widget;
		widget.set_theme(this.night);
		widget.set_language(getLocale());
		widget.set_can_unfold(this.unfolds);
		if (this.weave) widget.set_weave(this.weave);
		widget.set_rig_wire_provider(this.wireOptions);
		void this.loadPictures();
		this.observer = new ResizeObserver(() => this.fit());
		this.observer.observe(this.host);
		this.fit();
		this.bind();
		const frame = (now: number) => {
			if (this.stopped || !this.widget) return;
			const gestures = JSON.parse(this.widget.frame(now / 1000)) as SporeGesture[];
			for (const g of gestures) this.ongesture(g);
			if (this.onselection) this.onselection(this.selection());
			const drawn = this.widget.revision();
			if (drawn !== this.drawn) {
				this.drawn = drawn;
				this.onchange?.();
			}
			this.raf = requestAnimationFrame(frame);
		};
		this.raf = requestAnimationFrame(frame);
		return widget.backend();
	}

	/** the weave to draw (the contract's JSON) */
	show(weave: Spores.Weave | null, wireOptions?: WireOptions) {
		const json = weave ? JSON.stringify(weave) : null;
		if (json !== this.weave) {
			this.weave = json;
			if (json) this.widget?.set_weave(json);
		}
		if (wireOptions !== this.wireOptions) {
			this.wireOptions = wireOptions;
			this.widget?.set_rig_wire_provider(wireOptions);
		}
		const pictures = weave?.scope === 'story' ? [...new Set(weave.spores.flatMap((spore) => spore.picture ? [spore.picture] : []))].slice(0, 64) : [];
		if (pictures.length !== this.pictures.length || pictures.some((url, i) => url !== this.pictures[i])) {
			this.pictures = pictures;
			void this.loadPictures();
		}
	}

	runAdd(menu: number, action: number) {
		this.widget?.run_add(menu, action);
	}

	cancelAdd(menu: number) {
		this.widget?.cancel_add(menu);
	}

	private async loadPictures() {
		this.imageRequest?.abort();
		const widget = this.widget;
		if (!widget) return;
		const request = new AbortController();
		this.imageRequest = request;
		const width = 128, height = 72;
		const bytes = width * height * 4;
		const results = await Promise.all(this.pictures.map(async (url) => {
			try {
				const response = await fetch(url, { signal: request.signal });
				if (!response.ok) return null;
				const bitmap = await createImageBitmap(await response.blob());
				try {
					const canvas = document.createElement('canvas');
					canvas.width = width;
					canvas.height = height;
					const context = canvas.getContext('2d');
					if (!context) return null;
					const scale = Math.max(width / bitmap.width, height / bitmap.height);
					context.drawImage(bitmap, (width - bitmap.width * scale) / 2, (height - bitmap.height * scale) / 2, bitmap.width * scale, bitmap.height * scale);
					return { url, data: context.getImageData(0, 0, width, height).data };
				} finally {
					bitmap.close();
				}
			} catch {
				return null;
			}
		}));
		if (request.signal.aborted || this.widget !== widget) return;
		const ready = results.filter((result) => result !== null);
		const rgba = new Uint8Array(ready.length * bytes);
		ready.forEach(({ data }, i) => rgba.set(data, i * bytes));
		widget.set_story_pictures(ready.map(({ url }) => url), rgba);
	}

	theme(night: boolean) {
		this.night = night;
		this.widget?.set_theme(night);
	}

	/** a line of the spore's menu chosen: the core turns it into its gesture (Step in: enter), handed out next frame */
	runAction(spore: string, action: string): boolean {
		return this.widget?.run_action(spore, action) ?? false;
	}

	/** spore `spore`'s inside drawn in place (the weave of the level it enters) */
	unfold(spore: string, weave: Spores.Weave) {
		this.widget?.unfold(spore, JSON.stringify(weave));
	}

	/** spore `spore`'s connections, as the core reads them */
	connections(spore: string): SporeConnection[] {
		return this.widget ? (JSON.parse(this.widget.connections(spore)) as SporeConnection[]) : [];
	}

	/** go to a connection's far end: its spore picked on this level, or its far address followed (Alt ← returns) */
	go(connection: SporeConnection) {
		if (connection.address) this.widget?.follow(connection.address);
		else if (connection.spore) this.widget?.pick(connection.spore);
		this.canvas.focus({ preventScroll: true });
	}

	/** whether the scope can fetch a spore's inside: Unfold in place is offered only then */
	canUnfold(can: boolean) {
		this.unfolds = can;
		this.widget?.set_can_unfold(can);
	}

	/** where (x, y) on the canvas is on the page */
	pageAt([x, y]: [number, number]): { x: number; y: number } {
		const r = this.canvas.getBoundingClientRect();
		return { x: r.left + x, y: r.top + y };
	}

	/** what is selected, the focused spore first */
	selection(): string[] {
		return this.widget ? (JSON.parse(this.widget.selection()) as string[]) : [];
	}

	stop() {
		this.stopped = true;
		this.imageRequest?.abort();
		cancelAnimationFrame(this.raf);
		this.observer?.disconnect();
		this.unbind?.();
		this.widget?.free();
		this.widget = null;
	}

	private fit() {
		const k = Math.min(window.devicePixelRatio || 1, 2);
		const w = Math.max(1, Math.round(this.host.clientWidth * k));
		const h = Math.max(1, Math.round(this.host.clientHeight * k));
		this.canvas.style.width = `${this.host.clientWidth}px`;
		this.canvas.style.height = `${this.host.clientHeight}px`;
		this.widget?.resize(w, h, k);
	}

	private unbind: (() => void) | null = null;

	private bind() {
		const c = this.canvas;
		const at = (e: MouseEvent) => {
			const r = c.getBoundingClientRect();
			return [e.clientX - r.left, e.clientY - r.top] as const;
		};
		const move = (e: PointerEvent) => this.widget?.pointer_move(...at(e));
		const down = (e: PointerEvent) => {
			if (e.button > 1) return;
			c.focus();
			c.setPointerCapture(e.pointerId);
			this.widget?.pointer_down(...at(e), e.button, e.shiftKey);
			e.preventDefault();
		};
		const up = (e: PointerEvent) => {
			if (e.button > 1) return;
			if (c.hasPointerCapture(e.pointerId)) c.releasePointerCapture(e.pointerId);
			this.widget?.pointer_up(...at(e));
		};
		const cancel = () => this.widget?.pointer_cancel();
		const double = (e: MouseEvent) => {
			if (this.widget?.pointer_double(...at(e))) e.preventDefault();
		};
		// the menu key and shift+F10 come as keys (the widget's Menu); their contextmenu (button 0) is only prevented
		const context = (e: MouseEvent) => {
			e.preventDefault();
			if (e.button === 2) this.widget?.context(...at(e));
		};
		const wheel = (e: WheelEvent) => {
			// a pinch comes as a wheel with ctrl; a mouse notch zooms, a trackpad's two fingers pan
			const pinch = e.ctrlKey;
			const fingers = e.deltaMode === 0 && !pinch && Math.abs(e.deltaY) < 50 && e.deltaX !== 0;
			const scale = e.deltaMode === 1 ? 1 : 1 / 100;
			if (this.widget?.wheel(...at(e), -e.deltaX * scale, -e.deltaY * scale, fingers, pinch)) e.preventDefault();
		};
		const key = (down: boolean) => (e: KeyboardEvent) => {
			const name = e.altKey && e.key === 'ArrowLeft' ? 'Back' : e.key;
			// Alt ← never leaves the creator, also with nothing to go back to
			if (this.widget?.key(name, down, e.shiftKey, e.ctrlKey || e.metaKey) || name === 'Back') e.preventDefault();
		};
		const keydown = key(true);
		const keyup = key(false);
		c.tabIndex = 0;
		c.addEventListener('pointermove', move);
		c.addEventListener('pointerdown', down);
		c.addEventListener('pointerup', up);
		c.addEventListener('pointercancel', cancel);
		c.addEventListener('dblclick', double);
		c.addEventListener('contextmenu', context);
		c.addEventListener('wheel', wheel, { passive: false });
		c.addEventListener('keydown', keydown);
		c.addEventListener('keyup', keyup);
		this.unbind = () => {
			c.removeEventListener('pointermove', move);
			c.removeEventListener('pointerdown', down);
			c.removeEventListener('pointerup', up);
			c.removeEventListener('pointercancel', cancel);
			c.removeEventListener('dblclick', double);
			c.removeEventListener('contextmenu', context);
			c.removeEventListener('wheel', wheel);
			c.removeEventListener('keydown', keydown);
			c.removeEventListener('keyup', keyup);
		};
	}
}
