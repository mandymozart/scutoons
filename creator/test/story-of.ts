// Test helper: a list of webtoon scenes (the former chapter `groups`) as story scenes, one story scene per webtoon
// scene, each picked by the webtoon (unification MODEL.md §2). The webtoon scene keeps its fields as given; the canon and
// the pick name its id, or `scene-<n>` when it has none. (The same helper as shared/content/test/story-of.ts.)
// eslint-disable-next-line @typescript-eslint/no-explicit-any
export function storyOf(groups: readonly any[]): any[] {
	return groups.map((group, i) => {
		const ref = typeof group?.id === 'string' && group.id ? group.id : `scene-${i + 1}`;
		return {
			id: `story-${i + 1}`,
			canon: ref,
			representations: [{ kind: 'webtoon', ...group }],
			picks: [{ by: 'webtoon', rep: ref }]
		};
	});
}
