//! The one add list (ONE-CANVAS.md, unit 1): the spores a canvas can add, from one provider for each family. What is
//! offered depends on what is open (`Sources`) and on nothing else; the place the canvas is opened on only says which of
//! it is relevant there (`Relevance`), so every canvas is given the same ids. A new family is one more provider.
use crate::builtin::{self, camera_event, dmx_event, event, far_event, motion_event, ADDRESSED, HAND, LIBRARY};
use crate::results::{pick, story};
use crate::wildcard::Wildcard;
use deck_space::graph::Kind;
use deck_space::rig::{edit::node_kinds, weave::{kind_items, SporeWireChecks}, Bundle};
use protocol::canvas_events;
use protocol::spore_checks::{Candidate, Relevance, WireKind};
use protocol::spore_network as sp;
use serde_json::Value;

/// What a host holds open that publishes events of its own.
#[derive(Clone, Copy, Default)]
pub struct Sources<'a> {
    pub chapter: Option<Chapter<'a>>,
    pub rig: Option<&'a Bundle>,
    /// the Library items of other toons the host holds (#1208 unit 1); empty until a host passes them
    pub library: &'a [LibraryItem],
    /// the canvas uses of other decks the host knows (#1194): every event of each is offered as a far listener
    pub far: &'a [FarUse],
    /// the deck scenes the host knows with their enabled targets (#1212): a rig and a show row hear their found,
    /// lost and tap by the deck scene's own address (`deck_space::scene_targets::target_event_address`)
    pub scenes: &'a [SceneTargets],
}

/// A deck scene and its enabled targets (`story::scene_targets`), in authored order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SceneTargets {
    pub scene: String,
    pub targets: Vec<String>,
}

/// A canvas use of another deck: where its events are exposed. Every canvas event is exposed by default (owner,
/// 2026-12-11), so a use names no event; the address of each is `story::far::address`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FarUse {
    /// the deck's name (`deck.toml` `name`)
    pub deck: String,
    /// `chapter:<toon>:<n>`
    pub chapter: String,
    pub scene: String,
    pub representation: String,
}

/// A Library item of another toon a host holds: the parts a source candidate is offered from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryItem {
    /// the toon the item belongs to (`catpope`)
    pub toon: String,
    /// the item's key in that toon's Library, A14-shaped (`scene:nave`)
    pub item: String,
    /// what a person reads in the list
    pub label: String,
}

#[derive(Clone, Copy)]
pub struct Chapter<'a> {
    pub doc: &'a Value,
    /// `chapter:<toon>:<n>`
    pub address: &'a str,
    /// the enabled targets of a deck scene (`story::scene_targets`)
    pub targets: &'a dyn Fn(&str) -> Vec<String>,
}

/// What a canvas is opened on.
#[derive(Debug, Clone, Copy)]
pub enum Place<'a> {
    Slot { chapter: &'a str, scene: &'a str, representation: &'a str },
    /// a master with no slot
    Master,
    /// a level of a rig; `track`: a sound node can be added to it
    Rig { track: bool },
    /// a show's row
    Row,
}

impl Place<'_> {
    fn makes_versions(&self) -> bool {
        matches!(self, Place::Slot { .. } | Place::Master)
    }

    fn plays_sound(&self) -> bool {
        matches!(self, Place::Rig { track: true })
    }

    /// The runtime drivers a place has for a stored spore. A rig level with a track is the one canvas
    /// with the deck's sound engine today; slot and master canvases are authoring surfaces and a row is
    /// the conductor's. `editor` is every canvas's authoring-time driver.
    pub fn drivers(&self) -> &'static [sp::Driver] {
        match self {
            Place::Slot { .. } | Place::Master => &[sp::Driver::Editor, sp::Driver::Server],
            Place::Rig { track: true } => &[sp::Driver::Deck, sp::Driver::Editor],
            Place::Rig { track: false } => &[sp::Driver::Editor],
            Place::Row => &[sp::Driver::Conductor, sp::Driver::Editor],
        }
    }

    pub fn runs_driver(&self, driver: sp::Driver) -> bool {
        self.drivers().contains(&driver)
    }

    /// Whether the candidate's own driver is one this place runs. Sound candidates become deck-driven
    /// spores (`builtin::candidate_spore`, the rig's projection); a Library source becomes server-driven
    /// there too. The other families keep the driver's present meaning on their canvas, so the minimal
    /// unit opens the fact for the sound engine and the Library source only. A camera spore is the deck's
    /// sensor: it runs where the deck driver runs (#1208 U2), and stands elsewhere with the words for it.
    fn runs_candidate(&self, candidate: &Candidate) -> bool {
        if candidate.id.starts_with(LIBRARY) {
            return self.runs_driver(sp::Driver::Server);
        }
        if candidate.id.starts_with(builtin::CAMERA) {
            return self.runs_driver(sp::Driver::Deck);
        }
        // #1255: the deck reads the phone's motion; a show row's conductor hears its shake (show sequence `fired_by`)
        if candidate.id == builtin::MOTION {
            return self.runs_driver(sp::Driver::Deck) || matches!(self, Place::Row);
        }
        candidate.family != sp::Family::Sound || self.runs_driver(sp::Driver::Deck)
    }
}

/// A family of spores. `offers` does not see the place: a place cannot take an entry away.
struct Provider {
    offers: fn(&Sources) -> Vec<Candidate>,
    fits: fn(&Place, &Candidate) -> bool,
}

const PROVIDERS: [Provider; 18] = [
    Provider { offers: |_| vec![event(HAND, "By hand")], fits: |place, _| !matches!(place, Place::Rig { track: false }) },
    Provider { offers: own_events, fits: |place, candidate| place.makes_versions() || (matches!(place, Place::Row) && candidate.id.starts_with(canvas_events::KIND)) },
    Provider { offers: midi, fits: |place, _| place.plays_sound() },
    Provider { offers: dmx, fits: |place, _| place.plays_sound() },
    Provider { offers: track_events, fits: |place, _| place.plays_sound() },
    Provider { offers: generators, fits: |place, _| place.makes_versions() },
    // offered with every event; only a story canvas's run reads its expression, so it is relevant where versions are made
    Provider { offers: |_| vec![Candidate::new(builtin::CONDITION, "Condition", sp::Family::Rule, builtin::condition_items(""))], fits: |place, _| place.makes_versions() },
    Provider { offers: |_| vec![Candidate::new(builtin::LOOP, "Loop", sp::Family::Rule, builtin::loop_items(""))], fits: |place, _| place.makes_versions() },
    Provider { offers: |_| Wildcard::ALL.map(Wildcard::candidate).into(), fits: |place, _| place.makes_versions() },
    // the camera's two sensors: one spore each. They may stand on a canvas that can hold a source; only the deck runs
    // them (`runs_candidate`), so a slot and a row list them with the not-running words.
    Provider { offers: camera, fits: |place, _| matches!(place, Place::Slot { .. } | Place::Rig { track: true } | Place::Row) },
    // the phone's motion (#1255): its values wire to a knob on a rig track, its shake to a slot's patch start and a row
    Provider { offers: |_| vec![motion_event(builtin::MOTION, "Motion")], fits: |place, _| matches!(place, Place::Slot { .. } | Place::Rig { track: true } | Place::Row) },
    Provider { offers: modules, fits: |place, _| place.plays_sound() || place.makes_versions() || matches!(place, Place::Row) },
    // Generic toon and universe broadcasts have no transport (#1151). Hosted canvas events have their own addresses below.
    Provider { offers: wide_events, fits: |_, _| false },
    Provider { offers: chapter_events, fits: of_another_use },
    // another deck's canvas events (#1194): every event of every use the host knows is exposed
    Provider { offers: far_events, fits: |place, _| matches!(place, Place::Slot { .. }) },
    Provider { offers: target_events, fits: |place, _| matches!(place, Place::Slot { .. }) },
    // the same targets by the deck scene's address (#1212): a rig track and a show row hear them where they run
    Provider { offers: scene_target_events, fits: |place, _| matches!(place, Place::Rig { track: true } | Place::Row) },
    // a Library source from another toon: relevant where a canvas can hear a far source (slot, rig track, row)
    Provider { offers: library_sources, fits: |place, _| matches!(place, Place::Slot { .. } | Place::Rig { track: true } | Place::Row) },
];

/// Every spore a canvas can add, each with its relevance for `place`.
pub fn candidates(sources: &Sources, place: &Place) -> Vec<Candidate> {
    PROVIDERS.iter().flat_map(|provider| {
        let mut offered = (provider.offers)(sources);
        for candidate in &mut offered {
            candidate.relevance = if (provider.fits)(place, candidate) { Relevance::Here } else { Relevance::Elsewhere };
            candidate.runs_here = match place {
                Place::Rig { track } => *track && candidate.relevance == Relevance::Here && !candidate.id.starts_with(LIBRARY),
                _ => place.runs_candidate(candidate),
            };
        }
        offered
    }).collect()
}

/// The list on a rig's canvas; `from` is the outlet of a wire let go on it.
pub fn on_rig(checks: &SporeWireChecks, from: Option<&sp::End>) -> Vec<Candidate> {
    on_rig_with_library(checks, from, &[])
}

/// The list on a rig's canvas with the Library items its host holds.
pub fn on_rig_with_library(checks: &SporeWireChecks, from: Option<&sp::End>, library: &[LibraryItem]) -> Vec<Candidate> {
    on_rig_with(checks, from, library, &[])
}

/// The list on a rig's canvas with the Library items and the deck scenes' targets its host holds (#1212).
pub fn on_rig_with(checks: &SporeWireChecks, from: Option<&sp::End>, library: &[LibraryItem], scenes: &[SceneTargets]) -> Vec<Candidate> {
    let sources = Sources { rig: Some(checks.bundle()), library, scenes, ..Sources::default() };
    let mut all = candidates(&sources, &Place::Rig { track: checks.add_track().is_some() });
    if from.is_some() {
        all.retain(|candidate| candidate.runs_here);
    }
    if from.is_some_and(|from| !checks.starts_patch(from)) {
        for patch in all.iter_mut().filter(|candidate| candidate.id == Kind::Events.name()) {
            patch.items.retain(|item| item.id != "start");
        }
    }
    all
}

/// The base's change and what this canvas says about its own runs.
fn own_events(_: &Sources) -> Vec<Candidate> {
    let mut all = vec![event(&story::event_kind(story::CHANGED), "On change")];
    all.extend(canvas_events::ALL.map(|name| event(&story::event_kind(name), name)));
    all
}

/// The wider event scopes as ordinary rows of the one list. Their transport is not built (#1151's external remainder):
/// each names the clearance it would need, through the same missing-clearance refusal as every other row.
fn wide_events(_: &Sources) -> Vec<Candidate> {
    let mut toon = far_event("event:toon", "Toon event");
    toon.clearance = Some("toon editor".into());
    let mut universe = far_event("event:universe", "Universe event");
    universe.clearance = Some("two-toon listener grant".into());
    vec![toon, universe]
}

fn midi(_: &Sources) -> Vec<Candidate> {
    let mut all = vec![event("event:midi", "MIDI note · omni")];
    all.extend((1..=16).map(|channel| event(&format!("event:midi:{channel}"), &format!("MIDI note · channel {channel}"))));
    all
}

/// A DMX input spore per channel. Its crossing threshold starts at the midpoint 128; the universe stays the device
/// layer's routing (an authored spore may suggest one), never the rig address.
fn dmx(_: &Sources) -> Vec<Candidate> {
    (1..=512).map(|channel| dmx_event(&format!("event:dmx:{channel}"), &format!("DMX channel {channel}"))).collect()
}

/// The camera's two sensors as one spore each (#1215 U8): `camera.face` carries the 52 blendshapes and the head's pose,
/// `camera.motion` the frame's movement, centroid and luma, each value a control outlet from the core's own list (A6).
fn camera(_: &Sources) -> Vec<Candidate> {
    use deck_core::sensors::{CAMERA_FACE_ORDER, CAMERA_MOTION_ORDER};
    vec![
        camera_event(builtin::CAMERA_FACE, "Camera · face", &CAMERA_FACE_ORDER),
        camera_event(builtin::CAMERA_MOTION, "Camera · movement", &CAMERA_MOTION_ORDER),
    ]
}

/// What the open rig's tracks say about their sound canvases.
fn track_events(sources: &Sources) -> Vec<Candidate> {
    sources.rig.map(Bundle::sound_event_addresses).into_iter().flatten()
        .map(|(track, name)| event(&format!("{}{track}:{name}", canvas_events::KIND), &format!("{track} · {name}")))
        .collect()
}

fn generators(_: &Sources) -> Vec<Candidate> {
    let pick = pick::spore("pick".into(), String::new(), sp::Signal::Picture, WireKind::Carried(sp::CarriedKind::Video))
        .and_then(|spore| spore.interface)
        .map(|interface| interface.items)
        .unwrap_or_default();
    vec![
        Candidate::new("render", "Render", sp::Family::Action, builtin::render_items()),
        Candidate::new(builtin::DRIVER, "Driver", sp::Family::Action, builtin::driver_items()),
        Candidate::new(builtin::INSTRUCTIONS, "Instructions", sp::Family::Action, builtin::instructions_items()),
        Candidate::new(builtin::FRAME, "Frame", sp::Family::Action, builtin::frame_items()),
        Candidate::new(builtin::STILL_DRIVER, "Driver for a still", sp::Family::Action, builtin::still_driver_items()),
        Candidate::new(builtin::STILL_INSTRUCTIONS, "Instructions for a still", sp::Family::Action, builtin::still_instructions_items()),
        Candidate::new(builtin::VIDEO_DRIVER, "Driver for a video", sp::Family::Action, builtin::video_driver_items()),
        Candidate::new("pick", "Pick", sp::Family::Action, pick),
        Candidate::new(builtin::PROMPT, "Prompt", sp::Family::Variable, vec![builtin::prompt_item("")]),
    ]
}

fn modules(_: &Sources) -> Vec<Candidate> {
    node_kinds().into_iter().filter_map(Kind::parse)
        .map(|kind| Candidate::new(kind.name(), kind.name(), sp::Family::Sound, kind_items(kind)))
        .collect()
}

fn chapter_events(sources: &Sources) -> Vec<Candidate> {
    sources.chapter.map(|chapter| story::chapter_events(chapter.doc, chapter.address)).unwrap_or_default()
}

fn far_events(sources: &Sources) -> Vec<Candidate> {
    sources.far.iter().flat_map(|far| {
        canvas_events::ALL.map(|name| {
            builtin::address_candidate(
                &story::far::address(&far.deck, &far.chapter, &far.scene, &far.representation, name),
                &format!("{} \u{2014} {}/{} \u{2014} {name}", far.deck, far.scene, far.representation),
            )
        })
    }).collect()
}

/// A use hears its own runs through `own_events`, not by its address.
fn of_another_use(place: &Place, candidate: &Candidate) -> bool {
    let Place::Slot { chapter, scene, representation } = place else { return false };
    let own = story::listen_address(chapter, scene, representation, "");
    candidate.id.strip_prefix(ADDRESSED).is_some_and(|address| !address.starts_with(&own))
}

fn target_events(sources: &Sources) -> Vec<Candidate> {
    sources.chapter.map(|chapter| story::target_events(chapter.doc, chapter.address, chapter.targets)).unwrap_or_default()
}

/// Every enabled target of every deck scene the host knows, its found, lost and tap each an `event:address` candidate
/// under the deck scene's own address – the one a rig's world node compiles (`TargetListener::from_rig_address`) and a
/// show row's conductor hears by.
fn scene_target_events(sources: &Sources) -> Vec<Candidate> {
    use deck_space::scene_targets::{target_event_address, TargetEventKind};
    sources.scenes.iter().flat_map(|scene| scene.targets.iter().flat_map(move |target| {
        [TargetEventKind::Found, TargetEventKind::Lost, TargetEventKind::Tap].map(|kind| builtin::address_candidate(
            &target_event_address(&scene.scene, target, kind),
            &format!("{} \u{2014} {target} \u{2014} {}", scene.scene, kind.event_name()),
        ))
    })).collect()
}

/// The other toons' Library items, one source candidate each: `library:<toon>/<item>` cannot collide with the
/// canvas's own things, which never carry the `library` word (A14: places and sources never share a word).
fn library_sources(sources: &Sources) -> Vec<Candidate> {
    sources.library.iter()
        .map(|item| event(&format!("{LIBRARY}{}/{}", item.toon, item.item), &format!("{} · {}", item.toon, item.label)))
        .collect()
}

/// What the platform ships, with nothing open.
#[cfg(test)]
pub(crate) fn shipped() -> Vec<Candidate> {
    candidates(&Sources::default(), &Place::Master)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::{add_rows, Access, Group};
    use protocol::spore_text::Language;
    use serde_json::{json, Value};

    const CHAPTER: &str = "chapter:catpope:3";
    const SLOT: Place = Place::Slot { chapter: CHAPTER, scene: "story-25", representation: "render" };

    fn doc() -> Value {
        let film = json!({ "id": "render", "kind": "video", "ref": "generator:render" });
        json!({ "scenes": [
            { "id": "story-25", "representations": [film.clone(), { "id": "wall", "kind": "scene", "ref": "scene:poster" }] },
            { "id": "story-26", "representations": [film] },
        ] })
    }

    fn here(all: &[Candidate]) -> Vec<&str> {
        all.iter().filter(|c| c.relevance == Relevance::Here).map(|c| c.id.as_str()).collect()
    }

    /// a rig whose drone track publishes its start
    fn rig() -> Bundle {
        let add = |bundle: &Bundle, kind: &str| {
            bundle.add_spore("drone", &protocol::spore_checks::SporeAddition { spore_kind: kind.into(), wire: None }).unwrap()
        };
        add(&add(&Bundle::core("character.catpope").unwrap().unwrap(), HAND), "events")
    }

    #[test]
    fn a_slot_a_rig_and_a_row_are_given_the_same_ids() {
        let (doc, rig) = (doc(), rig());
        let targets = |_: &str| vec!["catpope".to_string()];
        let sources = Sources { chapter: Some(Chapter { doc: &doc, address: CHAPTER, targets: &targets }), rig: Some(&rig), library: &[], far: &[], scenes: &[] };
        let ids = |place: Place| candidates(&sources, &place).into_iter().map(|c| c.id).collect::<Vec<_>>();
        let slot = ids(SLOT);
        for place in [Place::Master, Place::Rig { track: true }, Place::Rig { track: false }, Place::Row] {
            assert_eq!(ids(place), slot, "{place:?}");
        }
        for id in [
            "event:hand", "event:changed", "event:canvas:failed", "event:toon", "event:universe", "event:midi:16", "event:canvas:drone:canvas.started",
            "event:camera:face", "event:camera:motion", "event:motion",
            "render", "pick", "prompt", "condition", "loop", "wildcard:canon", "mixer", "events",
            "event:address:story:chapter:catpope:3/story-25/render#canvas.failed",
            "event:address:story:chapter:catpope:3/story-26/render#canvas.failed",
            "event:address:story:chapter:catpope:3/story-25/wall/targets/catpope#target.found",
        ] {
            assert!(slot.iter().any(|known| known == id), "{id} in {slot:?}");
        }
        let unique: std::collections::HashSet<_> = slot.iter().collect();
        assert_eq!(unique.len(), slot.len(), "an id names one entry");
    }

    /// #1212: the deck scenes' targets the host knows are on every list, under the deck scene's own address; a rig
    /// track and a show row hear them where they run, a slot keeps the chapter's name for the same target
    #[test]
    fn a_rig_track_and_a_row_offer_the_targets_of_the_deck_scenes() {
        let scenes = [SceneTargets { scene: "poster-wall".into(), targets: vec!["catpope".into()] }];
        let sources = Sources { scenes: &scenes, ..Sources::default() };
        let found = "event:address:scene:poster-wall/targets/catpope#target.found";
        for place in [Place::Rig { track: true }, Place::Row] {
            let list = candidates(&sources, &place);
            let here = here(&list);
            for name in story::TARGET_EVENTS {
                let id = format!("event:address:scene:poster-wall/targets/catpope#{name}");
                assert!(here.contains(&id.as_str()), "{id} in {place:?}: {here:?}");
            }
            assert!(list.iter().find(|c| c.id == found).unwrap().runs_here, "{place:?} runs it");
        }
        for place in [SLOT, Place::Master, Place::Rig { track: false }] {
            let list = candidates(&sources, &place);
            assert_eq!(list.iter().find(|c| c.id == found).map(|c| c.relevance), Some(Relevance::Elsewhere), "{place:?}");
        }
        assert!(deck_space::scene_targets::TargetListener::from_rig_address(found.strip_prefix(ADDRESSED).unwrap()).is_ok(),
            "the rig compiles what the list offers");
    }

    #[test]
    fn the_shipped_render_declares_an_optional_sketch_input() {
        let render = shipped().into_iter().find(|candidate| candidate.id == "render").unwrap();
        let sketch = render.items.iter().find(|item| item.id == "sketch").unwrap();
        assert_eq!(sketch.dir, sp::Direction::In);
        assert_eq!(sketch.signal, sp::Signal::Picture);
        assert_eq!(sketch.kinds, Some(vec![sp::CarriedKind::Still]));
        assert_eq!(sketch.accepts, sp::InterfaceAccepts::Many);
        assert_eq!(sketch.optional, Some(true), "the shipped spore declares the hand-drawn sketch input optional");
    }

    #[test]
    fn the_place_says_what_is_relevant() {
        let (doc, rig) = (doc(), rig());
        let targets = |_: &str| vec!["catpope".to_string()];
        let sources = Sources { chapter: Some(Chapter { doc: &doc, address: CHAPTER, targets: &targets }), rig: Some(&rig), library: &[], far: &[], scenes: &[] };
        let mut shipped = vec![
            "event:hand", "event:changed", "event:canvas:started", "event:canvas:succeeded", "event:canvas:failed",
            "event:canvas:refused", "event:canvas:picked", "render", "driver", "instructions", "frame", "driver:still", "instructions:still", "driver:video", "pick",
            "prompt", "condition", "loop", "wildcard:slot", "wildcard:shot",
            "wildcard:canon", "wildcard:sketches",
        ];
        shipped.extend(node_kinds());
        assert_eq!(here(&candidates(&sources, &Place::Master)), shipped);
        let slot = candidates(&sources, &SLOT);
        let slot = here(&slot);
        // the camera's two spores and the motion spore may stand on a slot too, before the modules in the registry's order
        let mut on_slot = shipped.clone();
        let first_module = on_slot.len() - node_kinds().len();
        on_slot.splice(first_module..first_module, [builtin::CAMERA_FACE, builtin::CAMERA_MOTION, builtin::MOTION]);
        assert_eq!(slot[..on_slot.len()], on_slot[..]);
        assert_eq!(slot.len(), on_slot.len() + canvas_events::ALL.len() + story::TARGET_EVENTS.len());
        assert!(!slot.iter().any(|id| id.contains("/story-25/render#")), "its own runs are not listed by address");

        let track = candidates(&sources, &Place::Rig { track: true });
        let track = here(&track);
        assert_eq!(track[..3], ["event:hand", "event:midi", "event:midi:1"]);
        assert!(track.contains(&"event:dmx:1") && track.contains(&"event:dmx:512"), "every DMX channel can be added");
        let dmx = candidates(&sources, &Place::Rig { track: true }).into_iter().find(|candidate| candidate.id == "event:dmx:12").unwrap();
        assert!(dmx.items.iter().any(|item| item.id == "value" && item.signal == sp::Signal::Control && item.dir == sp::Direction::Out));
        assert!(dmx.items.iter().any(|item| item.id == "events" && item.signal == sp::Signal::Event && item.dir == sp::Direction::Out));
        assert!(track.ends_with(&node_kinds()));
        assert!(track.contains(&"event:canvas:drone:canvas.started") && !track.contains(&"render"));
        assert!(here(&candidates(&sources, &Place::Rig { track: false })).is_empty());
        let row_candidates = candidates(&sources, &Place::Row);
        let row = here(&row_candidates);
        assert_eq!(row.first(), Some(&"event:hand"));
        for name in canvas_events::ALL {
            assert!(row.iter().any(|id| *id == story::event_kind(name)), "{name} in {row:?}");
        }
        assert!(!row.contains(&"event:changed"), "a row has no base whose change it hears");
        assert!(row.ends_with(&node_kinds()), "a module may stand on the row's canvas: {row:?}");
    }

    fn empty_weave(scope: sp::Scope) -> sp::Weave {
        sp::Weave {
            scope,
            toons: None,
            context: "test".into(),
            levels: Vec::new(),
            spores: Vec::new(),
            threads: Vec::new(),
            stubs: Vec::new(),
            problems: Vec::new(),
            canvas: None,
            home: None,
        }
    }

    #[test]
    fn a_sound_module_added_on_a_slot_canvas_is_stored_without_a_validation_refusal() {
        let list = candidates(&Sources::default(), &SLOT);
        let module = list.iter().find(|candidate| candidate.id == "mixer").unwrap();
        let spore = builtin::candidate_spore(module, "mixer", "generator:render");
        assert_eq!((spore.family, spore.driver), (sp::Family::Sound, sp::Driver::Deck));
        let mut doc = crate::authoring::CanvasDoc {
            canvas: crate::authoring::FORMAT,
            id: "generator:render".into(),
            name: "Render".into(),
            home: "story:chapter:catpope:3/story-25/render".into(),
            version: 1,
            clone_of: None,
            archived: false,
            listeners_off: Default::default(),
            variables: Default::default(),
            spores: Vec::new(),
            threads: Vec::new(),
            stubs: Vec::new(),
            layout: None,
        };
        let command = crate::authoring::edit::Command::Add {
            spore: Box::new(spore),
            at: sp::Point { x: 4.0, y: 3.0 },
            join: None,
        };
        let slot = doc.home.clone();
        assert!(doc.edit(&slot, &empty_weave(sp::Scope::Story), &command).unwrap(), "the stored canvas takes the not-running spore");
        assert_eq!(doc.spores[0].kind, "mixer");
    }

    #[test]
    fn a_module_on_a_slot_or_row_is_addable_with_the_not_running_words() {
        for (place, scope) in [(SLOT, sp::Scope::Story), (Place::Row, sp::Scope::Show)] {
            let list = candidates(&Sources::default(), &place);
            let module = list.iter().find(|candidate| candidate.id == "mixer").unwrap();
            assert_eq!(module.relevance, Relevance::Here, "the module may stand there");
            assert!(!module.runs_here, "its deck driver is not there");
            for (language, words) in [(Language::English, "not running here"), (Language::German, "läuft hier nicht")] {
                let rows = add_rows(&empty_weave(scope), None, &list, language, &Access::default()).unwrap();
                let row = rows.rows.iter().find(|row| row.addition.spore_kind == "mixer").expect("the module row");
                assert!(row.addable(), "the note does not disable the add");
                assert_eq!(row.chip.as_deref(), Some(words));
                assert!(row.shown_detail().contains(words), "{}", row.shown_detail());
            }
        }
        let rig = candidates(&Sources::default(), &Place::Rig { track: true });
        let mixer = rig.iter().find(|candidate| candidate.id == "mixer").unwrap();
        assert!(mixer.runs_here, "the rig's deck driver runs it");
        let rows = add_rows(&empty_weave(sp::Scope::Rig), None, &rig, Language::English, &Access::default()).unwrap();
        assert!(rows.rows.iter().find(|row| row.addition.spore_kind == "mixer").unwrap().chip.is_none());
        assert!(here(&candidates(&Sources::default(), &Place::Rig { track: false })).is_empty(), "the rig keeps its compiled-only rule");
    }

    /// #1215 U8: the camera's two spores offer its values as control outlets and its blink as the one event outlet, on
    /// every canvas that can hold a source. Only the deck runs them, so a slot and a row stand them with the not-running
    /// words; the rig's deck driver runs them without a note.
    #[test]
    fn a_camera_spore_offers_its_values_as_controls_and_its_blink_as_an_event() {
        use deck_core::sensors::{CAMERA_FACE_ORDER, CAMERA_MOTION_ORDER};
        let list = candidates(&Sources::default(), &SLOT);
        let find = |id: &str| list.iter().find(|candidate| candidate.id == id).unwrap_or_else(|| panic!("{id} offered"));
        for (id, values) in [
            (builtin::CAMERA_FACE, CAMERA_FACE_ORDER.as_slice()),
            (builtin::CAMERA_MOTION, CAMERA_MOTION_ORDER.as_slice()),
        ] {
            let candidate = find(id);
            assert_eq!(candidate.relevance, Relevance::Here, "a slot may stand the camera spore");
            let blink = candidate.items.iter().find(|item| item.id == "events").expect("the blink outlet");
            assert_eq!((blink.signal, blink.dir), (sp::Signal::Event, sp::Direction::Out));
            for address in values {
                let value = candidate.items.iter().find(|item| item.id == *address).unwrap_or_else(|| panic!("{address} outlet"));
                assert_eq!((value.signal, value.dir), (sp::Signal::Control, sp::Direction::Out), "{address}");
            }
            assert_eq!(candidate.items.len(), values.len() + 1, "the blink and one outlet per value");
        }
        // the same two ids on every place, and the relevance each place gives them
        let ids = |place: Place| candidates(&Sources::default(), &place).into_iter().map(|candidate| candidate.id).collect::<Vec<_>>();
        let slot = ids(SLOT);
        for place in [Place::Master, Place::Rig { track: true }, Place::Rig { track: false }, Place::Row] {
            assert_eq!(ids(place), slot, "{place:?}");
        }
        for place in [Place::Rig { track: true }, Place::Row, SLOT] {
            let candidate = candidates(&Sources::default(), &place).into_iter().find(|c| c.id == builtin::CAMERA_FACE).unwrap();
            assert_eq!(candidate.relevance, Relevance::Here, "{place:?}");
        }
        for place in [Place::Master, Place::Rig { track: false }] {
            let candidate = candidates(&Sources::default(), &place).into_iter().find(|c| c.id == builtin::CAMERA_FACE).unwrap();
            assert_eq!(candidate.relevance, Relevance::Elsewhere, "{place:?}");
        }
        // not running here: a slot and a row stand the spore, the deck driver is not there
        for (place, scope) in [(SLOT, sp::Scope::Story), (Place::Row, sp::Scope::Show)] {
            let list = candidates(&Sources::default(), &place);
            for (language, words) in [(Language::English, "not running here"), (Language::German, "läuft hier nicht")] {
                let rows = add_rows(&empty_weave(scope), None, &list, language, &Access::default()).unwrap();
                for id in [builtin::CAMERA_FACE, builtin::CAMERA_MOTION] {
                    let row = rows.rows.iter().find(|row| row.addition.spore_kind == id).expect("the camera row");
                    assert!(row.addable(), "the note does not disable the add");
                    assert_eq!(row.chip.as_deref(), Some(words), "{place:?} {id}");
                    assert!(row.shown_detail().contains(words), "{}", row.shown_detail());
                }
            }
        }
        // the rig's deck driver runs it: no note
        let rig = candidates(&Sources::default(), &Place::Rig { track: true });
        let face = rig.iter().find(|candidate| candidate.id == builtin::CAMERA_FACE).unwrap();
        assert!(face.runs_here, "the rig's deck driver runs the camera spore");
        let rows = add_rows(&empty_weave(sp::Scope::Rig), None, &rig, Language::English, &Access::default()).unwrap();
        assert!(rows.rows.iter().find(|row| row.addition.spore_kind == builtin::CAMERA_FACE).unwrap().chip.is_none());
        // the stored spore is an event source that keeps its kind, its detail and its blink outlet
        let stored = builtin::candidate_spore(face, "face", "generator:render");
        assert_eq!((stored.kind.as_str(), stored.family, stored.driver), (builtin::CAMERA_FACE, sp::Family::Event, sp::Driver::Deck));
        assert_eq!(stored.detail.as_deref(), Some(builtin::CAMERA_DETAIL));
        assert_eq!(crate::weave::event_outlet(&stored).map(|port| port.id.as_str()), Some("events"), "the blink carries its play");
        assert!(protocol::spore_checks::interface_problems(&stored).is_empty());
    }

    /// #1215 U8, the second half: the story slot's run takes the camera's blink. The camera spore a slot's canvas stores
    /// is an event source; `run` starts from its blink outlet as from a play by hand, and the wire it reaches runs.
    #[test]
    fn a_camera_spores_blink_starts_a_story_slots_run() {
        use crate::authoring::edit::Command;
        use crate::results::story;
        let fixture: Value = serde_json::from_str(include_str!("../../ui/src/story_editor/fixtures/by-hand.json")).unwrap();
        let mut doc = fixture["chapters"][CHAPTER].clone();
        let face = candidates(&Sources::default(), &SLOT).into_iter().find(|candidate| candidate.id == builtin::CAMERA_FACE).unwrap();
        let camera = builtin::candidate_spore(&face, "face", "generator:render");
        assert!(story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &Command::Add {
            spore: Box::new(camera),
            at: sp::Point { x: 4.0, y: 3.0 },
            join: None,
        }).unwrap(), "the slot's canvas takes the camera spore");
        assert!(story::canvas_edit(&mut doc, CHAPTER, "story-25", "render", &Command::Connect {
            from: sp::End { spore: "face".into(), port: "events".into() },
            to: sp::End { spore: "render".into(), port: "start".into() },
        }).unwrap(), "the blink's wire lands on Render's start");
        let blink = sp::End { spore: "face".into(), port: "events".into() };
        assert!(story::run(&mut doc, CHAPTER, "story-25", "render", &blink, sp::Point { x: 0.0, y: 0.0 }).unwrap(),
            "the blink starts the run the camera spore is wired to");
        let made = story::results(&doc, CHAPTER, "story-25", "render").unwrap().unwrap();
        assert_eq!(made.items().len(), 1, "the blink's run lands the slot's version, as a press by hand does");
    }

    #[test]
    fn a_library_source_from_another_toon_is_here_on_a_slot_a_rig_track_and_a_row() {
        let items = [LibraryItem { toon: "catpope".into(), item: "scene:nave".into(), label: "Nave".into() }];
        let sources = Sources { library: &items, ..Sources::default() };
        for place in [SLOT, Place::Rig { track: true }, Place::Row] {
            let list = candidates(&sources, &place);
            let source = list.iter().find(|candidate| candidate.id == "library:catpope/scene:nave")
                .unwrap_or_else(|| panic!("the source is offered on {place:?}"));
            assert_eq!(source.relevance, Relevance::Here, "{place:?}");
        }
        // the same id everywhere: the offers do not see the place, and the id shares no word with the canvas's own things
        let slot = candidates(&sources, &SLOT).into_iter().map(|c| c.id).collect::<Vec<_>>();
        for place in [Place::Rig { track: true }, Place::Row, Place::Master, Place::Rig { track: false }] {
            assert_eq!(candidates(&sources, &place).into_iter().map(|c| c.id).collect::<Vec<_>>(), slot, "{place:?}");
        }
        let unique: std::collections::HashSet<_> = slot.iter().collect();
        assert_eq!(unique.len(), slot.len(), "an id names one entry");
        assert!(slot.iter().filter(|id| id.starts_with(LIBRARY)).count() == 1, "one fixture item, one source id");
        // a master and a trackless rig level list it as Elsewhere: nothing there hears a far source
        for place in [Place::Master, Place::Rig { track: false }] {
            let source = candidates(&sources, &place).into_iter().find(|c| c.id == "library:catpope/scene:nave").unwrap();
            assert_eq!(source.relevance, Relevance::Elsewhere, "{place:?}");
        }
        // nothing offered without a host passing the items
        assert!(!candidates(&Sources::default(), &SLOT).iter().any(|c| c.id.starts_with(LIBRARY)));
    }

    #[test]
    fn a_library_source_builds_its_server_driven_spore_with_the_source_address() {
        let items = [LibraryItem { toon: "catpope".into(), item: "scene:nave".into(), label: "Nave".into() }];
        let sources = Sources { library: &items, ..Sources::default() };
        let slot = candidates(&sources, &SLOT);
        let candidate = slot.iter().find(|candidate| candidate.id == "library:catpope/scene:nave").unwrap();
        assert!(candidate.runs_here, "a story canvas has the server driver");
        let spore = builtin::candidate_spore(candidate, "nave-listener", "generator:render");
        assert_eq!(spore.kind, protocol::spore_checks::LIBRARY_SOURCE);
        assert_eq!(spore.address, "library:catpope/scene:nave");
        assert_eq!((spore.family, spore.driver), (sp::Family::Event, sp::Driver::Server));
        assert_eq!(spore.detail.as_deref(), Some(builtin::LIBRARY_SOURCE_DETAIL));
        assert!(spore.interface.as_ref().unwrap().items.iter().any(|item| item.id == "events" && item.dir == sp::Direction::Out));
        assert_eq!(crate::weave::event_outlet(&spore).map(|port| port.id.as_str()), Some("events"), "the source carries its play");
        assert!(protocol::spore_checks::interface_problems(&spore).is_empty());
        assert!(protocol::spore_checks::spore_runs_in_scope(sp::Scope::Story, &spore));

        for (place, scope) in [(Place::Row, sp::Scope::Show), (Place::Rig { track: true }, sp::Scope::Rig)] {
            let list = candidates(&sources, &place);
            let candidate = list.iter().find(|candidate| candidate.id == "library:catpope/scene:nave").unwrap();
            assert_eq!(candidate.relevance, Relevance::Here, "the source may stand there");
            assert!(!candidate.runs_here, "the place has no server driver");
            assert!(!protocol::spore_checks::spore_runs_in_scope(scope, &spore));
            let mut weave = empty_weave(scope);
            weave.toons = Some(vec!["other".into()]);
            let access = Access {
                toon_scope: protocol::proof::ToonScope { all: false, toons: vec!["catpope".into(), "other".into()] },
                ..Access::default()
            };
            for (language, words) in [(Language::English, "not running here"), (Language::German, "läuft hier nicht")] {
                let rows = add_rows(&weave, None, &list, language, &access).unwrap();
                let row = rows.rows.iter().find(|row| row.addition.spore_kind == candidate.id).expect("the Library source row");
                assert!(row.addable(), "the note does not disable the add");
                assert_eq!(row.chip.as_deref(), Some(words));
            }
        }
    }

    #[test]
    fn the_rigs_menu_lists_what_fits_a_track() {
        let rig = rig();
        let checks = rig.spore_wire_checks("drone").unwrap();
        let weave = rig.spores("drone").unwrap();
        let list = |from: Option<&sp::End>| add_rows(&weave, from, &on_rig(&checks, from), Language::English, &Access::default()).unwrap();
        let all = list(None);
        let fits: Vec<&str> = all.rows.iter().filter(|row| row.group == Group::Fits).map(|row| row.label.as_str()).collect();
        assert_eq!(fits[0], "By hand");
        assert!(fits.contains(&"drone · canvas.started") && fits.contains(&"DMX channel 512") && node_kinds().iter().all(|kind| fits.contains(kind)), "{fits:?}");
        assert!(all.rows.iter().any(|row| row.label == "Render" && row.group == Group::Elsewhere), "an entry that does not fit is listed, not hidden");
        assert!(all.rows.iter().all(|row| row.reason.is_none() || matches!(row.addition.spore_kind.as_str(), "event:toon" | "event:universe")),
            "only the wide scopes' missing clearances refuse a row, never its place: {:?}", all.rows.iter().filter_map(|row| row.reason.as_ref()).collect::<Vec<_>>());

        // an Events patch's start takes a local note: By hand, not a tone's output
        let starts = |from: sp::End| on_rig(&checks, Some(&from)).iter()
            .any(|c| c.id == "events" && c.items.iter().any(|item| item.id == "start"));
        let hand = weave.spores.iter().find(|spore| crate::weave::event_outlet(spore).is_some()).unwrap();
        assert!(starts(sp::End { spore: hand.id.clone(), port: "events".into() }));
        assert!(!starts(sp::End { spore: "fifth".into(), port: "out".into() }));
        let root = rig.spore_wire_checks("").unwrap();
        let root = add_rows(&rig.spores("").unwrap(), None, &on_rig(&root, None), Language::English, &Access::default()).unwrap();
        assert!(root.rows.iter().all(|row| row.group == Group::Elsewhere) && !root.rows.is_empty(), "a level that plays nothing fits nothing and still lists everything");
    }
}
