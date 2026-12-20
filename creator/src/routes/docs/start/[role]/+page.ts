import { error } from '@sveltejs/kit';
import { findCase, type Case } from '$lib/docs/catalog.ts';
import { GROUPS, STARTS } from '$lib/docs/tutorials.ts';
import type { EntryGenerator, PageLoad } from './$types.js';

export const entries: EntryGenerator = () => Object.keys(STARTS).map((role) => ({ role }));

const task = (slug: string): Case | undefined => findCase(GROUPS, slug)?.item;

export const load: PageLoad = ({ params }) => {
	const start = STARTS[params.role];
	if (!start) error(404, 'No start page for this role');
	return {
		start,
		first: start.first.map((slug) => task(slug)).filter((c): c is Case => !!c),
		next: start.next.map((slug) => task(slug)).filter((c): c is Case => !!c)
	};
};
