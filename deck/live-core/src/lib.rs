//! `live-core` – the universal core for the browser deck (#184, DECISIONS 2026-10-30; P6 #320: deck-engine, the native
//! deck's engine): one wasm module a Web Worker hosts (shared/live-core). The boundary carries no JSON on the hot path:
//!
//! - **In:** the worker writes wire records (wire.rs) straight into the **inbox** – a region of wasm memory it holds a
//!   `Uint8Array` view on – and calls `lc_apply(len)`. No argument copying, no glue.
//! - **Out:** `lc_render` / `lc_analyse` return pointers; the worker reads the audio (interleaved device channels) and
//!   the analysis frame as `Float32Array` views and copies them once into its SharedArrayBuffer rings.
//! - **Edges:** the scene goes in as TOML text (`lc_load`, once), the load table comes out as JSON in the **outbox**
//!   (once); errors too (a negative length).
//!
//! Exports (all `lc_*`, no imports): `lc_init(rate, channels)`, `lc_inbox(len) -> ptr`, `lc_outbox() -> ptr`,
//! `lc_load(len) -> ±len`, `lc_crossfade(len, ms) -> ±len` (#467: a show's other piece – the scene loaded while the one
//! before keeps sounding under it for `ms`), `lc_recast(len, ms) -> ±len` (#516: the same for a playing scene whose cast
//! changed, its running values carried), `lc_apply(len) -> count | -len`, `lc_context(len, energy, touch, strain) -> 0 | -len` (#409:
//! the deck's live context for the module nodes), `lc_render(frames) -> ptr`, `lc_analyse(dt, lead) -> ptr`,
//! `lc_signals() -> len`, `lc_signals_at() -> ptr`; the tempo clock (#321, clock.rs): `lc_clock_frame(now_ms) -> ptr`
//! (the state block, `clock::STATE` f64), `lc_clock_stamp`, `lc_clock_pong`, `lc_clock_tempo`, `lc_clock_midi`,
//! `lc_clock_joined`, `lc_clock_mode` (#370), `lc_clock_key`, `lc_clock_line(now_ms) -> len` (the line, in the outbox),
//! `lc_clock_report(now_ms) -> len` (#387: the report's clock line with the last minute's error, in the outbox), the
//! MIDI clock out `lc_clock_out_on(on)`, `lc_clock_out() -> count`, `lc_clock_out_at() -> ptr`; the adaptive lead (#365,
//! deck-core `lead`) `lc_lead_class(class) -> frames`, `lc_lead(now_ms, dropouts) -> frames`; the audio side of the
//! monitor (#364, deck-core `monitor::AudioWindow`) `lc_note_block(us)`, `lc_note_analysis(us)`, `lc_note_gap(ms)`,
//! `lc_note_warm(ms)`, `lc_monitor_take() -> ptr` (`lc_monitor_words()` f64 for the page's monitor); the browser motion
//! adapter's deck-core sensor rules (#1214) `lc_motion_orientation(...) -> ptr` (four f32), `lc_motion_fold(...) -> ptr`
//! (tilt.x, tilt.y, turn, accel as four f32), `lc_motion_shake(accel, at_ms) -> bool`, `lc_motion_shake_reset()`, `lc_place_fold(lat, lon, accuracy,
//! precise) -> ptr` (place lat, lon, accuracy as three f64, coarse unless `precise`); the camera adapter's (#1215)
//! `lc_camera_fold(yaw, pitch, roll, energy, cx, cy, luma) -> ptr` (the 52 blendshape coefficients are the inbox's first
//! 208 bytes, the answer is 59 f32: the 55 `camera:face` channels then the four `frame:` ones) and `lc_camera_blink(at_ms)
//! -> bool` (the same inbox bytes through deck-core's rate-capped blink detector). The control
//! half steps inside the render (every 128-frame quantum) – there is no step export. A grown memory detaches the views – the
//! host re-makes them (shared/live-core).
pub mod clock;
pub mod core;
pub mod layout;
pub mod signals;
pub mod wire;

use std::cell::RefCell;

pub use crate::clock::Clock;
pub use crate::core::{Core, DmxInputReport};
use deck_core::lead::{AdaptiveLead, DeviceClass};
use deck_core::monitor::AudioWindow;
use deck_core::sensors::{fold_camera, fold_motion_parts, fold_place, orientation_quat, BlinkDetector, CameraSample, MotionSample, PlacePrecision, PlaceSample, ShakeDetector, MOTION_VALUE_ORDER};
use deck_core::tempo::Anchor;
use deck_engine::control::Context;

/// The inbox's first size; `lc_inbox(len)` grows it for a bigger scene.
pub const INBOX: usize = 64 * 1024;

/// The state behind the exports: the inbox / outbox and the loaded core.
pub struct Host {
    rate: f32,
    /// the device channels the page's audio destination has (the engine renders them all)
    channels: usize,
    inbox: Vec<u8>,
    outbox: Vec<u8>,
    core: Option<Core>,
    /// the tempo clock: it outlives a scene (the show goes on)
    pub clock: Clock,
    /// #365: the adaptive lead (the page's device class), #364: the audio side's window and its words for the page;
    /// the last render's frames (a block's budget)
    pub lead: AdaptiveLead,
    pub audio: AudioWindow,
    words: Vec<f64>,
    rendered: usize,
    /// #409: the deck's live context last given (it outlives a scene, like the clock)
    context: Option<Context>,
    /// #467: the scene before a crossfade, sounding under the new one until its frames are through
    fading: Option<Fading>,
    /// the crossfade's mix (the device channels, interleaved)
    mix: Vec<f32>,
    /// #1214: the motion sensor fold's last answers (the host writes them before the page reads them)
    motion_values: [f32; 4],
    motion_orientation: [f32; 4],
    motion_shake: ShakeDetector,
    /// #1214: the position fold's last answer (`place:lat`, `place:lon`, `place:accuracy`)
    place_values: [f64; 3],
    /// #1215: the camera fold's last answer – the 55 `camera:face` values in wire order, then the four `frame:` ones
    camera_values: [f32; 59],
    camera_blink: BlinkDetector,
}

/// #467: the scene a crossfade leaves – it keeps rendering while it fades out, the new one fades in over the same frames.
struct Fading {
    core: Core,
    frames: usize,
    done: usize,
}

/// The crossfade's gains at `t` (0..1 of its length): (the new scene's, the old one's) – equal power, so the sum holds
/// its loudness through the middle (a linear one dips 3 dB). Square roots, not sin / cos: IEEE rounds them exactly, so
/// native ≡ wasm (headless/tests/wasm.rs) – a target's own sin may differ in the last bit.
pub fn crossfade_gains(t: f32) -> (f32, f32) {
    let t = t.clamp(0.0, 1.0);
    (t.sqrt(), (1.0 - t).sqrt())
}

/// #1215: the 52 blendshape coefficients the page wrote into the inbox's first 208 bytes, little-endian f32 in deck-core's
/// `CAMERA_FACE_ORDER` (the browser wrapper is the writer; a short inbox reads zero, which never happens – it is 64 KiB).
fn camera_shapes(inbox: &[u8]) -> [f32; 52] {
    std::array::from_fn(|i| {
        let at = i * 4;
        if at + 4 > inbox.len() {
            return 0.0;
        }
        f32::from_le_bytes([inbox[at], inbox[at + 1], inbox[at + 2], inbox[at + 3]])
    })
}

impl Host {
    pub fn new(rate: f32, channels: usize) -> Host {
        let lead = AdaptiveLead::of(DeviceClass::Desktop);
        let audio = AudioWindow::with_lead(lead.current(), rate);
        Host { rate, channels, inbox: vec![0; INBOX], outbox: Vec::new(), core: None, clock: Clock::new(rate), lead, audio, words: vec![0.0; AudioWindow::WORDS], rendered: 0, context: None, fading: None, mix: Vec::new(), motion_values: [0.0; 4], motion_orientation: [0.0; 4], motion_shake: ShakeDetector::new(), place_values: [0.0; 3], camera_values: [0.0; 59], camera_blink: BlinkDetector::new() }
    }

    /// The inbox, at least `len` bytes.
    pub fn inbox(&mut self, len: usize) -> &mut [u8] {
        if self.inbox.len() < len {
            self.inbox.resize(len.next_power_of_two(), 0);
        }
        &mut self.inbox
    }

    pub fn outbox(&self) -> &[u8] {
        &self.outbox
    }

    fn answer(&mut self, r: Result<String, String>) -> i32 {
        let (ok, text) = match r {
            Ok(t) => (true, t),
            Err(e) => (false, e),
        };
        self.outbox = text.into_bytes();
        let n = self.outbox.len() as i32;
        if ok {
            n
        } else {
            -n
        }
    }

    /// The scene in the inbox's first `len` bytes (UTF-8 TOML) → the load table in the outbox (> 0) or an error (< 0).
    pub fn load(&mut self, len: usize) -> i32 {
        let r = std::str::from_utf8(&self.inbox[..len.min(self.inbox.len())])
            .map_err(|e| format!("the scene is not UTF-8: {e}"))
            .and_then(|text| Core::load(text, self.rate, self.channels));
        let r = r.map(|mut core| {
            let table = core.table_json();
            self.clock.loaded(core.tempo(), core.tempo_node());
            if let Some(c) = self.context {
                core.context(c);
            }
            self.core = Some(core);
            self.fading = None;
            table
        });
        self.answer(r)
    }

    /// #467: like `load`, but the scene before keeps sounding under the new one for `ms` (equal power,
    /// `crossfade_gains`), counted in rendered frames – the same on every target. A scene that does not load leaves the
    /// old one playing (the error in the outbox); no scene before, or 0 ms, is a plain load.
    pub fn crossfade(&mut self, len: usize, ms: u32) -> i32 {
        self.change(len, ms, false)
    }

    /// #516: a playing scene whose cast changed (deck-space scene_play.rs: a member joined or left) – `crossfade`, and the
    /// running values of the scene before carried onto the nodes both have (`Core::carry`): the rest plays on as it was set
    pub fn recast(&mut self, len: usize, ms: u32) -> i32 {
        self.change(len, ms, true)
    }

    fn change(&mut self, len: usize, ms: u32, carry: bool) -> i32 {
        let old = self.core.take();
        let n = self.load(len);
        if n < 0 {
            self.core = old;
            return n;
        }
        if let (true, Some(new), Some(old)) = (carry, self.core.as_mut(), old.as_ref()) {
            new.carry(old);
        }
        let frames = (ms as f32 * self.rate / 1000.0).round() as usize;
        self.fading = old.filter(|_| frames > 0).map(|core| Fading { core, frames, done: 0 });
        n
    }

    /// #467: how far a crossfade is (0..1); None when none runs
    pub fn crossfading(&self) -> Option<f32> {
        self.fading.as_ref().map(|f| f.done as f32 / f.frames as f32)
    }

    /// The warm-up (#356, `Core::warm`): the scene in the inbox's first `len` bytes rendered by a throwaway twin for
    /// `quanta` quanta; the loaded core is not touched. 0, or an error in the outbox (< 0).
    pub fn warm(&mut self, len: usize, quanta: usize) -> i32 {
        let r = std::str::from_utf8(&self.inbox[..len.min(self.inbox.len())])
            .map_err(|e| format!("the scene is not UTF-8: {e}"))
            .and_then(|text| Core::warm(text, self.rate, self.channels, quanta));
        match r {
            Ok(()) => 0,
            Err(e) => self.answer(Err(e)),
        }
    }

    /// The records in the inbox's first `len` bytes → how many were applied, or an error in the outbox (< 0).
    pub fn apply(&mut self, len: usize) -> i32 {
        let Some(core) = self.core.as_mut() else {
            return self.answer(Err("no scene loaded".into()));
        };
        match core.apply(&self.inbox[..len.min(self.inbox.len())]) {
            Ok(n) => n as i32,
            Err(e) => self.answer(Err(e)),
        }
    }

    /// #409: the deck's live context for the module nodes – the inbox's first `len` bytes are `mood\npersona` (UTF-8),
    /// the senses 0 … 1 – kept across scene loads (a scene loaded later gets it at once). 0, or an error (< 0).
    pub fn context(&mut self, len: usize, energy: f32, touch: f32, strain: f32) -> i32 {
        let text = match std::str::from_utf8(&self.inbox[..len.min(self.inbox.len())]) {
            Ok(t) => t,
            Err(e) => return self.answer(Err(format!("the context is not UTF-8: {e}"))),
        };
        let (mood, persona) = text.split_once('\n').unwrap_or((text, ""));
        let c = Context::new(mood, persona, energy, touch, strain);
        self.context = Some(c);
        if let Some(core) = self.core.as_mut() {
            core.context(c);
        }
        0
    }

    pub fn core(&mut self) -> Option<&mut Core> {
        self.core.as_mut()
    }

    /// `frames` frames of the loaded scene (counted by the clock); None before a scene is loaded
    pub fn render(&mut self, frames: usize) -> Option<&[f32]> {
        let core = self.core.as_mut()?;
        self.clock.rendered(frames);
        self.rendered = frames;
        let new = core.render(frames);
        let Some(f) = self.fading.as_mut() else { return Some(new) };
        // #467: the old scene under the new one, frame by frame on the crossfade's gains
        self.mix.clear();
        self.mix.extend_from_slice(new);
        let ch = self.channels.max(1);
        let old = f.core.render(frames);
        for (i, (m, o)) in self.mix.chunks_exact_mut(ch).zip(old.chunks_exact(ch)).enumerate() {
            let (gin, gout) = crossfade_gains((f.done + i) as f32 / f.frames as f32);
            for (m, o) in m.iter_mut().zip(o) {
                *m = *m * gin + *o * gout;
            }
        }
        f.done += frames;
        if f.done >= f.frames {
            self.fading = None;
        }
        Some(&self.mix)
    }

    /// the analysis frame of what is heard now, the clock's position at the heard moment in it
    pub fn analyse(&mut self, dt: f32, lead: usize) -> Option<&[f32]> {
        let now = self.clock.controller().now();
        let frame = self.core.as_mut()?.analyse(dt, lead, &now);
        self.audio.limiter(frame[wire::REDUCTION]);
        Some(frame)
    }

    /// #365: the lead for the page's device class (deck-core's table) – its first value (frames)
    pub fn lead_class(&mut self, class: DeviceClass) -> u32 {
        self.lead = AdaptiveLead::of(class);
        self.audio.lead = self.lead.current();
        self.audio.lead
    }

    /// #365: the worklet's dropouts so far at `now_ms` → the lead (frames)
    pub fn lead(&mut self, now_ms: f64, dropouts: u64) -> u32 {
        self.audio.lead = self.lead.update(now_ms / 1000.0, dropouts);
        self.audio.lead
    }

    /// #364: the last render took `us` (the worker's stopwatch) – against its frames' budget
    pub fn note_block(&mut self, us: f32) {
        self.audio.block(us, self.rendered as f32 * 1e6 / self.rate);
    }

    /// #364: the window so far as words (the page's monitor reads them); it starts again
    pub fn monitor_take(&mut self) -> &[f64] {
        self.audio.take().to_words(&mut self.words);
        &self.words
    }

    /// #1214: DeviceOrientation's angles through deck-core's conversion; the answer is stable until the next call.
    pub fn motion_orientation(&mut self, alpha: f32, beta: f32, gamma: f32, screen: f32) -> *const f32 {
        self.motion_orientation = orientation_quat(alpha, beta, gamma, screen);
        self.motion_orientation.as_ptr()
    }

    /// #1214: one raw motion sample's acceleration and z turn through deck-core's fold; the answer order is
    /// `tilt.x`, `tilt.y`, `turn`, `accel` (the generated TypeScript contract names the same order).
    pub fn motion_fold(&mut self, ax: f32, ay: f32, az: f32, rz: f32) -> *const f32 {
        let values = fold_motion_parts(ax, ay, az, rz);
        for (i, address) in MOTION_VALUE_ORDER.into_iter().enumerate() {
            self.motion_values[i] = values.get(address).expect("the motion fold answers every ordered source");
        }
        self.motion_values.as_ptr()
    }

    /// #1214: one folded `motion:accel` value into deck-core's rate-capped shake detector.
    pub fn motion_shake(&mut self, accel: f32, at_ms: f64) -> u32 {
        u32::from(self.motion_shake.push_accel(accel, at_ms))
    }

    pub fn motion_shake_reset(&mut self) {
        self.motion_shake.reset();
    }

    /// #1214: one position fix through deck-core's place fold, coarse unless `precise`; the answer order is
    /// `place:lat`, `place:lon`, `place:accuracy`, stable until the next call.
    pub fn place_fold(&mut self, lat: f64, lon: f64, accuracy: f32, precise: bool) -> *const f64 {
        let sample = PlaceSample { lat, lon, accuracy, heading: 0.0, speed: 0.0, at_ms: 0.0 };
        let precision = if precise { PlacePrecision::Precise } else { PlacePrecision::Coarse };
        let values = fold_place(&sample, precision);
        self.place_values = [values.lat, values.lon, values.accuracy as f64];
        self.place_values.as_ptr()
    }

    /// #1215: one camera sample through deck-core's fold – the 52 blendshape coefficients are the inbox's first 208 bytes
    /// (little-endian f32), the head angles are in radians, `frame` is `[energy, centroid x, centroid y, luma]`; the answer is
    /// 59 f32 (`CAMERA_FACE_ORDER` then `CAMERA_MOTION_ORDER`), stable until the next camera call.
    pub fn camera_fold(&mut self, yaw: f32, pitch: f32, roll: f32, frame: [f32; 4]) -> *const f32 {
        let sample = CameraSample { shapes: camera_shapes(&self.inbox), yaw, pitch, roll, energy: frame[0], centroid: [frame[1], frame[2]], luma: frame[3], at_ms: 0.0 };
        let values = fold_camera(&sample);
        let mut at = 0;
        for (_, value) in values.face_entries() {
            self.camera_values[at] = value;
            at += 1;
        }
        for (_, value) in values.frame_entries() {
            self.camera_values[at] = value;
            at += 1;
        }
        self.camera_values.as_ptr()
    }

    /// #1215: deck-core's blink detector over the inbox's 52 blendshape coefficients at the adapter's `at_ms` – one closed
    /// burst is one blink, a second inside the cap is none.
    pub fn camera_blink(&mut self, at_ms: f64) -> u32 {
        let sample = CameraSample { shapes: camera_shapes(&self.inbox), yaw: 0.0, pitch: 0.0, roll: 0.0, energy: 0.0, centroid: [0.0; 2], luma: 0.0, at_ms };
        u32::from(self.camera_blink.push(&sample))
    }

    /// #1214: one raw motion sample into the loaded deck's device input path; the answer is how many shake events it
    /// caused (0 or 1). A stopped engine has no bus and answers 0.
    pub fn motion_input(&mut self, sample: MotionSample) -> u32 {
        self.core.as_mut().map_or(0, |core| core.motion_input(&sample) as u32)
    }
}

thread_local! {
    static HOST: RefCell<Host> = RefCell::new(Host::new(48_000.0, 2));
}

fn with<R>(f: impl FnOnce(&mut Host) -> R) -> R {
    HOST.with(|h| f(&mut h.borrow_mut()))
}

/// A fresh host at the audio context's sample rate for a device of `channels` channels (drops a loaded scene).
#[no_mangle]
pub extern "C" fn lc_init(rate: f32, channels: usize) {
    with(|h| *h = Host::new(rate, channels));
}

/// The inbox's address, grown to at least `len` bytes (a grown wasm memory → the host re-makes its views).
#[no_mangle]
pub extern "C" fn lc_inbox(len: usize) -> *mut u8 {
    with(|h| h.inbox(len).as_mut_ptr())
}

/// The outbox's address (its length is what `lc_load` / `lc_apply` returned).
#[no_mangle]
pub extern "C" fn lc_outbox() -> *const u8 {
    with(|h| h.outbox().as_ptr())
}

#[no_mangle]
pub extern "C" fn lc_load(len: usize) -> i32 {
    with(|h| h.load(len))
}

/// #467: the scene in the inbox (`len` bytes of TOML) loaded while the one before fades out under it for `ms`. ±len.
#[no_mangle]
pub extern "C" fn lc_crossfade(len: usize, ms: u32) -> i32 {
    with(|h| h.crossfade(len, ms))
}

/// #516: the scene in the inbox (`len` bytes of TOML) – the playing scene with a member joined or left – loaded like
/// `lc_crossfade`, the running values of the one before carried onto the nodes both have. ±len.
#[no_mangle]
pub extern "C" fn lc_recast(len: usize, ms: u32) -> i32 {
    with(|h| h.recast(len, ms))
}

/// The warm-up (#356): the scene in the inbox (`len` bytes of TOML) played silently by a throwaway twin for `quanta`
/// quanta (0 = `core::WARM_QUANTA`) – the code a scene runs is compiled and optimised before it is heard. 0 or −len.
#[no_mangle]
pub extern "C" fn lc_warm(len: usize, quanta: usize) -> i32 {
    with(|h| h.warm(len, if quanta == 0 { core::WARM_QUANTA } else { quanta }))
}

/// Press one local event spore on the loaded scene. A positive count is actual delivery.
#[no_mangle]
pub extern "C" fn lc_fire_spore(len: usize) -> i32 {
    with(|h| {
        let result = h.inbox.get(..len).and_then(|bytes| std::str::from_utf8(bytes).ok())
            .ok_or("Invalid event outlet.").and_then(|slot| {
                h.core.as_mut().ok_or("The sound engine is stopped.")?.fire_spore(slot)
            });
        match result {
            Ok(count) => count as i32,
            Err(why) => h.answer(Err(why.into())),
        }
    })
}

#[no_mangle]
pub extern "C" fn lc_apply(len: usize) -> i32 {
    with(|h| h.apply(len))
}

/// #409: the deck's live context (space-web `DeckState`'s) for the engine's module nodes: `mood\npersona` in the inbox's
/// first `len` bytes, the being's energy, touch and strain (0 … 1). 0 or −len.
#[no_mangle]
pub extern "C" fn lc_context(len: usize, energy: f32, touch: f32, strain: f32) -> i32 {
    with(|h| h.context(len, energy, touch, strain))
}

/// `frames` frames rendered (× the device channels, interleaved); their address (null before a scene is loaded).
#[no_mangle]
pub extern "C" fn lc_render(frames: usize) -> *const f32 {
    with(|h| h.render(frames).map_or(std::ptr::null(), <[f32]>::as_ptr))
}

/// The analysis frame's address (`wire::FRAME` f32 + the values at `wire::VALUE_COUNT`; null before a scene is loaded).
#[no_mangle]
pub extern "C" fn lc_analyse(dt: f32, lead: usize) -> *const f32 {
    with(|h| h.analyse(dt, lead).map_or(std::ptr::null(), <[f32]>::as_ptr))
}

/// The device messages the scene's `[outputs]` sent since the last call (#282): their length in bytes; the records
/// (signals.rs) are at `lc_signals_at()` until the next call. 0 before a scene is loaded.
#[no_mangle]
pub extern "C" fn lc_signals() -> usize {
    with(|h| h.core().map_or(0, |c| c.take_signals().len()))
}

/// The address of the records `lc_signals()` just handed out.
#[no_mangle]
pub extern "C" fn lc_signals_at() -> *const u8 {
    with(|h| h.core().map_or(std::ptr::null(), |c| c.signals_ptr()))
}


/// #1214: DeviceOrientationEvent alpha/beta/gamma (degrees) and the screen angle through deck-core's quaternion
/// conversion; the four f32 (x/y/z/w) are at the returned address until the next sensor call.
#[no_mangle]
pub extern "C" fn lc_motion_orientation(alpha: f32, beta: f32, gamma: f32, screen: f32) -> *const f32 {
    with(|h| h.motion_orientation(alpha, beta, gamma, screen))
}

/// #1214: acceleration x/y/z and rotation around z (already in the core sample's units) through deck-core's fold;
/// the four f32 (`tilt.x`, `tilt.y`, `turn`, `accel`) are at the returned address until the next sensor call.
#[no_mangle]
pub extern "C" fn lc_motion_fold(ax: f32, ay: f32, az: f32, rz: f32) -> *const f32 {
    with(|h| h.motion_fold(ax, ay, az, rz))
}

/// #1214: one folded `motion:accel` value at the adapter's milliseconds into deck-core's rate-capped shake detector.
#[no_mangle]
pub extern "C" fn lc_motion_shake(accel: f32, at_ms: f64) -> u32 {
    with(|h| h.motion_shake(accel, at_ms))
}

/// #1214: a newly connected browser sensor starts the core detector again.
#[no_mangle]
pub extern "C" fn lc_motion_shake_reset() {
    with(|h| h.motion_shake_reset())
}

/// #1214: one geolocation fix (degrees, metres) through deck-core's place fold; `precise` 0 is the coarse default.
/// The three f64 (lat, lon, accuracy) are at the returned address until the next place call.
#[no_mangle]
pub extern "C" fn lc_place_fold(lat: f64, lon: f64, accuracy: f32, precise: u32) -> *const f64 {
    with(|h| h.place_fold(lat, lon, accuracy, precise != 0))
}

/// #1215: one camera sample through deck-core's fold. The 52 blendshape coefficients are the inbox's first 208 bytes
/// (little-endian f32, `CAMERA_FACE_ORDER`); yaw, pitch and roll are radians, the frame analysis carries energy, the moving
/// content's centroid x/y and the mean luma. The 59 f32 (the 55 `camera:face` channels, then the four `frame:` ones) are at
/// the returned address until the next camera call.
#[no_mangle]
pub extern "C" fn lc_camera_fold(yaw: f32, pitch: f32, roll: f32, energy: f32, cx: f32, cy: f32, luma: f32) -> *const f32 {
    with(|h| h.camera_fold(yaw, pitch, roll, [energy, cx, cy, luma]))
}

/// #1215: one camera sample's 52 blendshape coefficients (the inbox's first 208 bytes) at the adapter's `at_ms` into
/// deck-core's rate-capped blink detector. The answer is whether it is a blink now (0 or 1).
#[no_mangle]
pub extern "C" fn lc_camera_blink(at_ms: f64) -> u32 {
    with(|h| h.camera_blink(at_ms))
}

/// #1214: one raw motion sample (accel x/y/z, rotation x/y/z, orientation x/y/z/w, adapter ms) into the loaded deck's
/// device input path. The answer is how many rate-capped `motion.shake` events it caused (0 or 1).
#[no_mangle]
pub extern "C" fn lc_motion_input(ax: f32, ay: f32, az: f32, rx: f32, ry: f32, rz: f32, qx: f32, qy: f32, qz: f32, qw: f32, at_ms: f64) -> u32 {
    with(|h| h.motion_input(MotionSample::new([ax, ay, az], [rx, ry, rz], [qx, qy, qz, qw], at_ms)))
}

/// #365: the adaptive lead for the page's device class (0 phone, 1 desktop – deck-core `DeviceClass`) → its first value
/// (frames)
#[no_mangle]
pub extern "C" fn lc_lead_class(class: u32) -> u32 {
    with(|h| h.lead_class(DeviceClass::from_code(class)))
}

/// #365: the worklet's dropouts so far (a running total) at the page's `now_ms` → the lead (frames)
#[no_mangle]
pub extern "C" fn lc_lead(now_ms: f64, dropouts: f64) -> u32 {
    with(|h| h.lead(now_ms, dropouts as u64))
}

/// #364: the last `lc_render` took `us` (the worker's stopwatch)
#[no_mangle]
pub extern "C" fn lc_note_block(us: f32) {
    with(|h| h.note_block(us))
}

/// #364: an analysis frame (+ its signals) took `us` – between blocks
#[no_mangle]
pub extern "C" fn lc_note_analysis(us: f32) {
    with(|h| h.audio.analysis(us))
}

/// #364: the worker's pump paused `ms` since its last run
#[no_mangle]
pub extern "C" fn lc_note_gap(ms: f32) {
    with(|h| h.audio.gap(ms))
}

/// #356: the warm-up before the first sound took `ms`
#[no_mangle]
pub extern "C" fn lc_note_warm(ms: f32) {
    with(|h| h.audio.warm_ms = ms)
}

/// #364: the audio window since the last call as `lc_monitor_words()` f64 (deck-core `AudioWindow::to_words`) – the
/// address; the window starts again
#[no_mangle]
pub extern "C" fn lc_monitor_take() -> *const f64 {
    with(|h| h.monitor_take().as_ptr())
}

/// #364: how many words `lc_monitor_take` hands out (`AudioWindow::WORDS`)
#[no_mangle]
pub extern "C" fn lc_monitor_words() -> usize {
    AudioWindow::WORDS
}

/// One clock frame at the page's `now_ms` (`performance.timeOrigin + performance.now()`): the state block's address
/// (`clock::STATE` f64 – the heard moment's beat, the show clock, a ping due, an anchor to send).
#[no_mangle]
pub extern "C" fn lc_clock_frame(now_ms: f64) -> *const f64 {
    with(|h| h.clock.frame(now_ms).as_ptr())
}

/// The clock's line at the page's `now_ms` (deck-core `Controller::line`: the tempo line and the source's state, the
/// native HUD's texts, #370) → its length; the text is in the outbox.
#[no_mangle]
pub extern "C" fn lc_clock_line(now_ms: f64) -> i32 {
    with(|h| {
        let line = h.clock.hud_line(now_ms);
        h.answer(Ok(line))
    })
}

/// #387: the clock in the sound report's words at the page's `now_ms` (deck-core `Controller::report`: the source, the
/// tempo, the status, the last minute's error on the show's line) → its length; the text is in the outbox.
#[no_mangle]
pub extern "C" fn lc_clock_report(now_ms: f64) -> i32 {
    with(|h| {
        let line = h.clock.report(now_ms);
        h.answer(Ok(line))
    })
}


/// The page's MIDI OUT: the clock out on (1) or off (0) – deck-core's `ClockOut`, the native deck's schedule.
#[no_mangle]
pub extern "C" fn lc_clock_out_on(on: u32) {
    with(|h| h.clock.set_out(on != 0));
}

/// The clock out's messages of the last clock frame → how many; at `lc_clock_out_at()`: [page ms, status, d1, d2] f64
/// each (NaN = no such data byte), to write to Web MIDI with that timestamp.
#[no_mangle]
pub extern "C" fn lc_clock_out() -> usize {
    with(|h| h.clock.out().len() / 4)
}

#[no_mangle]
pub extern "C" fn lc_clock_out_at() -> *const f64 {
    with(|h| h.clock.out().as_ptr())
}

/// `getOutputTimestamp`: context second `context` heard at the page's `heard_ms`; `skew` = the worklet's context frame
/// minus the frames it played
#[no_mangle]
pub extern "C" fn lc_clock_stamp(context: f64, heard_ms: f64, skew: f64) {
    with(|h| h.clock.stamp(context, heard_ms, skew));
}

/// a pong: `t0_us` (the page's µs it sent), the relay's `t1_ms`, back at the page's `t2_ms`
#[no_mangle]
pub extern "C" fn lc_clock_pong(t0_us: f64, t1_ms: f64, t2_ms: f64) {
    with(|h| h.clock.pong(t0_us, t1_ms, t2_ms));
}

/// the relay's `tempo`: the anchor (relay ms `at`), arrived at the page's `arrived_ms`
#[no_mangle]
pub extern "C" fn lc_clock_tempo(bpm: f64, per_bar: u32, beat: f64, at: f64, running: u32, arrived_ms: f64) {
    let a = Anchor { bpm, per_bar, beat, at: at as i64, running: running != 0 };
    with(|h| h.clock.anchor(a, arrived_ms));
}

/// Web MIDI: a clock message (status byte first), stamped with the page's ms
#[no_mangle]
pub extern "C" fn lc_clock_midi(status: u32, d1: u32, d2: u32, at_ms: f64) {
    with(|h| h.clock.midi([status as u8, d1 as u8, d2 as u8], at_ms));
}

/// joined the relay (again)
#[no_mangle]
pub extern "C" fn lc_clock_joined(now_ms: f64) {
    with(|h| h.clock.joined(now_ms));
}

/// the picker: `deck_core::tempo::ClockMode::ALL`'s index (show, own, lead, midi) – #370
#[no_mangle]
pub extern "C" fn lc_clock_mode(mode: u32) {
    with(|h| h.clock.set_mode(mode as usize));
}

/// a key: 0 tap, 1 faster, 2 slower, 3 start / stop, 4 the click
#[no_mangle]
pub extern "C" fn lc_clock_key(key: u32, at_ms: f64) {
    with(|h| h.clock.key(key as usize, at_ms));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::{encode_send, Mode};

    const OSC: &[u8] = b"[[node]]\nid = \"o\"\nkind = \"osc\"\nfreq = 440.0\ngain = 0.0\n[[node]]\nid = \"out\"\nkind = \"audio_out\"\n[[link]]\nfrom = \"o\"\nto = \"out.in\"\n";

    #[test]
    fn the_host_loads_applies_and_answers() {
        let mut h = Host::new(48_000.0, 2);
        assert!(h.apply(0) < 0);
        assert_eq!(std::str::from_utf8(h.outbox()).unwrap(), "no scene loaded");
        h.inbox(OSC.len())[..OSC.len()].copy_from_slice(OSC);
        let n = h.load(OSC.len());
        assert!(n > 0, "{}", std::str::from_utf8(h.outbox()).unwrap());
        let table: serde_json::Value = serde_json::from_slice(&h.outbox()[..n as usize]).unwrap();
        assert_eq!(table["channels"], 2);
        assert_eq!(table["nodes"][0]["ports"][1], "freq");
        let mut b = vec![];
        encode_send(&mut b, Mode::Force, 0, 2, 1.0, &[0.5]);
        encode_send(&mut b, Mode::Blend, 0, 1, 0.5, &[880.0]);
        h.inbox(b.len())[..b.len()].copy_from_slice(&b);
        assert_eq!(h.apply(b.len()), 2);
        for _ in 0..40 {
            h.core().unwrap().render(128);
        }
        assert!(h.core().unwrap().render(256).iter().any(|x| x.abs() > 0.3), "after the glide (#188)");
        // a broken scene keeps the running one
        h.inbox(4)[..4].copy_from_slice(b"[[no");
        assert!(h.load(4) < 0);
        assert!(h.core().is_some());
    }

    /// #467: a crossfade keeps the old scene sounding under the new one for its frames, then only the new one plays; a
    /// scene that does not load leaves the old one alone
    #[test]
    fn a_crossfade_hands_the_old_scene_over_to_the_new() {
        let tone = |f: f32| String::from_utf8(OSC.to_vec()).unwrap().replace("gain = 0.0", "gain = 0.5").replace("440.0", &format!("{f:.1}"));
        let put = |h: &mut Host, s: &str| {
            h.inbox(s.len())[..s.len()].copy_from_slice(s.as_bytes());
            s.len()
        };
        let mut h = Host::new(48_000.0, 2);
        let n = put(&mut h, &tone(220.0));
        assert!(h.load(n) > 0);
        assert_eq!(h.crossfading(), None);
        for _ in 0..20 {
            h.render(128);
        }
        let n = put(&mut h, &tone(660.0));
        assert!(h.crossfade(n, 100) > 0, "{}", std::str::from_utf8(h.outbox()).unwrap());
        assert_eq!(h.crossfading(), Some(0.0));
        // 100 ms = 4800 frames: halfway after 2432
        for _ in 0..19 {
            h.render(128);
        }
        let t = h.crossfading().unwrap();
        assert!((t - 0.5).abs() < 0.03, "{t}");
        assert!(h.render(128).unwrap().iter().any(|x| x.abs() > 0.2), "both sound in the middle");
        for _ in 0..20 {
            h.render(128);
        }
        assert_eq!(h.crossfading(), None, "over");
        let (gin, gout) = crossfade_gains(0.5);
        assert!((gin * gin + gout * gout - 1.0).abs() < 1e-6, "equal power");
        assert_eq!(crossfade_gains(0.0), (0.0, 1.0));
        // a broken scene: the old one plays on, no crossfade starts; a plain load ends a running one
        let n = put(&mut h, "[[no");
        assert!(h.crossfade(n, 100) < 0);
        assert!(h.core().is_some() && h.crossfading().is_none());
        let n = put(&mut h, &tone(330.0));
        assert!(h.crossfade(n, 100) > 0);
        let n = put(&mut h, &tone(440.0));
        assert!(h.load(n) > 0);
        assert_eq!(h.crossfading(), None, "a load cuts");
    }

    /// #356: the warm-up renders a twin – the loaded core plays on bit for bit as if nothing had happened, a broken
    /// scene is an error with its reason
    #[test]
    fn the_warm_up_never_touches_what_is_heard() {
        let scene = String::from_utf8(OSC.to_vec()).unwrap().replace("gain = 0.0", "gain = 0.5");
        let heard = |warm: bool| {
            let mut h = Host::new(48_000.0, 2);
            h.inbox(scene.len())[..scene.len()].copy_from_slice(scene.as_bytes());
            assert!(h.load(scene.len()) > 0);
            let mut out = h.core().unwrap().render(128).to_vec();
            if warm {
                assert_eq!(h.warm(scene.len(), 64), 0);
            }
            for _ in 0..20 {
                out.extend_from_slice(h.core().unwrap().render(128));
            }
            out
        };
        let (cold, warmed) = (heard(false), heard(true));
        assert!(cold.iter().zip(&warmed).all(|(a, b)| a.to_bits() == b.to_bits()), "the same samples");
        let mut h = Host::new(48_000.0, 2);
        h.inbox(4)[..4].copy_from_slice(b"[[no");
        assert!(h.warm(4, 8) < 0);
        assert!(!h.outbox().is_empty());
    }

    #[test]
    fn the_inbox_grows_for_a_big_scene() {
        let mut h = Host::new(48_000.0, 2);
        assert_eq!(h.inbox(10).len(), INBOX);
        assert_eq!(h.inbox(INBOX + 1).len(), 2 * INBOX);
    }

    /// the device's channel count reaches the engine: a stereo scene on six channels plays on the first two
    #[test]
    fn the_host_renders_the_devices_channels() {
        let mut h = Host::new(48_000.0, 6);
        let scene = String::from_utf8(OSC.to_vec()).unwrap().replace("gain = 0.0", "gain = 0.5");
        h.inbox(scene.len())[..scene.len()].copy_from_slice(scene.as_bytes());
        assert!(h.load(scene.len()) > 0);
        let out = h.core().unwrap().render(1024).to_vec();
        assert_eq!(out.len(), 1024 * 6);
        let peak = |c: usize| out[c..].iter().step_by(6).fold(0.0f32, |m, x| m.max(x.abs()));
        assert!(peak(0) > 0.3 && peak(1) > 0.3);
        assert!((2..6).all(|c| peak(c) == 0.0), "no outlet on 3..6");
    }

    #[test]
    fn a_place_fix_comes_out_coarse_unless_precise() {
        let mut h = Host::new(48_000.0, 2);
        let read = |p: *const f64| unsafe { std::slice::from_raw_parts(p, 3).to_vec() };
        let coarse = read(h.place_fold(52.512_345, 13.398_765, 8.0, false));
        assert!((coarse[0] - 52.512).abs() < 1e-9 && (coarse[1] - 13.399).abs() < 1e-9, "{coarse:?}");
        assert_eq!(coarse[2], 100.0);
        assert_eq!(read(h.place_fold(52.512_345, 13.398_765, 8.0, true)), vec![52.512_345, 13.398_765, 8.0]);
    }

    /// #1215: one camera sample crosses the wasm boundary as deck-core's 59 values, and a closed burst is one blink
    #[test]
    fn a_camera_sample_folds_and_blinks_through_the_host() {
        let mut h = Host::new(48_000.0, 2);
        let write_shapes = |h: &mut Host, shapes: &[f32; 52]| {
            for (i, value) in shapes.iter().enumerate() {
                let at = i * 4;
                h.inbox(208)[at..at + 4].copy_from_slice(&value.to_le_bytes());
            }
        };
        let mut closed = [0.0f32; 52];
        closed[deck_core::sensors::FACE_JAW_OPEN] = 0.75;
        closed[deck_core::sensors::FACE_EYE_BLINK_LEFT] = 0.6;
        closed[deck_core::sensors::FACE_EYE_BLINK_RIGHT] = 0.6;
        write_shapes(&mut h, &closed);
        let read = |p: *const f32| unsafe { std::slice::from_raw_parts(p, 59).to_vec() };
        let values = read(h.camera_fold(std::f32::consts::FRAC_PI_4, -std::f32::consts::FRAC_PI_8, 0.0, [0.6, 0.25, 0.75, 0.4]));
        assert_eq!(values.len(), 59);
        let jaw = deck_core::sensors::FACE_JAW_OPEN;
        assert!((values[jaw] - 0.75).abs() < 1e-6, "jawOpen: {}", values[jaw]);
        assert!((values[52] - 0.5).abs() < 1e-6, "yaw: {}", values[52]);
        assert!((values[53] + 0.25).abs() < 1e-6, "pitch: {}", values[53]);
        assert!(values[54].abs() < 1e-6, "roll: {}", values[54]);
        assert!((values[55] - 0.6).abs() < 1e-6, "frame:motion: {}", values[55]);
        assert!((values[56] - 0.25).abs() < 1e-6, "frame:x: {}", values[56]);
        assert!((values[57] - 0.75).abs() < 1e-6, "frame:y: {}", values[57]);
        assert!((values[58] - 0.4).abs() < 1e-6, "frame:luma: {}", values[58]);
        assert_eq!(h.camera_blink(1_000.0), 1, "the closed burst is one blink");
        assert_eq!(h.camera_blink(1_050.0), 0, "still shut: no second blink");
        write_shapes(&mut h, &[0.0; 52]);
        assert_eq!(h.camera_blink(1_100.0), 0, "open again: no blink");
        write_shapes(&mut h, &closed);
        assert_eq!(h.camera_blink(1_300.0), 1, "the cap boundary lets the next one through");
    }
}
