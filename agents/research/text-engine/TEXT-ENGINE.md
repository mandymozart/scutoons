Status 2026-12-03: research for #775 done on `research/775-text-engine`, waiting for the owner's answers (§7); nothing built in deck/kit, deck/editor or the creator. Corrected 2026-12-03: the node canvas is the Spores canvas (the designs' name; "Flow" was #763's old word), and the text box is the separate lettering case.

# A text engine for deck-kit's widgets (#775)

The question (#775, owner 2026-11-21: *"also i get the text engine issue. we should really takle this."*): a canvas our own
code draws gets none of the browser's text. What carries shaping, line breaking, rich spans, editing with IME,
accessibility and one layout in the browser and natively, for the Spores canvas first (labels only, #763), then the slice
editor's lettering (#1112 G2) and perhaps the reader (#764)?

## 1. Where the deck's text is today

- **deck-kit's editor text is egui 0.37** (`deck/kit` base/screen.rs, `Screen::with_egui_text`): harfrust shapes, skrifa
  reads outlines (variable fonts too), vello_cpu rasters into egui's atlas, fallback runs down a family list. Rich spans
  are `LayoutJob` sections (face, size, colour, underline, background, variation axes). What it lacks: **no bidi**
  (epaint's own TODO), **CJK wrap breaks between any two CJK characters, Hangul included** (epaint text_layout.rs
  `is_cjk_break_allowed`), so a Korean text box breaks inside words; no hyphenation; accessibility only through egui's own
  widgets, which the kit does not use.
- The decks' screens keep the slim `ab_glyph` atlas (#485) and are out of this question.
- No CJK face ships: the kit's faces are Noto Sans Latin subsets.

## 2. Wasm sizes, measured

Each candidate built as a minimal wasm32 cdylib doing the least we need of it (lay out two styled sections, edit, draw)
at the browser deck's profile (`wasm-web`: release, fat LTO, one codegen unit, abort, opt-level s), then wasm-bindgen.
No font inside (the page hands it in). wasm-opt is not installed on this PC, so there is no wasm-opt column; brotli is
what a CDN serves. Probes and the script: `probes/` (`CARGO_TARGET_DIR=<outside> ./measure.sh`).

| Probe | What it carries | wasm bytes | gzip -9 | brotli 11 | brotli over its base |
|---|---|---:|---:|---:|---:|
| p0-base | wasm-bindgen, one function | 13,715 | 5,955 | 5,108 | – |
| p1-egui-text | egui's text as the kit uses it (shape, wrap, paint, tessellate) | 2,074,799 | 739,729 | 553,491 | base of p2, p3, p4, p7 |
| p2-egui-edit | p1 + egui's `TextEdit` fed IME events | 2,204,592 | 792,707 | 594,581 | **+41 KB** |
| p3-parley | p1 + parley layout + `PlainEditor` (compose, word moves, selection geometry); rasters with egui's | 3,228,703 | 1,170,586 | 855,799 | **+302 KB** |
| p4-cosmic | p1 + cosmic-text Buffer + Editor + swash raster | 3,082,536 | 1,053,668 | 762,813 | **+209 KB** |
| p7-hybrid | p1 + a DOM textarea with composition and input listeners, wired from Rust | 2,082,989 | 740,497 | 555,556 | **+2 KB** |
| p5-gpu | the browser widget's floor: wgpu (WebGPU + WebGL2) + egui-wgpu + egui's text, one frame | 4,185,042 | 1,512,207 | 1,116,139 | base of p6 |
| p6-glyphon | p5 + cosmic-text drawn by glyphon in the same pass | 5,125,318 | 1,802,640 | 1,305,499 | **+189 KB** |

Read: egui's text is already paid for in every deck-kit widget in the browser (p1 is half of p5). On top of it, the
cheapest real engine is cosmic-text (+209 KB brotli, or +189 KB through glyphon, which shares wgpu), parley is the
dearest (+302 KB; most of it is ICU4X's segmenter and property data that gives it UAX #14, keep-all and bidi). Its own
rasteriser is not counted: it reuses skrifa and vello_cpu, which egui links already. The hybrid costs nothing in wasm.
For scale: the Spores widget (spores-web) today is the p5 floor plus the kit's editor and deck-spores. And a CJK face
is the larger item: Noto Sans KR is 10.4 MB as a variable font; a webtoon's lettering needs it subset (or loaded per
language), whatever engine is chosen.

## 3. The candidates against the ticket's table

Versions read and built: egui / epaint 0.37.0 (the kit's), parley 0.14.0, cosmic-text 0.19.0, glyphon 0.12.0 (on wgpu 30,
the deck's). "Ours" means code we would write.

| Need | egui's own text (today) | parley | cosmic-text + glyphon | Hybrid (DOM textarea over the box) |
|---|---|---|---|---|
| Shaping, ligatures, kerning | harfrust (HarfBuzz port) | harfrust, the same | harfrust (+ swash) | the browser while editing; the canvas engine at rest |
| Font fallback | a family list we set | fontique: a family list, script-aware, system fonts natively | fontdb, script-aware fallback lists | browser's |
| Line breaking | spaces, and **any CJK pair (breaks Hangul words)** | UAX #14 (ICU4X), `word-break: keep-all` for Korean, overflow-wrap | UAX #14 (unicode-linebreak), no keep-all | browser's CSS (`word-break: keep-all`), but only while editing: at rest it is the canvas engine's, so the two can differ |
| Bidi | none | yes (parlance / ICU4X) | yes (unicode-bidi) | browser's while editing |
| Rich spans (face, size, colour, weight axes) | sections of a `LayoutJob` | a style tree or ranges, inline boxes, variable axes | `AttrsList` spans | plain text only while editing |
| Editing core | `TextEdit` widget (its look, not ours, H8) or our own model on the galley's cursor API (the prototype) | `PlainEditor`: selection, word / line moves, **compose (preedit) state**, `ime_cursor_area` | `Editor`: actions, selection, undo crate; **no preedit state**, the host splices it | the browser's, complete |
| IME | events in (`Ime::Preedit`, `Commit`), `IMEOutput` out; browser needs a textarea the page owns | the same host plumbing; the editor holds the compose range | the same plumbing, the preedit is ours | native to the browser; natively it needs a native editor anyway |
| Accessibility | AccessKit via egui widgets only | AccessKit support lives in Masonry, not in parley 0.14 | none | the browser's, while editing only |
| One layout in browser and natively | yes (same Rust both sides) | yes | yes | **no**: browser layout while editing, ours at rest; a jump on focus |
| Draws through | epaint meshes, the kit's one renderer | glyph runs; we raster them with what egui links (skrifa, vello_cpu) into the kit's atlas | glyphon: a second text renderer on wgpu beside egui-wgpu | the kit for display |
| Fit with RULES H8 / L7 | is the kit's base | under the kit's base, drawn by it | a second text stack and renderer beside egui's | a web-only path; natively nothing |

## 4. IME

Tested 2026-12-03 on this Windows 10 PC (Korean IME, Microsoft 2-set, installed), with the prototype (§5).

- **Browser, headed Chrome with WebGPU (backend: webgpu), canvas mode:** Korean typed through Chrome's IME pipeline
  (CDP `Input.imeSetComposition` steps ㅎ, 하, 한 then commit; ㄱ, 그, 글 then commit). The page saw the real event
  sequence (`compositionstart`, `compositionupdate` ㅎ 하 한, `compositionend` 한, again for 글), the canvas drew each
  preedit underlined at the caret, and the fields read back right: the text box `거기 누구야?\n…대답해!한글`, the label,
  retitled with select-all, two compositions, a backspace inside the text and plain typing, `옥상 3`. No console errors
  (one 404, the favicon).
- **Browser, hybrid mode:** the same composition in the visible textarea over the text box; the field read back
  `…대답해!한`. Works, with the expected cost: while editing, the browser's layout and Chrome's own composition marking
  (yellow ground) show, not ours (shot 03).
- **Not tested by hand:** the OS IME's own key handling (typing g, k, s with the Korean layout on) in Chrome and in the
  native window. It needs desktop control, which this run could not get approved (the owner was away from the computer).
  The native host builds and runs on Windows (eframe 0.37, wgpu); its IME path is winit's `Ime::Preedit` / `Commit` into
  egui, the same path egui's own text fields use on Windows.
- **macOS: not available here.** Not tested (Safari's and macOS's IME, and winit's on macOS, which has its own known
  quirks with dead keys and the candidate window).

What the tests showed about the design: in the browser, an IME needs a focused DOM text element; the canvas cannot be
that element. Every canvas engine (egui, parley, cosmic-text) therefore needs the same small page part: a textarea at
the caret, its composition and input events passed into the widget. That part is a thin adapter (A1: it moves events;
the edit is the core's) and is the same for all of the kit's widgets. Where the candidate window opens is set by that
textarea's position, which the widget reports per frame.

## 5. The prototype

`proto/` (its own workspace; it depends on deck-kit by path and changes nothing in it): two separate cases on one test page. A spore whose **label** is
edited in place (the Spores canvas case), and, apart from it, a webtoon **text box** whose text is lettered in place (the lettering case of a webtoon scene, not part of the Spores canvas), centred and wrapped. Drawn on deck-kit's base
(egui's context, painter and shaped text; the kit's tokens, night and day; the kit's Noto Sans with Noto Sans KR behind
it). The editing model is ours and small (`widget.rs`, its `Field` about 90 lines: text, cursor, anchor, preedit, undo; arrows, Home /
End, select all, undo, copy / cut / paste, Enter, Tab, Escape, click and drag to select). Both hosts feed it the same
egui events:
- **Browser** (`src/web.rs`, `web/index.html`): shaped like deck/spores-web (wgpu on a canvas, egui-wgpu), inside a
  creator-like floating panel with the kit's editor tokens. The page owns a hidden textarea that it moves to the caret the
  widget reports every frame; the browser's IME composes there, the page hands `compositionupdate` / `compositionend` /
  `input` / keys / clipboard to the widget, and the canvas draws the preedit underlined. A switch puts the panel in the
  **hybrid** mode instead: a visible textarea lies over the focused box and the canvas leaves that text out.
- **Natively** (`src/main.rs`): eframe (winit + wgpu); winit's IME events arrive as egui's `Ime` events, and the
  widget's `IMEOutput` tells Windows where the candidate window goes.

It is not wired into the creator: a real creator panel would change `creator/` (line 2's files); the page uses the
creator's own token sheet instead. Run it: build with `cargo build --release --lib --target wasm32-unknown-unknown`
and `wasm-bindgen --target web --out-dir web/pkg …/text_proto.wasm`, copy a Korean face to `web/local/NotoSansKR-VF.ttf`,
serve the repo root, open `agents/research/text-engine/proto/web/index.html`; natively `cargo run --release`
(`--day`, F2 switches). The test driver is `web/drive.mjs`.

Shots (C:\Users\Nutzer\AppData\Local\Temp\scutoons-shots\775-text-engine\): `01-canvas-night-composing.png` (the
text box mid-composition of 글, preedit underlined, caret after it), `02-canvas-day-selection.png` (the label in edit, two
syllables selected), `03-overlay-day-composing.png` (the hybrid: the browser's own textarea composing 한 over the
text box). Known roughness: the text box's tail seam, the label sits low in the card.

## 6. Recommendation and order

**One engine path, in two steps, under the kit (H8), drawn by the kit's one renderer (L7), each step built when its
widget needs it (L1, L3).**

1. **The Spores canvas, labels only (first):** stay on **egui's text**, as the kit has it. It costs no bytes (already in
   every browser widget), shapes Hangul and Latin, falls back to a Korean face. Labels are one line, so its two gaps
   (bidi, CJK breaking) do not show. What the kit needs added: a Korean face in the fallback list (Noto Sans KR, OFL),
   subset and loaded on demand, not baked into the wasm. Editing stays in the panels, as #763 decided.
2. **When text is edited on a canvas** (a label renamed in place, any field in a deck-kit widget): **one text field
   component in the kit**, with our small editing model (the prototype's) over egui's galley, and **one IME bridge per
   platform**: natively winit's IME through egui (no code of ours beyond `IMEOutput`), in the browser the hidden
   textarea at the caret, a thin TS adapter shared by every widget the creator hosts. Not egui's `TextEdit` (its look,
   not ours; +41 KB) and not the visible DOM overlay (two layouts, a jump on focus, nothing natively).
3. **The slice editor's lettering (G2, #1112), then the reader:** **parley under the kit**, as a build feature
   (`rich-text`, L3) only the slice editor and the reader carry: UAX #14 with `keep-all` (a Korean text box must not break
   inside a word, which egui does), bidi, rich spans (face, size, weight axis, colour per run), and `PlainEditor`, which
   already holds the compose range the IME bridge feeds. Its glyph runs are rastered by what egui links already (skrifa,
   vello_cpu) into the kit's atlas, so one renderer stays. +302 KB brotli in those two widgets only.
   **Not cosmic-text with glyphon**, although 90 KB smaller: a second text stack and a second text renderer beside
   egui-wgpu, no compose state, no keep-all.
4. **Accessibility** is the open part for every canvas option: none of the engines gives a screen reader anything.
   The kit should publish AccessKit nodes for its text (egui carries AccessKit); in the browser that needs an AccessKit
   web adapter or a hidden DOM mirror. Until that exists, the reader stays HTML (or draws lettering from the core while
   the text also sits in the DOM, see question 5).

Order: (a) the Korean face in the kit; (b) the Spores canvas's labels on it;
(c) the kit's text field and the browser IME bridge, when the first in-place edit is wanted; (d) parley as `rich-text`
for G2; (e) accessibility; (f) the reader, after C2-4 (#1092) brings the core into it as wasm.

## 7. Owner questions

1. Spores canvas labels on egui's text as it is, editing stays in the panels (#763), no new engine now? Recommended: yes.
2. In-place editing on canvases later through one kit text field and the hidden-textarea bridge, not the visible DOM
   overlay? Recommended: yes (one layout, works natively too).
3. The slice editor's lettering on parley, as a kit build feature only the slice editor and reader carry (+302 KB brotli
   there)? Recommended: yes; cosmic-text with glyphon is the fallback if size wins over one renderer.
4. Korean text boxes break only at spaces (`keep-all`) unless the letterer breaks by hand? Recommended: yes, the webtoon
   convention.
5. The reader: keep HTML text, or draw lettering with the core (same layout as the editor) and keep the text in the DOM
   only for screen readers and search? Recommended: the core draws it, with the text in the DOM, once #1092 is in.
6. Korean face: Noto Sans KR (OFL) subset and loaded on demand, or another face for lettering? Recommended: Noto Sans KR
   for the UI now; lettering faces are a content choice to make with G2.
7. Hand test on a Mac and with the real Korean keyboard here (the prototype's page and window), when you are at the
   computer? Recommended: yes, a ten minute owner step before (c) is built.

## 8. Build tickets that follow (sketches)

- **Kit: a Korean face in the fallback** (S): Noto Sans KR subset in `deck/kit` fonts, loaded on demand in the browser
  (fetched, not in the wasm), from the system or the font folder natively; the editor and every widget fall back to it.
  Done when a Korean label renders in the native editor and the creator's Spores tab.
- **Kit: the text field** (M): the editing model from `proto/src/widget.rs` as a kit editor component (single and
  multi line), caret, selection, clipboard, undo, `IMEOutput`; the kit's look. Done when the native editor renames a
  node in place with the Korean IME.
- **Creator: the IME bridge for kit widgets** (S, line 2's files): one TS adapter (a `ui:` / `adapter:` line in
  bridge-files.json) that every kit widget in a creator panel uses: hidden textarea at the reported caret, composition,
  input, keys, clipboard. Done when the Spores canvas takes Korean in place.
- **Kit: `rich-text` on parley** (L, for #1112): parley under the kit behind a feature; glyph runs into the kit's atlas;
  keep-all, bidi, spans; `PlainEditor` behind the text field. Done when a text box letters Korean with keep-all and a
  mixed Latin / Korean run, natively and in the browser, with the same line breaks.
- **Kit: accessibility for text** (M, research first): AccessKit nodes from the kit's text fields; the browser adapter
  or a DOM mirror. Done when a screen reader reads a node label in the native editor and in the creator.
- **Reader: lettering from the core** (M, after #1092 and G2): the reader draws lettering through the core's wasm with
  the same layout as the slice editor, the text kept in the DOM.

## 9. The owner's answers (2026-12-03)
- **Names:** there are no balloons; the slice editor has **text boxes** (in code `Dialog`, `Slice.dialog`; variants bubble, caption, narration, lyrics; shapes box, wobbly; free tails speech and thought; the presets Narration, Speech, Thought, Onomatopoeia, Story, Scene, Lyrics). This paper says text box throughout.
- **T2, "later":** *"should we do it right once?"* Yes: the kit text field with the hidden-textarea bridge is built once and used for every text edited on a canvas (spore labels, text boxes, later the reader). This also replaces T1's in-between step (labels edited in panels only).
- **T3:** asked whether parley is the font. It is not: parley is the layout engine (shaping, line breaking, keep-all, bidi, cursor and composition); the faces are separate (T6, and the lettering faces Bangers / ABC Areal Mono today). Still open: parley or cosmic-text.
- **T4:** text boxes, not balloons; kit entries for the text boxes as stage elements and their variations come first (filed as their own ticket). The keep-all question stays open.
- **T4 keep-all, T5 and T6, later the same day:** *"text engine recommendations are fine"*. Korean text boxes break only at spaces (`keep-all`) unless the letterer breaks by hand; the reader's lettering is drawn by the core, with the text kept in the DOM for screen readers and search, once #1092 is in; Noto Sans KR (subset, on demand) for the UI, lettering faces chosen with G2. **T3 (parley or cosmic-text) waits for the egui cost measurement, #1134** (*"Yes, measure first"*).
- **T7:** no Mac; skipped for now. The Korean keyboard test on this PC stays.
