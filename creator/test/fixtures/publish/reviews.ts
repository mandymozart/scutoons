// The publish test's review rules: the toons in `reviewed` publish through a review
export const reviewed = new Set<string>();
export const reviews = { needsReview: (toon: string | null | undefined) => !!toon && reviewed.has(toon), load: async () => {} };
