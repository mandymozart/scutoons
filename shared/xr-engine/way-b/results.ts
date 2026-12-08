/** The runs, kept on this device only. */

const KEY = 'scutoons-way-b';

export interface Result {
	at: string;
	phone: string;
	browser: string;
	report: Record<string, unknown> & { mode: string; seconds: number; checks: { name: string; value: number | null; limit: number; ok: boolean }[] };
}

export function results(): Result[] {
	try {
		return JSON.parse(localStorage.getItem(KEY) ?? '[]') as Result[];
	} catch {
		return [];
	}
}

export const keep = (result: Result): void => localStorage.setItem(KEY, JSON.stringify([...results(), result]));
export const clear = (): void => localStorage.removeItem(KEY);

const spread = (value: unknown): string => {
	if (typeof value !== 'object' || value === null) return 'not measured';
	const { mean, p95, max } = value as Record<string, number>;
	return `mean ${mean}, p95 ${p95}, max ${max}`;
};

/** one run as lines: the limits first, then what explains them */
export function lines({ at, phone, report }: Result): string[] {
	const starts = Object.entries(report.starts as Record<string, number>).map(([name, ms]) => `${name} ${ms}`);
	const { backend = 'none (8th Wall draws)', canvas, camera } = report.facts as Record<string, unknown>;
	return [
		`${report.mode}, ${report.seconds} s, ${phone || 'phone not named'}, ${at}`,
		...report.checks.map((c) => `${c.ok ? 'OK' : 'OVER'}  ${c.name}: ${c.value ?? 'not measured'} (limit ${c.limit})`),
		`interval ms: ${spread(report.interval)}`,
		`late frames ${report.late}, stalls ${report.stalls}`,
		`picture to pose ms: ${spread(report.skew)}`,
		`newest picture to pose ms: ${spread(report.skewOfTheNewestPicture)}`,
		`camera to draw ms: ${spread(report.cameraToDraw)}`,
		`poses without their picture: ${report.posesWithoutPicture ?? 'none asked'} %`,
		`camera ${report.cameraFps ?? '?'} a second, poses ${report.posesPerSecond} a second, poster in view ${report.foundShare} %`,
		`backend ${backend}, canvas ${canvas}, camera ${camera}`,
		`start ms: ${starts.join(', ')}`,
		`events: ${(report.events as [string, number][]).map(([name]) => name).join(', ') || 'none'}`
	];
}
