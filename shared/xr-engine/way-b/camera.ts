import type { Deck } from './deck.ts';
import { frameTime } from './deck.ts';

/** What the browser says of the camera's picture on screen: its running number, and when the camera took it (NaN: not said). */
export function watch(video: HTMLVideoElement): { count: number; taken: number } {
	const said = { count: NaN, taken: NaN };
	const next = (_: number, frame: VideoFrameCallbackMetadata) => {
		said.count = frame.presentedFrames;
		said.taken = frame.captureTime ?? NaN;
		video.requestVideoFrameCallback(next);
	};
	if ('requestVideoFrameCallback' in video) video.requestVideoFrameCallback(next);
	return said;
}

/** The deck alone: the page opens the camera as the tracker would and hands the deck its pictures. Returns the stop. */
export async function playCamera(deck: Deck): Promise<() => void> {
	const stream = await navigator.mediaDevices.getUserMedia({ audio: false, video: { facingMode: 'environment', width: { ideal: 960 }, height: { ideal: 720 } } });
	const video = document.createElement('video');
	video.muted = true;
	video.playsInline = true;
	video.className = 'camera';
	video.srcObject = stream;
	document.body.append(video);
	const said = watch(video);
	await video.play();
	deck.mark('camera', performance.now());
	let frame = 0;
	const draw = () => {
		frame = requestAnimationFrame(draw);
		deck.picture(video, said.count, said.taken, performance.now());
		deck.frame(frameTime());
	};
	frame = requestAnimationFrame(draw);
	return () => {
		cancelAnimationFrame(frame);
		stream.getTracks().forEach((track) => track.stop());
	};
}
