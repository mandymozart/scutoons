import { browser } from '$app/environment';
import { preloadCode } from '$app/navigation';
import { localizeHref } from '$lib/paraglide/runtime.js';
import { API_URL } from '$lib/config.ts';
import { asset } from '$lib/utils/cdn.ts';
import { whenFirstScreen } from '$lib/lookahead.ts';
import { MEDIA_CACHE } from '$lib/sw/cache-rules.ts';
import {
	aliasesFor,
	bytesByKind,
	documentUrls,
	fileSize,
	isSavedCacheName,
	planSave,
	savedCacheName,
	savedReadable,
	saveKindOf,
	toPurge,
	type ChapterFiles,
	type Level,
	type SavedManifest,
	type SaveKind
} from '$lib/sw/saved-rules.ts';
import type { RefreshPlan } from '$lib/sw/saved-update-rules.ts';
import { loadedFonts, manifestUrl, measureCache, storeAll, storeDocs, writeManifest } from './save-files.ts';
import { SaveError, failureOf, type SaveFailure } from './save-failure.ts';

export interface SaveJob {
	mode: 'save' | 'refresh';
	done: number;
	total: number;
	kinds: Record<SaveKind, { done: number; total: number }>;
	label: string;
	controller: AbortController;
}

export interface SaveOptions {
	title: string;
	label: string;
	toonTitle: string;
	locale: string;
	level: Level;
	videos: boolean;
	list: ChapterFiles;
	accessUntil: string | null;
}

const key = (toon: string, chapter: number) => `${toon}/${chapter}`;
const href = (path: string) => new URL(asset(path)).href;

function aliasUrls(list: ChapterFiles, saved: ChapterFiles['files']): Record<string, string> {
	const out: Record<string, string> = {};
	for (const [from, to] of Object.entries(aliasesFor(list.files, saved))) out[href(from)] = href(to);
	return out;
}

function cacheReaderCore(signal: AbortSignal): Promise<void> {
	return new Promise((resolve, reject) => {
		const worker = navigator.serviceWorker.controller;
		if (!worker) return reject(new SaveError('storage', 'No service worker'));
		if (signal.aborted) return reject(signal.reason);
		const channel = new MessageChannel();
		const finish = (error?: unknown) => {
			clearTimeout(timer);
			signal.removeEventListener('abort', abort);
			channel.port1.close();
			if (error) reject(error);
			else resolve();
		};
		const abort = () => finish(signal.reason);
		const timer = setTimeout(() => finish(new SaveError('network', 'Reader core save timed out')), 300000);
		signal.addEventListener('abort', abort, { once: true });
		channel.port1.onmessage = ({ data }) => {
			finish(data?.name === 'TypeError' ? new TypeError(data.message) : data ? new DOMException(data.message, data.name) : undefined);
		};
		try {
			worker.postMessage({ type: 'CACHE_READER_CORE' }, [channel.port2]);
		} catch (error) {
			finish(error);
		}
	});
}

class SavedChapters {
	list = $state<SavedManifest[]>([]);
	jobs = $state<Record<string, SaveJob>>({});
	outdated = $state<Record<string, number>>({});
	supported = $state(false);
	failures = $state<Record<string, SaveFailure>>({});
	#loaded: Promise<void> | null = null;
	#running = new Set<string>();

	init() {
		if (!browser || !('caches' in window) || !('serviceWorker' in navigator)) return;
		this.supported = !!navigator.serviceWorker.controller;
		navigator.serviceWorker.addEventListener('controllerchange', () => (this.supported = !!navigator.serviceWorker.controller));
		void this.refresh().then(async () => {
			if (this.supported && navigator.onLine && this.list.length) {
				await whenFirstScreen();
				void cacheReaderCore(AbortSignal.timeout(300000)).catch(() => {});
				for (const m of this.list) void this.#preload(m.toon, m.chapter);
			}
		});
	}

	async #preload(toon: string, chapter: number) {
		for (const path of [`/${toon}`, `/${toon}/chapter/${chapter}`, '/account']) await preloadCode(localizeHref(path)).catch(() => {});
	}

	refresh(): Promise<void> {
		this.#loaded = (async () => {
			const out: SavedManifest[] = [];
			try {
				for (const name of await caches.keys()) {
					if (!isSavedCacheName(name)) continue;
					const cache = await caches.open(name);
					const manifest = (await (await cache.match(manifestUrl()))?.json().catch(() => null)) as SavedManifest | null;
					if (manifest) out.push(manifest);
					else if (!this.#running.has(name)) await caches.delete(name);
				}
			} catch {}
			this.list = out.sort((a, b) => b.savedAt - a.savedAt);
		})();
		return this.#loaded;
	}

	loaded(): Promise<void> {
		return this.#loaded ?? this.refresh();
	}

	get(toon: string, chapter: number): SavedManifest | undefined {
		return this.list.find((m) => m.toon === toon && m.chapter === chapter);
	}

	readable(toon: string, chapter: number): boolean {
		const saved = this.get(toon, chapter);
		return !!saved && savedReadable(saved);
	}

	job(toon: string, chapter: number): SaveJob | undefined {
		return this.jobs[key(toon, chapter)];
	}

	get bytes(): number {
		return this.list.reduce((sum, m) => sum + m.bytes, 0);
	}

	async files(toon: string, chapter: number, locale: string): Promise<ChapterFiles> {
		const url = `${API_URL}/library/toons/${encodeURIComponent(toon)}/chapters/${chapter}/files?locale=${encodeURIComponent(locale)}`;
		const response = await fetch(url, { credentials: 'omit' });
		if (!response.ok) throw new SaveError('server', `files ${response.status}`);
		return (await response.json()) as ChapterFiles;
	}

	#begin(toon: string, chapter: number, mode: SaveJob['mode'], files: ChapterFiles['files'], label: string) {
		const id = key(toon, chapter);
		const name = savedCacheName(toon, chapter);
		const controller = new AbortController();
		const total = files.reduce((sum, f) => sum + fileSize(f), 0);
		const kinds = Object.fromEntries(Object.entries(bytesByKind(files)).map(([k, t]) => [k, { done: 0, total: t }])) as SaveJob['kinds'];
		this.jobs = { ...this.jobs, [id]: { mode, done: 0, total, kinds, label, controller } };
		if (this.failures[id]) {
			const { [id]: _was, ...rest } = this.failures;
			this.failures = rest;
		}
		this.#running.add(name);
		const progress = (bytes: number, kind: SaveKind, unplanned = false) => {
			const job = this.jobs[id];
			if (!job) return;
			const k = job.kinds[kind];
			const grown = unplanned ? bytes : 0;
			this.jobs = {
				...this.jobs,
				[id]: { ...job, done: job.done + bytes, total: job.total + grown, kinds: { ...job.kinds, [kind]: { done: k.done + bytes, total: k.total + grown } } }
			};
		};
		const end = () => {
			this.#running.delete(name);
			const { [id]: _done, ...rest } = this.jobs;
			this.jobs = rest;
		};
		return { name, controller, progress, end };
	}

	#failed(toon: string, chapter: number, error: unknown) {
		const failure = failureOf(error, navigator.onLine);
		this.failures = { ...this.failures, [key(toon, chapter)]: failure };
		console.warn(`[saved] ${toon} ${chapter}: ${failure}`, error);
	}

	failure(toon: string, chapter: number): SaveFailure | null {
		return this.failures[key(toon, chapter)] ?? null;
	}

	async save(toon: string, chapter: number, options: SaveOptions): Promise<'saved' | 'cancelled' | 'failed'> {
		if (this.jobs[key(toon, chapter)]) return 'cancelled';
		const plan = planSave(options.list.files, options.level, options.videos);
		const { name, controller, progress, end } = this.#begin(toon, chapter, 'save', plan.files, `${options.toonTitle} · ${options.label}`);
		try {
			if (!this.list.length) void navigator.storage?.persist?.().catch(() => false);
			await caches.delete(name);
			const cache = await caches.open(name);
			await this.#preload(toon, chapter);
			await cacheReaderCore(controller.signal);
			const docs = await storeDocs(cache, documentUrls(API_URL, toon, chapter, options.locale), controller.signal, (b) => progress(b, 'data', true));
			const files = [...plan.files.map((f) => ({ url: href(f.path), kind: f.kind })), ...loadedFonts().map((url) => ({ url, kind: 'font' }))];
			await storeAll(cache, await caches.open(MEDIA_CACHE), files, controller.signal, (b, kind) => progress(b, saveKindOf(kind), kind === 'font'));

			const kinds = await measureCache(cache, new Set());
			await writeManifest(cache, {
				toon,
				chapter,
				locale: options.locale,
				title: options.title,
				label: options.label,
				toonTitle: options.toonTitle,
				level: options.level,
				videos: options.videos,
				bytes: Object.values(kinds).reduce((sum, b) => sum + b, 0),
				kinds,
				urls: [...new Set(files.map((f) => f.url))],
				docs,
				aliases: aliasUrls(options.list, plan.files),
				version: options.list.version,
				gated: options.list.gated,
				accessUntil: options.list.gated ? options.accessUntil : null,
				savedAt: Date.now()
			});
			this.tellWorker();
			await this.refresh();
			return 'saved';
		} catch (error) {
			await caches.delete(name).catch(() => {});
			if (controller.signal.aborted) return 'cancelled';
			this.#failed(toon, chapter, error);
			return 'failed';
		} finally {
			end();
		}
	}

	async update(saved: SavedManifest, list: ChapterFiles, plan: RefreshPlan): Promise<'updated' | 'cancelled' | 'failed'> {
		const { toon, chapter } = saved;
		if (this.jobs[key(toon, chapter)]) return 'cancelled';
		const { name, controller, progress, end } = this.#begin(toon, chapter, 'refresh', plan.add, `${saved.toonTitle ?? toon} · ${saved.label ?? chapter}`);
		const cache = await caches.open(name);
		const had = new Set(saved.urls);
		const files = plan.add.map((f) => ({ url: href(f.path), kind: f.kind }));
		try {
			await this.#preload(toon, chapter);
			await cacheReaderCore(controller.signal);
			await storeAll(cache, await caches.open(MEDIA_CACHE), files, controller.signal, (b, kind) => progress(b, saveKindOf(kind)));
			const docs = await storeDocs(cache, documentUrls(API_URL, toon, chapter, saved.locale), controller.signal, (b) => progress(b, 'data', true), saved.docs);
			const drop = new Set(plan.drop);
			const kinds = await measureCache(cache, drop);
			const kept = planSave(list.files, saved.level, saved.videos).files;
			await writeManifest(cache, {
				...saved,
				bytes: Object.values(kinds).reduce((sum, b) => sum + b, 0),
				kinds,
				urls: plan.urls,
				docs,
				aliases: aliasUrls(list, kept),
				version: list.version,
				gated: list.gated,
				accessUntil: list.gated ? saved.accessUntil : null,
				refreshedAt: Date.now()
			});
			for (const url of drop) await cache.delete(url);
			const { [key(toon, chapter)]: _was, ...rest } = this.outdated;
			this.outdated = rest;
			this.tellWorker();
			await this.refresh();
			return 'updated';
		} catch (error) {
			for (const { url } of files) if (!had.has(url)) await cache.delete(url).catch(() => false);
			if (controller.signal.aborted) return 'cancelled';
			this.#failed(saved.toon, saved.chapter, error);
			return 'failed';
		} finally {
			end();
		}
	}

	cancel(toon: string, chapter: number) {
		this.jobs[key(toon, chapter)]?.controller.abort();
	}

	async remove(toon: string, chapter: number) {
		this.cancel(toon, chapter);
		await caches.delete(savedCacheName(toon, chapter)).catch(() => {});
		const { [key(toon, chapter)]: _was, ...rest } = this.outdated;
		this.outdated = rest;
		this.tellWorker();
		await this.refresh();
	}

	async removeAll() {
		for (const id of Object.keys(this.jobs)) this.jobs[id]?.controller.abort();
		for (const name of await caches.keys()) if (isSavedCacheName(name)) await caches.delete(name);
		this.outdated = {};
		this.tellWorker();
		await this.refresh();
	}

	async checkAccess(access: { known: boolean; valid: boolean; until: string | null }) {
		await this.loaded();
		const gone = toPurge(this.list, access);
		for (const m of gone) await caches.delete(savedCacheName(m.toon, m.chapter)).catch(() => {});
		if (access.known && access.valid) {
			for (const m of this.list) {
				if (!m.gated || m.accessUntil === access.until) continue;
				await writeManifest(await caches.open(savedCacheName(m.toon, m.chapter)), { ...m, accessUntil: access.until });
			}
		}
		if (gone.length) this.tellWorker();
		await this.refresh();
	}

	tellWorker() {
		navigator.serviceWorker?.controller?.postMessage({ type: 'SAVED_CHANGED' });
	}
}

export const savedChapters = new SavedChapters();
