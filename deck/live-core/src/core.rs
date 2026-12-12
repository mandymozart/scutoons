//! The engine one worker runs (#184, P6 #320): deck-engine – the one engine of the universal core, the native deck's –
//! built from the scene for the device's channels, its control half stepped inside every 128-frame quantum, sent values
//! applied as the native deck's frame thread applies them (the face `Controls`: commands into the engine, the heard
//! block's values back), the rendered audio analysed for the page (deck-core's `Analyzer`, looking back by the output
//! lead). Safe Rust; lib.rs puts it behind the raw wasm exports. No allocation after `load` (tests/no_alloc.rs).
use crate::signals::{Outputs, Slot};
use crate::wire::{self, Mode, FRAME, LIMITER_BAR, MAX_OUTPUTS, MAX_FRAME_VALUES, OUTPUT_COUNT, PEAKS, POSITIONS, REDUCTION, VALUES_AT, VALUE_COUNT, ZONES};
use deck_core::analysis::{Analyzer, SPECTRUM};
use deck_core::meters::Meters;
use deck_core::sensors::{CameraSample, MotionSample};
use deck_core::tempo::{Config, Now, Shared};
use std::sync::Arc;
use deck_engine::control::{Context, Controls};
use deck_engine::dispatch::Routing;
use deck_engine::sensors::adopt_camera;
use deck_engine::{tempo_config, Build, DeckConfig, Engine, Handles, Seams, Sequencing, QUANTUM};
use deck_events::adapters::camera::Camera;
use deck_events::adapters::dmx::{ChannelState, Dmx};
use deck_events::adapters::motion::Motion;
use deck_events::{Event, Stats};
use deck_space::graph::{Graph, Kind, PortType};
use deck_core::stage::carries_node;
use deck_space::rig::engine::carries;
use deck_space::scene::Scene;

/// One table row's place in the frame's values: its node, its inputs (`ins` of them) then its outputs from `at`, each
/// output audio (a block peak) or control (the heard block's value).
struct Row {
    node: usize,
    ins: usize,
    outs: Vec<PortType>,
    at: usize,
}

/// The live deck's device input path: latest values and event triggers in deck-events' adapters, then the engine's
/// routing rings. There is no dispatcher thread in the worker; the input methods fan events out synchronously before
/// the next quantum.
struct DeviceInput {
    dmx: Option<Dmx>,
    motion: Option<Motion>,
    /// #1215 U12: the camera's rate-capped blink (`face.blink`, deck-events' adapter, U7) – the deck's one camera event
    camera: Option<Camera>,
    routing: Routing,
    events: Vec<Event>,
    stats: Stats,
    /// the scene's DMX world spores as (suggested universe, channel), for the nothing-connected line (#1213)
    dmx_worlds: Vec<(Option<u16>, u16)>,
}

/// What one DMX input frame did inside the core: the control inlet writes and the threshold crossings it caused.
/// The host needs the crossing count to hand the same device event to the show conductor; the engine's own event
/// inlets were already fed synchronously.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct DmxInputReport {
    pub written: usize,
    pub events: usize,
}

pub struct Core {
    rate: f32,
    channels: usize,
    graph: Graph,
    engine: Engine,
    handles: Handles,
    /// the native frame thread's face of the control half: sends and bases go to the engine through it, the heard
    /// block's values come back from its snapshot ring
    controls: Controls,
    rows: Vec<Row>,
    analyzer: Analyzer,
    /// the rendered frames, interleaved (`channels` per frame)
    audio: Vec<f32>,
    frame: Vec<f32>,
    /// each device channel's largest sample since the last analysis frame
    peaks: [f32; MAX_OUTPUTS],
    /// the peaks held between the frames, falling (deck-core `meters`, #373): what the frame carries
    meters: Meters,
    /// the scene's `[outputs]` (#211, signals.rs), if it has any
    outputs: Option<Outputs>,
    /// the device messages since the last `take_signals` (signal records) and the ones just handed out
    signals: Vec<u8>,
    signals_out: Vec<u8>,
    /// #1213: the DMX world nodes' control inlet rings (suggested universe, channel, producer), filled by `dmx_input`
    dmx_values: Vec<(Option<u16>, u16, rtrb::Producer<f32>)>,
    /// the device input adapters and event routing, present when the scene has a device world node
    devices: Option<DeviceInput>,
}

/// room for the device messages of one analysis frame before a push would allocate
const SIGNALS: usize = 64 * 1024;
/// frames rendered at most per call before `render` grows its buffer (the worker asks for one quantum)
const RENDER: usize = 1024;
/// the warm-up's quanta (#356): enough for every function of the scene to be compiled and most to reach the optimised
/// tier (a desktop's V8: the first block 146 % of its budget cold, ~2 % after 64 quanta, ~1 % after 400) – 256 quanta
/// are 0.7 s of sound, rendered in ~25 ms on a desktop and ~100–200 ms on a phone, once, before the first sound
pub const WARM_QUANTA: usize = 256;
/// an analysis frame per this many quanta in the warm-up (the worker's ≈ 60 a second)
const ANALYSE_EVERY: usize = 6;


impl Core {
    /// A scene in the deck's TOML (the edge: text, once) for a device of `channels` channels (the destination's –
    /// 2 on a phone). Every node must be one the browser's engine carries (deck-core's `BROWSER_MODULES`): `lower()`
    /// hands the others to the page before a scene gets here.
    pub fn load(scene_toml: &str, rate: f32, channels: usize) -> Result<Core, String> {
        let scene = Scene::parse(scene_toml).map_err(|e| format!("{e:#}"))?;
        if let Some(n) = scene.nodes.iter().find(|n| !carries_node(&n.id, &n.kind, &n.params, carries)) {
            return Err(format!("node '{}': the browser's engine does not carry '{}' yet", n.id, n.kind));
        }
        let graph = Graph::build(&scene).map_err(|e| format!("{e:#}"))?;
        let seams = Seams::with_deck(DeckConfig::device(channels));
        let channels = seams.deck.channels;
        let (engine, mut handles) =
            Engine::build_seams(&graph, rate, 1.0, Build::detect(), Sequencing::InBlock, &seams).map_err(|e| format!("{e:#}"))?;
        let controls = Controls::new(&graph, Some(&mut handles));
        let mut at = 0;
        let rows = graph
            .nodes
            .iter()
            .enumerate()
            .map(|(node, n)| {
                let row = Row { node, ins: n.kind.inputs().len(), outs: n.kind.outputs().iter().map(|p| p.ty).collect(), at };
                at += row.ins + row.outs.len();
                row
            })
            .collect();
        let outputs = Self::outputs_of(&scene, &graph)?;
        let mut dmx_worlds = Vec::new();
        let mut motion_world = false;
        let mut camera_world = false;
        for node in graph.nodes.iter().filter(|n| n.kind == Kind::World) {
            let world = deck_space::world::World::of(node).map_err(|e| format!("{e:#}"))?;
            match world.source {
                deck_space::world::Source::Dmx { channel, universe, threshold } => {
                    dmx_worlds.push((world.listen, channel, universe, threshold));
                }
                deck_space::world::Source::Motion => motion_world = true,
                // #1215 U12: a camera world node takes the adapter's rate-capped blink (U7's cable, proven once; this
                // is the deck's device path that feeds it)
                deck_space::world::Source::Camera => camera_world = true,
                _ => {}
            }
        }
        let devices = if dmx_worlds.is_empty() && !motion_world && !camera_world {
            None
        } else {
            let dmx = if dmx_worlds.is_empty() {
                None
            } else {
                let mut adapter = Dmx::new(&mut handles.events.names, None);
                for (listen, channel, universe, threshold) in &dmx_worlds {
                    if listen.iter().any(|name| name == deck_events::adapters::dmx::CROSS) {
                        adapter.watch_routed(*universe, *channel, *threshold).map_err(|e| e.to_string())?;
                    }
                }
                Some(adapter)
            };
            let motion = motion_world.then(|| Motion::new(&mut handles.events.names, None));
            let camera = camera_world.then(|| Camera::new(&mut handles.events.names, Some("camera:face")));
            Some(DeviceInput {
                dmx,
                motion,
                camera,
                routing: handles.events.take_routing(),
                events: Vec::with_capacity(deck_events::graph::INJECT_CAP),
                stats: Stats::default(),
                dmx_worlds: dmx_worlds.iter().map(|(_, channel, universe, _)| (*universe, *channel)).collect(),
            })
        };
        let dmx_values = handles.events.take_dmx_values();
        Ok(Core {
            rate,
            channels,
            engine,
            handles,
            controls,
            rows,
            analyzer: Analyzer::new(rate, 0.25),
            audio: vec![0.0; RENDER * channels],
            frame: vec![0.0; FRAME + at.min(MAX_FRAME_VALUES)],
            peaks: [0.0; MAX_OUTPUTS],
            meters: Meters::new(channels.min(MAX_OUTPUTS)),
            outputs,
            signals: Vec::with_capacity(SIGNALS),
            signals_out: Vec::with_capacity(SIGNALS),
            dmx_values,
            devices,
            graph,
        })
    }

    /// The warm-up (#356): a throwaway twin of `scene_toml`, built and rendered for `quanta` quanta in silence (an
    /// analysis frame every few, as the worker asks for them), then dropped. A wasm engine compiles each function on its
    /// first call and optimises it only once it is hot – on a phone the first blocks of a new kind take several budgets
    /// (the S22's dropouts after Start). The twin pays that before the sound: the audible core never sees it, so what is
    /// heard does not change (no state is shared). Natively it only costs the time.
    pub fn warm(scene_toml: &str, rate: f32, channels: usize, quanta: usize) -> Result<(), String> {
        let mut twin = Core::load(scene_toml, rate, channels)?;
        let every = ANALYSE_EVERY;
        for q in 0..quanta {
            twin.render(QUANTUM);
            if q % every == every - 1 {
                twin.analyse((every * QUANTUM) as f32 / rate, RENDER, &Now::default());
                twin.take_signals();
            }
        }
        Ok(())
    }

    /// the device channels the engine renders
    pub fn channels(&self) -> usize {
        self.channels
    }

    /// the engine's tempo map (the clock publishes into it, the engine reads it per block)
    pub fn tempo(&self) -> Arc<Shared> {
        self.handles.tempo.clone()
    }

    /// the scene's `tempo` node as the clock's config (None: the scene has none – the clock stays as it is)
    pub fn tempo_node(&self) -> Option<Config> {
        self.graph.first(Kind::Tempo)?;
        tempo_config(&self.graph).ok()
    }

    pub fn fire_spore(&mut self, slot: &str) -> Result<usize, &'static str> {
        self.handles.events.fire_spore(slot)
    }

    /// Feed a transition already emitted by the scene tracker to the rig's target listeners.
    pub fn target_input(&mut self, event: &deck_space::scene_targets::TargetEvent) -> usize {
        self.handles.events.target_input(event)
    }

    /// #1213: one input universe's DMX frame (`ch` its first 1-based channel). deck-events' DMX adapter owns the latest
    /// levels and threshold crossings; every DMX world spore whose channel is inside the range and whose suggested
    /// universe is open or matches gets the newest level as a control value 0…1, and crossings are routed synchronously
    /// into the engine's event inlets. The control half keeps the newest when several frames arrive inside one quantum.
    /// Returns the control inlet writes.
    pub fn dmx_input(&mut self, universe: u16, ch: u16, values: &[u8]) -> usize {
        self.dmx_input_report(universe, ch, values).written
    }

    /// `dmx_input` with the crossings counted for the host. A crossing is one physical `dmx.cross` even when several
    /// watches overlap; the show conductor hears the event by its name, while the engine's receivers filter its props.
    pub fn dmx_input_report(&mut self, universe: u16, ch: u16, values: &[u8]) -> DmxInputReport {
        let Some(devices) = self.devices.as_mut() else { return DmxInputReport::default() };
        let Some(adapter) = devices.dmx.as_mut() else { return DmxInputReport::default() };
        devices.events.clear();
        if adapter.feed_range(universe, u64::from(ch), values, &mut devices.events).is_err() {
            return DmxInputReport::default();
        }
        let events = devices.events.len();
        for event in devices.events.drain(..) {
            let outlets = &mut devices.routing.outlets;
            devices.routing.table.route(event, &mut devices.stats, |o, e| outlets.get_mut(o).is_some_and(|ring| ring.push(e).is_ok()));
        }
        let mut written = 0;
        for (suggested, channel, tx) in &mut self.dmx_values {
            if !suggested.is_none_or(|u| u == universe) || *channel < ch {
                continue;
            }
            let at = usize::from(*channel - ch);
            if values.get(at).is_none() { continue };
            let Some(level) = adapter.value(universe, *channel) else { continue };
            if tx.push(f32::from(level) / 255.0).is_ok() {
                written += 1;
            }
        }
        DmxInputReport { written, events }
    }

    /// #1214: one motion sample in deck-core's channel semantics. deck-events' motion adapter owns the rate-capped
    /// shake decision; a shake is routed synchronously into every world/event inlet that listens for `motion.shake`.
    /// Returns how many physical shake events the sample caused (0 or 1), whether or not a listener is wired.
    pub fn motion_input(&mut self, sample: &MotionSample) -> usize {
        let Some(devices) = self.devices.as_mut() else { return 0 };
        let Some(adapter) = devices.motion.as_mut() else { return 0 };
        devices.events.clear();
        if !adapter.feed(sample, &mut devices.events) {
            return 0;
        }
        let events = devices.events.len();
        for event in devices.events.drain(..) {
            let outlets = &mut devices.routing.outlets;
            devices.routing.table.route(event, &mut devices.stats, |o, e| outlets.get_mut(o).is_some_and(|ring| ring.push(e).is_ok()));
        }
        events
    }

    /// #1215 U12: one camera sample into the core – the device input path in miniature, as `motion_input` is. The sample
    /// reaches both `camera.face` and `camera.motion` through deck-engine's one writer (A6), and the adapter's rate-capped
    /// blink (`face.blink`, U7) is routed to the scene's camera world nodes. The answer is the blink count (0 or 1): the
    /// host hands that one event to the show conductor, as the motion path does.
    pub fn camera_input(&mut self, sample: &CameraSample) -> usize {
        adopt_camera(&self.handles.sensors, &mut |_sensor: deck_engine::sensors::Sensor, _status: deck_engine::sensors::Status| {}, sample);
        let Some(devices) = self.devices.as_mut() else { return 0 };
        let Some(adapter) = devices.camera.as_mut() else { return 0 };
        devices.events.clear();
        if !adapter.feed(sample, &mut devices.events) {
            return 0;
        }
        let events = devices.events.len();
        for event in devices.events.drain(..) {
            let outlets = &mut devices.routing.outlets;
            devices.routing.table.route(event, &mut devices.stats, |o, e| outlets.get_mut(o).is_some_and(|ring| ring.push(e).is_ok()));
        }
        events
    }

    /// #1213: one channel as a reader sees it – the latest level (zero before its source first connects) and the
    /// connected flag that keeps an absent source from looking like a live zero. None when the scene has no DMX input.
    pub fn dmx_channel_state(&self, universe: Option<u16>, ch: u16) -> Option<ChannelState> {
        self.devices.as_ref()?.dmx.as_ref()?.channel_state(universe, ch)
    }

    /// #1213 (nothing connected is said): the one line the flash report / HUD shows while a DMX world spore's source
    /// has never connected – the spore reads as zero, and this line is its flag in words. None once every spore's
    /// source has been heard, and None when the scene has no DMX input at all (an absent adapter is a status line,
    /// never a crash).
    pub fn dmx_status_line(&self) -> Option<String> {
        let devices = self.devices.as_ref()?;
        let adapter = devices.dmx.as_ref()?;
        let mut missing: Vec<u16> = Vec::new();
        for &(universe, channel) in &devices.dmx_worlds {
            let connected = adapter.channel_state(universe, channel).is_some_and(|s| s.connected);
            if !connected && !missing.contains(&channel) {
                missing.push(channel);
            }
        }
        if missing.is_empty() {
            return None;
        }
        let channels = missing.iter().map(u16::to_string).collect::<Vec<_>>().join(" ");
        Some(format!("dmx · ch {channels} · nothing connected"))
    }

    /// #409: the deck's live context (its `Deck::context` – the mood, persona, the being's senses) for the engine's
    /// module nodes, applied at the next quantum's start (the face's command ring, as on the native deck)
    pub fn context(&mut self, c: Context) {
        self.controls.set_context(c);
    }

    /// #516: the running values of the scene before (`old`, whose cast changed) onto this one's nodes of the same id and
    /// kind – deck-engine's `Controls::carry`, applied at the next quantum
    pub fn carry(&mut self, old: &Core) {
        self.controls.carry(&old.controls);
    }

    /// the live context the engine applied last (the default before any)
    pub fn applied_context(&self) -> &Context {
        self.engine.control().context()
    }

    /// The parameter paths a mapping may read: every node's `node.<input>`, its control outputs `node.<output>`, and
    /// `node` / `node.out` for its first output.
    fn paths(graph: &Graph) -> Vec<(String, Slot)> {
        let mut out = Vec::new();
        for (i, n) in graph.nodes.iter().enumerate() {
            for (p, port) in n.kind.inputs().iter().enumerate() {
                out.push((format!("{}.{}", n.id, port.name), Slot::In(i, p)));
            }
            out.push((n.id.clone(), Slot::Out(i, 0)));
            for (k, port) in n.kind.outputs().iter().enumerate() {
                if port.name != "out" && port.ty == PortType::Control {
                    out.push((format!("{}.{}", n.id, port.name), Slot::Out(i, k)));
                }
            }
            out.push((format!("{}.out", n.id), Slot::Out(i, 0)));
        }
        out
    }

    /// The scene's `[outputs]` table checked against this graph's paths (profile files are not available in the
    /// browser – the built-in ones are); a wrong table is an error that lists every problem, as on the native deck.
    fn outputs_of(scene: &Scene, graph: &Graph) -> Result<Option<Outputs>, String> {
        let Some(table) = scene.outputs.as_ref() else {
            return Ok(None);
        };
        let paths = Self::paths(graph);
        let known: Vec<String> = paths.iter().map(|p| p.0.clone()).collect();
        let load = |name: &str| -> Result<String, String> { Err(format!("{name}: the browser has no profile files")) };
        let plan = deck_outputs::parse(table, Some(&known), &load).map_err(|errs| format!("the scene's [outputs]:\n  {}", errs.join("\n  ")))?;
        let slots = plan
            .paths
            .iter()
            .map(|p| paths.iter().find(|x| &x.0 == p).map(|x| x.1).ok_or_else(|| format!("outputs: no path '{p}'")))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Outputs::new(plan, slots))
    }

    /// The device messages the scene's `[outputs]` sent since the last call, as signal records (signals.rs) – valid
    /// until the next call.
    pub fn take_signals(&mut self) -> &[u8] {
        self.signals_out.clear();
        std::mem::swap(&mut self.signals, &mut self.signals_out);
        &self.signals_out
    }

    /// Where the records `take_signals` just returned are.
    pub fn signals_ptr(&self) -> *const u8 {
        self.signals_out.as_ptr()
    }

    /// A device channel's peak so far: `block` is what channel `channel` played.
    pub fn meter(&mut self, channel: usize, block: impl Iterator<Item = f32>) {
        if let Some(p) = self.peaks.get_mut(channel) {
            *p = block.fold(*p, |m, x| m.max(x.abs()));
        }
    }

    /// The load table, the one JSON that leaves the core: `{"channels":n,"nodes":[{"id","kind","ports":[…],"outs":[…],
    /// "at":k}],"notes":[…]}` – the host resolves `node.port` names to the indices of the wire records with it, and reads
    /// a path's value in the analysis frame at `at` (the inputs first, then the outputs; -1 = past the frame's room).
    /// `notes`: what the build did with the device (a fold, an outlet without channels) in words.
    pub fn table_json(&self) -> String {
        let q = |s: &str| {
            let mut o = String::with_capacity(s.len() + 2);
            o.push('"');
            for c in s.chars() {
                match c {
                    '"' => o.push_str("\\\""),
                    '\\' => o.push_str("\\\\"),
                    c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
                    c => o.push(c),
                }
            }
            o.push('"');
            o
        };
        let list = |names: &mut dyn Iterator<Item = &str>| names.map(q).collect::<Vec<_>>().join(",");
        let nodes: Vec<String> = self
            .graph
            .nodes
            .iter()
            .zip(&self.rows)
            .map(|(n, r)| {
                let at = if r.at + r.ins + r.outs.len() <= MAX_FRAME_VALUES { r.at as i64 } else { -1 };
                format!(
                    "{{\"id\":{},\"kind\":{},\"ports\":[{}],\"outs\":[{}],\"at\":{at}}}",
                    q(&n.id),
                    q(n.kind.name()),
                    list(&mut n.kind.inputs().iter().map(|p| p.name)),
                    list(&mut n.kind.outputs().iter().map(|p| p.name))
                )
            })
            .collect();
        let notes = list(&mut self.handles.notes.iter().map(String::as_str));
        format!("{{\"channels\":{},\"nodes\":[{}],\"notes\":[{notes}]}}", self.channels, nodes.join(","))
    }

    /// Applies the records of `bytes`; returns how many.
    pub fn apply(&mut self, bytes: &[u8]) -> Result<usize, String> {
        let mut n = 0;
        for r in wire::records(bytes) {
            let r = r.map_err(|e| e.to_string())?;
            self.send(r.mode, r.node as usize, r.port as usize, r.amount, r.values())?;
            n += 1;
        }
        Ok(n)
    }

    /// A float vector onto node `node`'s inputs: the components land on consecutive inputs from `port`, the ones past
    /// the node's last input are dropped (the node maps what it has, #189). The engine applies it at its next quantum.
    pub fn send(&mut self, mode: Mode, node: usize, port: usize, amount: f32, values: impl Iterator<Item = f32>) -> Result<(), String> {
        let Some(row) = self.rows.get(node) else { return Err(format!("wire: no node {node}")) };
        let amount = mode.amount(amount);
        for (k, v) in values.enumerate().take(row.ins.saturating_sub(port)) {
            if mode == Mode::Base {
                self.controls.set_base(node, port + k, v);
            } else {
                self.controls.send(node, port + k, v, amount);
            }
        }
        Ok(())
    }

    /// `frames` frames of the device channels, interleaved, after the engine's master, limiter and fold (#188 – never
    /// over 1, no hard clip); the main pair's mean goes to the analyzer, every channel to its peak.
    pub fn render(&mut self, frames: usize) -> &[f32] {
        let ch = self.channels;
        let len = frames * ch;
        if self.audio.len() < len {
            self.audio.resize(len, 0.0);
        }
        self.engine.render(&mut self.audio[..len], ch, |x| x);
        let main = ch.min(2);
        let k = 1.0 / main as f32;
        for f in self.audio[..len].chunks_exact(ch) {
            self.analyzer.push(f[..main].iter().sum::<f32>() * k);
        }
        for c in 0..ch.min(MAX_OUTPUTS) {
            let p = &mut self.peaks[c];
            *p = self.audio[c..len].iter().step_by(ch).fold(*p, |m, x| m.max(x.abs()));
        }
        // the scene's outputs, on the audio clock: the control values as the last quantum left them
        if let Some(o) = self.outputs.as_mut() {
            let control = self.engine.control();
            let read = |s: Slot| match s {
                Slot::In(n, p) => control.input_at(n, p).unwrap_or(0.0),
                Slot::Out(n, k) => control.outputs(n).get(k).copied().unwrap_or(0.0),
            };
            o.advance(frames as f64 / f64::from(self.rate), read, &mut self.signals);
        }
        &self.audio[..len]
    }

    /// The analysis frame (wire.rs: level, bass, mid, high, the spectrum, the limiter's gain reduction in dB since the
    /// last frame, the device channels' held peaks with their places on the dB scale and zones, the limiter's bar,
    /// then every table row's values) of what the speaker plays now when `lead`
    /// is the ring's fill: the window ends `lead` frames before the newest rendered one, and the control values are the
    /// heard block's (the snapshot ring, plan 3.3). An audio output's value is its newest block's peak (built for a scene
    /// with a `space` node – the being's hoses). `now`: the clock at the heard moment (clock.rs).
    pub fn analyse(&mut self, dt: f32, lead: usize, now: &Now) -> &[f32] {
        let bands = self.analyzer.update(dt, lead);
        self.frame[..wire::BANDS.len()].copy_from_slice(&bands);
        self.analyzer.spectrum(&mut self.frame[wire::SPECTRUM_AT..wire::SPECTRUM_AT + SPECTRUM]);
        self.frame[REDUCTION] = self.handles.take_reduction();
        self.frame[OUTPUT_COUNT] = self.channels as f32;
        self.meters.push(&self.peaks, dt);
        self.peaks = [0.0; MAX_OUTPUTS];
        for (i, held) in self.meters.held().iter().enumerate() {
            let r = deck_core::meters::reading(*held);
            self.frame[PEAKS + i] = r.level;
            self.frame[POSITIONS + i] = r.position;
            self.frame[ZONES + i] = r.zone as u8 as f32;
        }
        self.frame[LIMITER_BAR] = deck_core::meters::limiter_bar(self.frame[REDUCTION]);
        self.controls.update(dt, lead, now);
        let room = self.frame.len() - FRAME;
        self.frame[VALUE_COUNT] = room as f32;
        let values = &mut self.frame[VALUES_AT..];
        let meters = self.handles.meters.as_deref();
        for r in &self.rows {
            if r.at + r.ins + r.outs.len() > room {
                break;
            }
            for p in 0..r.ins {
                values[r.at + p] = self.controls.input_at(r.node, p).unwrap_or(f32::NAN);
            }
            let control = self.controls.outputs(r.node);
            for (k, ty) in r.outs.iter().enumerate() {
                values[r.at + r.ins + k] = match ty {
                    PortType::Control => control.get(k).copied().unwrap_or(0.0),
                    _ => meters.map_or(0.0, |m| m.level(r.node, k)),
                };
            }
        }
        &self.frame
    }
}

#[cfg(test)]
#[path = "core_tests.rs"]
mod tests;
