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
