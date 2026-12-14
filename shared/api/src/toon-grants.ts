// #1264: an account's toon grants (#301) as a proposal change – the MCP's `propose_changes` kind `toon_grants`, shown and
// applied by the admin's proposal card. The list is replaced as a whole (PUT /api/admin/users/{id}/toon-grants), like the
// admin's user page saves it; the proposal keeps the list it read (`base`), so Apply refuses when it changed since.
import type { AdminChange, AdminToonGrant } from './admin.ts';

export type ToonGrantsChange = Extract<AdminChange, { type: 'toon_grants' }>;

/** sorted by toon, as the server lists them */
export const sortGrants = (grants: readonly AdminToonGrant[]): AdminToonGrant[] =>
	[...grants].map((g) => ({ toon: g.toon, access: g.access })).sort((a, b) => (a.toon < b.toon ? -1 : a.toon > b.toon ? 1 : 0));

export const sameGrants = (a: readonly AdminToonGrant[], b: readonly AdminToonGrant[]): boolean =>
	JSON.stringify(sortGrants(a)) === JSON.stringify(sortGrants(b));

/**
 * The change for one account, or a problem line. `current` = the account's grants now, `wanted` = the whole new list,
 * `known` = the toon ids that exist (the catalog's toons). null = nothing to change.
 */
export function toonGrantsChange(
	account: { id: string; email: string },
	current: readonly AdminToonGrant[],
	wanted: readonly AdminToonGrant[],
	known: ReadonlySet<string>
): ToonGrantsChange | string | null {
	const where = `toon grants ${account.email}`;
	const seen = new Set<string>();
	for (const g of wanted) {
		if (seen.has(g.toon)) return `${where}: ${g.toon} is listed twice`;
		seen.add(g.toon);
		if (!known.has(g.toon)) return `${where}: no toon ${g.toon} (list_toons)`;
	}
	if (sameGrants(current, wanted)) return null;
	return { type: 'toon_grants', user: account.id, email: account.email, base: sortGrants(current), grants: sortGrants(wanted) };
}

/** per toon what changes: before / after access, null = no grant */
export function grantDiff(base: readonly AdminToonGrant[], grants: readonly AdminToonGrant[]): { toon: string; before: string | null; after: string | null }[] {
	const before = new Map(base.map((g) => [g.toon, g.access]));
	const after = new Map(grants.map((g) => [g.toon, g.access]));
	const toons = [...new Set([...before.keys(), ...after.keys()])].sort();
	return toons
		.map((toon) => ({ toon, before: before.get(toon) ?? null, after: after.get(toon) ?? null }))
		.filter((d) => d.before !== d.after);
}
