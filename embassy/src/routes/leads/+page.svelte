<script lang="ts">
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { Button, Chip, Field, Select, Toggle } from '@scutoons/ui/editor';
	import { ORG_TYPES, STAGES, TIERS, TRACKS, type OrgSummary } from '@scutoons/api';
	import { embassy } from '$lib/api.ts';
	import { label, relativeDay } from '$lib/labels.ts';
	import { m } from '$lib/paraglide/messages.js';

	/** All organisations with their leads; the filters live in the URL (shareable, back button) */
	const FILTERS = ['q', 'track', 'stage', 'type', 'country', 'tier', 'owner', 'due', 'quiet'] as const;
	const PAGE = 100;

	const params = $derived(Object.fromEntries(FILTERS.map((k) => [k, page.url.searchParams.get(k) ?? ''])) as Record<(typeof FILTERS)[number], string>);

	let items = $state<OrgSummary[]>([]);
	let total = $state(0);
	let loading = $state(true);
	let error = $state<string | null>(null);
	let q = $state('');

	$effect(() => {
		q = params.q;
	});

	async function load(offset = 0) {
		loading = true;
		error = null;
		try {
			const result = await embassy.orgs({ ...params, limit: PAGE, offset });
			items = offset ? [...items, ...result.items] : result.items;
			total = result.total;
		} catch (e) {
			error = e instanceof Error ? e.message : String(e);
		} finally {
			loading = false;
		}
	}

	$effect(() => {
		void params;
		load();
	});

	function set(key: string, value: string) {
		const url = new URL(page.url);
		if (value) url.searchParams.set(key, value);
		else url.searchParams.delete(key);
		goto(url.pathname + url.search, { replaceState: true, keepFocus: true, noScroll: true });
	}

	let searchTimer: ReturnType<typeof setTimeout> | undefined;
	function search(value: string) {
		q = value;
		clearTimeout(searchTimer);
		searchTimer = setTimeout(() => set('q', value.trim()), 300);
	}

	const shownLead = (org: OrgSummary) => (params.track ? org.leads.filter((l) => l.track === params.track) : org.leads);
</script>

<h1>{m['leads.title']()}</h1>

<div class="filters">
	<div class="search"><Field label={m['leads.search']()} type="search" value={q} oninput={(e) => search(e.currentTarget.value)} /></div>
	<label class="field"><span>{m['leads.track']()}</span><Select label={m['leads.track']()} value={params.track} onchange={(v) => set('track', v)} options={[{ value: '', label: m['leads.all']() }, ...TRACKS.map((t) => ({ value: t, label: label('track', t) }))]} /></label>
	<label class="field"><span>{m['leads.stage']()}</span><Select label={m['leads.stage']()} value={params.stage} onchange={(v) => set('stage', v)} options={[{ value: '', label: m['leads.all']() }, ...STAGES.map((s) => ({ value: s, label: label('stage', s) }))]} /></label>
	<label class="field"><span>{m['leads.type']()}</span><Select label={m['leads.type']()} value={params.type} onchange={(v) => set('type', v)} options={[{ value: '', label: m['leads.all']() }, ...ORG_TYPES.map((t) => ({ value: t, label: label('type', t) }))]} /></label>
	<div class="narrow"><Field label={m['leads.country']()} value={params.country} maxlength={2} placeholder="AT" onchange={(e) => set('country', e.currentTarget.value.trim().toUpperCase())} /></div>
	<label class="field narrow"><span>{m['leads.tier']()}</span><Select label={m['leads.tier']()} value={params.tier} onchange={(v) => set('tier', v)} options={[{ value: '', label: m['leads.all']() }, ...TIERS.map((t) => ({ value: t, label: t }))]} /></label>
	<label class="field"><span>{m['leads.owner']()}</span><Select label={m['leads.owner']()} value={params.owner} onchange={(v) => set('owner', v)} options={[{ value: '', label: m['leads.all']() }, { value: 'me', label: m['today.mine']() }, { value: 'none', label: m['today.unowned']() }]} /></label>
	<Toggle label={m['leads.due_only']()} shown on={params.due === '1'} onchange={(on) => set('due', on ? '1' : '')} />
	<!-- answered before, quiet for 90 days, nothing planned: worth a call again (owner 2026-10-04) -->
	<Toggle label={m['leads.quiet_only']()} shown title={m['leads.quiet_hint']()} on={params.quiet === '1'} onchange={(on) => set('quiet', on ? '1' : '')} />
</div>

{#if error}
	<p class="error-box">{error}</p>
{/if}
<p class="muted caption">{m['leads.count']({ shown: items.length, total })}</p>

{#if !loading && !items.length && !error}
	<p class="card">{m['leads.empty']()}</p>
{/if}

<ul class="list" data-testid="org-list">
	{#each items as org (org.id)}
		<li>
			<a href={`/orgs/${org.id}`}>
				<span class="title">
					<span>{org.name}</span>
					<span class="muted caption">{label('type', org.type)}{org.city || org.country ? ` · ${[org.city, org.country].filter(Boolean).join(', ')}` : ''}</span>
					{#if org.tier}<Chip on label={org.tier} />{/if}
					{#if org.do_not_contact}<Chip tone="error" label={m['org.blocked']()} />{/if}
				</span>
				<span class="leads">
					{#each shownLead(org) as lead (lead.id)}
						<span class="lead caption">
							<span>{label('track', lead.track)}</span> {label('stage', lead.stage)}{lead.next_at ? ` · ${m['leads.next']({ date: relativeDay(lead.next_at) })}` : ''}{lead.owner_email ? ` · ${lead.owner_email.split('@')[0]}` : ''}
						</span>
					{:else}
						<span class="caption muted">{m['leads.no_leads']()}</span>
					{/each}
				</span>
			</a>
		</li>
	{/each}
</ul>

{#if items.length < total}
	<Button variant="framed" disabled={loading} onclick={() => load(items.length)}>{m['leads.more']()}</Button>
{/if}

<style>
	.filters {
		display: grid;
		grid-template-columns: repeat(auto-fill, minmax(min(12rem, 100%), 1fr));
		align-items: end;
		gap: var(--space-05) var(--space-075);
		margin-bottom: var(--space-1);
	}
	.filters .search {
		grid-column: 1 / -1;
	}
	.filters :global(.field),
	.filters :global(.kit-select) {
		width: 100%;
	}
	.list {
		margin: 0 0 var(--space-1);
		padding: 0;
		list-style: none;
		border-top: var(--editor-edge) solid var(--tool-line);
	}
	.list a {
		display: flex;
		flex-direction: column;
		gap: var(--space-025);
		padding: var(--space-075) var(--space-05);
		text-decoration: none;
		border-bottom: var(--editor-edge) solid var(--tool-line);
	}
	.list a:hover {
		background: var(--tool-hover);
	}
	.title {
		display: flex;
		flex-wrap: wrap;
		align-items: baseline;
		gap: var(--space-05);
	}
	.leads {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-025) var(--space-1);
	}
</style>
