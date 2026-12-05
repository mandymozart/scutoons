/** UTF-8 input and signed results at the live-core Wasm boundary. */
import type { Exports, WasmCore } from './engine.ts';

const encoder = new TextEncoder();
const decoder = new TextDecoder();

export function outboxText(x: Exports, length: number): string {
	return decoder.decode(new Uint8Array(x.memory.buffer, x.lc_outbox(), Math.abs(length)));
}

export function checked(x: Exports, result: number): number {
	if (result < 0) throw new Error(outboxText(x, result));
	return result;
}

export function callText<Args extends number[]>(
	core: WasmCore, input: string, operation: (len: number, ...args: Args) => number, ...args: Args
): number {
	const bytes = encoder.encode(input);
	core.inbox(bytes.length).set(bytes);
	return checked(core.x, operation.call(core.x, bytes.length, ...args));
}
