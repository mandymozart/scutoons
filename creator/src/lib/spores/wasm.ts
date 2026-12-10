/** the wasm module's widget (deck/spores-web) */
export interface SporesWidget {
	backend(): string;
	set_theme(night: boolean): void;
	set_language(language: string): void;
	resize(w: number, h: number, scale: number): void;
	/** the weave, opened with its startup (`Spores.Startup` as JSON); none: read only on the weave's own home */
	set_weave(json: string, startup?: string): void;
	set_wire_provider(provider?: (request: string) => string): void;
	run_add(menu: number, action: number): boolean;
	cancel_add(menu: number): void;
	/** the add menu for a query as the core orders it (`AddEntry[]` as JSON) */
	add_entries(menu: number, query: string, show_all: boolean): string;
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
	StoryWorkspace: { create(canvas: HTMLCanvasElement, prefer: string): Promise<StoryWidget> };
}

export interface StoryWidget {
	load_fixture(text: string): void;
	set_theme(day: boolean): void;
	resize(w: number, h: number, scale: number): void;
	pointer_down(x: number, y: number): void;
	pointer_move(x: number, y: number): void;
	pointer_up(): void;
	context(x: number, y: number): boolean;
	key(key: string, repeat: boolean): boolean;
	wheel(x: number, y: number, steps: number): boolean;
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
