import type { AudioConfiguration } from '@scutoons/content';
import { SLICE_PLAYER_EVENT, type SliceAudioPlayer, type SlicePlayerDetail } from '@scutoons/reader';
import type { Action } from 'svelte/action';
import { getCurrentAudioContext } from '$lib/contexts/audio.svelte.ts';
import { setFirstScreen } from '$lib/lookahead.ts';
import { firstScreenFor } from '$lib/reading/first-slices.ts';

/**
 * The current audio context as the player `@scutoons/reader`'s `sliceAudio` action expects (null = no audio).
 * Resolved when the slice sets up its action, like the former `audioEvents` action did.
 */
export function audioPlayer(): SliceAudioPlayer | null {
	const audioContext = getCurrentAudioContext();
	if (!audioContext) return null;
	return {
		triggerSample: (sample) => audioContext.triggerSample(sample),
		// the announced tracks while the music still loads, so the volumes of the slices in view are kept
		getTrackIds: () => audioContext.getTrackIds(),
		updateMusicVolumes: (tracks) => audioContext.updateMusicVolumes(tracks)
	};
}

export const audio: Action<HTMLElement, AudioConfiguration | null | undefined> = (
	node,
	audioConfig
) => {
	const audioContext = getCurrentAudioContext();
	let currentConfig: AudioConfiguration | null | undefined = null;
	let destroyed = false;
	// the chapter's first screen gates every guess (lib/lookahead.ts): next images, later tracks, the first loop video
	const firstScreen = firstScreenFor(node);
	const clearFirstScreen = setFirstScreen(firstScreen);

	async function setup(config: AudioConfiguration | null | undefined) {
		if (!audioContext) return;
		if (config === currentConfig) return;

		currentConfig = config;
		audioContext.expect(config ?? null);

		if (config) {
			await firstScreen;
			if (destroyed || config !== currentConfig) return;
			await audioContext.loadConfiguration(config);
			// left while loading: the destroy's unload ran before anything was loaded
			if (destroyed) return void audioContext.unload();
			if (config !== currentConfig) return;
			audioContext.startMusic();
		}
	}

	setup(audioConfig);

	// a player video slice (a music video) has its own sound: the chapter's music pauses while it plays
	const onPlayer = (event: Event) => {
		const detail = (event as CustomEvent<SlicePlayerDetail>).detail;
		if (detail && detail.state !== 'time') audioContext?.holdForPlayer(detail.playing);
	};
	node.addEventListener(SLICE_PLAYER_EVENT, onPlayer);

	return {
		update: setup,
		destroy: async () => {
			destroyed = true;
			clearFirstScreen();
			node.removeEventListener(SLICE_PLAYER_EVENT, onPlayer);
			if (audioContext) {
				await audioContext.unload();
			}
		}
	};
};
