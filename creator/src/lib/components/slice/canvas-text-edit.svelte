<script lang="ts">
	import type { ContentDoc } from '$lib/editor/doc.svelte.ts';
	import type { Path } from '@scutoons/content';
	import { onMount, tick, untrack } from 'svelte';
	import { m } from '$lib/paraglide/messages.js';
	import { unturn } from '$lib/editor/canvas-geometry.ts';

	/**
	 * A text box's words edited in place on the slice canvas (owner 2026-10-17: "edit text boxes in place – currently that
	 * is only possible with the side menu"): a double click on the box opens it, in the canvas's language. It lies on the
	 * reader's drawn text: its place, width and type (font, size after the fit, line height, spacing, case, italic …) are
	 * read from the drawn box, never set here, so the lines wrap and sit as in the reader. Every keystroke writes the
	 * document (the inspector's text field shows the same value – one state); Escape puts the text from before back, a
	 * click outside or Ctrl / Cmd + Enter closes it. Enter is a line break, like in the side field. Paragraph lists
	 * (`string[]`) are edited with a blank line between entries and stay lists (as in LocaleText).
	 */
	let {
		doc,
		path,
		locale,
		drawn,
		rotation = 0,
		scale = 1,
		onclose
	}: {
		doc: ContentDoc;
		/** the text box's path (its `text` is under it) */
		path: Path;
		locale: string;
		/** the reader's drawn box (shared/reader dialog.svelte) whose text this field lies on */
		drawn: () => HTMLElement | null | undefined;
		/** the box's turn (deg) and scale: the drawn box and the canvas box around this field share them */
		rotation?: number;
		scale?: number;
		onclose: () => void;
	} = $props();

	const textPath = $derived([...path, 'text']);
	const key = $derived(`text:${locale}:${textPath.join('.')}`);
	/** the text of each language when the editor first showed it (Escape / ✕ put it back) */
	const befores = new Map<string, unknown>();
	const before = $derived.by(() => {
		if (!befores.has(locale)) befores.set(locale, untrack(() => doc.text([...path, 'text'], locale)));
		return befores.get(locale);
	});
	const asList = untrack(() => Array.isArray(doc.text([...path, 'text'], locale)));
	let area: HTMLTextAreaElement | undefined = $state();

	const value = $derived.by(() => {
		const v = doc.text(textPath, locale);
		return Array.isArray(v) ? v.join('\n\n') : typeof v === 'string' ? v : '';
	});

	function write(input: string) {
		const next = asList && input ? input.split(/\n{2,}/).map((p) => p.replace(/^\n+|\n+$/g, '')) : input;
		doc.setText(textPath, locale, next, key);
	}

	function onkeydown(e: KeyboardEvent) {
		e.stopPropagation();
		if (e.key === 'Escape') {
			e.preventDefault();
			revert();
			onclose();
		} else if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) {
			e.preventDefault();
			onclose();
		}
	}

	function revert() {
		doc.setText(textPath, locale, (before ?? '') as string | string[], key);
	}
	const flat = (v: unknown) => (Array.isArray(v) ? v.join('\n\n') : typeof v === 'string' ? v : '');
	/** a translation shows the source as its placeholder */
	const sourceText = $derived(locale === doc.textSource ? '' : flat(doc.text(textPath, doc.textSource)));

	/** what the field takes over from the drawn text, as computed there */
	const TYPE = ['font-family', 'font-size', 'font-weight', 'font-style', 'font-stretch', 'font-variant', 'font-feature-settings', 'font-kerning', 'line-height', 'letter-spacing', 'word-spacing', 'text-transform', 'text-align', 'direction', 'hyphens', 'overflow-wrap', 'word-break'];
	/** the field's place and type, rem in the canvas box's own frame; null = no drawn text found (the field fills the box) */
	let placed = $state<{ left: number; top: number; width: number; height: number; type: string; ink: string | null } | null>(null);
	const px = (v: string) => parseFloat(v) || 0;
	/** the drawn text: the plain lines, or a gradient's front layer */
	const drawnText = () => drawn()?.querySelector<HTMLElement>('.box > .content, .paint-fill') ?? null;

	/** the drawn text's content box, in the frame of the canvas box around the field (both turn and scale alike) */
	function place() {
		const text = drawnText();
		const frame = area?.parentElement;
		const stage = frame?.parentElement;
		if (!text || !frame || !stage) return (placed = null);
		const zoom = stage.getBoundingClientRect().width / (px(getComputedStyle(stage).width) || 1) || 1;
		const t = text.getBoundingClientRect();
		const f = frame.getBoundingClientRect();
		// a turned box's bounding rect keeps its centre: the centres' distance, unturned, is the distance in the box's frame
		const d = unturn((t.left + t.width / 2 - f.left - f.width / 2) / zoom, (t.top + t.height / 2 - f.top - f.height / 2) / zoom, rotation, scale);
		const ts = getComputedStyle(text);
		const fs = getComputedStyle(frame);
		const inset = (s: CSSStyleDeclaration, side: 'Left' | 'Right' | 'Top' | 'Bottom') => px(s[`padding${side}`]) + px(s[`border${side}Width`]);
		/** the border box's size (computed width / height is the content box's unless border-box) */
		const outer = (s: CSSStyleDeclaration, axis: 'width' | 'height') => {
			const v = px(s[axis]);
			if (s.boxSizing === 'border-box') return v;
			return axis === 'width' ? v + inset(s, 'Left') + inset(s, 'Right') : v + inset(s, 'Top') + inset(s, 'Bottom');
		};
		const tw = outer(ts, 'width');
		const th = outer(ts, 'height');
		// set in rem (DESIGN.md): the measured px ÷ the root font size
		const rem = px(getComputedStyle(document.documentElement).fontSize) || 16;
		const inRem = (v: string) => v.replace(/(-?[\d.]+(?:e-?\d+)?)px/g, (_, n: string) => `${parseFloat(n) / rem}rem`);
		placed = {
			left: (outer(fs, 'width') / 2 + d.x - tw / 2 + inset(ts, 'Left') - px(fs.borderLeftWidth)) / rem,
			top: (outer(fs, 'height') / 2 + d.y - th / 2 + inset(ts, 'Top') - px(fs.borderTopWidth)) / rem,
			width: (tw - inset(ts, 'Left') - inset(ts, 'Right')) / rem,
			height: (th - inset(ts, 'Top') - inset(ts, 'Bottom')) / rem,
			type: TYPE.map((p) => `${p}:${inRem(ts.getPropertyValue(p))}`).join(';'),
			// a gradient's letters are see-through (the paint is cut to them): the caret keeps the tool's colour there
			ink: /rgba\(.*,\s*0\)$/.test(ts.color) ? null : ts.color
		};
	}

	let pending = 0;
	/** once the reader has redrawn (and fitted) the text: two frames on */
	function follow() {
		cancelAnimationFrame(pending);
		tick().then(() => (pending = requestAnimationFrame(() => (pending = requestAnimationFrame(place)))));
	}
	$effect(() => {
		void [value, rotation, scale];
		follow();
	});

	onMount(() => {
		place();
		area?.focus();
		area?.select();
		const observer = new ResizeObserver(follow);
		const root = drawn();
		const text = drawnText();
		if (root) observer.observe(root);
		if (text) observer.observe(text);
		document.fonts?.addEventListener('loadingdone', follow);
		return () => {
			cancelAnimationFrame(pending);
			observer.disconnect();
			document.fonts?.removeEventListener('loadingdone', follow);
		};
	});
</script>

<!-- svelte-ignore a11y_autofocus -->
<textarea
	bind:this={area}
	class="canvas-text-edit"
	class:placed={placed !== null}
	style={placed?.type ?? null}
	style:left={placed ? `${placed.left}rem` : null}
	style:top={placed ? `${placed.top}rem` : null}
	style:width={placed ? `${placed.width}rem` : null}
	style:min-height={placed ? `${placed.height}rem` : null}
	style:--drawn-ink={placed?.ink ?? null}
	aria-label="{m['creator.field_text']()} · {locale}"
	data-focus-own
	spellcheck="true"
	{value}
	placeholder={sourceText || null}
	oninput={(e) => write(e.currentTarget.value)}
	onblur={onclose}
	{onkeydown}
	onpointerdown={(e) => e.stopPropagation()}
	ondblclick={(e) => e.stopPropagation()}
	data-testid="canvas-text-edit"
></textarea>

<style>
	/* on the drawn text, its place and type read from it (place()): the reader's own letters show through (they follow
	   every keystroke), the field gives the caret and the selection. Until that is read, or without drawn text, it fills
	   the box with its own letters on the tool's ground, the live frame around it */
	.canvas-text-edit {
		position: absolute;
		inset: 0 0 auto;
		box-sizing: border-box;
		width: 100%;
		height: auto;
		min-height: 100%;
		field-sizing: content;
		overflow: hidden;
		margin: 0;
		padding: 0;
		border: 0;
		outline: var(--border-width-regular) solid var(--tool-text);
		background: var(--tool-control);
		color: var(--tool-text);
		font: inherit;
		white-space: pre-wrap;
		resize: none;
		cursor: text;
		/* the canvas is user-select: none (drags); inherited, it kept a finger from placing the caret or selecting */
		-webkit-user-select: text;
		user-select: text;
	}
	.canvas-text-edit.placed {
		right: auto;
		outline: none;
		background: none;
		color: transparent;
		caret-color: var(--drawn-ink, var(--tool-text));
	}
	.canvas-text-edit.placed::placeholder {
		color: var(--drawn-ink, var(--tool-text));
		opacity: 0.5;
	}
	.canvas-text-edit:not(.placed):focus-visible {
		outline: var(--border-width-regular) solid var(--tool-text);
	}
</style>
