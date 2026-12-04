import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { belongsToItem } from '../src/sold-product.ts';

const fixture = (name: string) => JSON.parse(readFileSync(new URL(`../../../server/tests/fixtures/catalog/${name}.json`, import.meta.url), 'utf8'));

test('the item and its explicit product back-reference agree in the linked catalog fixtures', () => {
	const products = fixture('products').products as Record<string, unknown>[];
	const items = fixture('items').items as { id: string; product?: string }[];
	const linked = items.filter((item) => item.product);
	assert.ok(linked.length > 1);
	for (const item of linked) {
		assert.ok(belongsToItem(products.find((p) => p.id === item.product), item.id), item.id);
	}
});

test('a shared edition, equal product id, tombstone or missing row cannot identify a product for an item', () => {
	const product = { id: 'item_a', edition_id: 'edition', item_id: 'item_b' };
	assert.equal(belongsToItem(product, 'item_b'), true);
	for (const row of [product, { ...product, item_id: null }, { ...product, item_id: 'item_a', removed: true }, null]) {
		assert.equal(belongsToItem(row, 'item_a'), false);
	}
});
