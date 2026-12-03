<script lang="ts">
	import KitTextBoxes from '$lib/components/page/kit-text-boxes.svelte';

	/** The kit's Stage workspace: what lies on the stage, each in its states – first the slice editor's text boxes. */
</script>

<div class="stage">
	<KitTextBoxes />
</div>

<style>
	.stage {
		padding-top: 1rem;
	}
</style>
