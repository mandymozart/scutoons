// The shell's addresses (research/redesign/PLAN.md §2.1): every opened item is a tab named by its `kind:id` address, and
// its kind decides the workspace it opens in. The creator's routes stay the URLs (RULES I1 covers only the reader's),
// so a route reads as an address and an address leads back to a route. Pure: test/shell.test.ts.
import { CATALOG_DOC_KINDS, catalogDocKey, type CatalogDocKind } from '@scutoons/api';
import { parseEntityKey } from '@scutoons/content';

/** what an opened item is edited in – one background and its default panels each */
export type WorkspaceKind = 'toon' | 'chapter' | 'character' | 'catalog' | 'map' | 'scene' | 'spores' | 'text' | 'help';

/** an item's kind → its workspace and the icon its tab carries */
const KINDS: Record<string, { workspace: WorkspaceKind; icon: string }> = {
	toon: { workspace: 'toon', icon: 'book' },
	season: { workspace: 'toon', icon: 'layers' },
	chapter: { workspace: 'chapter', icon: 'columns' },
	character: { workspace: 'character', icon: 'smile' },
	characters: { workspace: 'character', icon: 'users' },
	catalog: { workspace: 'catalog', icon: 'package' },
	map: { workspace: 'map', icon: 'map' },
	scene: { workspace: 'scene', icon: 'box' },
	scenes: { workspace: 'scene', icon: 'box' },
	spores: { workspace: 'spores', icon: 'share-2' },
	kanon: { workspace: 'text', icon: 'file-text' },
	guide: { workspace: 'help', icon: 'help-circle' },
	notifications: { workspace: 'help', icon: 'bell' }
};
const CATALOG = { workspace: 'catalog' as const, icon: 'package' };
/** a file's kind (the Library's `image`, `video` …) → its icon */
export const FILE_ICONS: Readonly<Record<string, string>> = { image: 'image', video: 'film', audio: 'music', model: 'box', animation: 'activity', file: 'file' };

export const kindOf = (address: string): string => address.slice(0, Math.max(0, address.indexOf(':'))) || address;

/** the workspace an address opens in (an unknown kind: none – it is not a tab) */
export function workspaceOf(address: string): WorkspaceKind | null {
	if (catalogDocKey(address)) return 'catalog';
	return KINDS[kindOf(address)]?.workspace ?? null;
}

export function iconOf(address: string): string {
	if (catalogDocKey(address)) return CATALOG.icon;
	return KINDS[kindOf(address)]?.icon ?? 'file';
}

/** Stored tabs, picks and uses naming retired editor addresses are dropped (`generator:new` was the Generate workspace's tab; a Library generator a slot holds stays; `storyboard:` was the Storyboard workspace's, `rig:` and `module:` Sound design's). */
const GONE_ADDRESSES: readonly string[] = ['characters:wanted', 'experiences:all', 'catalog:experiences', 'generator:new'];
export const isGone = (address: string): boolean => GONE_ADDRESSES.includes(address) || ['experience', 'storyboard', 'rig', 'module'].includes(kindOf(address));

/** the kinds the deck edits and the creator only keeps a record of: their old editor URL (`/edit/<address>`) shows that record */
const RECORD_KINDS: readonly string[] = ['rig', 'module'];
/** a rig's or a module's record: the Library's details with Open in deck; any other address: null */
export const recordHref = (address: string): string | null => {
	const kind = kindOf(address);
	return RECORD_KINDS.includes(kind) && address.length > kind.length + 1 ? `/edit/${address}` : null;
};
/** a URL that shows such a record */
export const isRecordPath = (href: string): boolean => href.startsWith('/edit/') && !!recordHref(decodeURIComponent(href.slice(6).split(/[?#]/)[0]));

/** Retired Creator URLs (the XR experiences, the Generate workspace #1115) may still be in the browser's recent places. */
export const isRemovedPath = (href: string): boolean => /^\/(?:(?:catalog\/)?experiences|generate)(?:[/?#]|$)/.test(href);

/** the areas' own addresses (a list, not one item): what their tab is called before an item is picked */
export const AREAS = {
	characters: 'characters:all',
	map: 'map:world',
	scenes: 'scenes:all',
	spores: 'spores:universe',
	guide: 'guide:style',
	notifications: 'notifications:push'
} as const;

/** an area's list tab (`scenes:all`) opened one of its items (`scene:x`): the tab becomes that item, no second tab beside it */
export function pickedInArea(front: string | null, address: string | null): boolean {
	if (!front || !address || front === address || !(Object.values(AREAS) as string[]).includes(front)) return false;
	const ws = workspaceOf(front);
	return ws !== null && ws === workspaceOf(address);
}

/**
 * A navigation brought another item to the front: its page starts at the top. The stage scrolls itself (not the window),
 * so the router's own scroll reset never reaches it; Back keeps where the page was.
 */
export function startsAtTop(from: URL | null | undefined, to: URL | null | undefined, type: string): boolean {
	if (!from || !to || type === 'popstate' || type === 'enter') return false;
	return addressOf(from.pathname, from.search) !== addressOf(to.pathname, to.search);
}

const TOON = /^[a-z0-9][a-z0-9_-]*$/;
const RESERVED = new Set(['workspace', 'characters', 'map', 'scenes', 'spores', 'guide', 'notifications', 'catalog', 'edit', 'kanon', 'generate', 'toons', 'docs', 'h', 'kit']);

/**
 * The address a creator URL edits: one item per tab, so a toon's own pages (its board, script, credits,
 * settings) are the toon's tab, a season's cover and script the season's, a chapter's script the chapter's. Home (`/`,
 * `/toons`) and anything unknown: null.
 */
export function addressOf(pathname: string, search = ''): string | null {
	if (isRemovedPath(pathname)) return null;
	const params = new URLSearchParams(search);
	const parts = pathname.split('/').filter(Boolean).map((p) => decodeURIComponent(p));
	const [first, second, third, fourth] = parts;
	if (!first || first === 'toons') return null;
	switch (first) {
		case 'characters': {
			const id = params.get('id');
			return id ? `character:${id}` : AREAS.characters;
		}
		case 'map':
			return AREAS.map;
		case 'scenes':
			return second ? `scene:${second}` : AREAS.scenes;
		case 'spores':
			return AREAS.spores;
		case 'guide':
			return AREAS.guide;
		case 'notifications':
			return AREAS.notifications;
		case 'catalog': {
			if (second === 'items' && third && fourth === 'collage') return `item:${third}`;
			const page = (second && second in CATALOG_DOC_KINDS ? second : 'items') as CatalogDocKind;
			const id = params.get('id');
			return id ? `${CATALOG_DOC_KINDS[page]}:${id}` : `catalog:${page}`;
		}
		case 'edit':
			// a rig's or a module's record: no tab of its own
			return null;
		case 'kanon':
			return second ? `kanon:${second}` : null;
	}
	if (RESERVED.has(first) || !TOON.test(first)) return null;
	if (second === 'season' && third) return `season:${first}:${third}`;
	if (second === 'chapter' && third) return `chapter:${first}:${third}`;
	return `toon:${first}`;
}

/** the old Storyboard page: it opens the chapter in the deck's Story */
export const storyHref = (toon: string, chapter: number): string => `/${toon}/chapter/${chapter}/storyboard`;

/** where an address is edited (its default page); unknown: null */
export function hrefOf(address: string): string | null {
	const [kind, ...rest] = address.split(':');
	const id = rest.join(':');
	if (address === AREAS.characters) return '/characters';
	if (address === AREAS.map || kind === 'place' || kind === 'route' || kind === 'region') return kind === 'map' ? '/map' : `/map?${kind === 'place' ? 'location' : kind}=${encodeURIComponent(id)}`;
	if (address === AREAS.scenes) return '/scenes';
	if (address === AREAS.spores) return '/spores';
	if (address === AREAS.guide) return '/guide';
	if (address === AREAS.notifications) return '/notifications';
	if (kind === 'catalog' && id && Object.hasOwn(CATALOG_DOC_KINDS, id)) return `/catalog/${encodeURIComponent(id)}`;
	const record = recordHref(address);
	if (record) return record;
	const doc = catalogDocKey(address);
	if (doc) return `/catalog/${doc.kind}?id=${encodeURIComponent(doc.id)}`;
	const ref = parseEntityKey(address);
	switch (ref?.kind) {
		case 'toon':
			return ref.toon ? `/${ref.toon}` : null;
		case 'season':
			return `/${ref.toon}/season/${ref.number}`;
		case 'chapter':
			return `/${ref.toon}/chapter/${ref.number}`;
		case 'storyboard':
			return storyHref(ref.toon ?? '', ref.number ?? 0);
		case 'character':
			return `/characters?id=${encodeURIComponent(ref.id ?? '')}`;
		case 'scene':
			return `/scenes/${encodeURIComponent(ref.id ?? '')}`;
		case 'kanon':
			return `/kanon/${ref.id}`;
	}
	return null;
}

/**
 * An address as the Log's scope: a path of `word/id` pairs, a toon's items under `toon/<id>`, a chapter under its season
 * when `seasonOf` knows it (`chapter:catpope:3` → `toon/catpope/season/1/chapter/3`); any other `kind:id` → `kind/id`.
 */
export function scopeOf(address: string | null | undefined, seasonOf?: (toon: string, chapter: number) => number | null | undefined): string | null {
	if (!address) return null;
	const ref = parseEntityKey(address);
	if (ref?.toon && (ref.kind === 'toon' || ref.kind === 'season' || ref.kind === 'chapter' || ref.kind === 'storyboard')) {
		const toon = `toon/${ref.toon}`;
		if (ref.kind === 'toon') return toon;
		if (ref.kind === 'season') return `${toon}/season/${ref.number}`;
		const season = seasonOf?.(ref.toon, ref.number ?? 0);
		const chapter = `${toon}${season != null ? `/season/${season}` : ''}/chapter/${ref.number}`;
		return ref.kind === 'storyboard' ? `${chapter}/storyboard` : chapter;
	}
	return address.split(':').filter(Boolean).join('/') || null;
}

/** an address typed by hand (`character:catpope`, `chapter:catpope:3`): its page when it is one */
export function resolveTyped(text: string): string | null {
	const address = text.trim();
	if (!address.includes(':')) return null;
	return workspaceOf(address) || parseEntityKey(address) ? hrefOf(address) : null;
}
