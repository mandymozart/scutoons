//! The capabilities an adapter needs beyond bytes in / out that the core does not offer yet (BRIDGE-AUDIT.md §1, §2).
//! Each lives today only in the native platform crate (main.rs and its modules) or in the browser's TypeScript – a place
//! the headless host cannot reach, because it has nothing to hide a rule behind. A scenario step calls one by name
//! (`do = "stats"`, …) and states what it must answer; until the move ticket lands, the call fails with `Missing` and the
//! scenario carries `expected_fail = "#N …"`.
//!
//! **How a move ticket closes one:** the core grows the capability (a function in deck-core / deck-space / a UI-model
//! crate, built for native and wasm); its arm here calls it and turns the answer into the JSON the scenario expects; the
//! scenario passes, the runner then fails on its `expected_fail` (an expected failure that passes) – remove the line.
//! No logic is written here: an arm that computes the answer itself is the same defect in a third place.
use deck_core::devices::{DeviceMonitor, Kind};
use deck_core::lead::{AdaptiveLead, DeviceClass};
use deck_core::meters::{self, Meters};
use deck_core::monitor::{AudioWindow, Monitor};
use deck_space::controls::Controls;
use deck_space::deck::{Deck, Slider, Why};
use deck_space::gamepad::Pad;
use deck_space::gesture::{Act, Fingers, Touch, ZOOM_STEP};
use deck_space::mood::Ladder;
use deck_space::push;
use deck_space::quality;
use deck_space::relay;
use deck_space::rig::face::Resolved;
use deck_space::rig::policy;
use deck_space::rig::validate::Request;
use deck_space::rig::wiring::Wiring;
use deck_space::rig::Bundle;
use serde_json::{json, Value};

fn empty_scene() -> deck_space::scene_edit::SceneEdit {
    use deck_space::scene_document::SceneDocument;
    use deck_space::scene_edit::SceneEdit;
    use deck_space::scene_resolve::{core_rigs, no_sets};
    SceneEdit::open(SceneDocument::new("empty", "Empty", vec![]), None, &core_rigs, &no_sets)
        .expect("an empty scene plays").0
}

fn drop_character(input: &Value) -> Value {
    let Some(character) = input["character"].as_str() else {
        return json!({ "error": "a character address is required" });
    };
    let at = serde_json::from_value(input["at"].clone()).unwrap_or(None);
    let mut edit = empty_scene();
    match edit.add_slot_at(protocol::address_book::AddressKind::Character, character, at) {
        Ok(i) => {
            let holder = &edit.doc.holders[i];
            json!({ "holders": edit.doc.holders.len(), "preview": holder.preview.as_ref().map(|p| p.list()), "at": holder.at })
        }
        Err(error) => json!({ "error": error }),
    }
}

fn drop_image(input: &Value) -> Value {
    let Some(file) = input["file"].as_str() else {
        return json!({ "error": "an image file is required" });
    };
    let mut edit = empty_scene();
    match edit.drop_picture(file, None) {
        Ok(i) => json!({ "layers": edit.doc.stage.layers.len(), "image": edit.doc.stage.layers[i].image }),
        Err(error) => json!({ "error": error }),
    }
}

fn drop_video(input: &Value) -> Value {
    let Some(file) = input["file"].as_str() else {
        return json!({ "error": "a video file is required" });
    };
    let mut edit = empty_scene();
    match edit.add_video_file(file) {
        Ok(i) => {
            let node = &edit.doc.nodes[i];
            json!({ "videos": edit.videos().len(), "kind": node.kind, "src": node.params.get("src").and_then(toml::Value::as_str) })
        }
        Err(error) => json!({ "error": error }),
    }
}

/// a capability the core lacks: its move ticket, what it is, where it lives today
#[derive(Debug, Clone, PartialEq)]
pub struct Missing {
    pub ticket: &'static str,
    pub what: &'static str,
    pub lives: &'static str,
}

impl std::fmt::Display for Missing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "missing capability {}: {} – today: {}", self.ticket, self.what, self.lives)
    }
}

/// every capability the runner knows by name: (name, ticket, what, where it lives today)
/// the unit test of the `expected_fail` rule has its own stand-in
#[cfg(not(test))]
pub const CAPS: &[(&str, &str, &str, &str)] = &[(
    "code_rig_moods",
    "#290",
    "a code rig's policy RUN per mood under this host: a module runtime the headless host (native and wasm32) can carry – the live mood (#409) and the deck applying @preset (#410) are built",
    "deck-native's engine (wasmtime, tests/modules.rs: the real catpope_rig module chooses the tables' presets); the browser's engine and this host carry no module",
)];
#[cfg(test)]
pub const CAPS: &[(&str, &str, &str, &str)] = &[("test_missing", "#0", "a stand-in for the unit test of the runner", "nowhere")];

/// the steps the core answers now (their move tickets landed): name, ticket – `hud` (#374, deck-ui) is a step of the
/// runner's (lib.rs: it reads the deck's clock)
pub const MOVED: &[(&str, &str)] = &[("stats", "#364"), ("lead", "#365"), ("mood", "#367"), ("rig_facts", "#368"), ("device_text", "#373"), ("meters", "#373"), ("gesture", "#376"), ("knob", "#369"), ("sync", "#371"), ("relay_join", "#366"), ("quality_options", "#375"), ("code_rig", "#408"), ("code_rig_deck", "#410"), ("event_rig", "#430"), ("ballot", "#556"), ("midi_notes", "#734"), ("drop_character", "#953"), ("drop_image", "#954"), ("drop_video", "#955")];

/// Call the capability `name` with the step's input: its answer, or what is missing.
pub fn call(name: &str, input: &Value) -> Result<Value, Missing> {
    match name {
        "stats" => return Ok(stats(input)),
        "lead" => return Ok(lead(input)),
        "mood" => return Ok(mood(input)),
        "rig_facts" => return Ok(rig_facts(input)),
        "device_text" => return Ok(device_text(input)),
        "meters" => return Ok(meters(input)),
        "gesture" => return Ok(gesture(input)),
        "knob" => return Ok(knob(input)),
        "sync" => return Ok(sync(input)),
        "relay_join" => return Ok(relay_join(input)),
        "quality_options" => return Ok(quality_options()),
        "code_rig" => return Ok(code_rig(input)),
        "code_rig_deck" => return Ok(code_rig_deck(input)),
        "event_rig" => return Ok(event_rig(input)),
        "midi_notes" => return Ok(midi_notes(input)),
        "ballot" => return Ok(ballot(input)),
        "drop_character" => return Ok(drop_character(input)),
        "drop_image" => return Ok(drop_image(input)),
        "drop_video" => return Ok(drop_video(input)),
        _ => {}
    }
    match CAPS.iter().find(|c| c.0 == name) {
        Some(&(_, ticket, what, lives)) => Err(Missing { ticket, what, lives }),
        None => Err(Missing { ticket: "#363", what: "an unknown step", lives: "nowhere" }),
    }
}

pub fn known(name: &str) -> bool {
    CAPS.iter().any(|c| c.0 == name) || MOVED.iter().any(|c| c.0 == name)
}

fn num(v: &Value, k: &str, or: f64) -> f64 {
    v.get(k).and_then(Value::as_f64).unwrap_or(or)
}

/// #364: deck-core's monitor fed like an adapter feeds it – `frames` animation frames `frame_ms` apart with `work_ms`
/// each, every `drawn_every`-th drawn (the fps cap's skips), under a `target_fps` cap; underruns at `glitches_at_s`;
/// an audio window of `blocks` ([load, count] pairs), the `limiter_db`, the `lead` at `rate` – then its report.
fn stats(i: &Value) -> Value {
    let mut m = Monitor::new();
    m.target(num(i, "target_fps", 0.0) as f32);
    let (ms, frames, work, every) = (num(i, "frame_ms", 16.667), num(i, "frames", 0.0) as u64, num(i, "work_ms", 0.0) as f32, num(i, "drawn_every", 1.0).max(1.0) as u64);
    let mut t = 0.0;
    for k in 0..=frames {
        m.frame(t, work, k % every == 0);
        t += ms;
    }
    let mut totals = [0u64; 3];
    for at in i.get("glitches_at_s").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_f64) {
        totals[2] += 1;
        m.glitches(at * 1000.0, totals);
    }
    if let Some(blocks) = i.get("blocks").and_then(Value::as_array) {
        let mut w = AudioWindow::with_lead(num(i, "lead", 0.0) as u32, num(i, "rate", 48_000.0) as f32);
        for b in blocks.iter().filter_map(Value::as_array) {
            let (load, n) = (b.first().and_then(Value::as_f64).unwrap_or(0.0) as f32, b.get(1).and_then(Value::as_u64).unwrap_or(1));
            (0..n).for_each(|_| w.block(load, 1.0));
        }
        w.limiter(num(i, "limiter_db", 0.0) as f32);
        m.audio(t, w);
    }
    let mut out = serde_json::to_value(m.report(t)).unwrap_or(Value::Null);
    // #388: what the run came to – the exit line's numbers (`summary`) and the line as native prints it (`summary_line`)
    out["summary"] = serde_json::to_value(m.summary()).unwrap_or(Value::Null);
    out["summary_line"] = json!(m.summary().line());
    out
}

/// #365: deck-core's adaptive lead for a device `class`, fed a `glitches` script of [s, running total] – the lead after
/// each look
fn lead(i: &Value) -> Value {
    let class = i.get("class").and_then(Value::as_str).and_then(DeviceClass::from_name).unwrap_or(DeviceClass::Native);
    let mut l = AdaptiveLead::of(class);
    let leads: Vec<u32> = i
        .get("glitches")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_array)
        .map(|g| l.update(g.first().and_then(Value::as_f64).unwrap_or(0.0), g.get(1).and_then(Value::as_u64).unwrap_or(0)))
        .collect();
    json!({ "class": format!("{class:?}").to_lowercase(), "floor": l.policy.floor, "start": l.policy.start, "cap": l.policy.cap, "leads": leads })
}

/// #367: deck-space's energy ladder (mood.rs – the walk the native being's head runs) over `moods`, fed like an adapter
/// feeds it: each of `level` (with `touch`, a number or one per level) held `step_s` seconds in frames of `frame_ms`, the
/// clock at `bpm` (`running`, default on) – the mood each frame said, the first and the last, every one seen in order,
/// the mood at the end of each level and the energy then.
fn mood(i: &Value) -> Value {
    let list = |k: &str| i.get(k).and_then(Value::as_array).cloned().unwrap_or_default();
    let moods: Vec<String> = list("moods").iter().filter_map(Value::as_str).map(String::from).collect();
    let mut d = Deck::new();
    d.ladder = Ladder::new(moods);
    let (bpm, running) = (num(i, "bpm", 0.0) as f32, i.get("running").and_then(Value::as_bool).unwrap_or(true));
    let (step_s, frame_s) = (num(i, "step_s", 1.0), num(i, "frame_ms", 1000.0 / 60.0) / 1000.0);
    let touches = list("touch");
    let mut said: Vec<String> = Vec::new();
    let mut rungs = Vec::new();
    for (k, level) in list("level").iter().filter_map(Value::as_f64).enumerate() {
        let touch = touches.get(k).and_then(Value::as_f64).unwrap_or_else(|| num(i, "touch", 0.0));
        for _ in 0..(step_s / frame_s).round() as usize {
            if let Some(m) = d.step(level as f32, bpm, running, touch as f32, frame_s as f32) {
                said.push(m.mood);
            }
        }
        rungs.push(d.mood().to_string());
    }
    let mut seen: Vec<&String> = Vec::new();
    for m in &said {
        if !seen.contains(&m) {
            seen.push(m);
        }
    }
    json!({ "first": said.first(), "last": said.last(), "said": said, "seen": seen, "rungs": rungs, "energy": crate::deck::round(f64::from(d.ladder.energy()), 4) })
}

/// #368: deck-space's deck playing a core rig (`subject`) at the mood `from`, then replayed for `to` – what a page
/// applies: the scene's sticks, streamed paths and knob targets, whether the mood's turn reloads and what it moves.
fn rig_facts(i: &Value) -> Value {
    let text = |k: &str| i.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    let mut d = Deck::new();
    d.ladder.pin(Some(&text("from")));
    let play = d.play_core(&text("subject"), "");
    let p = d.played();
    let sticks: Vec<&String> = p.sticks.iter().flatten().filter(|s| !s.is_empty()).collect();
    let streamed: Vec<&String> = p.streamed.iter().map(|(path, _)| path).collect();
    let targets: Vec<&str> = p.knobs.iter().filter_map(|k| d.target(&k.path)).collect();
    let audio_out = p.nodes.iter().filter(|n| n.kind == "audio_out").count();
    let mut out = json!({ "rig": play.rig, "failed": play.failed, "note": play.note, "sticks": sticks, "streamed": streamed, "targets": targets, "audio_out": audio_out, "room": d.room() });
    d.ladder.pin(Some(&text("to")));
    let step = d.step(0.0, 0.0, false, 0.0, 1.0 / 60.0);
    let turn = step.as_ref().and_then(|s| s.turn.as_ref());
    let mut changed: Vec<&String> = turn.map(|t| t.values.iter().map(|(p, _)| p).collect()).unwrap_or_default();
    changed.sort();
    out["mood"] = json!(step.as_ref().map(|s| s.mood.as_str()));
    out["reload"] = json!(turn.map(|t| t.reload));
    out["changed"] = json!(changed);
    out
}

/// #373: deck-core's device-message monitor fed like an adapter feeds it – `messages` ({ at (ms), kind = midi | dmx | osc, … }
/// as protocol/schema.json's `DeviceMsg`) – then read at `read_at` ms (default: the last message's): per protocol the
/// count, the line, the activity and whether the lamp is lit.
fn device_text(i: &Value) -> Value {
    let mut m = DeviceMonitor::new();
    let mut last = 0.0;
    for msg in i.get("messages").and_then(Value::as_array).into_iter().flatten() {
        last = num(msg, "at", 0.0);
        deck_space::devices::push_json(&mut m, msg, last);
    }
    let now = num(i, "read_at", last);
    let mut out = serde_json::Map::new();
    for k in Kind::ALL {
        let activity = m.activity(k, now);
        out.insert(k.name().into(), json!({ "count": m.count(k), "text": m.text(k), "activity": crate::deck::round(activity, 4), "active": activity >= deck_core::devices::LIT }));
    }
    out.insert("rows".into(), json!(m.rows(now).iter().map(|r| r.kind.name()).collect::<Vec<_>>()));
    Value::Object(out)
}

/// #373: deck-core's meters fed like the engine feeds them – `frames` ({ dt (s), peaks }) – then what a page draws: the held
/// peaks, their places on the dB scale, their zones; the limiter's bar for `limiter_db`.
fn meters(i: &Value) -> Value {
    let list = |v: &Value| v.as_array().into_iter().flatten().filter_map(Value::as_f64).map(|x| x as f32).collect::<Vec<f32>>();
    let frames: Vec<&Value> = i.get("frames").and_then(Value::as_array).into_iter().flatten().collect();
    let n = frames.iter().map(|f| list(&f["peaks"]).len()).max().unwrap_or(0);
    let mut m = Meters::new(n);
    for f in &frames {
        m.push(&list(&f["peaks"]), num(f, "dt", 0.0) as f32);
    }
    let r4 = |x: f32| crate::deck::round(f64::from(x), 4);
    let readings: Vec<_> = (0..n).map(|k| m.reading(k)).collect();
    json!({
        "held": readings.iter().map(|r| r4(r.level)).collect::<Vec<_>>(),
        "db": m.held().iter().map(|&x| r4(meters::level_db(x))).collect::<Vec<_>>(),
        "positions": readings.iter().map(|r| r4(r.position)).collect::<Vec<_>>(),
        "zones": readings.iter().map(|r| r.zone.name()).collect::<Vec<_>>(),
        "limiter_bar": r4(meters::limiter_bar(num(i, "limiter_db", 0.0) as f32)),
    })
}

/// #376: deck-space's fingers fed like an adapter feeds them – `events` ([id, phase, x, y], phase 0 down · 1 moved · 2 up:
/// the page's pointer events and winit's touches as the stage takes them) – what the stage did: the acts in order, the
/// pinch's zoom steps and the camera's distance factor (`ZOOM_STEP` to their power), which finger drives at the end.
fn gesture(i: &Value) -> Value {
    let mut fingers = Fingers::new();
    let (mut acts, mut steps) = (Vec::new(), 0.0f32);
    for e in i.get("events").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_array) {
        let n = |k: usize| e.get(k).and_then(Value::as_f64).unwrap_or(0.0);
        match fingers.event(n(0) as u64, Touch::from_code(n(1) as u32), n(2) as f32, n(3) as f32) {
            Some(Act::Press(..)) => acts.push("press"),
            Some(Act::Drag(..)) => acts.push("drag"),
            Some(Act::Lift(..)) => acts.push("lift"),
            Some(Act::Pinch(s)) => {
                steps += s;
                acts.push("pinch");
            }
            None => {}
        }
    }
    let r4 = |x: f32| crate::deck::round(f64::from(x), 4);
    json!({ "acts": acts, "zoom_steps": r4(steps), "camera_factor": r4(ZOOM_STEP.powf(steps)), "step": r4(ZOOM_STEP), "driver": fingers.driver(), "touching": fingers.touching() })
}

/// #371: deck-space's push machine through a scripted push (push.rs `script`: the push, the deck's quality, the API's
/// and the CDN's replies) – the URL it asked, every line an adapter reports in order, and the last answer.
fn sync(i: &Value) -> Value {
    let script: push::Script = match serde_json::from_value(i.clone()) {
        Ok(s) => s,
        Err(e) => return json!({ "error": e.to_string() }),
    };
    let calls = push::script(&script, "https://api.test/api", "https://cdn.test/");
    let of = |name: &'static str| calls.iter().filter(move |c| c.name == name).map(|c| c.answer.clone());
    let lines: Vec<Value> = of("line").collect();
    let fetched: Vec<Value> = of("next_fetch").filter_map(|a| a.get(1).cloned()).collect();
    let last = of("answer").next_back().unwrap_or(Value::Null);
    json!({
        "url": calls[0].answer, "fetched": fetched, "lines": lines, "push_line": lines.last(), "state": last["state"],
        "done": last["done"], "total": last["total"], "bytes": last["bytes"], "ready": last["ready"], "missing": last["missing"], "why": last["why"]
    })
}

/// #366: deck-space's relay client through a scripted link (relay.rs `script`: how it joins, the socket's events) – what
/// an adapter did: the kinds it sent in order, the pings, the backoff waits, when it was welcomed, how often it dialled,
/// every state the status went through.
fn relay_join(i: &Value) -> Value {
    let script: relay::Script = match serde_json::from_value(i.clone()) {
        Ok(s) => s,
        Err(e) => return json!({ "error": e.to_string() }),
    };
    let turns = match relay::script(&script) {
        Ok(t) => t,
        Err(e) => return json!({ "error": e }),
    };
    let outs = || turns.iter().flat_map(|t| t.outs.iter().map(move |o| (t.at, o)));
    let sent: Vec<String> = outs()
        .filter_map(|(_, o)| if let relay::Out::Send(s) = o { serde_json::from_str::<Value>(s).ok()?["kind"].as_str().map(String::from) } else { None })
        .collect();
    let waits: Vec<u32> = outs().filter_map(|(_, o)| if let relay::Out::Status(relay::Status { wait: Some(w), .. }) = o { Some(*w) } else { None }).collect();
    let joined = outs().find_map(|(at, o)| matches!(o, relay::Out::Joined { .. }).then_some(at));
    let dials = outs().filter(|(_, o)| matches!(o, relay::Out::Dial(_))).count();
    let states: Vec<Value> = outs().filter_map(|(_, o)| if let relay::Out::Status(s) = o { serde_json::to_value(s.state).ok() } else { None }).collect();
    json!({ "pings": sent.iter().filter(|k| *k == "ping").count(), "sent": sent, "backoff_s": waits, "joined_at_s": joined, "dials": dials, "states": states })
}

/// #556: a deck's ballot through a scripted link (the relay client's script: `join`, `steps` – `open`, `message`, … as
/// `relay_join` takes them) with the deck's own steps between: `draw` (the ballot is painted for a `size` screen in
/// `locale`, as a deck's frame does: what the layer says, none when nothing shows), `input` (`up`, `down`, `enter` – a
/// key or a pad's button as the menu's adapter names it) and `press` (an option by its place in the list, where it was
/// painted). What the ballot answers is done as a deck does it: a cast goes to the relay client. The answer: `drew` (a
/// list of texts per `draw`), `mine` (this deck's option's label per `draw`, "" = none), `took` (per input: was it the
/// ballot's), `sent` (the kinds the client sent), `casts` (the options it cast).
fn ballot(i: &Value) -> Value {
    use deck_ui::ballot::Page;
    use deck_ui::live::Do;
    use deck_ui::menu::Input;
    let join: relay::Options = match serde_json::from_value(i["join"].clone()) {
        Ok(o) => o,
        Err(e) => return json!({ "error": e.to_string() }),
    };
    let steps: Vec<relay::Step> = match serde_json::from_value(i["steps"].clone()) {
        Ok(s) => s,
        Err(e) => return json!({ "error": e.to_string() }),
    };
    let locale = i["locale"].as_str().unwrap_or("en");
    let size = (i["size"][0].as_f64().unwrap_or(1280.0) as f32, i["size"][1].as_f64().unwrap_or(720.0) as f32);
    let mut c = match relay::Client::new(join) {
        Ok(c) => c,
        Err(e) => return json!({ "error": e }),
    };
    let mut page = Page::default();
    let (mut drew, mut mine, mut took, mut outs) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    // the picture a deck's frame has on its stage: kept between draws (the page says only what changed)
    let mut shown: Vec<String> = Vec::new();
    c.start(0.0);
    outs.extend(c.take());
    for st in &steps {
        let now = st.at * 1000.0;
        while let Some(at) = c.next_wake().filter(|&at| at <= now) {
            c.tick(at);
            outs.extend(c.take());
        }
        let view = c.ballot().view(now, locale);
        let input = |name: &str| match name {
            "up" => Some(Input::Up),
            "down" => Some(Input::Down),
            "enter" => Some(Input::Enter),
            _ => None,
        };
        let pressed = match st.what.as_str() {
            "draw" => {
                if let Some(layer) = page.paint(view.as_ref(), size, 0.6) {
                    shown = layer.map(|l| l.list.texts().into_iter().map(String::from).collect()).unwrap_or_default();
                }
                drew.push(shown.clone());
                mine.push(view.as_ref().and_then(|v| v.choices.iter().find(|c| c.mine)).map(|c| c.label.clone()).unwrap_or_default());
                None
            }
            "input" => match input(st.with.as_str().unwrap_or_default()) {
                Some(i) => Some(i),
                None => return json!({ "error": format!("input {}: up, down or enter", st.with) }),
            },
            "press" => {
                let (x, y) = st.with.as_u64().and_then(|o| page.at(o as usize)).unwrap_or((-1.0, -1.0));
                Some(Input::Press(x, y))
            }
            _ => {
                if let Err(e) = relay::step(&mut c, now, st) {
                    return json!({ "error": e });
                }
                None
            }
        };
        if let Some(i) = pressed {
            let (was, did) = page.input(i, view.as_ref());
            took.push(was);
            if let Some(Do::Cast(option)) = did {
                c.vote_cast(option as i64);
            }
        }
        outs.extend(c.take());
    }
    let sent: Vec<Value> = outs.iter().filter_map(|o| if let relay::Out::Send(s) = o { serde_json::from_str::<Value>(s).ok() } else { None }).collect();
    json!({
        "drew": drew,
        "mine": mine,
        "took": took,
        "sent": sent.iter().filter_map(|e| e["kind"].as_str()).collect::<Vec<_>>(),
        "casts": sent.iter().filter(|e| e["kind"] == "vote.cast").map(|e| e["p"]["option"].clone()).collect::<Vec<_>>(),
    })
}

/// #375: deck-space's option lists as the browser's sheet gets them (`options_json`, the one place they exist – native's F4
/// page reads the same constants): levels with their labels, fps caps, scales, heights, pixel ratios, light and size limits.
fn quality_options() -> Value {
    serde_json::from_str(&quality::options_json()).unwrap_or(Value::Null)
}

/// #408: a code rig as the core takes it (T1 of #314) – the core rig `core` with `policy` (its mood tables dropped
/// unless `keep_moods`) and the policy module's descriptor `module`: the validator's answer (validate.rs, what the build
/// service's POST /validate runs: problems, warnings), then, when valid, what it plays – the nodes, the policy's kind,
/// its cables (the wiring's links out of it), the preset choices, the streamed paths, the knobs – and its face
/// (Rig::describe: each target resolved, the inputs the policy drives).
fn code_rig(i: &Value) -> Value {
    let subject = i["core"].as_str().unwrap_or_default();
    let b = match code_bundle(i) {
        Ok(b) => b,
        Err(e) => return e,
    };
    let request = Request {
        kind: "rigs".into(),
        id: subject.into(),
        document: by_value(&b.rig),
        instruments: b.instruments.iter().map(by_value).collect(),
        presets: b.presets.iter().map(by_value).collect(),
        modules: b.modules.iter().map(by_value).collect(),
        ..Default::default()
    };
    let answer = match request.answer() {
        Ok(a) => a,
        Err(e) => return json!({ "error": e }),
    };
    let mut out = json!({ "problems": answer.problems, "problem": answer.problems.first().cloned().unwrap_or_default(), "warnings": answer.warnings });
    if !answer.problems.is_empty() {
        return out;
    }
    let (p, face) = match (b.play(None, None), b.rig.describe(&b.library())) {
        (Ok(p), Ok(f)) => (p, f),
        (Err(e), _) | (_, Err(e)) => return json!({ "error": format!("{e:#}") }),
    };
    let w = p.wiring().unwrap_or_else(|e| Wiring::of_error(&e));
    let mut cables: Vec<String> = w.links.iter().filter(|l| w.nodes[l.from].id == policy::NODE).map(|l| format!("{} → {}.{}", l.value, w.nodes[l.to].id, l.input)).collect();
    cables.sort();
    let presets: serde_json::Map<String, Value> = p.presets.iter().map(|c| (c.track.clone(), json!(c.choices))).collect();
    let targets: Vec<String> = face.policy.iter().flat_map(|f| &f.targets).map(|t| match &t.resolved {
        Resolved::Input { input } | Resolved::Strip { input } => format!("{} → {input}", t.path),
        Resolved::Preset { track, .. } => format!("{} → preset of {track}", t.path),
    }).collect();
    let mut driven: Vec<&str> = face.tracks.iter().flat_map(|t| &t.addressable).filter(|a| a.driven.is_some()).map(|a| a.path.as_str()).collect();
    driven.sort();
    out["nodes"] = json!(p.nodes.iter().map(|n| &n.id).collect::<Vec<_>>());
    out["kind"] = json!(p.nodes.iter().find(|n| n.id == policy::NODE).map(|n| &n.kind));
    out["cables"] = json!(cables);
    out["presets"] = Value::Object(presets);
    out["streamed"] = json!(p.streamed.iter().map(|(s, _)| s).collect::<Vec<_>>());
    out["knobs"] = json!(p.knobs.iter().map(|k| &k.path).collect::<Vec<_>>());
    out["targets"] = json!(targets);
    out["driven"] = json!(driven);
    out
}

/// #430: a rig of tracks and event cables as the core answers it (the headless host has no module runtime – #290 – so the
/// sound is deck-native's tests/modules.rs): the document's problems, the played scene's event cables, the event inputs no
/// cable reaches (they hear nothing), the tracks' strips, the silent tracks, the world nodes' filters (`rig`, `instrument`,
/// `module` as the bundle's documents).
/// #734: MIDI messages on their inputs (`messages`: `at` seconds, `port`, `bytes`) through deck-events' MIDI adapter, one
/// per input, and the `world` node's port and channel (deck-space world.rs) as the event host lets them through: the live
/// events in order (a key down plays at once, held; its key up ends it) and their recorded form (deck-events' Recorder).
/// The sound of it is deck-native's tests/modules.rs (no module runtime here, #290).
fn midi_notes(i: &Value) -> Value {
    use deck_events::adapters::midi::{Midi, Recorder};
    use deck_events::{Names, Time};
    use deck_space::world::World;
    let params = i.get("world").cloned().map(serde_json::from_value::<toml::Table>).transpose();
    let world = match params.map_err(|e| e.to_string()).and_then(|p| World::read("world", &p.unwrap_or_default()).map_err(|e| format!("{e:#}"))) {
        Ok(w) => w,
        Err(e) => return json!({ "problem": e }),
    };
    let mut names = Names::new();
    let mut recorder = Recorder::new(&mut names);
    let key = |names: &mut Names, k: &str| names.key(k).expect("a plain word");
    let (port_key, ch_key, note_key) = (key(&mut names, "port"), key(&mut names, "ch"), key(&mut names, "note"));
    let secs = |t: Time| match t {
        Time::Seconds(s) => s,
        _ => f64::NAN,
    };
    let mut inputs: Vec<Midi> = Vec::new();
    let (mut heard, mut recorded) = (Vec::new(), Vec::new());
    for m in i.get("messages").and_then(Value::as_array).into_iter().flatten() {
        let port = num(m, "port", 1.0) as usize;
        while inputs.len() < port {
            inputs.push(Midi::new(&mut names, None, inputs.len() as u8 + 1));
        }
        let bytes: Vec<u8> = m.get("bytes").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_u64).map(|b| b as u8).collect();
        let mut out = Vec::new();
        inputs[port.max(1) - 1].feed(&bytes, num(m, "at", 0.0), &mut out);
        for e in out.iter().filter(|e| world.filter.passes(e.props.get(port_key), e.props.get(ch_key))) {
            heard.push(format!("{:.3} {} {}", secs(e.start), names.name(e.name), e.props.get(note_key).unwrap_or(f32::NAN)));
            recorder.take(e, &mut recorded);
        }
    }
    let recorded: Vec<Value> = recorded.iter().map(|e| json!({ "note": e.props.get(note_key), "start": secs(e.start), "dur": e.dur.map(secs) })).collect();
    json!({ "heard": heard, "recorded": recorded })
}

fn event_rig(i: &Value) -> Value {
    let b: Bundle = match serde_json::from_value(i.clone()) {
        Ok(b) => b,
        Err(e) => return json!({ "error": format!("{e:#}") }),
    };
    let request = Request {
        kind: "rigs".into(),
        id: b.rig.subject.clone(),
        document: by_value(&b.rig),
        instruments: b.instruments.iter().map(by_value).collect(),
        presets: b.presets.iter().map(by_value).collect(),
        modules: b.modules.iter().map(by_value).collect(),
        ..Default::default()
    };
    let answer = match request.answer() {
        Ok(a) => a,
        Err(e) => return json!({ "error": e }),
    };
    let mut out = json!({ "problems": answer.problems, "problem": answer.problems.first().cloned().unwrap_or_default() });
    if !answer.problems.is_empty() {
        return out;
    }
    let p = match b.play(None, None) {
        Ok(p) => p,
        Err(e) => return json!({ "error": format!("{e:#}") }),
    };
    let w = p.wiring().unwrap_or_else(|e| Wiring::of_error(&e));
    let mut cables: Vec<String> = w.links.iter().filter(|l| l.ty == "event").map(|l| format!("{}.{} → {}.{}", w.nodes[l.from].id, l.out, w.nodes[l.to].id, l.input)).collect();
    cables.sort();
    let mut deaf: Vec<String> = w.nodes.iter().enumerate().flat_map(|(n, node)| {
        node.inputs.iter().filter(|p| p.ty == "event" && !w.links.iter().any(|l| l.to == n && l.input == p.name)).map(|p| format!("{}.{}", node.id, p.name)).collect::<Vec<_>>()
    }).collect();
    deaf.sort();
    let strips: Vec<String> = p.links.iter().filter(|l| l.to.starts_with("mix")).map(|l| l.from.clone()).collect();
    let silent: Vec<&str> = b.rig.tracks.iter().filter(|t| b.instruments.iter().any(|ins| ins.id == t.instrument && ins.out.is_none())).map(|t| t.id.as_str()).collect();
    let world: serde_json::Map<String, Value> = w.nodes.iter().filter_map(|n| n.world.as_ref().map(|s| (n.id.clone(), serde_json::to_value(s).unwrap_or(Value::Null)))).collect();
    out["cables"] = json!(cables);
    out["deaf"] = json!(deaf);
    out["strips"] = json!(strips);
    out["silent"] = json!(silent);
    out["world"] = Value::Object(world);
    out
}

/// the core rig `core` as a code rig: `policy` (its mood tables dropped unless `keep_moods`) and the policy module's
/// descriptor `module`
fn code_bundle(i: &Value) -> Result<Bundle, Value> {
    let subject = i["core"].as_str().unwrap_or_default();
    let mut b = match Bundle::core(subject) {
        Some(Ok(b)) => b,
        _ => return Err(json!({ "error": format!("no core rig {subject}") })),
    };
    if !i["keep_moods"].as_bool().unwrap_or(false) {
        b.rig.moods.clear();
    }
    let parsed = serde_json::from_value(i["policy"].clone()).map(|p| b.rig.policy = Some(p)).and_then(|_| match i.get("module") {
        Some(m) => serde_json::from_value(m.clone()).map(|d| b.modules = vec![d]),
        None => Ok(()),
    });
    parsed.map(|_| b).map_err(|e| json!({ "error": e.to_string() }))
}

/// #410 (T3 of #314): the deck playing a code rig (`code_bundle`) beside the declarative core rig, fed like an adapter
/// feeds it (`Deck::frame`): for each of `moods` the mood's frame, then a frame with the policy's preset outputs as the
/// engine would stream them (`outputs.<mood>`, in `paths`' order – a stand-in: this host runs no module). What it did: the
/// paths it reads, the inputs the policy owns, the voice's preset per mood, the moods whose choice replayed the rig,
/// whether every track plays the tables' preset in every mood and whether a turn ever moved an owned input.
fn code_rig_deck(i: &Value) -> Value {
    let b = match code_bundle(i) {
        Ok(b) => b,
        Err(e) => return e,
    };
    let (mut code, mut tables) = (Deck::new(), Deck::new());
    if let Err(e) = code.play(Some(b), "") {
        return json!({ "error": format!("{e:#}") });
    }
    tables.play_core(i["core"].as_str().unwrap_or_default(), "");
    let paths: Vec<String> = code.preset_paths().map(String::from).collect();
    let owned = code.played().owned.clone();
    let plays = |d: &Deck| d.played().tracks.iter().map(|t| (t.track.clone(), t.preset.clone())).collect::<Vec<_>>();
    let (mut presets, mut chose, mut same, mut moved) = (serde_json::Map::new(), Vec::new(), true, false);
    for mood in i["moods"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        tables.ladder.pin(Some(mood));
        tables.step(0.0, 0.0, false, 0.0, 1.0 / 60.0);
        // the platforms' one call: the mood's frame with the outputs as heard (the frame after it: the policy hears late)
        code.ladder.pin(Some(mood));
        let heard: Vec<f32> = i["outputs"][mood].as_array().into_iter().flatten().filter_map(Value::as_f64).map(|x| x as f32).collect();
        for h in [&[][..], &heard] {
            if let Some(t) = code.frame(0.0, 0.0, false, 0.0, 1.0 / 60.0, h).and_then(|s| s.turn) {
                if t.why == Why::Preset {
                    chose.push(mood.to_string());
                }
                moved |= t.values.iter().any(|(p, _)| owned.contains(p));
            }
        }
        same &= plays(&code) == plays(&tables);
        let voice = code.played().tracks.iter().find(|t| t.track == "voice").and_then(|t| t.preset.clone());
        presets.insert(mood.to_string(), json!(voice));
    }
    json!({ "paths": paths, "owned": owned, "presets": presets, "chose": chose, "same_as_tables": same, "owned_moved": moved })
}

/// a document as the validate request carries it (by value)
fn by_value<T: serde::Serialize>(x: &T) -> Value {
    serde_json::to_value(x).unwrap_or(Value::Null)
}

/// #369: deck-space's controls over one knob (`min`, `max`, `log`) as a page hands it in – its value at `position`, that
/// value dragged by `drag_px` over `range_px` (`fine`); a gamepad's left stick out to each of `pad` (its x) – whether the
/// stick is down after each poll.
fn knob(i: &Value) -> Value {
    let k = Slider { path: "k.v".into(), min: num(i, "min", 0.0) as f32, max: num(i, "max", 1.0) as f32, value: f32::NAN, log: i["log"].as_bool().unwrap_or(false), label: String::new() };
    let mut c = Controls::new::<&str>(&[]);
    c.set_knobs(&[k], None);
    let value = c.value("k.v", num(i, "position", 0.0) as f32);
    let fine = i["fine"].as_bool().unwrap_or(false);
    let dragged = value.and_then(|v| c.turn("k.v", v, num(i, "drag_px", 0.0) as f32, num(i, "range_px", 1.0) as f32, fine));
    let mut pad = Pad::default();
    let pressed: Vec<bool> = i["pad"].as_array().into_iter().flatten().filter_map(Value::as_f64).map(|x| (pad.poll(&[x as f32], &[]), pad.is_down(0)).1).collect();
    let r4 = |x: Option<f32>| x.map(|x| crate::deck::round(f64::from(x), 4));
    json!({ "value": r4(value), "dragged": r4(dragged), "pressed": pressed })
}
