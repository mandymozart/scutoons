// The publish test's server (test/publish-rigs.test.ts): what `$lib/api.ts` answers, set and read by the test.
type Row = { key: string; kind: string; toon: string | null; latest: number; published: number | null; same_as_published?: boolean; read_only?: boolean; latest_at?: string };
export interface PublishServer {
	index: Record<string, Row[]>;
	plan: { entities: (Row & { needed_by: string })[]; refused?: { key: string; reason: string }[] };
	partial: { published: { key: string }[]; refused: { key: string; reason: string }[]; review: string[] };
	asked: { plan: { key: string; version: number }[][]; partial: { key: string; version: number }[][]; review: { items: { key: string; version?: number }[]; note: string }[] };
}
export const server = (): PublishServer => (globalThis as unknown as { publishServer: PublishServer }).publishServer;

export const contentIndex = async (toon: string) => ({ entities: server().index[toon] ?? [] });
export const withContent = async () => ({ entities: [] });
export const publishPlan = async (asked: { key: string; version: number }[]) => (server().asked.plan.push(asked), server().plan);
export const publishPartial = async (asked: { key: string; version: number }[]) => (server().asked.partial.push(asked), server().partial);
export const contentApi = {
	async submitReview(items: { key: string; version?: number }[], note: string) {
		server().asked.review.push({ items, note });
		return { reviewers: ['reviewer@scutoons.test'] };
	}
};
