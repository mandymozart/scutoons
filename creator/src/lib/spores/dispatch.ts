import type { SporeGesture } from './view.ts';

export type SporeOp = Extract<SporeGesture, { kind: 'weave' | 'cut' | 'reconnect' | 'set' | 'fire' }>;

export interface SporeHandlers {
	enter?: (address: string) => void;
	openEditor?: (address: string) => void;
	level?: (address: string) => void;
	apply?: (op: SporeOp) => void;
}

export function dispatchSporeGesture(offer: SporeHandlers | null, gesture: SporeGesture): void {
	switch (gesture.kind) {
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
		case 'set':
		case 'fire':
			offer?.apply?.(gesture);
			break;
	}
}
