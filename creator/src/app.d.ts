// See https://svelte.dev/docs/kit/types#app.d.ts
// for information about these interfaces
declare global {
	namespace App {
		// interface Error {}
		// interface Locals {}
		// interface PageData {}
		interface PageState {
			seasonFromSpores?: boolean;
			/** the explicit item path a scoped Map entry carries (`toon/catpope`, …); absent: Universe */
			mapEntry?: string;
		}
		// interface Platform {}
	}
}

export {};
