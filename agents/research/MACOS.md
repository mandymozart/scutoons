Status: draft, awaiting the owner (#1230). Written 2026-12-09. Nothing built, nothing run on a Mac. Deadline: installable by 2026-12-25, beta 2026-12-26 to 2027-02-02, then the workshop.

# MACOS: a Mac deck for the beta test, with VideoToolbox, without an Apple developer account

The owner, 2026-12-09 (#1230): *"MacOS Build. for it we definitely need the VideoToolbox. i have test people, Berni and Chris and Tilmann and Lukas. this is needed by christmas for the beta test phase"*. Also: *"beta test phase 26 of december till 2. February. than we start with the workshop. during that time we fix what is possible"*, and: *"i do not have an apple developer account, and i only want to delivery the software to trusted collaborators. is there a way around the apple developer licencse? for now?"*

How to read the marks: **[code]** read in this repository today, **[CI]** read from GitHub Actions' records, **[web]** read on the web today (sources in section 12), **[memory]** known from before, not checked today, **[unknown]** nobody knows until a Mac runs it. No Mac was available. Nothing in this paper is tested on one.

## 0. The answer in short

1. **Yes, there is a way around the Apple licence for four trusted testers.** An ad-hoc signed app (free, no account) runs on Apple silicon. Gatekeeper only stops files that carry the quarantine mark, and that mark is set by browsers, Mail and chat apps, not by `curl`. So the testers install with three lines in Terminal and nothing is blocked. Section 5.
2. **The Mac target has not been compiled since 2026-11-01.** The deck workflow runs by hand only since #216. Its last run was 2026-11-01. Since then about 1700 commits touched `deck/`, and four crates were added that no Mac compiler has ever seen: the editor, the hardware video crate, the kit and story. The first unit is one click: run the workflow and read what breaks. Section 1.
3. **The repository is public, so GitHub's macOS runners cost nothing.** The reason for "by hand only" (#216: macOS counts ten times) holds for private repositories. [CI: `gh repo view` says PUBLIC] [memory: standard runners are free for public repositories]. The runner is our only compiler and our only automatic test bed for the Mac.
4. **VideoToolbox is a third sibling of `mf.rs` and `vaapi.rs`**, about 400 lines, with Apple's own generated bindings (`objc2-video-toolbox`), whose crate family wgpu already brings. It is simpler than both siblings: no bitstream parsing, no Annex B conversion. For Christmas it copies NV12 pictures back, as the siblings do. Zero-copy to Metal is a January unit. Section 4.
5. **The biggest risk is not the code, it is the missing Mac.** One technical tester who builds from source and runs three commands is worth more than any other measure. Ask one of the four for an hour in the first week. Section 6 and question 1.
6. **Day one needs:** the app opens by the three lines, the deck draws on Metal, sound plays, a show opens, H.264 plays through VideoToolbox, the build label is visible, a log file exists. **January can bring:** HEVC, VP9 and AV1 through VideoToolbox, zero-copy, an in-app update notice, Ableton Link, the Mac title bar of the editor, audio thread priority. Section 9.

## 1. What is already there

| Area | State on macOS | Mark |
|---|---|---|
| CI job | `.github/workflows/deck.yml:93-95` builds `--release` and runs `cargo test` for `aarch64-apple-darwin` on `macos-latest`. Trigger: by hand only (`workflow_dispatch`). | [code] |
| Last Mac run | 2026-11-01, run 41325091840: the macOS job green (the Windows job failed). The run before, 41316052979: all green, the Mac job took 7 minutes. | [CI] |
| Since that run | 1734 commits under `deck/`. Added after it: `deck/editor` and `deck/media/hw` (2026-11-09), `deck/kit` (2026-11-19), `deck/story` (2026-12-03). **None of them was ever compiled for a Mac.** | [code: git log] |
| The local CI | `npm run deck:ci` (scripts/deck-ci.mjs) runs the host's target only, so Windows. It never sees the Mac. | [code] |
| What CI does not do | It does not run the release binary, opens no window, draws no frame that anyone looks at, plays no sound, makes no app bundle, keeps no artifact. The release binary (fat LTO, `strip = true`, `panic = "abort"`) has never been started on a Mac. | [code] |
| Crates of the deck | `deck-native` (binary `deck`): winit 0.30, wgpu 30, cpal 0.15, midir, rosc, serialport, ureq, rustls with ring, tungstenite, wtransport, deck-space, deck-engine, deck-media, deck-media-hw, deck-outlet, deck-ui, deck-link. `deck-editor` (binary `deck-editor`): deck-native plus egui-wgpu, resvg, arboard, wasmtime (feature `modules`). | [code: Cargo.toml of both] |
| Two apps | The deck is the player. The native editor is its own binary and sits beside it: F9 hands over, "deck-editor next to deck (the same folder)" on Windows and macOS (deck/native/src/handoff.rs:7). The creator is the web app (creator.scutoons.com), and its Electron shell (creator-app) is built for Windows only: the mac dmg target is "configured and untested" (electron-builder.config.ts:1). | [code] |
| Graphics | Outside Linux the deck asks wgpu for every backend, so Metal (gpu.rs:26-30). Limits asked: WebGL2's low set, widened to the adapter's resolution (gpu.rs:79). Features asked: BC textures (HAP) and, in the editor, timestamp queries, each only where the adapter has them. Surface: the first non-sRGB format. | [code] |
| Ink passes | Targets `Rgb10a2Unorm` and `Rg32Uint` plus `Depth32Float` (space/src/space/prepass.rs:13-16), 2x supersampling, readback by `copy_texture_to_buffer` and `map_async`. All of it is WebGPU's base set, which Metal on Apple silicon covers. BC textures are supported on Apple silicon Macs. | [code] + [memory] |
| Audio | cpal 0.15.3 with its CoreAudio host (coreaudio-rs 0.11 in the lock file). The device catalog already knows the word `coreaudio` (audio/backend.rs:699). No microphone input anywhere (no `build_input_stream`). | [code] |
| Audio thread priority | `audio/priority.rs` has branches for Windows and Linux only. On a Mac the deck's own render and sequencer threads run at normal priority. CoreAudio's callback thread is real-time by itself. | [code] + [memory] |
| MIDI | midir 0.10.4, on a Mac through CoreMIDI (coremidi 0.9.2 in the lock file). | [code] |
| DMX over USB | serialport 4.10. The widget detection already handles macOS listing every device twice and counts `/dev/cu.*` only, with a unit test (adapters/dmx-usbpro/src/detect.rs:38, :125). | [code] |
| Art-Net, OSC, relay | Plain UDP and TCP sockets, QUIC through wtransport with ring. No system TLS library. | [code] |
| Ableton Link | Feature `link`, not in the default build. Needs cmake and a C++ compiler at build time. | [code] |
| Gamepad | Feature `gamepad`, not in the default build. Needs nothing on macOS (Cargo.toml:64). | [code] |
| Sensors | Phones send them through the relay (deck/core/src/sensors.rs, deck/events/src/adapters/motion.rs). The Mac deck reads no camera, no microphone, no motion sensor of its own. | [code] |
| Shortcuts | The editor accepts Cmd wherever it accepts Ctrl (`control_key() || super_key()`, editor/src/main.rs:1478 and others). | [code] |
| Window buttons | The editor draws its own window frame on Windows only. On a Mac it keeps the system's title bar: "macOS later" (editor/src/frame.rs:8-12). It works, it is not the design. | [code] |
| Browser links | `open` on macOS for the docs and the conductor's page (editor/src/home.rs:14, show/session.rs:45). | [code] |
| Build label | `deck_native::BUILD`, from `DECK_BUILD_VERSION` or git at build time, drawn top right in the deck and logged at start (native/src/lib.rs:30, ui/src/lib.rs:190-212). In the editor it sits on the dashboard. | [code] |
| Video decoding | Software: AV1 (rav1d) and HAP. Hardware: Media Foundation on Windows, VA-API on Linux x86_64. **macOS: no adapter**, `install()` installs nothing (media/hw/src/lib.rs:16-21). H.264, HEVC and VP9 are refused on a Mac. | [code] |
| 8th Wall | `@8thwall/engine` is a dependency of the web viewer only (viewer/package.json:62). The native deck does not link it. It is JavaScript and WebAssembly in the browser, so the chip does not matter. | [code] |
| Closed or x86-only parts | None found in the deck's Mac build. ASIO is Windows only (the feature adds nothing elsewhere). cros-codecs and PipeWire are Linux only. rav1d is built without assembly. Rosetta is not needed. | [code] |

## 2. What is missing

| Missing | Why it matters | Mark |
|---|---|---|
| A green Mac build of today's code | Nothing else can start before it. Expect small breaks in the four new crates (a `cfg(windows)` without its other half, an unused import that clippy refuses). | [CI] |
| The VideoToolbox adapter | Without it the Mac deck refuses H.264, HEVC and VP9. | [code] |
| An app bundle | There is no `.app`, no Info.plist, no icon file for the Mac, no packaging step, no artifact. Windows runs from a cargo build on the owner's machine today. | [code] |
| Places for files on a Mac | `deck.toml` defaults to `/var/lib/deck/deck.toml` unless `DECK_TOML` is set (audio/deck_toml.rs:100, live/config.rs:20). deck-link's run directory defaults to `/run/deck-link` unless `DECK_LINK_DIR` is set (link/src/pairing.rs:23). Neither folder exists on a Mac, and an app started from Finder gets no variables. Reading falls back to defaults, **writing the audio choice back fails**. The cache lands in `~/.cache/scutoons/deck-cache` (cache.rs:18-23), which works. The editor's sign-in lives in the cache (`editor-link`), which works. | [code] |
| A log file | The deck logs to stderr (main.rs:1669). Started from Finder, that goes nowhere. There is no panic hook. | [code] |
| A way to get updates | `deck-update` (signed bundles, Ed25519) installs under the Linux deck's own paths only. Nothing for a Mac. | [code] |
| A feedback path | None for testers. | [code] |
| The first-run path | From a double click to a playing show on a machine that is not a Deck OS image: which arguments, which sign-in, whether the deck needs pairing or plays a published show without it. Not read through for this paper. It is the same question for a Windows tester. | [unknown] |

## 3. The parts a tester's Mac decides

Nothing below can be known from here.

| Question | What we expect | Who answers |
|---|---|---|
| Does the deck draw correctly on Metal, the Ink passes included? | Yes [memory: all formats are in Metal's base set on Apple silicon]. | A CI screenshot if the runner has a GPU adapter [unknown], else a tester's screenshot. |
| Frame rate on a Retina display | A 14 inch MacBook Pro has 3024 x 1964 pixels. With 2x supersampling the Ink targets are 6048 x 3928, about 380 MB for the three targets. Within Metal's 16384 limit. Speed unknown. | Tester: the HUD's frame time. |
| Fullscreen | winit's borderless fullscreen uses a macOS Space, the exclusive one changes the display mode. The notch of MacBooks is an open point. | Tester. |
| Sound without glitches | CoreAudio's default device at 48 kHz should play. Under load the missing thread priority may show. | Tester: the HUD's AUDIO lines. |
| An audio interface with many channels (an RME on a Mac) | cpal lists the device's channels. Not looked at. | Tester with such a device, January. |
| MIDI in and out | CoreMIDI needs no permission. | Tester with a MIDI device. |
| USB DMX | FTDI widgets have Apple's built-in driver since OS X 10.9 [memory]. | Tester with a widget, January. |
| The Local Network question of macOS 15 and later | The first connection to a device on the LAN (a venue relay, Art-Net, OSC) raises one system prompt. The hosted relay (wss://live.scutoons.com) is the internet and raises none [memory]. | Tester. |
| F keys | F9, F1, F3 need the fn key on a MacBook unless the tester changes the keyboard setting. | A line in the tester note. |
| VideoToolbox in hardware | Section 4. | Tester: one log line names it. |

## 4. The VideoToolbox decode adapter

### 4.1 How `deck/media/hw` is built [code]

- `deck-media` owns everything that decides: demux, the choice of a derivative, decode-ahead, seeking, timing, and `backend::Auto`, which tries hardware, then the platform's software, then the core's software, and on a failure goes on in the next one from the next key frame (media/src/backend.rs:1-6).
- An adapter implements two small traits. `Hardware`: `codecs()` (what this machine decodes, asked once) and `backend()` (one decoder for a stream). `DecodeBackend`: `caps`, `configure(&Stream)`, `submit(Packet)`, `poll() -> Option<Decoded>` in presentation order, `drain`, `reset` (backend.rs:44-61).
- A `Stream` carries the codec, the size and the container's config bytes (avcC, hvcC, vpcC, av1C). A `Packet` carries the sample's bytes, an `id` and the key flag. The id is the frame's index in presentation order plus the lap (media/src/player.rs:278), so sorting by id is sorting by presentation time.
- A picture comes back as `Picture` with `Format::Nv12 { matrix, full }` and tight rows. deck-space has the NV12 pass already. `Format::Held` exists for a picture that stays on the GPU (the browser uses it).
- `mf.rs` is 548 lines, `vaapi.rs` 328. Each has a `codecs()` capability query and a test that compares the hardware picture with a reference within rounding. The Media Foundation test needs a clip named in `DECK_HW_CLIP`: the repository holds AV1 and HAP fixtures only, no H.264 file.
- The host installs the adapter once: `deck_media_hw::install()` (native/src/render.rs:34). The deck setting "hardware decoding" can turn it off.

### 4.2 What the VideoToolbox backend does

| Step | Apple's call | Note | Mark |
|---|---|---|---|
| Capability | `VTIsHardwareDecodeSupported(codecType)` for H.264, HEVC, VP9, AV1. Before it, `VTRegisterSupplementalVideoDecoderIfAvailable` for VP9 and AV1 (macOS 11 and later). | This is `codecs()`. | [memory] |
| Describe the stream | `CMVideoFormatDescriptionCreate` with the extension `SampleDescriptionExtensionAtoms` holding the config box as it is: `avcC`, `hvcC`, `vpcC` or `av1C`. | No parameter set parsing. A WebM file has no `vpcC`: build the eight bytes from the stream, or leave VP9 from WebM to January. | [memory] |
| Open | `VTDecompressionSessionCreate` with the decoder specification `EnableHardwareAcceleratedVideoDecoder` and the output attributes: pixel format `420v` (NV12, video range), IOSurface backed, Metal compatible. | A second constructor without the hardware key is the reference for the test, as `MediaFoundation::software()` is. | [memory] |
| Submit | `CMBlockBufferCreateWithMemoryBlock`, `CMSampleBufferCreateReady`, `VTDecompressionSessionDecodeFrame`, the packet's id as the presentation time stamp. | **MP4 samples go in as they are**: VideoToolbox wants length-prefixed samples, the form MP4 and Matroska store. No Annex B conversion, the opposite of VA-API. | [memory] |
| Pictures out | The output callback hands a `CVPixelBuffer` in decode order. Lock it, copy the two planes row by row into a tight NV12 `Picture` (the code of `tight_nv12` in vaapi.rs:78), put it into a small queue sorted by id. `poll` gives the smallest id once the next expected one is there. | Synchronous decoding keeps it simple: the callback runs inside `DecodeFrame`. Reordering is ours to do, VideoToolbox does none. | [memory] |
| Drain, reset | `VTDecompressionSessionWaitForAsynchronousFrames` or `FinishDelayedFrames`. Reset clears the queue, and a new session is cheap. | | [memory] |
| Matrix and range | As the siblings: BT.709 from 720 lines up, else BT.601. Later from the buffer's own attachments. | | [code] |

### 4.3 Which crate

- **Recommended: `objc2-video-toolbox`, `objc2-core-media`, `objc2-core-video`** (version 0.3.x). They are generated from Apple's headers, maintained with the objc2 project, and `VTDecompressionSession` is there behind a feature of that name [web: docs.rs]. The lock file already holds this family at the same version through wgpu's Metal backend: `objc2` 0.6.5, `objc2-core-foundation` 0.3.2, `objc2-metal` 0.3.2, `objc2-io-surface` 0.3.2 [code: deck/Cargo.lock]. So the new crates are three thin siblings of what the deck links already.
- Not recommended: `video-toolbox-sys` and `core-media-sys` (old, thin, long without a release) [memory]. Hand-written `extern "C"` bindings for the dozen calls are possible and need no crate, at the price of writing every type by hand without a compiler nearby.
- The dependency guard (`check:deck-deps`, scripts/deck-deps.json) lists every crate a deck crate may pull. The unit adds the three names there. cros-codecs was owner-approved (media/hw/Cargo.toml:30): this needs the same word, question 4.
- **A trick for the missing Mac:** these crates are plain Rust with no C code and no bindgen. `cargo check --target aarch64-apple-darwin -p deck-media-hw` should therefore type-check the adapter on the Windows PC, without Apple's SDK, since checking does not link [memory, not tried: it needs the Rust target installed, which is a download the owner or a worker does]. The whole deck does not check this way: cpal's CoreAudio bindings need Apple's headers.

### 4.4 Codec coverage on the testers' chips

| Codec | M1, M2 | M3, M4 | In the deck's `Codec` enum |
|---|---|---|---|
| H.264 | hardware | hardware | yes |
| HEVC, 8 and 10 bit | hardware | hardware | yes (10 bit comes out as 8 bit NV12 when `420v` is asked: fine for now) |
| VP9 | hardware where the supplemental decoder registers [memory, less sure] | the same | yes |
| AV1 | **no hardware.** The deck's own rav1d plays it in software. | hardware [web, from VIDEO.md: from M3 on] | yes |
| ProRes | software everywhere, a hardware engine on the Pro and Max chips and on M4 [memory, web in VIDEO.md] | the same | **no row.** The deck's demuxer does not know ProRes. Out of scope: ProRes is an editing format, not a deck format. |
| HAP | not VideoToolbox's. The deck's own decoder, BC textures on the GPU. | the same | yes |

`Auto` already does the right thing per machine: where `codecs()` does not name AV1 (an M1), the core's software decoder takes it.

### 4.5 Zero-copy, later

On Apple silicon the decoder writes into an IOSurface in memory the GPU shares. The copy in 4.2 is one memcpy of 3 MB for a 1080p frame, about a millisecond or less [memory, estimate]. The true zero-copy path is: `CVMetalTextureCacheCreateTextureFromImage` for plane 0 as `R8Unorm` and plane 1 as `Rg8Unorm`, wrap both Metal textures into wgpu textures through wgpu-hal's Metal API, hand them on as `Format::Held`, and teach deck-space's native side to draw a held NV12 pair. It touches deck-space and wgpu's unsafe hal layer and cannot be tested without a Mac in the loop. **Not before Christmas.** It becomes interesting for 4K or several videos at once.

### 4.6 The cut into units

| Unit | What | Size | Lane | Verified by |
|---|---|---|---|---|
| VT1 | The skeleton: `vt.rs` behind `cfg(target_os = "macos")`, `codecs()` from `VTIsHardwareDecodeSupported`, the `Hardware` impl and the install line, the three crates in Cargo.toml and deck-deps.json. The deck logs "video: hardware decoding (VideoToolbox): [...]". | small | Claude | CI builds it. The log line on a tester's Mac. |
| VT2 | H.264 from MP4: format description from `avcC`, session, submit, copy to NV12, the id queue, drain and reset. A second constructor without the hardware key. | medium, the core of it | Claude | CI: the test below. |
| VT3 | A tiny H.264 fixture (a second or two, made with the owner's ffmpeg, a few hundred kB) and the sibling test: the pictures at three times against stored goldens within rounding. On the runner it runs through VideoToolbox's software decoder, which proves every line of ours except the hardware flag. | small | cheap lane for the fixture and goldens, Claude for the test | CI, on every run. |
| VT4 | HEVC: the `hvcC` atom, the same path. A fixture and its goldens. | small | cheap lane | CI if the runner decodes HEVC [unknown], else a tester. |
| VT5 | AV1 (the `av1C` atom, from M3 on) and VP9 (`vpcC`, built for WebM). | small each | cheap lane | A tester with an M3 or M4. |
| VT6 | Zero-copy, section 4.5. | large | Claude | Only with a Mac in the loop. |
| VT7 | The row in VIDEO.md's codec table when that table exists (V8 there), and `h264_videotoolbox`, `hevc_videotoolbox`, `prores_videotoolbox` as preset rows of the ffmpeg adapter. | small | cheap lane | Belongs to #1228's order, not to Christmas. |

VT1 to VT3 are the Christmas part. VT4 if the days allow. VT5 to VT7 are January.

## 5. Delivery without an Apple developer account

### 5.1 What Apple requires, and what it does not

| Rule | What it means for us | Mark |
|---|---|---|
| Apple silicon runs no native code without a signature. | An **ad-hoc** signature is enough. It names no person and needs no account. Apple's linker signs every binary ad-hoc by itself when it builds on a Mac. | [memory] |
| A bundle needs its seal. | After the packaging step puts the binaries, the Info.plist and the icon into the `.app`, one command seals it: `codesign --force --deep -s - "SCUTOONS Deck.app"`. It runs on the CI runner. The release profile strips the binaries, which is one more reason to sign once more at the end. | [memory] |
| Gatekeeper checks a file only when it carries the quarantine mark. | The mark (`com.apple.quarantine`) is put on by the program that fetched the file: browsers, Mail, Messages, most chat apps, and AirDrop [memory, the last one fairly sure]. `curl`, `scp`, `rsync`, `git clone` and a USB stick copied in Terminal do not put it on. An ad-hoc app without the mark starts like any other. | [memory] |
| Notarization | Only possible with a paid account. Not needed when the mark is absent. | [memory] |
| Entitlements | VideoToolbox, Metal, CoreAudio output, CoreMIDI, USB serial and network sockets need **none**, and no paid identity. Entitlements matter with the hardened runtime, which is only required for notarization. Without it nothing is asked. | [memory] |
| Privacy prompts (TCC) | The deck uses no camera, no microphone, no screen recording, no location. The only prompt to expect is Local Network on macOS 15 and later, and maybe a folder prompt if a tester opens a file from Documents, Desktop or Downloads. Keep our own files in `~/Library/Application Support/SCUTOONS` and the cache, which need none. | [code] + [memory] |
| Prompts after an update | macOS remembers a grant by the app's signing identity. An ad-hoc app has no stable identity, so every new build is a stranger: **the Local Network prompt comes again after each update.** One click each time. With a paid identity it would be remembered. | [web: Apple's developer forums] |

### 5.2 If a tester downloads with a browser anyway

Then the file is marked and Gatekeeper speaks. What it says depends on the system:

| macOS | What happens with a marked ad-hoc app | The way through | Mark |
|---|---|---|---|
| 13 Ventura, 14 Sonoma | "cannot be opened because the developer cannot be verified", sometimes "is damaged and can't be opened" on Apple silicon. | Right click (Control click) the app, Open, then Open in the dialog. Once. | [memory] |
| 15 Sequoia | The same messages. **The right click way is gone.** | System Settings, Privacy & Security, scroll to Security, "Open Anyway", confirm with the password. The button stays for about an hour after the blocked start. | [web: Apple's news post and user guide] |
| 15.1 | Reports that some unsigned apps could not be opened at all through the settings. Whether it concerned ad-hoc apps in general is unclear. | The Terminal line below. | [web: osnews, unconfirmed] |
| 26 Tahoe | The same flow as 15 as far as Apple's user guide says. No Apple statement found that names 26 specifically. | The same. | [web, likely, unverified] |
| every version | | `xattr -dr com.apple.quarantine "/Applications/SCUTOONS Deck.app"` takes the mark off. After it the app starts as if it had come by `curl`. | [memory] |

So the Terminal way is the one way that is the same on every system. That is why the tester steps use it from the start.

### 5.3 The other ways, and why not

- **The free Apple ID certificate ("Apple Development", personal team).** It needs Xcode on a Mac to make, it is meant for running on the developer's own machines, other Macs' Gatekeeper does not accept it, and the seven-day profiles belong to iOS. It solves nothing here and needs the Mac we do not have. [memory]
- **TestFlight.** For App Store apps, needs the paid account and App Review rules. No.
- **Homebrew.** A private tap could install the app without the mark. It adds a tool the testers must install and learn. The three lines do the same.
- **Building from source on the tester's Mac.** A real alternative for the technical ones, and the repository is public, so `git clone` needs no access. Needs: Xcode's command line tools (`xcode-select --install`, a few GB), rustup, then `cargo build --release -p deck-native -p deck-editor` in `deck/`. A locally built binary carries no mark and is signed by the linker: no Gatekeeper step at all. Time: the fat-LTO release build took about 7 minutes on the runner in November for a much smaller workspace [CI]. Today 15 to 30 minutes on an M-chip is a guess [unknown]. Its second use is worth more than the first: **such a tester can run `cargo test` for us**, section 6.

### 5.4 Where the file lives

The publishing rule (workspace CLAUDE.md) allows the owner's own systems only. Two places fit:

- **The owner's server**, a folder with a long random name or behind a password, holding `scutoons-deck-mac.zip`, `scutoons-deck-mac-previous.zip` and `latest.json`. CI or the owner's machine uploads. Recommended.
- A GitHub release. The repository is public, so a release there is public to the world. That contradicts "only to trusted collaborators". A workflow artifact needs a GitHub login with access and expires after 90 days: good for us, not for testers.

### 5.5 The steps for a tester, to paste into a message

```
SCUTOONS Deck for Mac (beta). Apple silicon (M1 or newer), macOS 13 or newer.

Install or update: open Terminal, paste these three lines, press Return.

  curl -fL "<LINK>/scutoons-deck-mac.zip" -o /tmp/scutoons-deck.zip
  rm -rf "/Applications/SCUTOONS Deck.app" && ditto -x -k /tmp/scutoons-deck.zip /Applications
  open "/Applications/SCUTOONS Deck.app"

Use Terminal, not the browser: a browser download makes macOS block the app.
If macOS still says the app is damaged or from an unknown developer, paste:

  xattr -dr com.apple.quarantine "/Applications/SCUTOONS Deck.app"

macOS may ask once to allow devices on your local network: allow it. It asks again after each update.
The build number stands top right in the deck. Tell it with every report.
Something broke? Send the newest files from here, with two lines on what you did:

  open ~/Library/Logs/SCUTOONS ~/Library/Logs/DiagnosticReports
```

`<LINK>` is the owner's. The folder `~/Library/Logs/SCUTOONS` exists once unit M5 is built.

### 5.6 What the paid account changes, later

99 USD a year. An individual enrolment is usually through in a day or two, an organisation needs a D-U-N-S number and takes longer [memory]. With it: a Developer ID certificate, notarization in the CI job (`notarytool`, `stapler`), a download from any browser that opens with one confirmation, privacy grants that survive updates, and Sparkle-style automatic updates in the usual form. The notarized build needs the hardened runtime, and with it one entitlement the deck will need: `allow-jit` for wasmtime (the editor's modules) [memory]. The certificate shows the account holder's name to users. It is a decision for the public release, the Blender way included: Blender's Mac builds are Developer ID signed and notarized. Nothing built for the beta is thrown away: the bundle, the CI job and the update file stay, signing gets one more step.

## 6. Testing without a Mac

| Test bed | What it proves | Limits |
|---|---|---|
| GitHub's `macos-latest` runner | It compiles and links. Every unit test passes on Apple silicon. With unit M2: the release binary starts, runs `--frames`, and its last frame is kept as a PNG we can look at. With VT3: our VideoToolbox code decodes H.264 correctly. | A virtual machine. Whether it offers wgpu a GPU adapter [unknown: the November run passed, which tests needed a GPU was not checked], whether its VideoToolbox decodes in hardware [memory: unlikely in a VM]. No sound device to hear, no display to see. |
| `cargo check` for the Mac target on Windows | Types and names of the adapter, in seconds instead of a CI round. | Only crates without C parts. Not tried. |
| One technical tester, building from source | Everything real: `cargo test -p deck-media-hw`, the deck on Metal, a clip in hardware, the frame time, sound. One hour, three commands, a log sent back. | Their time. Ask early. |
| All four testers, the packaged app | The install steps on their macOS versions, their chips, their displays and devices. | Feedback by message, with a day's delay. |

A rented cloud Mac (hourly M-series machines exist [memory]) would be a Mac in the loop for an agent. It is an outside service and a cost: question 6.

## 7. The beta, 2026-12-26 to 2027-02-02

### 7.1 How a fix reaches the testers

1. A fix merges. The Mac workflow runs (on a tag or by hand): build, tests, the frame check, the bundle, the ad-hoc seal, the zip.
2. The zip goes to the owner's server: the old `scutoons-deck-mac.zip` becomes `-previous.zip`, the new one takes its name, `latest.json` gets the build label, the date and three lines of "what changed".
3. The owner posts in the testers' channel: "build r…, what changed, paste the three lines". The same three lines as the install. One minute for a tester.
4. **Back to the last build** is the same three lines with `-previous` in the name. It is in the note from the first day.

From a merged fix to the testers: the CI time (15 to 30 minutes expected) plus one message. No tool to learn, nothing to install besides the app.

Later, in January, if the owner wants it: the deck reads `latest.json` at start and shows one line, "a newer build is there: r…", in the HUD and on the editor's dashboard. It does not download by itself: a file the app fetches itself and then starts is a pattern to treat with care without a real signature. The existing `deck-update` format (a manifest, Ed25519 over it) is the right base when self-updating comes, with or without Apple's account.

### 7.2 How testers report, and what we need from them

- **One channel**, the owner's choice (question 5). The shepherd or the owner turns a report into an issue with the label `beta-mac`. Testers do not need GitHub.
- **Four lines per report:** the build label, the Mac (chip, macOS version, "About This Mac"), what they did, what happened. The first two could be one line the deck writes at the top of its log, so "send the log" covers them.
- **The build label** is drawn top right in the deck and on the editor's dashboard [code]. CI must give it: the checkout needs the full history (`fetch-depth: 0`) or `DECK_BUILD_VERSION` set, else the label is wrong. Unit M3.
- **A crash log:** two files. macOS writes its own report for every crash to `~/Library/Logs/DiagnosticReports/deck-<date>.ips` [memory]. Ours (unit M5): `~/Library/Logs/SCUTOONS/deck.log` and `deck-editor.log`, the last few starts kept, with a panic hook that writes the panic's message and place before the process ends (`panic = "abort"` still runs the hook [memory]). The release build strips symbols, so Apple's report shows addresses only: the CI job keeps the unstripped binary of every build as a workflow artifact, and we resolve addresses here.

### 7.3 What may change during the beta, and what may not

The testers will have shows open and sessions planned. The rule: a new build never makes a working show worse without a way back.

| Safe to ship any day | Ship with a note and the previous build at hand | Not during the beta without the owner's word |
|---|---|---|
| The VideoToolbox adapter's later codecs (HEVC, VP9, AV1): `Auto` falls back to the next decoder on a failure, and the setting "hardware decoding" turns the adapter off. | Audio: thread priority, device choice, buffer sizes. A regression is silence in a session. | The relay protocol and anything that makes a Mac deck and a Windows deck or the server disagree. |
| Packaging, the tester note, the log file, the update notice. | Fullscreen and window behaviour. | The scene and show formats, the cache's layout, the settings file's keys. |
| Crash fixes with a test. | Zero-copy video (VT6). Behind a setting, off by default, until two testers have run it. | The wgpu, winit or cpal version. A bump is its own step (native/Cargo.toml:3) and waits for February. |
| The editor's Mac title bar. | | |

Two habits make it hold: every build goes through the CI frame check and keeps its screenshot, and the owner names days on which nothing ships (a tester's session, the days before the workshop).

## 8. The plan to Christmas

Lanes: **cheap** is the mailbox lane with a small model for work with a clear recipe, **Claude** for work that needs judgement or cannot be compiled here. Every unit is its own issue under #1230.

| # | Unit | Lane | Depends on | Risk | Only a Mac can verify |
|---|---|---|---|---|---|
| M0 | Run `deck.yml` on today's main, by hand. Read the Mac job's log, list what breaks. No code. | owner or shepherd, one click | | none | |
| M1 | Fix what M0 found until the Mac job is green. | Claude (each fix is a CI round, so think first) | M0 | unknown size: four crates never compiled there | |
| M2 | A Mac workflow of its own (`deck-mac.yml`): on a tag or by hand, build `deck` and `deck-editor` in release, run the tests, run `deck --frames 120 --screenshot` and keep the PNG, keep the unstripped binaries. Triggers that do not burn the other platforms' jobs. | cheap, with a recipe | M1 | the runner may have no GPU adapter: then the frame step reports that and does not fail the job | the picture itself, if the runner cannot draw |
| M3 | The bundle: `SCUTOONS Deck.app` with both binaries side by side in `Contents/MacOS` (the hand-off's rule), Info.plist (name, identifier `com.scutoons.deck`, version from the build label, minimum macOS, high resolution, a Local Network sentence), the icon as `.icns`, `codesign --force --deep -s -`, `ditto -c -k` to a zip, the artifact. The build label set right. | cheap, with a recipe | M2 | low | double click opens it, the icon, the Dock name |
| M4 | Places for files on a Mac: without `/var/lib/deck`, `deck.toml` and deck-link's directory default to a per-user folder (`~/Library/Application Support/SCUTOONS` on a Mac; the same rule gives Windows its `%APPDATA%` place if it has none yet). One function, used by the three call sites, with tests. | Claude | M1 | medium: it touches where settings live, on every platform. Read how Windows does it today first. | the audio choice survives a restart |
| M5 | The log file and the panic hook, section 7.2. For both apps, on every desktop platform. | cheap | M1 | low | the files appear and hold a start |
| M6 | The first-run path: read from code what a tester does from the double click to a playing show (sign-in, pairing or none, which show), fix what assumes a Deck OS image, write it into the tester note. | Claude | M1, M4 | medium: unread ground | the path works for a person who is not the owner |
| VT1 | VideoToolbox skeleton and capability line, section 4.6. | Claude | M1, question 4 | low | the list of codecs on a real chip |
| VT2 | H.264 decode. | Claude | VT1 | **the highest: FFI written blind.** Softened by the Windows-side check, VT3 on CI and a source-building tester. | hardware decode, smooth playback |
| VT3 | The fixture, the goldens, the CI test. | cheap + Claude | VT2 | low | |
| VT4 | HEVC. | cheap | VT3 | low | on a tester's Mac if the runner cannot |
| M7 | The upload: the zip, `-previous`, `latest.json` to the owner's server. The tester note with the real link. | owner's hands for the server side, cheap for the script | M3, question 2 | low | the three lines on four Macs |
| M8 | The dress rehearsal: one tester installs by the note, opens a show, plays an H.264 video, sends the log. Fix what it shows. | owner + Claude | all above | this is where the surprises are | everything |

Order: M0 today. M1 at once after it. Then two tracks side by side, as the two-session rule allows: the packaging track (M2, M3, M5, M7, cheap lane) and the code track (VT1, VT2, VT3, then M4, M6, Claude). M8 closes both.

## 9. Day by day, and the cut line

Today is Wednesday 2026-12-09. Each day names what should be true by its evening.

| Day | Packaging track | Code track | Owner |
|---|---|---|---|
| Wed 9 | | M0: the workflow run started, the breaks listed | reads this paper, answers the questions |
| Thu 10 | | M1: the Mac job green on main | asks the testers: chip, macOS version, who is technical |
| Fri 11 | M2: the Mac workflow, the frame check | VT1: the skeleton merged | |
| Sat 12, Sun 13 | M3: the bundle as an artifact | VT2: H.264 written, checked from Windows | |
| Mon 14 | M5: the log file | VT2 and VT3 green on the runner | sends the artifact to the technical tester (first contact with a real Mac) |
| Tue 15 | | fixes from the first real start. M4: the places for files | |
| Wed 16 | M7: the upload and the note | M6: the first-run path | sets up the server folder |
| Thu 17 | **beta candidate 1 to all four testers** | | posts the note |
| Fri 18 to Sun 20 | fixes from four Macs | VT4: HEVC, if nothing burns | collects the reports |
| Mon 21 | **beta candidate 2** | | |
| Tue 22 | fixes | fixes | M8: the dress rehearsal with one tester |
| Wed 23 | **the Christmas build**, frozen | | posts it |
| Thu 24, Fri 25 | nothing ships | nothing ships | |
| Sat 26 | the beta begins | | |

The plan has the first real Mac contact on day 6 and a full week of slack before the freeze. That week is not comfort: it is where the unknowns of section 3 land.

**The cut line, with the beta in mind.** The beta is six weeks of updates, so day one needs only what makes a tester able to start and to report. In the order things are dropped if days run out:

| Drop first | Then | Then | Never drop |
|---|---|---|---|
| VT4 (HEVC): January | M6's polish: the note explains the rough path instead | M4: the note tells the testers that the audio choice is asked at each start. Or the launcher sets the folder. | M1, M3, M5, M7: an app that starts, a log, a way to update |
| the Mac workflow's frame check | the `-previous` file | VT3 on CI: a tester's log line stands in | VT1 and VT2: the owner's word is "definitely" |

If VT2 itself is not proven on a real Mac by Monday 21: the Christmas build ships with it anyway, since `Auto` falls back to AV1 and HAP in software when the adapter fails, and the first January update finishes it. That is the honest worst case: the testers start the beta with an app that runs and video that plays only where an AV1 or HAP derivative exists. The owner should know it is possible.

**Arrives as updates in January:** HEVC, VP9 and AV1 through VideoToolbox (VT4, VT5), zero-copy (VT6), the update notice in the deck, audio thread priority on the Mac, the editor's Mac title bar, Ableton Link in the Mac build, DMX and multichannel audio checked with a tester's devices, the creator's Electron app for the Mac if anyone asks for it, an Intel build if a tester turns out to need one.

## 10. Questions only the owner can answer

1. **Which of the four is technical enough to build from source and run three commands, and can give an hour between 14 and 16 December?** Recommended: ask all four today for chip, macOS version and this. It is the single measure that lowers the risk most. (A side note: the epic names "Tilmann" as a tester. If that is the owner himself, is there a Mac in reach after all?)
2. **Where does the download live?** Recommended: a folder on your own server with a long random name, uploaded by a script from your machine or from CI. Not a GitHub release: the repository is public, so the release would be too.
3. **Is the Mac app the deck alone, or the deck with the native editor?** Recommended: both in one bundle, as the hand-off expects them side by side, and the web creator in the browser as on every platform. The creator's Electron app for the Mac: not for Christmas.
4. **May the deck take three new crates for the Mac: `objc2-video-toolbox`, `objc2-core-media`, `objc2-core-video`?** Recommended: yes. They are Apple's interfaces generated from Apple's headers, by the same project whose crates wgpu already brings, and they exist in the Mac build only.
5. **Which channel do the testers report in?** Recommended: one group chat or one mail address you already share with them, and the shepherd files the issues (label `beta-mac`). No GitHub accounts asked of the testers.
6. **A Mac for the agents?** Recommended: not for Christmas. If the first real start on 14 December shows more than the testers can carry by message, rent an M-series cloud Mac by the hour for a few days. It is an outside service, so it needs your word.
7. **May the deck workflow's Mac job run on every push to main again, since the repository is public and the minutes are free?** Recommended: yes, the Mac job only, until 2 February. Each run is the one automatic check the Mac has.
8. **The paid Apple account: when?** Recommended: not now. Decide it with the public release. Nothing built for the beta is lost by waiting.
9. **If VideoToolbox is not proven on a real Mac by 21 December, does the Christmas build ship with software video and VideoToolbox as the first January update?** Recommended: yes. An app that starts on the 26th is worth more than a decoder nobody could test.

## 11. What this paper did not look at

- How the Windows deck finds its `deck.toml` and its pairing today outside the owner's machine (M4 and M6 read it first).
- Whether the `--frames` check run needs a display on the runner.
- The audio path with an interface that has many channels on a Mac, and sample rate changes.
- The deck's behaviour with two displays on a Mac, and the notch.
- Whether any of the four testers has an Intel Mac. This paper assumes Apple silicon, as the epic does.

## 12. Sources

Read today (2026-12-09):

- The epic and its text: mandymozart/scutoons#1230. VIDEO.md (#1228), sections 3.4 and 6.
- GitHub Actions: `gh run list --workflow deck.yml` (the last runs, 2026-11-01), `gh run view 41316052979` and `41325091840` (the jobs), `gh repo view` (PUBLIC).
- Code: `.github/workflows/deck.yml`, `scripts/deck-ci.mjs`, `scripts/deck-deps.json`, `deck/Cargo.toml`, `deck/Cargo.lock`, `deck/native/Cargo.toml`, `deck/native/src/gpu.rs`, `cache.rs`, `handoff.rs`, `audio/deck_toml.rs`, `audio/backend.rs`, `audio/priority.rs`, `live/config.rs`, `deck/editor/Cargo.toml`, `deck/editor/src/frame.rs`, `home.rs`, `sign_in.rs`, `deck/media/src/backend.rs`, `lib.rs`, `player.rs`, `deck/media/hw/src/lib.rs`, `mf.rs`, `vaapi.rs`, `deck/link/src/pairing.rs`, `deck/update/src/lib.rs`, `deck/space/src/space/prepass.rs`, `creator-app/package.json`, `electron-builder.config.ts`, `viewer/package.json`.
- Web:
  - Apple, "Updates to runtime protection in macOS Sequoia" (the Control click override removed): https://developer.apple.com/news/?id=saqachfa
  - Apple, Mac User Guide, "Open a Mac app from an unknown developer" (Open Anyway, about an hour): https://support.apple.com/guide/mac-help/open-a-mac-app-from-an-unidentified-developer-mh40616/mac
  - The 15.1 report: https://www.osnews.com/story/141055/bug-or-intentional-macos-15-1-completely-removes-ability-to-launch-unsigned-applications/
  - Gatekeeper in Sequoia and Tahoe, Eclectic Light: https://eclecticlight.co/2026/08/06/can-you-disable-gatekeeper-and-xprotect/
  - Ad-hoc signatures and privacy grants lost on update, Apple developer forums: https://developer.apple.com/forums/thread/795739 and https://developer.apple.com/forums/thread/730043
  - `objc2-video-toolbox` (the `VTDecompressionSession` feature): https://docs.rs/objc2-video-toolbox
  - Apple, VTDecompressionSession: https://developer.apple.com/documentation/videotoolbox/vtdecompressionsession
  - From VIDEO.md: AV1 hardware decode from M3: https://bitmovin.com/blog/apple-av1-support/

Everything marked [memory] is from before June 2026 and unchecked today: the VideoToolbox call sequence, the quarantine mark's sources, the entitlement and privacy rules, the free certificate's limits, the account's price and enrolment time. The first real Mac start checks most of it in an hour.
