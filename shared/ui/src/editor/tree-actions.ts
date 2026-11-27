export type TreeActionId = 'add' | 'duplicate' | 'group' | 'remove';

export interface TreeAction {
	id: TreeActionId;
	label: string;
	icon: string;
	disabled: boolean;
	run: () => void;
}

export const treeActionHints: Record<TreeActionId, string> = {
	add: 'Insert', duplicate: 'Ctrl+D', group: 'Ctrl+G', remove: 'Delete'
};

export function treeShortcut(event: Pick<KeyboardEvent, 'key' | 'ctrlKey' | 'metaKey' | 'altKey' | 'shiftKey'>): TreeActionId | undefined {
	if (event.altKey || event.shiftKey) return;
	if (event.ctrlKey || event.metaKey) {
		switch (event.key.toLowerCase()) {
			case 'd': return 'duplicate';
			case 'g': return 'group';
		}
	} else {
		switch (event.key) {
			case 'Insert': return 'add';
			case 'Delete':
			case 'Backspace': return 'remove';
		}
	}
}
