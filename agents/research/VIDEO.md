Status 2026-12-09: draft, awaiting the owner, #1228 (refs #1225 unit 4, #1069). Nothing built. Written by an agent from the code at 7be37bec8, from probes on the owner's PC and from the web. Each claim is marked **[code]** (read here, with file and line), **[measured]** (run on this PC today), **[web]** (source in section 10) or **[memory]** (the agent's knowledge, not checked today). Not legal advice: section 7 says which points need a lawyer or the licensors' own terms.

# VIDEO: one mechanism for decode, encode and hardware acceleration

The owner, 2026-12-09 (#1228): *"since we already coded some decoders. and we want to make hard ware accelarion for av2 also possible... lets asses the entire programme, where ever we need these features. to not duplicate and keep platform compatibility high as possible"*. Also: *"if ffmpeg becomes a dependency, i dont mind that. it is powerful"*, *"its not just the ink video. any video editing and encoding could benefit from ffmpeg"*, *"if i ever release the software to the masses. i would go open source anyhow the blender way"*, *"or obs way"*.

## 0. The answer in short

1. **Playing stays where it is.** The core's own playback (deck-media) with the platform's decoders behind one trait is already the right shape and already covers Windows, Linux and the browser. ffmpeg does not replace it.
2. **Everything that makes a file goes through ffmpeg**, as an external program, behind one adapter with a typed job. The Ink render (#1225 unit 4) is its first user, the server's asset jobs its second (they call ffmpeg today with their own argument strings).
3. **A new codec is one row in one table**, for decoding (container names, codec string, the platform decoders' ids) and one row in a presets file for encoding. AV2 becomes such a row the day a platform decodes it. Today no shipping hardware decodes or encodes AV2.
4. **Determinism is required of the frames, not of the file.** The frames are proven in bytes already. No encoder gives the same file on every machine.
5. **Hardware encoders are an option, never the default.** On this PC the software encoder was as fast as the card for Ink pictures, and the ffmpeg on the PATH could not use the card at all.

## 1. Inventory: where the programme touches video today

### 1.1 Decoding and playing

| Where | What it does | Codecs | Hardware | Source |
|---|---|---|---|---|
| deck-media, the core | demux MP4, MOV, WebM, Matroska; the player (decode ahead, the frame for the heard time, seek); the choice of a derivative | all it can name: AV1, HAP, H.264, HEVC, VP9, AAC, Vorbis, Opus, FLAC, others by name | no | [code] deck/media/src/lib.rs:1-8, demux.rs:22-34, player.rs:1-3, choose.rs:1-5 |
| deck-media software backend | the floor that always exists | AV1 by rav1d (8 bit), HAP (Snappy + DXT). No H.264, HEVC or VP9 in software | no | [code] deck/media/src/av1.rs:1-2, hap.rs:1-3, Cargo.toml:25-28 |
| deck-media sound | a clip's sound decoded whole | AAC, Vorbis, FLAC, PCM, MP3 by symphonia | no | [code] deck/media/src/audio.rs:1-2, Cargo.toml:21 |
| deck-media-hw, Windows | Media Foundation decoder on the GPU's D3D11 decoder, NV12 copied back | H.264, HEVC, AV1, VP9 where the GPU and the installed decoders both take them | yes | [code] deck/media/hw/src/mf.rs:1-6, :38, :109-122 |
| deck-media-hw, Linux x86_64 | VA-API through cros-codecs, NV12 read back | what the driver's VA profiles decode | yes | [code] deck/media/hw/src/vaapi.rs:1-5, :69-78 |
| space-web, the browser deck | WebCodecs `VideoDecoder`, the frame stays on the GPU | what `isConfigSupported` says | yes and the browser's software | [code] deck/space-web/src/webcodecs.rs:1-6 |
| other platforms (macOS, Linux arm64) | no adapter: "other platforms play software" | AV1 and HAP only | no | [code] deck/media/hw/src/lib.rs:5, :7-10 |
| Who plays through it | decks' stage, the editor's Asset tab, the story timeline, the live frame on a video node's card | | | [code] deck/space/src/video.rs:1-3, deck/editor/src/media.rs:1-3, deck/editor/src/story/timeline.rs, deck/editor/src/posters.rs:1-3 |
| The reader, viewer, creator, admin | HTML `<video>` elements: slice videos, the music video player, trailers, the hero, previews | the browser's own | the browser's | [code] shared/reader/src/slice-video.svelte:7-12, player-overlay.svelte, viewer hero.svelte and chapter-teaser.svelte, creator asset-preview.svelte:46-48, admin asset-detail.svelte |
| The XR engine | three.js video textures | the browser's own | the browser's | [code] shared/xr-engine/osct/engine/src/scene/textures.ts; README says #1117 replaces this rendering with the deck |

### 1.2 Encoding, transcoding, cutting, thumbnails, probing

| Where | What it does | Mechanism | Source |
|---|---|---|---|
| Server asset jobs | video renditions 480p, 720p, 1080p as H.264 + AAC MP4 (x264 preset slow, CRF 24, 24, 22); WebP images and density variants; a video's poster; thumbs | PHP builds ffmpeg argument lists, five call sites. Runs on the owner's machine: the shared host has no shell and no ffmpeg | [code] server/src/Domain/Assets/AssetJobs.php:37, :205-257, server/docs/DEPLOY.md:53, config/settings.php:278-279 |
| Time map of a derivative | where the source's moment lies in a derivative | a Rust tool, `deck-asset-timemap`, that the PHP jobs call next to ffmpeg | [code] deck/media/src/timemap.rs:1-4, deck/media/hw/src/bin/deck-asset-timemap.rs:1-5, DEPLOY.md:55 |
| Probing size and duration | server side | ffprobe when installed, else nothing | [code] server/src/Domain/Assets/MediaProbe.php:9-10 |
| Uploads in the browser | images become WebP in a canvas; video is not converted ("needs ffmpeg, which the server doesn't have") | canvas; nothing for video | [code] shared/media/src/media-standard.ts:10-11, :55, media-upload.ts:9 |
| Frame, the still | a scene's picture read back, written as PNG, uploaded as a version | wgpu readback, the `image` crate | [code] deck/space/src/story_stage/render.rs:101-104, :263, :651, deck/editor/src/story/stage/still.rs:3, :170-180 |
| The Ink clip (#1225 unit 1) | frame k is the still of its moment; hands each RGBA frame to the caller; PNG file names | the same readback, no encoder | [code] deck/space/src/story_stage/clip.rs:87, :102, :119 |
| Render spore | wired on paper, `NOT_WIRED` until unit 5 | none yet | [code] ticket #1225, deck/spores/src/builtin.rs |
| Animatic | plays stills held for their shots in the editor; no file is written | the editor's replay | [code] deck/editor/src/story/replay/animatic.rs |
| Sound under a video | none: a generated video plays silent beside the song lane | by design so far | [code] agents/research/redesign/unification/RENDERED-VIDEO.md:63, :121 |
| Test fixtures | tiny clips made by hand with ffmpeg, the commands kept in comments | ffmpeg by hand | [code] deck/media/tests/common/mod.rs:1-5, tests/derivatives.rs:5-10, hw/tests/timemap_cli.rs:2 |
| Legacy studio | handheld takes encoded by ffmpeg, ffmpeg thumbs, MediaRecorder in the browser | described in a research note only; the code is not in this checkout | [code] agents/research/STUDIO-IN-CREATOR.md:60, :71 |
| Capture, streaming, screen recording | nothing in the code | | [code] grep for MediaRecorder, captureStream, VideoEncoder: no hits outside the generated wasm glue and one test script |

### 1.3 Duplicates and near twins

1. **Two callers of ffmpeg in the making.** The PHP asset jobs hold codec choices as argument strings (AssetJobs.php:205-257). The Ink encoder of #1225 would add a second set in Rust. Without a shared seam the H.264 settings exist twice. **Fold: one job description, one presets file, one runner (section 4.2).**
2. **The codec list lives in several places.** The `Codec` enum (demux.rs:22), the codec strings (rfc6381.rs), the Media Foundation list (mf.rs:38) and its GUIDs, the VA-API profile map (vaapi.rs), the choice rule (choose.rs). Adding AV2 today means touching each. **Fold: one codec table (section 4.1).**
3. **Four ways to a video's still picture.** The server's poster by ffmpeg (AssetJobs.php:239), the creator's first frame through `<video src="...#t=0.1">` (asset-preview.svelte:46-48), the editor card's live frame (posters.rs), Frame's still (render.rs:263). The first two answer the same need (a picture of a file) by two mechanisms; the last two are different things (live preview, a rendered scene). **Fold the first two: the poster is made once by a job, the creator shows it; its `#t=0.1` path stays only as the fallback for a file that has no poster yet.**
4. **Two image converters.** WebP in the browser's canvas (media-upload.ts:9) and WebP by ffmpeg on the owner's machine (AssetJobs.php:222-229). Both are in use for different moments (upload, optimisation). Not urgent; name one as the standard's reference when the job runner exists.
5. **Two probes.** ffprobe in PHP (MediaProbe.php) and deck-media's own demux. Small; the job runner's `probe` can serve both later.
6. **Not twins:** mf.rs, vaapi.rs and webcodecs.rs are three adapters of one trait, which is the design. The reader's `<video>` elements are not a twin of the deck's player: the reader is a web page for readers, RULES A5 speaks of decks.

## 2. Needs by platform

"Core" means deck-media with the platform's decoder adapter. "ffmpeg job" means the adapter of section 4.2. "Refuse" means the deck says by name what is missing.

| Need | Windows native | Linux native | macOS M3, M4 | Browser desktop deck | Phone PWA | Server (shared host) | Owner's machine as the job runner |
|---|---|---|---|---|---|---|---|
| Real-time playback on a deck | core + Media Foundation (built) | core + VA-API on x86_64 (built); arm64 software only | core, software only today: **a VideoToolbox adapter is missing** | core + WebCodecs (built) | core + WebCodecs where the phone's browser has it [memory: Safari has `VideoDecoder` since 16.4, Chrome on Android since 94] | not a need | not a need |
| Scrubbing in the editor | same player (built) | same | same, after the adapter | same in the creator's wasm | not a need | | |
| A reader watching a slice or a music video | | | | `<video>` (stays) | `<video>` (stays) | serves files only | |
| Offline render to a file (Ink, later any look) | ffmpeg job | ffmpeg job | ffmpeg job | refuse at first; later a WebCodecs encode adapter | refuse | cannot: no ffmpeg, no shell | ffmpeg job |
| Renditions of uploads for readers (480p to 1080p) | | | | | | cannot | ffmpeg job (today PHP strings) |
| Derivatives for decks (AV1, HAP, #325) | | | | | | cannot | ffmpeg job |
| Proxies for editing | ffmpeg job, when wanted | same | same | | | | same |
| Posters and thumbs of a video | | | | fallback only (`#t=0.1`) | | cannot | ffmpeg job (today PHP strings) |
| A song under a video for export | ffmpeg job (new) | same | same | | | | same |
| Capture or streaming of a deck's output | not in the code, not asked | | | | | | |

## 3. Codecs and hardware, per platform

### 3.1 This PC, measured

RTX 2070 SUPER, driver 591.74 (Windows reports 32.0.15.9174), Windows 10. Two ffmpeg builds are on the disk:

- `C:\Program Files\ffmpeg\bin\ffmpeg.exe`, the one on the PATH: a git build of **2020-04-17**, GPL, 65 MB. It lists h264_nvenc, hevc_nvenc, h264_qsv, hevc_qsv, h264_amf, hevc_amf, libx264, libx264rgb, libx265, libaom-av1, libvpx-vp9, prores, prores_ks, dnxhd, ffv1, utvideo, png. No SVT-AV1, no av1_nvenc.
- `C:\Program Files\ffmpeg\ffmpeg-2022-11-03-git-5ccd4d3060-full_build\bin\ffmpeg.exe`: gyan.dev full build of 2022-11-03, 122 MB. Adds libsvtav1, librav1e, h264_mf, hevc_mf, aac_mf, av1_qsv, vulkan. No av1_nvenc either.

What really works **[measured]** (1920 x 1080, 24 fps, 2 s, a black and white test picture with lines and a dot screen; times include starting ffmpeg and reading the source):

| Encoder | Result | Time | Size of 2 s |
|---|---|---|---|
| **Any NVENC encoder with the 2020 build** | **fails on every preset**: "Cannot get the preset configuration: unsupported param". The build is too old for the current driver | | |
| h264_nvenc 4:2:0, 2022 build, preset p7, QP 16 | works | 1.7 s | 294 KB |
| h264_nvenc 4:4:4, same | works, but slow here | 35 s | 354 KB |
| h264_nvenc lossless 4:4:4 | works, decoded frames equal the source | 11.5 s | 368 KB |
| hevc_nvenc 4:2:0, QP 18 | works | 1.2 s | 150 KB |
| hevc_nvenc 4:4:4 (Rext) | works | 1.0 s | 150 KB |
| hevc_nvenc 10 bit (Main 10) | works | 1.1 s | 216 KB |
| hevc_nvenc lossless 4:4:4 | works, decoded frames equal the source | 1.0 s | 234 KB |
| av1_nvenc | not in either build; this card has no AV1 encoder [memory: AV1 encode starts with RTX 40] | | |
| AV1 hardware decode | refused: "Your platform doesn't support hardware accelerated AV1 decoding" (d3d11va), av1_cuvid "not supported" [memory: AV1 decode starts with RTX 30] | | |
| h264_qsv, h264_amf | listed, but fail: no Intel GPU, no AMD runtime | | |
| h264_mf (Windows' own encoder) | works, but only Constrained Baseline | 0.7 s | 873 KB |
| libx264 4:2:0, CRF 16, tune animation | works | 1.2 to 7 s | 337 KB |
| libx264 4:4:4, CRF 16 | works | 1.2 to 3.6 s | 339 KB |
| libx264rgb lossless (QP 0) | works, decoded frames equal the source | 1.2 s | 557 KB |
| libx265 4:2:0, CRF 18 | works | 3.5 s | 400 KB |
| libsvtav1 preset 8, CRF 28 | works (2022 build only) | 4.5 s | 83 KB |
| libaom-av1 (2020 build) | works, far too slow: 393 s for 2 s of a noisier picture | | |
| libvpx-vp9 | works | 9.6 s (noisier picture) | |
| prores_ks 422 HQ | works | 4.9 s | 10.6 MB |
| prores_ks 4444, dnxhd DNxHR HQ and 444 | work (measured on the noisier picture: 70 MB, 44 MB, 88 MB for 2 s) | 2 to 28 s | |
| ffv1 level 3 | works, exact | 2.1 s | 1.6 MB |
| PNG sequence | works, exact | 2.0 s | 3.2 MB on the noisier picture, where FFV1 needed 25 MB |

What this says:

- **"ffmpeg is on the machine" is not enough.** The list of encoders (`-encoders`) names four hardware encoders here that do not work. Only a real tiny encode tells the truth. This is the case for a capability probe (section 4.3) and for a minimum version.
- **For Ink pictures the card buys nothing.** x264 took about as long as NVENC. The frames are the slow part (unit 1: 24 small frames in a few seconds), not the encoder.
- **4:4:4 against 4:2:0 does not matter for black and white.** A picture without colour has flat chroma, so halving it loses nothing: the two x264 files are the same size. It matters the moment a look carries coloured edges. 8 bit is enough for two tones; 10 bit helps only gradients.
- **What does matter for line art and halftone dots:** no scaling on the way (a dot screen turns to moiré), a low CRF (16 or lower; x264's `-tune animation`), the right colour tags (bt709, the range said) so black stays black, and the exact frame rate.
- **Quality numbers:** my PSNR runs were not usable (frame pairing between containers went wrong) and are left out. The lossless claims rest on frame hashes: all 48 decoded frames of the three lossless files and of FFV1 equal the source.

### 3.2 Same bytes on every machine? [measured]

- x264, same build, same settings, twice: **same file**.
- x264, same build, another thread count: **different file**.
- x264, the 2020 build against the 2022 build, same settings: **different file**.
- NVENC, twice on this card: same file. Across cards and drivers it differs [memory].

So no encoder is a determinism target, software included, unless the ffmpeg build and the thread count are pinned, and hardware not even then. **Recommended rule: the frames are exact (the render_clip test proves it in bytes); the file is checked by frame count, fps, duration and one decoded frame close to its still (the checks unit 4 already names). The version's `based` records the encoder, its version and the preset, so a file can be explained.** Where an exact master is wanted, the lossless forms are exact after decoding: PNG sequence, FFV1, lossless x264 or NVENC HEVC.

### 3.3 The options for a rendered file

| Option | For | Plays where | Notes |
|---|---|---|---|
| H.264 High 4:2:0 in MP4, x264 CRF 16 | **sharing, the default** | everywhere: browsers, phones, editors, the deck's own hardware decoders | patent pool (section 7); AAC or Opus sound |
| H.264 4:4:4 or lossless | a small exact master | VLC, mpv, ffmpeg; not Safari or phones, not the decks' GPU decoders [memory] | only as a master, never for sharing |
| HEVC (x265 or hevc_nvenc), 10 bit possible | smaller files, colour looks with gradients | Apple devices, recent Windows with the HEVC extension, Chrome with hardware; Firefox weak [memory] | the patent side is the messiest of all |
| AV1 (SVT-AV1) | **delivery to decks and readers, royalty free** | Chrome, Firefox, Edge; Safari only on devices with an AV1 hardware decoder (M3 and later, iPhone 15 Pro and later) [web, memory]; the core's rav1d everywhere | the best size here (83 KB); slower to encode |
| VP9 in WebM | older royalty free delivery | all browsers, the decks' GPU decoders | superseded by AV1 for new work |
| ProRes 422 HQ or 4444 in MOV | **handing a clip to an editor** (Resolve, Premiere, Final Cut) | every editor | large; ffmpeg's encoder is not Apple's (section 7) |
| DNxHR HQ or 444 | the same, Avid's family | every editor | large |
| FFV1 in MKV | archive, exact | ffmpeg, VLC, mpv; not Resolve [memory] | royalty free; weak on two-tone pictures (measured) |
| PNG sequence | **the exact master, exists already** (`Clip::file_name`) | every editor imports it | exact by construction; many files |
| Hardware H.264 or HEVC (NVENC, Quick Sync, AMF, VideoToolbox, VA-API, Media Foundation) | long colour transcodes where time matters | as their codec | worse quality per bit than x264 or x265 at the same size [memory]; different bytes per machine; needs a current ffmpeg; the OS or card vendor's codec licence applies |
| The browser's WebCodecs `VideoEncoder` | a browser deck that must make a file | as its codec | H.264, VP9, AV1 in Chrome and Edge, H.264 and HEVC in Safari, Firefox since 130 on desktop [memory]; the container must be written by our own code |

### 3.4 Hardware acceleration per platform

Decode: what the deck's adapters can reach. Encode: what ffmpeg can reach. [memory] unless marked.

| Platform | Decode H.264, HEVC, VP9 | Decode AV1 | Encode H.264, HEVC | Encode AV1 | ffmpeg's names |
|---|---|---|---|---|---|
| Windows, NVIDIA | yes (Media Foundation over D3D11; HEVC and AV1 need Microsoft's store extensions [code] mf.rs:5) | RTX 30 and later; **not this card** [measured] | yes, **this card** [measured] | RTX 40 and later | h264_nvenc, hevc_nvenc, av1_nvenc |
| Windows, Intel | yes | Gen 11 and later, Arc | yes | Arc, Meteor Lake and later | h264_qsv, hevc_qsv, av1_qsv |
| Windows, AMD | yes | RX 6000 and later | yes | RX 7000 and later | h264_amf, hevc_amf, av1_amf |
| Linux x86_64, Intel or AMD | yes, VA-API (built) | where the driver has the profile | yes | newer chips | h264_vaapi, hevc_vaapi, av1_vaapi; NVIDIA through nvenc |
| Linux arm64 (RK3588, Pi 5) | V4L2, **no adapter yet** ([code] hw/Cargo.toml:28 says ARM decks decode through V4L2) | RK3588 has AV1 decode | board specific | no | h264_v4l2m2m; rkmpp builds |
| macOS, M3 and M4 | VideoToolbox, **no adapter yet** | **yes, from M3 on** [web] | yes; ProRes in hardware too [web: Apple lists H.264, HEVC, ProRes, ProRes RAW engines for M4] | **no: AV1 is decode only on M3 and M4** [web] | h264_videotoolbox, hevc_videotoolbox, prores_videotoolbox |
| Browser | WebCodecs (built) | where the device has it; else the browser's software | WebCodecs `VideoEncoder` | Chrome software, hardware where present | not ffmpeg |
| iPhone, Android as PWA | the browser's | iPhone 15 Pro and later; recent Android chips | the browser's | few | not ffmpeg |

Open point: whether hevc_videotoolbox encodes 4:4:4 on M3 or M4 could not be confirmed [web: no source found]. 10 bit 4:2:0 and 4:2:2 are common knowledge [memory].

### 3.5 AV2, what is true on 2026-12-09

- **The specification is final:** AV2 1.0.0 is dated 2026-05-28, announced by AOMedia on 2026-06-09. The reference software is AVM. About 30 percent smaller than AV1 at the same quality is the claim [web].
- **Software decoder:** VideoLAN's dav2d, published 2026-05-31, CPU only; its own page still warns against production use [web]. An SVT-AV2 encoder is in development [web].
- **Hardware: none shipping.** Chips&Media (2026-05-12) and VeriSilicon have decoder designs for chip makers to license; that is not a product. A report of October 2026 says no consumer GPU or TV decodes AV2, and YouTube plans AV2 streams for early 2027 that will lean on the CPU [web]. Hardware in graphics cards and phones took about two to three years after AV1's specification [memory]; expect the same.
- **ffmpeg and browsers:** I found no confirmed AV2 decoder or encoder in a released ffmpeg, and no browser release note. Unknown, not "no" [web].
- **If "av2" was a slip for AV1:** AV1 is covered above. This card has neither AV1 decode nor encode in hardware [measured, memory]; the core plays AV1 in software by rav1d on every native deck.
- **What it means for the design:** nothing to build for AV2 now. The plan below makes it one row: when Windows ships an AV2 decoder for Media Foundation, a VA-API profile appears, or a browser answers `isConfigSupported` for an `av02` string, the row turns it on. A software floor would be dav2d (C, like the dav1d that rav1d was ported from) or a future Rust port: a separate decision, with a dependency, when someone needs AV2 on a machine without hardware.

## 4. The plan: one mechanism per need

### 4.1 Decoding stays with the core and the platform decoders

- Keep: deck-media's demux, player, choice and the `DecodeBackend` trait; mf.rs, vaapi.rs, webcodecs.rs. They exist, they are tested, they keep the frame on the GPU in the browser, and timing stays the core's (RULES A5 [own-video]).
- **Do not put ffmpeg under playback.** A process per playing clip, frames through a pipe, no GPU hand-over and no control over the frame for the heard time would be a step back.
- **New: one codec table.** One place (deck-media) holds a row per codec: its name, its names in MP4 and Matroska, how its RFC 6381 string is built, whether the software backend decodes it, and per adapter its id (Media Foundation subtype and DXVA profile, VA profile, later VideoToolbox's codec type and V4L2's format). demux.rs, rfc6381.rs, mf.rs:38, vaapi.rs and choose.rs read the table. `Codec::Other(String)` stays for what has no row.
- **New adapters, each one unit when its platform is wanted:** VideoToolbox for macOS (and iOS if a native deck ever comes), V4L2 for the arm64 Linux decks.
- A missing decoder is refused by name, as today: "this deck has no decoder for HEVC (install Microsoft's HEVC Video Extensions)".

### 4.2 Making files goes through ffmpeg, behind one adapter with a typed job

One crate on the native side (working name `deck-video`; not in the core, RULES A1 and A5: the core stays free of encoders), used as a library by the deck and editor and built as a small command line tool for the server's jobs, as `deck-asset-timemap` already is.

A job is data, not a command string:

```
Job {
  inputs:  [ Frames { width, height, fps, format: rgba8 } from stdin | File(path) ],
  sound:   optional File(path) with in and out point,
  edit:    optional { from, until, scale to height, fps, crop },
  preset:  a name from the presets file,
  output:  path, container follows the preset
}
```

- **The presets file is the only place that knows encoder arguments.** One data file (TOML or JSON beside the catalog), each row: name, purpose, container, video encoder and its arguments, sound encoder, a fallback row. First rows: `share` (H.264 4:2:0 CRF 16, faststart, bt709 tags), `master-png` (the sequence), `edit-prores` (422 HQ), `reader-480p / 720p / 1080p` (today's AssetJobs values), `poster`, `thumb`, later `deck-av1`, `deck-hap`, `share-fast` (the machine's hardware encoder).
- **The runner** finds ffmpeg, builds the arguments from the job and the preset, pipes frames to stdin, reads progress, and returns a sentence on failure with ffmpeg's last lines.
- **Finding ffmpeg, in this order:** the path in the deck's settings, a copy beside the deck's own binary (the bundled one), the PATH. The first that passes the probe wins. None: "Render needs ffmpeg 6 or newer; none was found (looked in ...)".
- **The server:** AssetJobs.php stops building ffmpeg arguments and calls the tool with a job (`deck-video run job.json`). The shared host still cannot run it; the jobs keep running on the owner's machine as today. Nothing changes for production hosting.
- **The browser deck:** Render is refused by name at first ("Render makes its file on a native deck"). If a browser deck must render later, a second adapter feeds the same `Job` to WebCodecs' `VideoEncoder` and a muxer of our own. ffmpeg compiled to wasm is not recommended: about 30 MB, slow, needs cross-origin isolation [memory].
- **Not ffmpeg's:** Frame's PNG (the `image` crate, one picture), the animatic's playing, the reader's `<video>`.

### 4.3 A capability probe instead of assumptions

At first use (and shown in `deck-check` and the editor's status): the ffmpeg found, its version, and for each preset whether its encoder **really encodes**: eight frames of 64 x 64 into the null output, a fraction of a second each. The list of encoders is not trusted (section 3.1). The result is cached per ffmpeg file and driver version.

Fallback order per preset, written in the presets file, never guessed in code: `share` is x264, and if the build has no x264 (an LGPL build): the platform's hardware H.264 (h264_nvenc, h264_qsv, h264_amf, h264_videotoolbox, h264_vaapi, last h264_mf), each only if the probe passed. `share-fast` is the reverse. A preset with no working row is refused by name.

### 4.4 What to delete or fold

1. AssetJobs.php's five ffmpeg argument lists become jobs with presets (twin 1).
2. The codec ids scattered over demux, rfc6381, mf, vaapi become the table (twin 2).
3. The fixture commands in test comments become a script that runs the same tool, so fixtures can be made again.
4. The poster: made by a job; the creator's `#t=0.1` stays as the fallback only (twin 3).
5. MediaProbe's ffprobe call can move to the tool's `probe` later (twin 5).
6. The legacy studio's ffmpeg use is not in this checkout; nothing to fold here.

## 5. A bundled ffmpeg

**What it means:** the deck ships its own ffmpeg file and uses it first, so a show machine needs no install and the probe's answers are known in advance.

- **How the decks ship today [code]:** Linux decks as a live image and signed update bundles (deck/os, deck/update, `npm run deck:update`); the image is built from Arch packages. Windows runs from a cargo build on the owner's machine; I found no Windows installer, no macOS bundle, no licence or third party notices file in the repository, and the workspace says `license = "UNLICENSED"` (deck/Cargo.toml:13). CYBERDECKS.md:125: macOS and Windows are unsigned for now.
- **So today:** on the Linux image ffmpeg is one more package of the distribution (its build, its updates, its licence texts come with it). On Windows and macOS there is nothing to bundle into yet: **expect ffmpeg on the machine, with a minimum version and the settings path**, until an installer exists.
- **Which build, when an installer exists:** under an open source release the GPL build with x264 and x265 is the natural one (below). Size [measured]: 65 MB (2020 build) and 122 MB (2022 full build) as single static files; a build of our own with only the needed parts is about 15 to 30 MB [memory]. Per platform: Windows x86_64, Linux from the distribution, macOS arm64 only (M3 and M4 need no universal build).
- **Updates and security:** ffmpeg parses untrusted files and gets security fixes several times a year [memory]. A bundled copy is ours to update: pin a release, note it in the update bundle's version, refresh it with each deck release. The risk is smaller for Render (our own frames in) than for transcoding uploads (strangers' files in), which runs on the owner's machine.
- **How others do it [memory]:** Blender (GPL) links ffmpeg's libraries and ships x264 in its official builds. OBS (GPL) links ffmpeg's libraries and x264 and talks to the hardware encoders itself. Shotcut and HandBrake (GPL) ship their own builds with x264 and x265. DaVinci Resolve (closed) licenses its codecs and uses the card's and the system's encoders; its free Linux version has no H.264 or AAC at all, which shows what the codec licences cost a closed product. Many closed tools ask the user to install ffmpeg or download it on first run for the same reason.

## 6. A Mac with M3 or M4

No Mac was available: nothing here is tested on one.

**What is there [code]:**
- CI builds and tests the whole deck workspace for `aarch64-apple-darwin` on GitHub's macOS runner on every run (.github/workflows/deck.yml:93-95, `cargo build --release` and `cargo test`); deck/README.md:41 and :155 say macOS needs nothing extra. Whether the GPU tests find a graphics adapter on that runner I did not check.
- The renderer picks every backend wgpu offers outside Linux, so Metal on a Mac (deck/native/src/gpu.rs:26-30).
- The Ink passes use `Rgb10a2Unorm` and `Rg32Uint` targets (deck/space/src/space/prepass.rs:13, :15) and 2x supersampling (deck/space/src/look.rs:39). Both formats are ordinary render targets in WebGPU's base set, and unit 1's test runs under WebGL2's lower limits already, so Metal should take them as they are [memory, not tested].
- **No hardware video decoder on macOS:** deck/media/hw has modules for Windows and Linux only (lib.rs:7-10). A Mac deck plays AV1 (rav1d) and HAP in software and refuses H.264, HEVC and VP9.

**What is missing for a Mac deck, in steps:**
1. Run the deck and the render_clip test on a real M3 or M4 (an hour with a Mac). [not done]
2. A VideoToolbox decode adapter in deck/media/hw (H.264, HEVC, VP9, AV1 from M3 on), the third sibling of mf.rs and vaapi.rs. Without it most of today's videos do not play. [code: missing]
3. ffmpeg for arm64: `brew install ffmpeg` gives a GPL build with x264, x265, SVT-AV1 and VideoToolbox [memory]. Presets gain `h264_videotoolbox`, `hevc_videotoolbox`, `prores_videotoolbox` as fallback rows. A report of 2023 found colour shifts with prores_videotoolbox on an M2 [web]; keep prores_ks as the ProRes default and treat the hardware one as opt-in until tested.
4. Sound, MIDI, Link on macOS: built by CI, not looked at here.
5. An app bundle, signing and notarisation: a Mac refuses unsigned downloads by default. A bundled ffmpeg must be signed with the same Developer ID and notarised with the app (an Apple developer account, 99 USD a year) [memory]. Until then: run from a build, ffmpeg from Homebrew.

**Encoders on M3 and M4:** H.264 and HEVC in hardware, ProRes in hardware, AV1 decode only, no AV1 encode [web]. AV1 files are made in software there (SVT-AV1 runs well on these chips [memory]).

## 7. Licences and patents, under "the Blender way"

Not legal advice. Points marked **(lawyer)** need a lawyer or the licensor's own terms before a public release.

- **The frame.** A public release as open source under the GPL (Blender: GPL 2 or later; OBS: GPL 2 or later) makes a GPL ffmpeg build with x264 and x265 compatible in principle. The closed-app questions (LGPL build only, dynamic linking, no x264) fall away. Until that release the project is unlicensed and private; using ffmpeg on the owner's own machines obliges nothing.
- **What the GPL obliges when distributing:** the licence text and the copyright notices of every part; the complete source of what is shipped, or a written offer of it, for the deck and for the bundled ffmpeg build (its exact source and build options); no extra restrictions. A third party notices file does not exist yet [code] and would be generated from Cargo and npm.
- **External program or linking?** Stay with the external program, also under the GPL. Reasons: playback already has its own decoders, and encoding is offline work, where a process costs nothing; no C build chain enters cargo (the project already carries cmake and libclang for Link and ASIO); a crash in ffmpeg cannot take the deck down; the user can swap the file; the server's jobs use the same tool. Linking ffmpeg's libraries, as Blender and OBS do, would become the better choice only for work inside the frame loop: streaming or recording a deck's live output, or reading arbitrary editing codecs frame by frame in the editor. Neither is asked today.
- **Dependencies against the GPL, roughly [measured: `cargo metadata` over 730 packages]:** nearly all MIT, Apache 2.0, BSD, Zlib, Unicode; 14 packages under MPL 2.0 (symphonia, serialport), which is GPL compatible. Apache 2.0 parts mean GPL **3** (or "2 or later", distributed as 3), not GPL 2 only. 71 packages are the project's own, marked UNLICENSED. npm packages were not checked.
- **What could clash (lawyer):**
  - **Ableton Link** (`rusty_link`, an optional feature, deck/native/Cargo.toml:59-62, :113): Link is GPL 2 or later, or a proprietary licence from Ableton [memory]. Fine under a GPL release; a question for any closed distribution before that.
  - **Steinberg's ASIO SDK** (the Windows build's default feature, Cargo.toml:23, :55-58): Steinberg's own licence, with a GPL 3 option in recent SDK versions [memory, verify].
  - **The 8th Wall engine** in the reader's XR engine (shared/xr-engine/README.md): a binary under its vendor's terms, not GPL compatible if the reader were released under the GPL as one work [memory]. It lives in the web reader, not the deck, and #1117 plans to replace that rendering with the deck.
  - **Fonts** (Bangers, IBM Plex Mono, Noto Sans in the repository): SIL Open Font Licence [memory]; shipping them beside GPL code is usual.
  - **Content** (characters, music, scenes) is not software and needs its own licence decision.
- **Patents are separate from copyright, and the GPL does not solve them (lawyer):**
  - **H.264:** a patent pool (Via LA). Many patents have expired, the rest run out over the next years [memory]. Distributing an encoder can require a licence; the pool has had a free tier for small unit counts [memory, verify]. Blender, OBS, HandBrake and VLC ship x264 regardless.
  - **HEVC:** several pools with overlapping claims; the riskiest to distribute.
  - **AAC:** its own pool, per unit fees [memory]. **Opus is royalty free** and plays in every current browser; MP4 with Opus is weaker on Apple devices than with AAC [memory].
  - **AV1, AV2, VP9, Opus, FFV1, PNG:** royalty free by their makers' terms; a third party pool claims AV1 patents, without known effect on software distributors [memory].
  - **ProRes:** ffmpeg's encoders are reverse engineered and not certified by Apple; files work in practice, Apple does not guarantee them [memory]. DNxHR is Avid's and openly specified (SMPTE VC-3).
  - **Hardware and system encoders** (NVENC, Quick Sync, AMF, VideoToolbox, Media Foundation): the card or system vendor has licensed the codec, which is why closed products prefer them. On this PC h264_mf and aac_mf work [measured], at poor quality.
- **A practical line for a release:** our own formats royalty free where we choose (AV1 and Opus for decks and readers, PNG or FFV1 masters); H.264 with AAC as the sharing format because the world plays it; HEVC only by the machine's hardware encoder.

## 8. Order of adoption, as small units

1. **V1 = #1225 unit 4: the job adapter and its first presets.** Crate `deck-video` (native): `Job`, the presets file with `share` and `master-png`, finding ffmpeg, the runner with frames on stdin, the refusal by name. Checks as unit 4 says: frame count, fps and duration read back with deck-media's MP4 reader, one decoded frame close to its still; a test with a fake ffmpeg for the refusal.
2. **V2: the probe.** Real tiny encodes per preset, cached; shown in `deck-check` and the editor's status; the fallback order from the presets file.
3. **V3 = #1225 unit 5:** the Render spore runs through V1 and writes encoder, version and preset into the version's `based`.
4. **V4: the server's jobs use the tool.** `deck-video run`, AssetJobs.php passes jobs; presets `reader-480p / 720p / 1080p`, `poster`, `thumb` carry today's values; the output compared once against today's files.
5. **V5: the codec table** in deck-media; demux, rfc6381, mf, vaapi and choose read it. No behaviour changes; the existing tests prove it.
6. **V6: presets for editing and sound:** `edit-prores`, a song under a video (`sound` in the job), a proxy preset when the editor needs one.
7. **V7: derivatives for decks (#325):** `deck-av1` (SVT-AV1) and `deck-hap`, with the time map tool as today.
8. **V8: macOS:** the VideoToolbox decode adapter and the videotoolbox preset rows. Needs a Mac.
9. **V9: Linux arm64:** the V4L2 decode adapter, with the first real board.
10. **V10: AV2:** one table row and one preset row, when a platform decoder or a released ffmpeg has it.

V1 does not wait for anything in this paper except questions 1 and 2 below.

## 9. Questions only the owner can answer

1. **Determinism: frames exact, files not?** Recommended: yes. The frames stay proven in bytes; a file is checked by count, fps, duration and one decoded frame, and its `based` names the encoder.
2. **The defaults for Ink.** Recommended: `share` = H.264 4:2:0, CRF 16, MP4, by x264, as what Render lands on the slot; the exact master is the PNG sequence, on request; ProRes 422 HQ as the hand-over to an editor. Which editor do you cut in (Resolve, Premiere, another)? That decides ProRes or DNxHR.
3. **Hardware encoders.** Recommended: off by default, a `share-fast` preset for long colour transcodes later. For Ink they bought no time on this PC.
4. **ffmpeg on the machine or bundled.** Recommended: expected on the machine now (settings path, minimum version 6, the Linux image gets the distribution's package); bundled when a Windows or macOS installer exists. Your PATH's ffmpeg is from 2020 and cannot use your card with today's driver: replace it with a current build (your download, or say so and an agent fetches a named build).
5. **"AV2" or AV1?** Recommended reading: AV1 is today's royalty free codec for decks and readers and is in the core already; AV2 is prepared as a table row and switched on when hardware exists, likely not before 2028.
6. **A Mac deck: now or later?** Recommended: later, as V8, and only with a Mac to test on. If you borrow an M3 or M4 for an hour, step 1 of section 6 answers most of it.
7. **The licence of a public release.** Recommended: GPL 3 or later (the Apache 2.0 dependencies need 3), decided before the first public build, with a lawyer's look at Ableton Link, the ASIO SDK, the 8th Wall binary and the codec patents (H.264, AAC).
8. **A browser deck that renders.** Recommended: refuse by name for now; a WebCodecs encoder adapter only when someone needs to render without a native deck.

## 10. Sources and probe files

Web, read 2026-12-09:
- AOMedia, "Alliance for Open Media Releases AV2 Codec", 2026-06-09: https://aomedia.org/press%20releases/Alliance-for-Open-Media-Releases-AV2-Codec/ ; the specification, 1.0.0 of 2026-05-28: https://av2.aomedia.org/
- AOMedia, "AV2: What the Final Specification Means for Implementers": https://aomedia.org/blog%20posts/AV2-What-the-Final-Specification-Means-for-Implementers/
- VideoLAN, dav2d, 2026-05-31: https://www-test.videolan.org/projects/dav2d/ ; Phoronix on dav2d: https://phoronix.com/news/dav2d-open-source-av2-decode ; Phoronix on SVT-AV2: https://phoronix.com/news/AV2-Adoption-Plus-SVT-AV2
- Chips&Media's AV2 decoder design, 2026-05-12: https://www.edge-ai-vision.com/?p=57682
- YouTube's AV2 plan for early 2027, no consumer hardware decode yet (October 2026): https://www.techpowerup.com/354107/youtube-sets-early-2027-target-for-av2-streams-on-the-web and https://hwbusters.com/news/youtube-av2-streams-are-headed-to-the-web-in-early-2027-and-the-first-wave-will-lean-on-your-cpu/
- Apple silicon: AV1 hardware decode from M3, no AV1 encode: https://bitmovin.com/blog/apple-av1-support/ ; ffmpeg ticket 10642 (AV1 decode on M3, fixed): https://trac.ffmpeg.org/ticket/10642 ; ffmpeg ticket 10182 (prores_videotoolbox colour report): https://trac.ffmpeg.org/ticket/10182

Probe files (a scratch folder, may be cleared): `C:/Users/Nutzer/AppData/Local/Temp/scutoons-shots/1225-encoders/`. `line.mkv` is the black and white source, `L_*` the 2020 build's outputs, `N_*` the 2022 build's, `err_*.txt` each failed encoder's message.
