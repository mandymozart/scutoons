export function menuDwell<Id>(open: (id: Id) => void, close: () => void) {
	let timer: ReturnType<typeof setTimeout> | undefined;

	function cancel() {
		clearTimeout(timer);
		timer = undefined;
	}

	function wait(action: () => void, delay: number) {
		cancel();
		timer = setTimeout(() => {
			timer = undefined;
			action();
		}, delay);
	}

	return {
		enter: (id: Id) => wait(() => open(id), 150),
		leave: () => wait(close, 250),
		cancel
	};
}
