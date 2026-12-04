/** Product and edition IDs are independent. Only a product's own item_id identifies its item. */
export function belongsToItem(product: Record<string, unknown> | null | undefined, itemId: string): boolean {
	return !!itemId && !!product && !product.removed && product.item_id === itemId;
}
