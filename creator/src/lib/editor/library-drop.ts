// The Library as the creator's media host: a slot's pick opens the Library on what fits, a tile dragged over a slot or
// a tree row (a slice row, a mood cell) asks the core whether the file fits; a drop that doesn't fit says why.
import type { AssetFamily, DropAnswer, LibraryFitAnswer, MediaHost, PickedFile, SlotFit, SlotPick } from '@scutoons/media';
import { MEDIA_QUALITIES, VIDEO_QUALITY_LABELS, type RegistryCharacter } from '@scutoons/content';
import { library } from '$lib/editor/library.svelte.ts';
import { imageRatio, libraryPiece, type PickedPiece } from '$lib/editor/collage-pick.ts';
import { asset } from '$lib/utils/cdn.ts';
import { toast } from '$lib/toasts.ts';
import { m } from '$lib/paraglide/messages.js';

export const ASSET_DRAG = 'application/x-scutoons-asset';

/** a Library tile is being dragged (its data can only be read on the drop) */
export const isAssetDrag = (e: DragEvent): boolean => !!e.dataTransfer?.types.includes(ASSET_DRAG);

/** the misfit in words */
export function misfitWords(answer: LibraryFitAnswer): string {
	if (answer.ok) return '';
	if ('unknown' in answer) return m['library.drop_unknown']();
	if (answer.square) return m['library.drop_not_square']();
	return m['library.drop_misfit']({ got: m[`library.kind_${answer.got}`](), wants: answer.wants.map((k) => m[`library.kind_${k}`]()).join(' / ') });
}

/** a family's files as a slot reads them (its levels, its still) */
const filesOf = (family: AssetFamily | null): PickedFile[] => family?.versions.map(({ path, kind, quality, label }) => {
	// The shelf reads the rendition name even when the registry has no quality tag.
	const namedLevel = kind === 'video' ? MEDIA_QUALITIES.find((level) => VIDEO_QUALITY_LABELS[level] === label) : undefined;
	return { path, kind, quality: quality ?? namedLevel ?? null };
}) ?? [];

/** while a tile is over a target that takes `fit`: whether it fits, and why not (null: no tile is dragged) */
export function overAsset(e: DragEvent, fit: SlotFit): DropAnswer | null {
	if (!isAssetDrag(e)) return null;
	const answer = library.dragging ? library.takes(library.dragging, fit) : null;
	return !answer || answer.ok ? { ok: true } : { ok: false, why: misfitWords(answer) };
}

/** the drop of a tile on a target that takes `fit`: `apply` with the file when it fits, else the reason as a toast */
export function dropAsset(e: DragEvent, fit: SlotFit, apply: (path: string, files: PickedFile[]) => void): boolean {
	const raw = e.dataTransfer?.getData(ASSET_DRAG);
	library.dragging = null;
	if (!raw) return false;
	e.preventDefault();
	let path = '';
	try {
		path = String(JSON.parse(raw).path ?? '');
	} catch {
		return false;
	}
	const answer = library.takes(path, fit);
	if (answer.ok) apply(path, filesOf(library.familyOf(path)));
	else toast(misfitWords(answer), { type: 'warning', kind: 'library' });
	return answer.ok;
}

async function dropFile(file: File, request: SlotPick, live: () => boolean) {
	try {
		if (!library.core) await library.load();
		if (!live()) return;
		const asked = library.core?.uploadPath(file.name, null, request.place) ?? null;
		const path = await library.uploadAndRefresh(file, asked);
		if (!live()) return;
		const answer = library.takes(path, request);
		if (answer.ok) request.onpick(path, filesOf(library.familyOf(path)));
		else toast(misfitWords(answer), { type: 'warning', kind: 'library' });
	} catch (error) {
		if (live()) toast(m['library.upload_failed']({ reason: error instanceof Error ? error.message : String(error) }), { type: 'error', kind: 'library' });
	}
}

/** what answers every media slot in the creator (setupMedia's `host`) */
export const libraryHost: MediaHost = {
	pick(request) {
		void library.load();
		return library.startPick({
			label: request.label,
			kinds: request.kinds,
			square: request.square,
			value: request.value || undefined,
			folder: request.place || undefined,
			onpick: (path) => request.onpick(path, filesOf(library.familyOf(path)))
		});
	},
	over(event, fit) {
		return overAsset(event, fit) ?? (event.dataTransfer?.types.includes('Files') ? { ok: true } : null);
	},
	drop(event, request) {
		if (isAssetDrag(event)) {
			dropAsset(event, request, request.onpick);
			return;
		}
		const file = event.dataTransfer?.files[0];
		if (!file) return;
		event.preventDefault();
		event.stopPropagation();
		const focus = library.focusRevision;
		let active = true;
		void dropFile(file, request, () => active && library.focusRevision === focus);
		return () => { active = false; };
	}
};

/** a collage piece from the Library: any picture; one without sizes gets its ratio by decoding it */
export function pickPiece(label: string, characters: readonly RegistryCharacter[], onpick: (piece: PickedPiece) => void) {
	void library.load();
	library.startPick({
		label,
		kinds: ['image'],
		onpick: (path) => {
			const piece = libraryPiece(path, library.familyOf(path), characters);
			if (piece.ratio) return onpick(piece);
			void imageRatio(asset(piece.src)).then((ratio) => onpick({ ...piece, ratio: ratio ?? undefined }));
		}
	});
}
