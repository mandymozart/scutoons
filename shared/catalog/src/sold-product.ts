/** Product and edition IDs are independent. Only a product's own item_id identifies its item. */
export function belongsToItem(product: Record<string, unknown> | null | undefined, itemId: string): boolean {
	return !!itemId && !!product && !product.removed && product.item_id === itemId;
}

export interface SoldEditionLink {
	id: string;
	source: 'item' | 'product' | 'both';
}

/** Call with the references of the open item and its verified Sold product. */
export function soldEditionLinks(itemEdition: unknown, productEdition: unknown): SoldEditionLink[] {
	const links: SoldEditionLink[] = [];
	if (typeof itemEdition === 'string' && itemEdition) {
		links.push({ id: itemEdition, source: itemEdition === productEdition ? 'both' : 'item' });
	}
	if (typeof productEdition === 'string' && productEdition && productEdition !== itemEdition) {
		links.push({ id: productEdition, source: 'product' });
	}
	return links;
}

export function matchesEdition(data: Record<string, unknown> | null | undefined, id: string): boolean {
	return !!data && data.id === id && !data.removed;
}
