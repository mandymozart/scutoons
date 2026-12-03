// A slot's side of a drag: the host says whether the dragged file fits, the slot lights or shows why not.
import { mediaHost } from './setup.ts';
import type { DropAnswer, SlotPick } from './slot-host.ts';

export class SlotDrop {
	/** the host's answer while a file is over the slot */
	answer = $state<DropAnswer | null>(null);

	private dismiss: (() => void) | void = undefined;

	constructor(readOwner: () => unknown, private request: () => SlotPick) {
		$effect.pre(() => {
			readOwner();
			return () => this.cancel();
		});
	}

	private cancel() {
		this.dismiss?.();
		this.dismiss = undefined;
	}

	pick = (request = this.request()) => {
		this.cancel();
		this.dismiss = mediaHost()?.pick(request);
	};

	over = (event: DragEvent) => {
		const answer = mediaHost()?.over(event, this.request()) ?? null;
		this.answer = answer;
		if (!answer?.ok) return;
		event.preventDefault();
		if (event.dataTransfer) event.dataTransfer.dropEffect = 'copy';
	};

	leave = () => {
		this.answer = null;
	};

	drop = (event: DragEvent) => {
		this.answer = null;
		const host = mediaHost();
		const request = this.request();
		if (!host?.over(event, request)) return;
		this.cancel();
		this.dismiss = host.drop(event, request);
	};
}
