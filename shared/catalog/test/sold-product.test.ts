import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { belongsToItem, matchesEdition, soldEditionLinks } from '../src/sold-product.ts';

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

test('the hoodie and tee resolve the same single edition and keep their own products', () => {
	const items = fixture('items').items as { id: string; product: string; edition_id: string }[];
	const products = fixture('products').products as { id: string; item_id: string; edition_id: string }[];
	const editions = fixture('editions') as { id: string }[];
	for (const id of ['dago_hoodie', 'dago_heavy_t']) {
		const item = items.find((i) => i.id === id)!;
		const product = products.find((p) => p.id === item.product)!;
		assert.ok(belongsToItem(product, id));
		const links = soldEditionLinks(item.edition_id, product.edition_id);
		assert.deepEqual(links, [{ id: '1_catpope_dago', source: 'both' }]);
		assert.equal(editions.filter((e) => matchesEdition(e, links[0].id)).length, 1);
	}
});

test('single references keep their source and two distinct IDs remain separate choices', () => {
	assert.deepEqual(soldEditionLinks(undefined, 'QR_A'), [{ id: 'QR_A', source: 'product' }]);
	assert.deepEqual(soldEditionLinks('QR_A', null), [{ id: 'QR_A', source: 'item' }]);
	assert.deepEqual(soldEditionLinks('QR_A', 'qr_a'), [{ id: 'QR_A', source: 'item' }, { id: 'qr_a', source: 'product' }]);
	assert.deepEqual(soldEditionLinks('', 7), []);
});

test('a late response for a different edition, a missing document and a tombstone cannot open the form', () => {
	assert.ok(matchesEdition({ id: 'edition_a' }, 'edition_a'));
	for (const data of [null, {}, { id: 'edition_b' }, { id: 'edition_a', removed: true }]) {
		assert.equal(matchesEdition(data, 'edition_a'), false);
	}
});
