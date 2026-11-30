Status 2026-11-30: 2D proof of concept built (#1019) – a browser draft, `LEARN-SEQUENCER.html` beside this file; nothing in the deck yet. 3D: not started.

# The learning sequencer – Stacy's sand garden

A tiny letter model starts blank and learns lyrics live, one letter per 16th note. Its learning is the sequencer: every training
step is a step of an acid line, and the picture shows the model's inside. The owner's words: agents/decisions/deck.md, 2026-11-30, `[modules]`.

## The picture (2D)
- **Top, the sand garden.** Each letter is a stone at the model's own place for it (its two embedding numbers as x / y). Stacy's fork
  pushes the stone the model just read; the push is the real weight change, so the garden sorts itself as the model learns (vowels
  together, space apart). Solid ring = the letter that came, dashed ring = the model's guess.
- **Middle, Stacy.** An ex-scorpion with her ten limbs (2 pincers, 8 legs), each with one job, all growing from behind her body:
  left pincer + both front legs rake the three letters the model just read (training moves all three) · left 2nd leg taps the guess
  (the note it plays) · left 3rd leg the letter that really came · right 2nd leg works the weaving shuttle (only while she places a word, tucked in otherwise) · right 3rd leg tosses each
  new word out of the fountain · right pincer catches kept words · the two back legs stamp the beat, left and right in turn ·
  the tail curls over her head and ends in the spike laser. Words spill from her mouth as bubbles (the fountain).
  Her body follows the work: up toward the garden while sorting (and toward the stones she rakes), down to the weave and
  sideways to where a found word goes while she places it; she leans into each move (tilt from her sideways speed).
- **The tail decides what dies.** A word that is no word of the lyrics *and* that the model is not sure of (below 60 %) is locked (the
  bubble turns red), the tail aims, fires on the next 8th: beam, burst, the letters fly apart. Early nearly everything burns; later most survives.
- **Bottom, the weave.** Kept words are caught and woven into readable lines on warp and weft threads.
- Readouts like the reference machine: STEP · LOSS · SURE · KEPT · BURNT, the surprise line, READ (the lyric cursor) and SAID (what it says).

## The sound (the acid voice)
| model | sound |
|---|---|
| one step per 16th | one acid step; a space in the lyric = a rest, so the lyric sets the rhythm |
| the guess's height in the sand | the pitch (A minor pentatonic from A3, two octaves – audible on phone speakers) |
| surprise above its running mean ×1.25 | accent |
| the read stone moved far (×1.6 of its mean) | slide |
| sureness | filter cutoff opens (500 Hz → 3.1 kHz) |
| a burnt word | zap + pop · a kept word: a soft pluck |
Saw → resonant low-pass (Q 15) → VCA → a 3/16 feedback delay.

## The model (what would become the core's `learn` module)
Letter context 3 → embeddings of 2 numbers each (the garden) → 32 tanh → softmax over the letters; plain SGD, lr 0.08, seeded
(seed 1019), so every run learns the same. One visible step per 16th plus *Learning speed* unseen practice steps from anywhere in the lyric.
Measured headless on the placeholder lyrics (≈ 900 letters, 124 BPM): at speed 16 real lyric words come out within the first minute,
loss ≈ 1.8 by minute 2 and flat after (the 2-number letters and the 3-letter context cap it); at speed 0 the arc is slower (loss 2.2 after 5 min).
Cost in JS: ≈ 0.2 ms per step at speed 16, ≈ 0.4 ms at 32 – small next to a 120 ms 16th.

## What this proves and what it doesn't
- Proves: the learning has an arc that reads as a show (noise → burning → words → lines), the garden is the model and not decoration,
  and the tail as a separate judge works as a second module (`learn` → words → `tail` → burn / weave).
- Doesn't: anything about the deck. Per A1–A3 `learn` and `tail` become Rust modules in the core and the picture lines from the core (L5);
  this page runs the logic in the browser only to try it. Native ≡ wasm with float training is still open (#1019).
- Demo lyrics: German, written from the owner's story of Stacy the Ex Scorpion meeting Top Toy (2026-11-30), chorus "red blobs flat";
  the Kanon's lyrics come from the API later; the page has a field to paste others. With them, "flat", "was ist", "red blobs" survive first.
- Stacy is drawn procedurally here; her real figure, and which body (spider, Stacy) carries it, is the owner's art step.

## Next, if the owner says go
1. 3D over the same two modules: the garden as a real sand plane, Stacy as a figure, bubbles in space (L1: only what the scene needs).
2. A headless Rust spike of `learn` (fixed-point or pinned op order) to answer native ≡ wasm and the cost on lean.
