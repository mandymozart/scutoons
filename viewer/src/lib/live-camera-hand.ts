// The phone camera page's handheld wiring (/live/cameras/<id>): pointer events go to the session's hand, and either
// Start (XR or orientation) marks the tap and starts the motion stream with the pose sensor. Pure plumbing between the
// page and CameraSession; the steering itself is the core's.
import type { CameraSession } from '$lib/live-camera.svelte.ts';

export function cameraHand(s: CameraSession | null, tapped: () => void, start: () => void) {
	return {
		down: (e: PointerEvent) => s?.hand.down(e),
		move: (e: PointerEvent) => s?.hand.move(e),
		up: (e: PointerEvent) => s?.hand.up(e),
		startXR: (root: HTMLElement) => {
			tapped();
			void (s && s.hand.startXR(root).finally(start));
		},
		startOrientation: () => {
			tapped();
			void s?.hand.startOrientation();
			start();
		}
	};
}
