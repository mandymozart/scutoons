// One tooltip for every tool (owner 2026-10-02: "we need universal tooltip styling"). Takes over the native `title`
// tooltips of the whole document: on hover and on keyboard focus the title is shown in one `.sc-tooltip` (styled in
// @scutoons/tokens tools.css), placed below the element (above when there is no room; beside a `data-sc-tip="side"`
// menu for its items) and kept inside the window;
// multi-line titles keep their line breaks. While shown, the title moves to `data-sc-title` so the browser's own
// tooltip doesn't appear as well; an element without an accessible name gets the title as its aria-label.
//
//   onMount(() => installTooltips());   // in a tool's root layout; returns the uninstall function

const GAP = 6;
const DELAY_MS = 350;

type Box = { left: number; top: number; right: number; bottom: number };

/**
 * Where the tooltip of `box` goes: below it (above when there is no room), inside the view. With `beside` (the box of the
 * menus it belongs to, marked `data-sc-tip="side"`, a menu opened from another's line included) it goes right of them, level
 * with the item – left when the right has no room, below or above them when neither side has – so it never covers an item.
 */
/** Whether `el` is a popover shown now – false on a browser without the `:popover-open` pseudo-class, which throws on it */
export const popoverOpen = (el: Pick<Element, 'matches'>): boolean => {
	try {
		return el.matches(':popover-open');
	} catch {
		return false;
	}
};

export function tipPlace(box: Box, tip: { width: number; height: number }, view: { width: number; height: number }, beside?: Box): { left: number; top: number } {
	const clampLeft = (left: number) => Math.max(GAP, Math.min(left, view.width - tip.width - GAP));
	if (beside) {
		const top = Math.max(GAP, Math.min(box.top + (box.bottom - box.top - tip.height) / 2, view.height - tip.height - GAP));
		if (beside.right + GAP + tip.width <= view.width - GAP) return { left: beside.right + GAP, top };
		if (beside.left - GAP - tip.width >= GAP) return { left: beside.left - GAP - tip.width, top };
		if (beside.bottom + GAP + tip.height <= view.height - GAP) return { left: clampLeft(box.left), top: beside.bottom + GAP };
		if (beside.top - GAP - tip.height >= GAP) return { left: clampLeft(box.left), top: beside.top - GAP - tip.height };
		return { left: clampLeft(beside.right + GAP), top };
	}
	const left = clampLeft(box.left);
	let top = box.bottom + GAP;
	if (top + tip.height > view.height - GAP && box.top - tip.height - GAP > 0) top = box.top - tip.height - GAP;
	return { left, top };
}

/** The box round every `data-sc-tip="side"` menu `el` lies in (a settings menu and the folded menu it opened from) */
function sideBox(el: Element): Box | undefined {
	let box: Box | undefined;
	for (let m = el.closest('[data-sc-tip="side"]'); m; m = m.parentElement?.closest('[data-sc-tip="side"]') ?? null) {
		const r = m.getBoundingClientRect();
		box = box ? { left: Math.min(box.left, r.left), top: Math.min(box.top, r.top), right: Math.max(box.right, r.right), bottom: Math.max(box.bottom, r.bottom) } : r;
	}
	return box;
}

export function installTooltips(root: Document = document): () => void {
	const tip = root.createElement('div');
	tip.className = 'sc-tooltip';
	tip.setAttribute('role', 'tooltip');
	tip.id = 'sc-tooltip';
	// a popover in the top layer, shown again on each show so it lies over the menus opened before it
	tip.setAttribute('popover', 'manual');
	tip.hidden = true;
	root.body.appendChild(tip);

	let current: HTMLElement | null = null;
	let timer: ReturnType<typeof setTimeout> | undefined;

	const textOf = (el: HTMLElement) => el.getAttribute('title') ?? el.dataset.scTitle ?? '';

	function show(el: HTMLElement) {
		const text = textOf(el);
		if (!text) return;
		if (el.hasAttribute('title')) {
			el.dataset.scTitle = text;
			el.removeAttribute('title');
		}
		if (!el.hasAttribute('aria-label') && !el.hasAttribute('aria-labelledby') && !el.textContent?.trim()) el.setAttribute('aria-label', text);
		el.setAttribute('aria-describedby', tip.id);
		current = el;
		tip.textContent = text;
		tip.hidden = false;
		if (popoverOpen(tip)) tip.hidePopover?.();
		tip.showPopover?.();
		place(el);
	}

	function place(el: HTMLElement) {
		const view = root.documentElement;
		const at = tipPlace(el.getBoundingClientRect(), { width: tip.offsetWidth, height: tip.offsetHeight }, { width: view.clientWidth, height: view.clientHeight }, sideBox(el));
		tip.style.left = `${at.left}px`;
		tip.style.top = `${at.top}px`;
	}

	function hide() {
		clearTimeout(timer);
		if (current) {
			if (current.dataset.scTitle) {
				current.setAttribute('title', current.dataset.scTitle);
				delete current.dataset.scTitle;
			}
			current.removeAttribute('aria-describedby');
		}
		current = null;
		tip.hidden = true;
		if (popoverOpen(tip)) tip.hidePopover?.();
	}

	const target = (e: Event) => (e.target instanceof Element ? (e.target.closest('[title], [data-sc-title]') as HTMLElement | null) : null);

	function over(e: Event) {
		const el = target(e);
		if (el === current) return;
		hide();
		if (!el) return;
		// take the title away at once so the native tooltip never starts
		if (el.hasAttribute('title')) {
			el.dataset.scTitle = el.getAttribute('title') ?? '';
			el.removeAttribute('title');
		}
		current = el;
		timer = setTimeout(() => current === el && show(el), e.type === 'focusin' ? 0 : DELAY_MS);
	}

	function out(e: Event) {
		const next = (e as MouseEvent | FocusEvent).relatedTarget;
		if (current && next instanceof Node && current.contains(next)) return;
		hide();
	}

	const key = (e: KeyboardEvent) => e.key === 'Escape' && hide();

	root.addEventListener('pointerover', over);
	root.addEventListener('pointerout', out);
	root.addEventListener('focusin', over);
	root.addEventListener('focusout', out);
	root.addEventListener('keydown', key);
	root.addEventListener('scroll', hide, true);
	root.addEventListener('pointerdown', hide);

	return () => {
		hide();
		root.removeEventListener('pointerover', over);
		root.removeEventListener('pointerout', out);
		root.removeEventListener('focusin', over);
		root.removeEventListener('focusout', out);
		root.removeEventListener('keydown', key);
		root.removeEventListener('scroll', hide, true);
		root.removeEventListener('pointerdown', hide);
		tip.remove();
	};
}
