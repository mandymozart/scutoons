// What the Library's rows of sold things end with: the shop's own catalog (GET /api/products/, the products in the
// database the shop front is generated from), read once a visit when a row first asks; the mark is library-list.ts'.
// The price is the shop's (the default variant's), sold out when every variant is – the shop's own rule.
import { createProductsApi } from '@scutoons/api';
import type { Product } from '@scutoons/content';
import { api } from '$lib/api.ts';
import { soldIndex, soldMark } from '$lib/editor/library-list.ts';
import { getLocale } from '$lib/paraglide/runtime.js';
import { shared } from '$lib/utils/shared.ts';

class Sold {
	private index = $state.raw<ReadonlyMap<string, readonly Product[]>>(new Map());
	private currency = 'EUR';
	private asked = false;

	/** an entry's mark: its price, sold out, or null (not sold, or the shop's catalog not read) */
	mark(address: string): ReturnType<typeof soldMark> {
		if (!this.asked) {
			this.asked = true;
			void createProductsApi(api)
				.fetchProducts()
				.then((catalog) => {
					this.currency = catalog.currency || 'EUR';
					this.index = soldIndex(catalog);
				})
				.catch(() => {
					// no shop catalog: the rows stay unmarked this visit
				});
		}
		return soldMark(this.index, address, this.currency, getLocale());
	}
}

export const sold = shared('creator-library-sold', () => new Sold());
