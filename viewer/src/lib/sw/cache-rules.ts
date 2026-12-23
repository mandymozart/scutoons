
export type DataTier = 'none' | 'light' | 'normal' | 'generous';

const MB = 1024 * 1024;

export const READER_CORE_FILES = ['/live/space_web.js', '/live/space_web_bg.wasm'] as const;

export function isReaderCorePath(path: string): boolean {
	return READER_CORE_FILES.some((file) => file === path);
}

export async function missingReaderCoreFiles(cache: Pick<Cache, 'match'>): Promise<string[]> {
	const missing: string[] = [];
	for (const file of READER_CORE_FILES) if (!(await cache.match(file))) missing.push(file);
	return missing;
}

export const MEDIA_CACHE = 'scutoons-media-v1';
export const LIBRARY_CACHE = 'scutoons-library-v1';

export const MEDIA_CAPS: Record<DataTier, number> = {
	none: 0,
	light: 50 * MB,
	normal: 150 * MB,
	generous: 150 * MB
};

export const QUOTA_SHARE = 0.25;

export const MEDIA_MAX_AGE = 30 * 24 * 60 * 60 * 1000;

export const LIBRARY_FRESH = 10 * 60 * 1000;

export const LIBRARY_TIMEOUT = 3000;

export const LIBRARY_MAX_ENTRIES = 200;

const IMAGE = /\.(webp|png|jpe?g|avif|gif|svg)$/i;

export function isDataTier(value: unknown): value is DataTier {
	return value === 'none' || value === 'light' || value === 'normal' || value === 'generous';
}

export function tierFromConnection(c: { saveData?: boolean; effectiveType?: string } | undefined): DataTier {
	if (c?.saveData || c?.effectiveType === 'slow-2g' || c?.effectiveType === '2g') return 'none';
	if (c?.effectiveType === '3g') return 'light';
	return 'normal';
}

export function mediaCap(tier: DataTier, quota?: number): number {
	const cap = MEDIA_CAPS[tier];
	return quota && quota > 0 ? Math.min(cap, Math.floor(quota * QUOTA_SHARE)) : cap;
}

export interface RequestLike {
	url: string;
	method: string;
	mode?: string;
	credentials?: string;
	cache?: string;
	headers: { has(name: string): boolean; get(name: string): string | null };
}

export function isMediaRequest(request: RequestLike, cdnOrigin: string): boolean {
	if (request.method !== 'GET' || request.mode === 'navigate') return false;
	if (request.cache === 'no-store' || request.cache === 'reload') return false;
	if (request.mode === 'cors' && request.credentials === 'include') return false;
	if (request.headers.has('range') || request.headers.has('authorization')) return false;
	const url = new URL(request.url);
	return url.origin === cdnOrigin && url.search === '' && IMAGE.test(url.pathname);
}

export function isLibraryRequest(request: RequestLike, apiUrl: string): boolean {
	if (request.method !== 'GET') return false;
	if (request.credentials === 'include' || request.cache === 'no-store' || request.cache === 'reload') return false;
	if (request.headers.has('authorization') || request.headers.has('x-device-id')) return false;
	const url = new URL(request.url);
	const api = new URL(apiUrl);
	if (url.origin !== api.origin) return false;
	const base = api.pathname.replace(/\/+$/, '');
	if (!url.pathname.startsWith(`${base}/library/`)) return false;
	return !url.searchParams.has('draft');
}

export function isCacheableAnswer(response: { status: number; type: string; headers: { get(name: string): string | null } }, kind: 'media' | 'library'): boolean {
	if (response.status !== 200) return false;
	if (response.type !== 'cors' && response.type !== 'basic') return false;
	const control = (response.headers.get('cache-control') ?? '').toLowerCase();
	if (/no-store|private/.test(control)) return false;
	if (kind === 'library') return /\bpublic\b/.test(control);
	return true;
}

export interface MediaEntry {
	url: string;
	size: number;
	used: number;
	fetched: number;
}

export function evictions(entries: MediaEntry[], cap: number): string[] {
	let total = entries.reduce((sum, e) => sum + e.size, 0);
	if (total <= cap) return [];
	const target = cap * 0.9;
	const out: string[] = [];
	for (const entry of [...entries].sort((a, b) => a.used - b.used)) {
		if (total <= target) break;
		out.push(entry.url);
		total -= entry.size;
	}
	return out;
}
