//! A world node (#430, research/EVENTS-VS-PARAMS.md §5): a source from outside a rig as a node of its graph, with ordinary
//! event outputs, cabled like a module's. It holds the name filter (`listen`) – the one place a document names a world
//! event. Module to module there are only cables; an event input with no cable hears nothing.
//!
//! Sources now, the others (carrier bag, VN state) are later tickets:
//! - `canvas` – a loaded sound track’s start/refusal notifications, scoped to this engine
//! - `hand` – the GUI play control, with no address or subscription
//! - `midi` – the MIDI adapter's events through the dispatcher, `listen = ["midi.note"]` (a live note's `midi.note_off`
//!   rides with it); `port` (the input, 1 …) and `channel` (1–16, or `"omni"`) say what it hears, both open when unset
//! - `motion` – the motion adapter's rate-capped device shake as `motion.shake`; the continuous values stay control
//!   sources (`motion:tilt.x` and its kin), not events
//! - `camera` – the camera adapter's rate-capped blink as `face.blink`; the continuous expressions, head pose and the
//!   frame's motion/luma stay control sources (`face:jawOpen`, `frame:motion` and their kin), not events
//! - `dmx` – a DMX input channel (1–512): its newest level on `value`, crossings of `threshold` as `dmx.cross` on
//!   `events`; `universe` is only the spore's suggestion to the device layer's routing, never address grammar
//! - `target` – one found, lost or tap event from a specific target in a deck scene
//! - `generator` – the deck-events patch in its `patch` table run by the node itself (the engine's `Host`), its notes
//!   going down its cables and nowhere else, so two generators stay apart; `listen` names what leaves it (`music.note`)
//! - `far` – another scene, character, rig or deck, named by its `address` (rig/address.rs: a place before the leaf,
//!   `character:catpope/analog:seq.notes`, or absolute `/deck:left/scene:nave/…`; #432, owner: reach is wide from the
//!   start). The deck's link asks the named deck over the relay and feeds what it sends into the cable's ring (far.rs,
//!   #442); the wiring and the validator list that it plays only while that deck is in the session. `listen` names
//!   what it lets through. The node's `value` output (#1159) carries the addressed control's newest value – a far
//!   node used for the value alone may leave `listen` empty.
use crate::graph::Node;
use crate::rig::address::Address;
use crate::scene_targets::TargetListener;
use anyhow::{anyhow, bail, Result};
use deck_events::patch::{NoteNames, Patch};
use deck_events::Names;
pub use protocol::canvas_events;

/// What a far source's holder may be from the toon's address book (#477; owner 2026-11-10: an address is real only where a
/// receiver of that type exists): the kinds a deck answers as a holder today – far.rs `offers` matches a `character` or an
/// `item` place against the subject the deck plays. No receiver takes a location yet; a persona or a look is no place in an
/// address (address.rs `Place`); chapters, groups and variables are the creator's references, not addresses.
pub const FAR_HOLDERS: [protocol::address_book::AddressKind; 2] = {
    use protocol::address_book::AddressKind::*;
    [Character, Item]
};

/// The event emitted by an addressless GUI spore.
pub const HAND_START: &str = NOTE_NAMES[0];

/// the names a note comes as: the generators' `music.note`, the MIDI adapter's `midi.note` – a note is a note on any cable
pub const NOTE_NAMES: [&str; 2] = ["music.note", "midi.note"];

/// the end of a live note (one with no length): it goes wherever the note goes
pub const NOTE_OFF: &str = deck_events::adapters::midi::NOTE_OFF;

pub fn is_note(name: &str) -> bool {
    NOTE_NAMES.contains(&name)
}

/// whether an event port sending `sends` can reach one taking `takes`: a name in common, or notes on both sides
pub fn shares_a_name(sends: &[String], takes: &[String]) -> bool {
    sends.iter().any(|s| takes.contains(s)) || (sends.iter().any(|s| is_note(s)) && takes.iter().any(|t| is_note(t)))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// A local press on this node. It has no transport address or subscription.
    Hand,
    /// A sound canvas in this loaded rig. Its notifications never enter a relay table.
    Canvas(String),
    Midi,
    /// the motion adapter's rate-capped device events
    Motion,
    /// the camera adapter's rate-capped blink; U7 fixed the node's vocabulary, U12 feeds it (the native deck's helper
    /// through engine's one writer, a headless deck's `camera_input`, the browser's worker through the page)
    Camera,
    Generator,
    /// a DMX input channel: `channel` 1…512, `universe` the device-layer routing this spore suggests (never address
    /// grammar, owner 2026-12-08), `threshold` the DMX level whose crossings are `dmx.cross` events
    Dmx { channel: u16, universe: Option<u16>, threshold: u8 },
    Target(TargetListener),
    /// another place's events (#432), carried over the relay by the deck's link (far.rs, #442)
    Far(Address),
}

/// Which MIDI input and channel a MIDI world node hears; None = any (omni). For a DMX world node the DMX fields carry
/// its universe suggestion, channel and threshold so the event host lets only its own crossings through.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Filter {
    /// the input, 1 = the first
    pub port: Option<u8>,
    /// 1–16
    pub channel: Option<u8>,
    /// the routed universe a DMX spore suggests; None = no suggestion
    pub universe: Option<u16>,
    /// a DMX channel, 1…512
    pub dmx_channel: Option<u16>,
    /// the crossing threshold this spore listens to
    pub threshold: Option<u8>,
}

impl Filter {
    /// whether an event from `port` (1 …) on `ch` (0–15, as the adapter gives it) passes; an event that lacks one passes
    /// only where the filter is open
    pub fn passes(&self, port: Option<f32>, ch: Option<f32>) -> bool {
        let fits = |want: Option<u8>, got: Option<f32>| want.is_none_or(|w| got == Some(f32::from(w)));
        fits(self.port, port) && fits(self.channel, ch.map(|c| c + 1.0))
    }

    /// whether a `dmx.cross` event belongs to this node's channel, universe suggestion and threshold. With no DMX
    /// channel in the filter (MIDI, hand, far) every event passes this half.
    pub fn passes_dmx(&self, universe: Option<f32>, ch: Option<f32>, threshold: Option<f32>) -> bool {
        let Some(want_ch) = self.dmx_channel else { return true };
        let fits = |want: Option<u16>, got: Option<f32>| want.is_none_or(|w| got == Some(f32::from(w)));
        fits(self.universe, universe)
            && ch == Some(f32::from(want_ch))
            && self.threshold.is_none_or(|w| threshold == Some(f32::from(w)))
    }
}

/// A world node's meaning: where its events come from, its name filter, and for MIDI its port and channel.
#[derive(Debug, Clone, PartialEq)]
pub struct World {
    pub source: Source,
    pub listen: Vec<String>,
    pub filter: Filter,
}

/// what a sound canvas can publish of `canvas_events`: it makes no result and has no pick
pub const SOUND_LIFECYCLE: [&str; 2] = [canvas_events::STARTED, canvas_events::REFUSED];
/// the one event a motion world node sends
pub const MOTION_EVENTS: [&str; 1] = [deck_events::adapters::motion::SHAKE];
/// the one event a camera world node sends
pub const CAMERA_EVENTS: [&str; 1] = [deck_events::adapters::camera::BLINK];
/// A camera spore's sensor. Older camera world nodes can listen to blink without choosing one.
pub(crate) const CAMERA_SENSOR: &str = "sensor";

pub(crate) fn camera_sensor(name: &str) -> Option<deck_module::Sensor> {
    deck_module::Sensor::from_name(name).filter(|sensor| {
        matches!(sensor, deck_module::Sensor::CameraFace | deck_module::Sensor::CameraMotion)
    })
}

/// Set by the rig compiler from track membership, including tracks with underscores.
pub const CANVAS_TRACK: &str = "_canvas_track";

/// The transitions this particular sound node can report on its owner's track.
pub fn sound_events(kind: &str, params: &toml::Table) -> &'static [&'static str] {
    if kind == "events" && params.get("start").and_then(|v| v.as_str()).is_some() {
        &SOUND_LIFECYCLE
    } else if kind == "world" && params.get("source").and_then(|v| v.as_str()) == Some("motion") {
        &MOTION_EVENTS
    } else if kind == "world" && params.get("source").and_then(|v| v.as_str()) == Some("camera") {
        &CAMERA_EVENTS
    } else if kind == "world" && matches!(params.get("source").and_then(|v| v.as_str()), Some("hand" | "midi" | "canvas")) {
        &[canvas_events::REFUSED]
    } else {
        &[]
    }
}

impl World {
    pub fn local_note_start(&self) -> bool {
        matches!(self.source, Source::Hand | Source::Canvas(_) | Source::Target(_))
            || (self.source == Source::Midi && self.listen.iter().any(|name| name == "midi.note"))
            || (self.source == Source::Motion && self.listen.iter().any(|name| name == deck_events::adapters::motion::SHAKE))
            || (self.source == Source::Camera && self.listen.iter().any(|name| name == deck_events::adapters::camera::BLINK))
    }

    /// `node`'s world params, checked: a known `source`, a `listen` of valid names that this source can send, a
    /// generator's `patch` that builds, a far source's `address` that parses and names a place
    pub fn of(node: &Node) -> Result<World> {
        World::read(&node.id, &node.params)
    }

    /// `of` from a document's node (its id and params), before it is a graph node
    pub fn read(id: &str, params: &toml::Table) -> Result<World> {
        let at = |what: String| anyhow!("world node '{id}': {what}");
        let str = |key: &str| params.get(key).and_then(|v| v.as_str());
        let source = match str("source") {
            Some("hand") => Source::Hand,
            Some("canvas") => {
                let track = str("address").and_then(|a| a.strip_prefix("track:"))
                    .ok_or_else(|| at("a canvas listener needs a local track:<id> address".into()))?;
                crate::rig::address::word(track, "canvas track").map_err(at)?;
                Source::Canvas(track.into())
            }
            Some("midi") => Source::Midi,
            Some("motion") => Source::Motion,
            Some("camera") => Source::Camera,
            Some("dmx") => {
                let channel = integer(params, "channel", 1, 512).map_err(at)?
                    .ok_or_else(|| at("a DMX source needs its `channel` (1…512)".into()))? as u16;
                let universe = integer(params, "universe", 0, i64::from(protocol::artnet::MAX_UNIVERSE)).map_err(at)?.map(|n| n as u16);
                let threshold = integer(params, "threshold", 0, 255).map_err(at)?.unwrap_or(128) as u8;
                Source::Dmx { channel, universe, threshold }
            }
            Some("target") => {
                let address = str("address").ok_or_else(|| at("a target source needs a scene target event address".into()))?;
                Source::Target(TargetListener::from_rig_address(address).map_err(at)?)
            }
            Some("generator") => Source::Generator,
            Some("far") => match str("address") {
                Some(text) => {
                    let a = Address::parse(text).map_err(|e| at(format!("`address` '{text}': {e}")))?;
                    if a.is_relative() {
                        return Err(at(format!("`address` '{text}' names no place – a far source is another scene, character, rig or deck (character:<id>/<track>:<node>.<port>, /deck:<id>/scene:<id>/…); inside the rig a cable joins the ports")));
                    }
                    Source::Far(a)
                }
                None => return Err(at("a far source needs an `address` (character:<id>/<track>:<node>.<port>, /deck:<id>/scene:<id>/…)".into())),
            },
            Some(other) => return Err(at(format!("unknown source '{other}' (hand, midi, motion, camera, dmx, target, generator, far, canvas)"))),
            None => return Err(at("it needs a `source` (hand, midi, motion, camera, dmx, target, generator, far, canvas)".into())),
        };
        let listen: Vec<String> = match params.get("listen") {
            Some(toml::Value::Array(a)) => a.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect(),
            _ => Vec::new(),
        };
        // #1159: a far or DMX node used for its `value` output alone lets no events through – `listen` may stay empty
        if listen.is_empty() && !matches!(source, Source::Far(_) | Source::Dmx { .. }) {
            return Err(at("it needs a `listen`: the names it lets through".into()));
        }
        let mut names = Names::new();
        for n in &listen {
            names.event(n).map_err(|e| at(format!("`listen` names '{n}': {e:?}")))?;
        }
        let port = number(params, "port", "any", 1, u8::MAX).map_err(at)?;
        if source != Source::Midi && port.is_some() {
            bail!("world node '{id}': `port` is a MIDI source's");
        }
        let midi_channel = match source {
            Source::Midi => number(params, "channel", "omni", 1, 16).map_err(at)?,
            Source::Dmx { .. } => None,
            _ if params.contains_key("channel") => bail!("world node '{id}': `channel` belongs to a MIDI or DMX source"),
            _ => None,
        };
        let mut filter = Filter { port, channel: midi_channel, ..Filter::default() };
        if let Source::Dmx { channel, universe, threshold } = &source {
            filter.universe = *universe;
            filter.dmx_channel = Some(*channel);
            filter.threshold = Some(*threshold);
        }
        match source {
            Source::Canvas(_) => {
                if listen.len() != 1 || !SOUND_LIFECYCLE.contains(&listen[0].as_str()) {
                    bail!("world node '{id}': this sound canvas publishes {}", SOUND_LIFECYCLE.join(" and "));
                }
            }
            Source::Hand => {
                if listen != [HAND_START] || params.contains_key("address") {
                    bail!("world node '{id}': By hand has no address and sends {HAND_START}");
                }
            }
            Source::Midi => {
                if let Some(n) = listen.iter().find(|n| !n.starts_with("midi.")) {
                    bail!("world node '{id}': MIDI sends midi.* names, not '{n}'");
                }
            }
            Source::Motion => {
                if listen != [deck_events::adapters::motion::SHAKE] {
                    bail!("world node '{id}': motion sends {}, not {}", deck_events::adapters::motion::SHAKE, listen.join(", "));
                }
            }
            Source::Camera => {
                if params.contains_key(CAMERA_SENSOR) && str(CAMERA_SENSOR).and_then(camera_sensor).is_none() {
                    bail!("world node '{id}': the camera sensor must be {} or {}",
                        deck_module::Sensor::CameraFace.name(), deck_module::Sensor::CameraMotion.name());
                }
                if listen != [deck_events::adapters::camera::BLINK] {
                    bail!("world node '{id}': the camera sends {}, not {}", deck_events::adapters::camera::BLINK, listen.join(", "));
                }
            }
            Source::Dmx { .. } => {
                if let Some(n) = listen.iter().find(|n| n.as_str() != deck_events::adapters::dmx::CROSS) {
                    bail!("world node '{id}': DMX sends {}, not '{n}'", deck_events::adapters::dmx::CROSS);
                }
            }
            Source::Target(ref listener) => {
                if listen != [listener.on.event_name()] {
                    bail!("world node '{id}': the target address names {}", listener.on.event_name());
                }
            }
            Source::Generator => {
                if listen != ["music.note"] {
                    bail!("world node '{id}': a generator sends music.note, so `listen` is [\"music.note\"]");
                }
                let Some(table) = params.get("patch").and_then(|p| p.as_table()) else {
                    bail!("world node '{id}': a generator needs a `patch` table (`generator`, `edge`, `out`)")
                };
                let notes = NoteNames::new(&mut names);
                Patch::from_table(table).and_then(|p| p.build(notes, &mut names).map(|_| ())).map_err(|e| at(format!("its patch: {e}")))?;
            }
            // what a far place sends is its own business; the filter says what this node lets through
            Source::Far(_) => {}
        }
        Ok(World { source, listen, filter })
    }
}

/// `key` as a whole number in `min ..= max`, or None when unset
fn integer(params: &toml::Table, key: &str, min: i64, max: i64) -> std::result::Result<Option<i64>, String> {
    match params.get(key) {
        None => Ok(None),
        Some(toml::Value::Integer(n)) if (min..=max).contains(n) => Ok(Some(*n)),
        Some(v) => Err(format!("`{key}` is {min}–{max}, not {v}")),
    }
}

/// `key` as a whole number in `min ..= max`, or None when unset or the word `open`
fn number(params: &toml::Table, key: &str, open: &str, min: u8, max: u8) -> std::result::Result<Option<u8>, String> {
    match params.get(key) {
        None => Ok(None),
        Some(toml::Value::String(s)) if s == open => Ok(None),
        Some(toml::Value::Integer(n)) if (i64::from(min)..=i64::from(max)).contains(n) => Ok(Some(*n as u8)),
        Some(v) => Err(format!("`{key}` is {min}–{max} or \"{open}\", not {v}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::Graph;
    use crate::scene::Scene;

    fn build(text: &str) -> Result<Graph> {
        Graph::build(&Scene::parse(text).unwrap())
    }

    #[test]
    fn a_midi_world_node_holds_its_filter_and_has_one_event_output() {
        let g = build("[[node]]\nid=\"keys\"\nkind=\"world\"\nsource=\"midi\"\nlisten=[\"midi.note\"]\n").unwrap();
        assert_eq!(g.nodes[0].kind.outputs().iter().map(|p| (p.name, p.ty)).collect::<Vec<_>>(), [("events", crate::graph::PortType::Event), ("value", crate::graph::PortType::Control)]);
        assert_eq!(World::of(&g.nodes[0]).unwrap(), World { source: Source::Midi, listen: vec!["midi.note".to_string()], filter: Filter::default() });
    }

    /// #1214 U6: a motion world node is the shake event's vocabulary; continuous tilt stays a control source.
    #[test]
    fn a_motion_world_node_sends_motion_shake_only() {
        let g = build("[[node]]\nid=\"move\"\nkind=\"world\"\nsource=\"motion\"\nlisten=[\"motion.shake\"]\n").unwrap();
        let w = World::of(&g.nodes[0]).unwrap();
        assert_eq!(w.source, Source::Motion);
        assert_eq!(w.listen, ["motion.shake"]);
        assert_eq!(sound_events("world", &g.nodes[0].params), [deck_events::adapters::motion::SHAKE]);
        for name in ["motion.tilt", "motion.turn", "midi.note"] {
            let bad = format!("[[node]]\nid=\"move\"\nkind=\"world\"\nsource=\"motion\"\nlisten=[\"{name}\"]\n");
            let e = build(&bad).unwrap_err().to_string();
            assert!(e.contains("motion sends motion.shake"), "{e}");
        }
    }

    /// #1215 U7: a camera world node is the blink event's vocabulary; the continuous face and frame values stay
    /// control sources, and `face.smile` is an event name the camera never sends.
    #[test]
    fn a_camera_world_node_sends_face_blink_only() {
        let g = build("[[node]]\nid=\"face\"\nkind=\"world\"\nsource=\"camera\"\nlisten=[\"face.blink\"]\n").unwrap();
        let w = World::of(&g.nodes[0]).unwrap();
        assert_eq!(w.source, Source::Camera);
        assert_eq!(w.listen, ["face.blink"]);
        assert!(w.local_note_start(), "a blink is a trigger, so a patch start plays it");
        assert_eq!(sound_events("world", &g.nodes[0].params), CAMERA_EVENTS);
        for name in ["face.smile", "motion.shake", "midi.note"] {
            let bad = format!("[[node]]\nid=\"face\"\nkind=\"world\"\nsource=\"camera\"\nlisten=[\"{name}\"]\n");
            let e = build(&bad).unwrap_err().to_string();
            assert!(e.contains("the camera sends face.blink"), "{e}");
        }
        for sensor in ["\"motion\"", "\"face:jawOpen\"", "1"] {
            let bad = format!("[[node]]\nid=\"face\"\nkind=\"world\"\nsource=\"camera\"\nlisten=[\"face.blink\"]\nsensor={sensor}\n");
            let e = build(&bad).unwrap_err().to_string();
            assert!(e.contains("the camera sensor must be camera.face or camera.motion"), "{e}");
        }
    }

    #[test]
    fn a_world_node_is_refused_with_a_sentence() {
        for (text, says) in [
            ("source=\"radio\"\nlisten=[\"midi.note\"]\n", "unknown source"),
            ("listen=[\"midi.note\"]\n", "needs a `source`"),
            ("source=\"midi\"\n", "needs a `listen`"),
            ("source=\"midi\"\nlisten=[\"story.fx\"]\n", "MIDI sends midi.*"),
            ("source=\"generator\"\nlisten=[\"midi.note\"]\n", "a generator sends music.note"),
            ("source=\"generator\"\nlisten=[\"music.note\"]\n", "needs a `patch`"),
            ("source=\"midi\"\nlisten=[\"midi.note\"]\nchannel=17\n", "`channel` is 1–16 or \"omni\""),
            ("source=\"midi\"\nlisten=[\"midi.note\"]\nport=0\n", "`port` is 1–255 or \"any\""),
            ("source=\"midi\"\nlisten=[\"midi.note\"]\nchannel=\"all\"\n", "`channel` is 1–16"),
            ("source=\"far\"\naddress=\"character:a/b:c.d\"\nlisten=[\"music.note\"]\nchannel=1\n", "`channel` belongs to a MIDI or DMX source"),
        ] {
            let e = build(&format!("[[node]]\nid=\"w\"\nkind=\"world\"\n{text}")).unwrap_err().to_string();
            assert!(e.contains("world node 'w'") && e.contains(says), "{e}");
        }
    }

    /// #432: a far source names a place outside the rig; it builds, and sends nothing until #442 carries it
    #[test]
    fn a_far_world_node_names_a_place_and_builds() {
        let g = build("[[node]]\nid=\"far\"\nkind=\"world\"\nsource=\"far\"\naddress=\"character:catpope/analog:seq.notes\"\nlisten=[\"music.note\"]\n").unwrap();
        let w = World::of(&g.nodes[0]).unwrap();
        assert_eq!(w.source, Source::Far(Address::parse("character:catpope/analog:seq.notes").unwrap()));
        assert_eq!(w.listen, ["music.note"]);
        let absolute = build("[[node]]\nid=\"far\"\nkind=\"world\"\nsource=\"far\"\naddress=\"/deck:left/scene:nave/character:catpope/@energy\"\nlisten=[\"story.cue\"]\n").unwrap();
        assert!(matches!(World::of(&absolute.nodes[0]).unwrap().source, Source::Far(a) if a.absolute));
        // #1159: a far node for its `value` output alone lets no events through – `listen` may stay empty
        let value_only = build("[[node]]\nid=\"far\"\nkind=\"world\"\nsource=\"far\"\naddress=\"/deck:left/scene:nave/character:catpope/cross:lfo.out\"\n").unwrap();
        assert_eq!(World::of(&value_only.nodes[0]).unwrap().listen, Vec::<String>::new());
        for (text, says) in [
            ("source=\"far\"\nlisten=[\"music.note\"]\n", "needs an `address`"),
            ("source=\"far\"\naddress=\"seq.notes\"\nlisten=[\"music.note\"]\n", "names no place"),
            ("source=\"far\"\naddress=\"nave/seq.notes\"\nlisten=[\"music.note\"]\n", "not a place"),
        ] {
            let e = build(&format!("[[node]]\nid=\"w\"\nkind=\"world\"\n{text}")).unwrap_err().to_string();
            assert!(e.contains("world node 'w'") && e.contains(says), "{e}");
        }
    }

    #[test]
    fn a_generator_holds_a_patch_that_builds() {
        let good = "[[node]]\nid=\"g\"\nkind=\"world\"\nsource=\"generator\"\nlisten=[\"music.note\"]\npatch = { out = \"w.notes\", generator = [{ id = \"w\", kind = \"random_walk\", seed = 3 }] }\n";
        assert_eq!(World::of(&build(good).unwrap().nodes[0]).unwrap().source, Source::Generator);
        let bad = good.replace("w.notes", "nobody.notes");
        assert!(build(&bad).unwrap_err().to_string().contains("its patch"));
    }

    #[test]
    fn a_midi_world_node_takes_a_port_and_a_channel_or_hears_them_all() {
        let w = |extra: &str| World::of(&build(&format!("[[node]]\nid=\"keys\"\nkind=\"world\"\nsource=\"midi\"\nlisten=[\"midi.note\"]\n{extra}")).unwrap().nodes[0]).unwrap().filter;
        let one = w("port=1\nchannel=1\n");
        assert_eq!(one, Filter { port: Some(1), channel: Some(1), ..Filter::default() });
        assert!(one.passes(Some(1.0), Some(0.0)), "input 1, channel 1 (the adapter's ch 0)");
        assert!(!one.passes(Some(1.0), Some(1.0)) && !one.passes(Some(2.0), Some(0.0)));
        assert!(!one.passes(None, Some(0.0)), "an event with no port passes only an open port");
        let omni = w("port=1\nchannel=\"omni\"\n");
        assert!(omni.passes(Some(1.0), Some(15.0)) && !omni.passes(Some(2.0), Some(0.0)));
        let open = w("");
        assert_eq!(open, w("port=\"any\"\nchannel=\"omni\"\n"));
        assert!(open.passes(None, None) && open.passes(Some(9.0), Some(3.0)));
    }

    /// #1213: a DMX world node owns its channel and threshold; `universe` is only a routing suggestion. The event
    /// filter passes exactly its own crossings, and a value-only DMX node may leave `listen` empty.
    #[test]
    fn a_dmx_world_node_takes_a_channel_threshold_and_universe_suggestion() {
        let w = |extra: &str| World::of(&build(&format!("[[node]]\nid=\"lamp\"\nkind=\"world\"\nsource=\"dmx\"\nchannel=12\n{extra}")).unwrap().nodes[0]).unwrap();
        let one = w("universe=2\nthreshold=128\nlisten=[\"dmx.cross\"]\n");
        assert!(matches!(one.source, Source::Dmx { channel: 12, universe: Some(2), threshold: 128 }));
        assert_eq!(one.filter, Filter { universe: Some(2), dmx_channel: Some(12), threshold: Some(128), ..Filter::default() });
        assert!(one.filter.passes_dmx(Some(2.0), Some(12.0), Some(128.0)));
        assert!(!one.filter.passes_dmx(Some(1.0), Some(12.0), Some(128.0)));
        assert!(!one.filter.passes_dmx(Some(2.0), Some(13.0), Some(128.0)));
        assert!(!one.filter.passes_dmx(Some(2.0), Some(12.0), Some(64.0)));
        let open = w("");
        assert!(matches!(open.source, Source::Dmx { channel: 12, universe: None, threshold: 128 }));
        assert_eq!(open.listen, Vec::<String>::new(), "a value-only DMX spore needs no event subscription");
        assert!(open.filter.passes_dmx(Some(9.0), Some(12.0), Some(128.0)), "no universe suggestion: any routed universe");
        for (text, says) in [
            ("source=\"dmx\"\nlisten=[\"dmx.cross\"]\n", "needs its `channel`"),
            ("source=\"dmx\"\nchannel=0\n", "`channel`"),
            ("source=\"dmx\"\nchannel=513\n", "`channel`"),
            ("source=\"dmx\"\nchannel=12\nlisten=[\"midi.note\"]\n", "DMX sends dmx.cross"),
        ] {
            let e = build(&format!("[[node]]\nid=\"w\"\nkind=\"world\"\n{text}")).unwrap_err().to_string();
            assert!(e.contains(says), "{e}");
        }
    }

    #[test]
    fn a_note_is_a_note_on_any_cable() {
        let v = |s: &[&str]| s.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert!(shares_a_name(&v(&["midi.note"]), &v(&["music.note"])));
        assert!(shares_a_name(&v(&["story.cue", "music.note"]), &v(&["story.cue"])));
        assert!(!shares_a_name(&v(&["story.cue"]), &v(&["music.note"])));
    }
}
