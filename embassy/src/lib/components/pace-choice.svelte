<script lang="ts">
	// Contacts per week and the reminder mail – the onboarding's two choices, also on Today to change them any time
	// (owner 2026-10-05: "a preset and adjustability on their own pace"). Presets 5 / 10 / 15 / 20, "other" = any number.
	import { Field, PillTabs } from '@scutoons/ui/editor';
	import { PACE_REMINDERS, type PaceReminder } from '@scutoons/api';
	import { m } from '$lib/paraglide/messages.js';

	let { perWeek = $bindable(), reminder = $bindable(), compact = false }: { perWeek: number; reminder: PaceReminder; compact?: boolean } = $props();

	const PRESETS = ['5', '10', '15', '20'];
	const REMINDER_LABELS: Record<PaceReminder, () => string> = { weekly: m['pace.weekly'], daily: m['pace.daily'], off: m['pace.off'] };
	// svelte-ignore state_referenced_locally
	let other = $state(!PRESETS.includes(String(perWeek)));
	const chosen = $derived(other ? 'other' : String(perWeek));
	// ~12 minutes a contact (a short mail or call, logging included), in half hours
	const hours = $derived(Math.max(0.5, Math.round(perWeek * 0.2 * 2) / 2));
</script>

<div class="pace" class:compact>
	<div>
		<p class="lbl">{m['pace.per_week']()}</p>
		<div class="row">
			<PillTabs
				label={m['pace.per_week']()}
				items={[...PRESETS.map((v) => ({ id: v, label: v })), { id: 'other', label: m['pace.other']() }]}
				on={chosen}
				onselect={(v) => (v === 'other' ? (other = true) : ((other = false), (perWeek = Number(v))))}
			/>
			{#if other}<Field label={m['pace.per_week']()} type="number" min={1} max={100} value={String(perWeek)} oninput={(e) => (perWeek = Number(e.currentTarget.value))} />{/if}
		</div>
		{#if !compact}<p class="caption muted">{m['pace.time']({ hours: String(hours) })}</p>{/if}
	</div>
	<div>
		<p class="lbl">{m['pace.reminder']()}</p>
		<PillTabs label={m['pace.reminder']()} items={PACE_REMINDERS.map((r) => ({ id: r, label: REMINDER_LABELS[r]() }))} on={reminder} onselect={(r) => (reminder = r as PaceReminder)} />
	</div>
</div>

<style>
	.pace {
		display: flex;
		flex-direction: column;
		gap: var(--space-1);
	}
	.lbl {
		margin: 0 0 var(--space-025);
		font-size: var(--type-caption-size);
		color: var(--text-muted);
	}
	.row {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-05);
	}
	.row :global(.field) {
		max-width: 7rem;
	}
	.caption {
		margin: var(--space-025) 0 0;
		font-size: var(--type-caption-size);
	}
	.muted {
		color: var(--text-muted);
	}
</style>
