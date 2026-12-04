import type { SporeGesture, WireOptions } from './view.ts';

export type SporeOp = Extract<SporeGesture, { kind: 'weave' | 'cut' | 'reconnect' | 'set' | 'fire' | 'group' | 'add_spore' }>;

export interface SporeHandlers {
	enter?: (address: string) => void;
	openEditor?: (address: string) => void;
	level?: (address: string) => void;
	apply?: (op: SporeOp) => void;
	wireOptions?: WireOptions;
}

export type SporeMenu = Extract<SporeGesture, { kind: 'menu' | 'addMenu' }>;

/** What the panel itself does: open the one menu (M1) with the core's lines for a spore. */
export interface SporeHost {
	menu?: (request: SporeMenu) => void;
	/** fetch the inside at `address` and draw it in place of `spore` */
	unfold?: (spore: string, address: string) => void;
	/** a change asked of an unfolded inside was refused: say why */
	refused?: (text: string) => void;
}

export function dispatchSporeGesture(offer: SporeHandlers | null, gesture: SporeGesture, host: SporeHost = {}): void {
	switch (gesture.kind) {
		case 'menu':
		case 'addMenu':
			host.menu?.(gesture);
			break;
		case 'unfold':
			host.unfold?.(gesture.spore, gesture.address);
			break;
		case 'refused':
			host.refused?.(gesture.text);
			break;
		case 'enter':
		case 'follow':
			offer?.enter?.(gesture.address);
			break;
		case 'openEditor':
			offer?.openEditor?.(gesture.address);
			break;
		case 'level':
			offer?.level?.(gesture.address);
			break;
		case 'weave':
		case 'cut':
		case 'reconnect':
		case 'add_spore':
		case 'group':
		case 'set':
		case 'fire':
			offer?.apply?.(gesture);
			break;
	}
}

/** Carry a cable gesture and the edge that was on screen to a scope's edit endpoint. */
export type FaceEdit = { kind: 'face'; spore: string; face: import('@scutoons/api').Spores.Faces | null };

export function faceEdit(spore: string, face: FaceEdit['face']): FaceEdit {
	return { kind: 'face', spore, face };
}

export function cableEdit(weave: import('@scutoons/api').Spores.Weave, operation: SporeOp | FaceEdit) {
	if (operation.kind === 'fire') return null;
	if (operation.kind === 'weave' || operation.kind === 'set' || operation.kind === 'face' || operation.kind === 'group' || operation.kind === 'add_spore') return operation;
	const expected = weave.threads.find((edge) => edge.id === operation.thread);
	if (!expected) throw new Error('The cable is no longer projected.');
	return { ...operation, expected };
}
