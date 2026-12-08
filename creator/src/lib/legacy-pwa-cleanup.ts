// Removes the creator PWA that builds before #672 installed: unsubscribe its push, unregister the worker and delete
// the app-shell cache. The creator has no worker of its own any more; this only cleans up what older builds left.
import { api } from '$lib/api.ts';

export function removeLegacyCreatorPwa(): void {
	if (typeof navigator === 'undefined' || !('serviceWorker' in navigator)) return;
	void navigator.serviceWorker.getRegistrations().then(async (registrations) => {
		await Promise.all(
			registrations.map(async (registration) => {
				const subscription = await registration.pushManager?.getSubscription().catch(() => null);
				if (subscription) {
					await api.post('/push/unsubscribe', { endpoint: subscription.endpoint }).catch(() => undefined);
					await subscription.unsubscribe().catch(() => false);
				}
				await registration.unregister().catch(() => false);
			})
		);
	});
	if (typeof caches === 'undefined') return;
	void caches.keys().then((names) => names.filter((name) => name.startsWith('scutoons-creator-')).map((name) => caches.delete(name)));
}
