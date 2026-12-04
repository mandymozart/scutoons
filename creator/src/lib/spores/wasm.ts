/** the wasm module's widget (deck/spores-web) */
export interface SporesWidget {
	backend(): string;
	set_theme(night: boolean): void;
	set_language(language: string): void;
	resize(w: number, h: number, scale: number): void;
	set_weave(json: string): void;
	set_story_pictures(keys: string[], rgba: Uint8Array): void;
	pointer_move(x: number, y: number): void;
	pointer_down(x: number, y: number, button: number, shift: boolean): void;
	pointer_up(x: number, y: number): void;
	pointer_cancel(): void;
	pointer_double(x: number, y: number): boolean;
	context(x: number, y: number): boolean;
	run_action(spore: string, action: string): boolean;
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

interface EditorWidgets {
	default(init: { module_or_path: string }): Promise<unknown>;
	Spores: { create(canvas: HTMLCanvasElement, prefer: string): Promise<SporesWidget> };
	TimelineSample: { create(canvas: HTMLCanvasElement, prefer: string): Promise<TimelineWidget> };
	StoryWorkspace: { create(canvas: HTMLCanvasElement, prefer: string): Promise<StoryWidget> };
}

export interface StoryWidget {
	load_fixture(text: string): void;
	set_theme(day: boolean): void;
	resize(w: number, h: number, scale: number): void;
	pointer_down(x: number, y: number): void;
	pointer_move(x: number, y: number): void;
	pointer_up(): void;
	wheel(x: number, y: number, steps: number): boolean;
	frame(): boolean;
	free(): void;
}

export interface TimelineWidget {
	set_theme(day: boolean): void;
	resize(w: number, h: number, scale: number): void;
	ruler_mode(): string;
	set_ruler_mode(mode: string): void;
	bpm(): number;
	set_bpm(bpm: number): void;
	tap_tempo(nowMs: number): void;
	curve_open(): boolean;
	picked_keys(): number;
	curve_modes(): string[];
	curve_mode(): string | undefined;
	set_curve_mode(mode: string): void;
	normalise_keys(low: number, high: number): void;
	reduce_keys(tolerance: number): void;
	smooth_keys(width: number): void;
	retime_keys(scale: number, offset: number): void;
	pointer_down(x: number, y: number): boolean;
	pointer_move(x: number, y: number): boolean;
	pointer_up(): void;
	pointer_cancel(): void;
	add_key_at(x: number, y: number): boolean;
	key(key: string): boolean;
	wheel(x: number, y: number, dx: number, dy: number, zoom: boolean): boolean;
	frame(): boolean;
	free(): void;
}

const modules = new Map<string, Promise<EditorWidgets>>();

export function loadEditorWidgets(base: string): Promise<EditorWidgets> {
	let m = modules.get(base);
	if (!m) {
		m = (async () => {
			const mod = (await import(/* @vite-ignore */ `${base}spores_web.js`)) as EditorWidgets;
			await mod.default({ module_or_path: `${base}spores_web_bg.wasm` });
			return mod;
		})();
		modules.set(base, m);
		m.catch(() => modules.delete(base));
	}
	return m;
}
