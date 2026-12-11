import type { Spores } from '@scutoons/api';
import type { WireOptions } from './view.ts';

export type SporeOp = Extract<Spores.Gesture, { kind: 'weave' | 'cut' | 'reconnect' | 'set' | 'fire' | 'group' | 'add_spore' | 'move_spores' }>;

export interface SporeHandlers {
	enter?: (address: string) => void;
	openEditor?: (address: string) => void;
	level?: (address: string) => void;
	apply?: (op: SporeOp) => void;
	wireOptions?: WireOptions;
}

export type SporeMenu = Extract<Spores.Gesture, { kind: 'menu' | 'addMenu' }>;

/** What the panel itself does: open the one menu (M1) with the core's lines for a spore. */
export interface SporeHost {
	menu?: (request: SporeMenu) => void;
	/** fetch the inside at `address` and draw it in place of `spore` */
	unfold?: (spore: string, address: string) => void;
	/** a change asked of an unfolded inside was refused: say why */
	refused?: (text: string) => void;
}

export function dispatchSporeGesture(offer: SporeHandlers | null, gesture: Spores.Gesture, host: SporeHost = {}): void {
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
		case 'text':
			// Frame/Render look choices belong to the Story canvas host; the creator's generic panel has none to offer.
			break;
		case 'weave':
		case 'cut':
		case 'reconnect':
		case 'add_spore':
		case 'move_spores':
		case 'group':
		case 'set':
		case 'fire':
			offer?.apply?.(gesture);
			break;
	}
}
