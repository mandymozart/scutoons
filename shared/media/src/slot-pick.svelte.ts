import { mediaHost } from './setup.ts';
import type { SlotPick } from './slot-host.ts';

/** Release the opening field's request when the field rebinds or unmounts. */
export function slotPicker(readOwner: () => unknown) {
	let dismiss: (() => void) | void;
	$effect.pre(() => {
		readOwner();
		return () => {
			dismiss?.();
			dismiss = undefined;
		};
	});
	return (request: SlotPick) => {
		dismiss = mediaHost()?.pick(request);
	};
}
