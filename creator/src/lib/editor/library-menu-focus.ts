type VerticalBounds = Pick<DOMRect, 'top' | 'bottom'>;

export function originScrollOffset(origin: VerticalBounds, pane: VerticalBounds, head: VerticalBounds, drawerTop: number, topmost: boolean) {
	const stickyTop = pane.top + (head.bottom - head.top);
	const bottom = drawerTop - stickyTop >= origin.bottom - origin.top ? Math.min(pane.bottom, drawerTop) : pane.bottom;
	if (topmost && origin.top >= Math.max(pane.top, head.bottom) && origin.bottom <= bottom) return 0;

	// Aim inside the band, clear of shell controls laid over the pane edges.
	return (origin.top + origin.bottom - stickyTop - bottom) / 2;
}

/** Scroll only the Library's host pane. Return false if sticky Details still covers the origin. */
export function revealFileMenuOrigin(origin: HTMLElement, head: HTMLElement, drawer: HTMLElement | null) {
	let pane = origin.parentElement;
	while (pane && !['auto', 'scroll'].includes(getComputedStyle(pane).overflowY)) pane = pane.parentElement;
	if (!pane) return true;

	const bounds = pane.getBoundingClientRect();
	const paneTop = Math.max(0, bounds.top + pane.clientTop);
	const paneBottom = Math.min(window.innerHeight, bounds.top + pane.clientTop + pane.clientHeight);
	const rect = origin.getBoundingClientRect();
	const drawerTop = drawer?.getBoundingClientRect().top ?? paneBottom;
	const hit = document.elementFromPoint(rect.left + rect.width / 2, rect.top + rect.height / 2);
	const offset = originScrollOffset(rect, { top: paneTop, bottom: paneBottom }, head.getBoundingClientRect(), drawerTop, origin.contains(hit));
	if (offset) pane.scrollBy({ top: offset, behavior: 'instant' });
	if (!drawer) return true;

	const target = origin.getBoundingClientRect();
	const details = drawer.getBoundingClientRect();
	const left = Math.max(0, bounds.left + pane.clientLeft, target.left, details.left);
	const right = Math.min(window.innerWidth, bounds.left + pane.clientLeft + pane.clientWidth, target.right, details.right);
	const overlapTop = Math.max(0, bounds.top + pane.clientTop, target.top, details.top);
	const overlapBottom = Math.min(paneBottom, target.bottom, details.bottom);
	return left >= right || overlapTop >= overlapBottom
		|| !drawer.contains(document.elementFromPoint((left + right) / 2, (overlapTop + overlapBottom) / 2));
}
