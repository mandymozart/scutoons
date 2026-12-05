export interface TimelineWidget {
	set_theme(day: boolean): void;
	resize(w: number, h: number, scale: number): void;
	height_rem(): number;
	pointer_down(x: number, y: number, nowMs: number): boolean;
	pointer_move(x: number, y: number): boolean;
	pointer_up(): void;
	pointer_cancel(): void;
	add_key_at(x: number, y: number): boolean;
	key(key: string, shift: boolean, command: boolean): boolean;
	blur(): boolean;
	pointer_leave(): boolean;
	wheel(x: number, y: number, dx: number, dy: number, zoom: boolean): boolean;
	frame(): boolean;
	free(): void;
}

interface TimelineSampleModule {
	default(init: { module_or_path: string }): Promise<unknown>;
	TimelineSample: { create(canvas: HTMLCanvasElement, prefer: string): Promise<TimelineWidget> };
}

let sample: Promise<TimelineSampleModule> | undefined;

export function loadTimelineSample(): Promise<TimelineSampleModule> {
	if (!sample) {
		const url = '/kit-wasm/timeline_sample';
		sample = (async () => {
			const mod = (await import(/* @vite-ignore */ `${url}.js`)) as TimelineSampleModule;
			await mod.default({ module_or_path: `${url}_bg.wasm` });
			return mod;
		})();
		sample.catch(() => { sample = undefined; });
	}
	return sample;
}
