//! The one add list (ONE-CANVAS.md, unit 1): the spores a canvas can add, from one provider for each family. What is
//! offered depends on what is open (`Sources`) and on nothing else; the place the canvas is opened on only says which of
//! it is relevant there (`Relevance`), so every canvas is given the same ids. A new family is one more provider.
use crate::builtin::{self, dmx_event, event, ADDRESSED, HAND};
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
}

/// A family of spores. `offers` does not see the place: a place cannot take an entry away.
struct Provider {
    offers: fn(&Sources) -> Vec<Candidate>,
    fits: fn(&Place, &Candidate) -> bool,
}

const PROVIDERS: [Provider; 12] = [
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
    Provider { offers: modules, fits: |place, _| place.plays_sound() },
    Provider { offers: chapter_events, fits: of_another_use },
    Provider { offers: target_events, fits: |place, _| matches!(place, Place::Slot { .. }) },
];

/// Every spore a canvas can add, each with its relevance for `place`.
pub fn candidates(sources: &Sources, place: &Place) -> Vec<Candidate> {
    PROVIDERS.iter().flat_map(|provider| {
        let mut offered = (provider.offers)(sources);
        for candidate in &mut offered {
            candidate.relevance = if (provider.fits)(place, candidate) { Relevance::Here } else { Relevance::Elsewhere };
        }
        offered
    }).collect()
}

/// The list on a rig's canvas; `from` is the outlet of a wire let go on it.
pub fn on_rig(checks: &SporeWireChecks, from: Option<&sp::End>) -> Vec<Candidate> {
    let sources = Sources { rig: Some(checks.bundle()), ..Sources::default() };
    let mut all = candidates(&sources, &Place::Rig { track: checks.add_track().is_some() });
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

/// A use hears its own runs through `own_events`, not by its address.
fn of_another_use(place: &Place, candidate: &Candidate) -> bool {
    let Place::Slot { chapter, scene, representation } = place else { return false };
    let own = story::listen_address(chapter, scene, representation, "");
    candidate.id.strip_prefix(ADDRESSED).is_some_and(|address| !address.starts_with(&own))
}

fn target_events(sources: &Sources) -> Vec<Candidate> {
    sources.chapter.map(|chapter| story::target_events(chapter.doc, chapter.address, chapter.targets)).unwrap_or_default()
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
    use serde_json::json;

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
        let sources = Sources { chapter: Some(Chapter { doc: &doc, address: CHAPTER, targets: &targets }), rig: Some(&rig) };
        let ids = |place: Place| candidates(&sources, &place).into_iter().map(|c| c.id).collect::<Vec<_>>();
        let slot = ids(SLOT);
        for place in [Place::Master, Place::Rig { track: true }, Place::Rig { track: false }, Place::Row] {
            assert_eq!(ids(place), slot, "{place:?}");
        }
        for id in [
            "event:hand", "event:changed", "event:canvas:failed", "event:midi:16", "event:canvas:drone:canvas.started",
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
        let sources = Sources { chapter: Some(Chapter { doc: &doc, address: CHAPTER, targets: &targets }), rig: Some(&rig) };
        let shipped = [
            "event:hand", "event:changed", "event:canvas:started", "event:canvas:succeeded", "event:canvas:failed",
            "event:canvas:refused", "event:canvas:picked", "render", "driver", "instructions", "frame", "driver:still", "instructions:still", "pick",
            "prompt", "condition", "loop", "wildcard:slot", "wildcard:shot",
            "wildcard:canon", "wildcard:sketches",
        ];
        assert_eq!(here(&candidates(&sources, &Place::Master)), shipped);
        let slot = candidates(&sources, &SLOT);
        let slot = here(&slot);
        assert_eq!(slot[..shipped.len()], shipped);
        assert_eq!(slot.len(), shipped.len() + canvas_events::ALL.len() + story::TARGET_EVENTS.len());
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
        assert!(all.rows.iter().all(|row| row.reason.is_none()), "no place refuses a row: {:?}", all.rows.iter().filter_map(|row| row.reason.as_ref()).collect::<Vec<_>>());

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
