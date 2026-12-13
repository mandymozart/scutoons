//! The spore canvases the platform ships (#1114, TRANSFORMS §6): the authored spores and threads a built-in canvas
//! projects into a slot's canvas until stored canvas documents arrive (TRANSFORMS §6a). "Scene to video"
//! (`generator:render`) is the built-in Render canvas: the slot's base spore feeds Render, whose takes the pick
//! spore sends on to the output the slot is locked to; a "by hand" event spore carries the run's play. The render
//! backend is deck-video's ffmpeg adapter, run by the native editor (`results::story::render`).
use crate::results::pick;
use protocol::spore_checks::{self, WireKind};
use protocol::spore_network as sp;

/// the built-in Render canvas's Library address – the shipped "Scene to video" example (TRANSFORMS §6)
pub const RENDER: &str = "generator:render";

/// the shipped Library canvas whose address names the look Ink (#1224): the factory's inked-still master, a scene
/// through Frame in this look into one still; the picture module itself is built into the deck
pub const INK: &str = deck_space::story::INK;

/// The built-in Render spore's kind: a story scene (or one shot) through its cameras as a video file, made by the host's
/// stage and the one ffmpeg adapter (#1225); a browser deck cannot make it and says so.
pub const RENDER_SPORE: &str = "render";

/// what the Render spore says it does
pub const RENDER_DETAIL: &str = "the scene through its shots' cameras as a video, made here by ffmpeg";

/// the built-in Frame's one sentence in the add list and on its card
pub const FRAME_DETAIL: &str = "one frame through the shot's camera, made here";

/// The slot's base as the canvas's source spore draws it: the base representation's id, its address (`ref`) and
/// its kind – `scene`, `still`, `video`, `song`, `script` …
#[derive(Debug, Clone, PartialEq)]
pub struct Base {
    pub label: String,
    pub address: String,
    pub kind: String,
}

fn port(id: &str, label: &str, signal: sp::Signal, dir: sp::Direction) -> sp::Port {
    sp::Port {
        id: id.into(),
        label: label.into(),
        signal,
        dir,
        many: None,
        hidden: None,
        matter: None,
    }
}

fn item(
    id: &str,
    label: &str,
    signal: sp::Signal,
    dir: sp::Direction,
    kinds: Option<Vec<sp::CarriedKind>>,
    accepts: sp::InterfaceAccepts,
) -> sp::InterfaceItem {
    sp::InterfaceItem {
        id: id.into(),
        label: label.into(),
        signal,
        dir,
        kinds,
        min: None,
        max: None,
        default: None,
        value: None,
        unit: None,
        text: None,
        optional: None,
        also: None,
        accepts,
    }
}

fn spore(
    id: &str,
    kind: &str,
    family: sp::Family,
    (label, detail): (&str, Option<&str>),
    address: String,
    driver: sp::Driver,
    items: Vec<sp::InterfaceItem>,
) -> sp::Spore {
    let ports = items
        .iter()
        .map(|item| port(&item.id, &item.label, item.signal, item.dir))
        .collect();
    sp::Spore {
        id: id.into(),
        kind: kind.into(),
        family,
        label: label.into(),
        detail: detail.map(str::to_string),
        clearance: None,
        address,
        driver,
        interface: Some(sp::Interface { items }),
        faces: None,
        ports,
        enter: None,
        can_open_editor: None,
        picture: None,
        home: None,
    }
}

fn thread(id: &str, from: (&str, &str), to: (&str, &str), signal: sp::Signal) -> sp::Thread {
    sp::Thread {
        id: id.into(),
        from: sp::End { spore: from.0.into(), port: from.1.into() },
        to: sp::End { spore: to.0.into(), port: to.1.into() },
        signal,
        label: None,
        home: None,
        crosses: None,
        count: None,
    }
}

/// the shipped Render canvas's Library name (UniverseIndex CANVASES answers the same)
pub const RENDER_NAME: &str = "Scene to video";

/// the look Ink's Library name (UniverseIndex CANVASES answers the same)
pub const INK_NAME: &str = deck_space::story::INK_NAME;

/// the spore id the authored weave reserves for the slot's own source (TRANSFORMS §6a.1: "Its own are:
/// the source (this slot's)") – never stored in a canvas document, injected per slot
pub(crate) const SOURCE: &str = "source";

/// the spore id of the output the slot is locked to: its label is the slot's, so a stored canvas's
/// output spore is relabelled per use
pub(crate) const OUTPUT: &str = "output";

/// does the platform ship a canvas under this `generator:<id>` (its document then comes from `author`)
pub fn ships(canvas: &str) -> bool {
    matches!(canvas, RENDER | INK)
}

/// The slot's source as the spore its canvas requires: the base representation's id, address (`ref`) and kind.
pub(crate) fn required_source(base: &Base) -> sp::Required {
    let (signal, kinds) = carried(&base.kind);
    sp::Required {
        id: SOURCE.into(),
        label: base.label.clone(),
        address: Some(base.address.clone()),
        item: item("out", "Base", signal, sp::Direction::Out, kinds, sp::InterfaceAccepts::One),
        locked: Some(true),
    }
}

/// The slot's output as the spore its canvas requires: `label` is the slot's, `kind` what the slot holds.
pub(crate) fn required_output(label: &str, kind: &str) -> sp::Required {
    let (signal, kinds) = carried(kind);
    let inlet = kinds.as_ref().and_then(|k| k.first()).map_or(signal.as_str(), |k| k.as_str());
    sp::Required {
        id: OUTPUT.into(),
        label: label.into(),
        address: None,
        item: item("in", inlet, signal, sp::Direction::In, kinds, sp::InterfaceAccepts::One),
        locked: Some(true),
    }
}

/// A required in spore drawn on the canvas, feeding Render's scene inlet when it carries a scene. `fed` says it can
/// feed the built-in Render; the caller warns when it cannot.
pub(crate) fn required_spore(required: &sp::Required) -> (sp::Spore, bool) {
    let fed = required.item.kinds.as_ref().is_some_and(|kinds| kinds.contains(&sp::CarriedKind::Scene));
    let spore = spore(
        &required.id,
        &required.id,
        sp::Family::Entity,
        (&required.label, Some("the base")),
        required.address.clone().unwrap_or_default(),
        sp::Driver::Deck,
        vec![required.item.clone()],
    );
    (spore, fed)
}

/// what a slot of `kind` carries: its source on the outlet, its output on the inlet
fn carried(kind: &str) -> (sp::Signal, Option<Vec<sp::CarriedKind>>) {
    use sp::CarriedKind as K;
    match kind {
        "scene" => (sp::Signal::Scene, Some(vec![K::Scene])),
        "still" | "sketch" => (sp::Signal::Picture, Some(vec![K::Still])),
        "video" => (sp::Signal::Picture, Some(vec![K::Video])),
        "song" => (sp::Signal::Audio, None),
        _ => (sp::Signal::Address, Some(vec![K::Text])),
    }
}

/// the kind of the one event with no address behind it: the run starts by hand
pub const HAND: &str = "event:hand";

/// An event spore's entry in the add list: one outlet, its events.
pub(crate) fn event(id: &str, label: &str) -> spore_checks::Candidate {
    let events = item("events", "Events", sp::Signal::Event, sp::Direction::Out, None, sp::InterfaceAccepts::Many);
    spore_checks::Candidate::new(id, label, sp::Family::Event, vec![events])
}

/// A far event scope's entry in the add list: one outlet, what reaches it from outside this canvas.
pub(crate) fn far_event(id: &str, label: &str) -> spore_checks::Candidate {
    let events = item("events", "Events", sp::Signal::Far, sp::Direction::Out, None, sp::InterfaceAccepts::Many);
    spore_checks::Candidate::new(id, label, sp::Family::Far, vec![events])
}

/// A DMX input spore's entry in the add list: its threshold crossings and its channel level as a control outlet.
pub(crate) fn dmx_event(id: &str, label: &str) -> spore_checks::Candidate {
    let events = item("events", "Threshold", sp::Signal::Event, sp::Direction::Out, None, sp::InterfaceAccepts::Many);
    let value = item("value", "Value", sp::Signal::Control, sp::Direction::Out, None, sp::InterfaceAccepts::One);
    spore_checks::Candidate::new(id, label, sp::Family::Event, vec![events, value])
}

/// The camera spores' kinds (#1215 U8): one per sensor the deck names, `camera.face` and `camera.motion`. The `camera:`
/// word is the deck's own camera here; the scene camera's `camera:focus` and `camera:distance` are a source of their own,
/// and A14 keeps two sources apart in their addresses, so the values' scopes stay `face:` and `frame:` (U1).
pub const CAMERA_FACE: &str = "event:camera:face";
pub const CAMERA_MOTION: &str = "event:camera:motion";
/// the word every camera spore's kind starts with
pub const CAMERA: &str = "event:camera:";
/// what a camera spore says it does
pub const CAMERA_DETAIL: &str = "the camera's values as controls and its blink as an event; a deck runs it, a canvas without one stands it";

/// A camera spore's entry in the add list (#1215 U8), in the shape of `dmx_event`: the camera's blink as the one event
/// outlet and one control outlet per value the core names for that sensor (`CAMERA_FACE_ORDER`, `CAMERA_MOTION_ORDER`),
/// so a mapping and a module read the same addresses (A6). The control outlet's id is the value's source address.
pub(crate) fn camera_event(id: &str, label: &str, values: &[&'static str]) -> spore_checks::Candidate {
    let blink = item("events", "Blink", sp::Signal::Event, sp::Direction::Out, None, sp::InterfaceAccepts::Many);
    let values = values.iter().map(|address| {
        let name = address.split_once(':').map_or(*address, |(_, name)| name);
        item(address, name, sp::Signal::Control, sp::Direction::Out, None, sp::InterfaceAccepts::One)
    });
    spore_checks::Candidate::new(id, label, sp::Family::Event, std::iter::once(blink).chain(values).collect())
}

/// The motion spore's kind (#1255): the phone's motion as a world node, `deck_space`'s own word for it.
pub const MOTION: &str = deck_space::rig::weave::MOTION_KIND;
/// what the motion spore says it does
pub const MOTION_DETAIL: &str = "the phone's tilt, turn and acceleration as controls and its shake as an event; a deck runs it";

/// The motion spore's entry in the add list (#1255), in the shape of `camera_event`: the shake as the one event outlet and
/// one control outlet per value deck-core names (`MOTION_VALUE_ORDER`), the outlet's id the value's source address.
pub(crate) fn motion_event(id: &str, label: &str) -> spore_checks::Candidate {
    let shake = item("events", "Shake", sp::Signal::Event, sp::Direction::Out, None, sp::InterfaceAccepts::Many);
    let values = deck_core::sensors::MOTION_VALUE_ORDER.iter().map(|address| {
        let name = address.split_once(':').map_or(*address, |(_, name)| name);
        item(address, name, sp::Signal::Control, sp::Direction::Out, None, sp::InterfaceAccepts::One)
    });
    spore_checks::Candidate::new(id, label, sp::Family::Event, std::iter::once(shake).chain(values).collect())
}

/// The Render's preset item: its text names a row of deck-video's `presets.toml`, the file the run makes. The run takes a
/// file preset (`share`, `edit-prores`, any future one); a sequence preset (`master-png`) is a folder of pictures, which
/// the Library's one file cannot store, and deck-video refuses it by name. A preset set on an instance is an overwrite of
/// this text, not a copy (MASTERS.md rule 7), so the canvas version pins how the video is made.
pub const RENDER_PRESET: &str = "preset";

/// The preset a Render makes its file with when its Interface names none: H.264 to share (deck-video `presets.toml`).
pub const RENDER_PRESET_DEFAULT: &str = "share";

/// the built-in Render's Interface: a scene and optional hand-drawn sketches in, the look and the video preset, Ink's
/// Line and Hold, a video out
pub(crate) fn render_items() -> Vec<sp::InterfaceItem> {
    use sp::{Direction::*, InterfaceAccepts::*};
    let mut sketch = item("sketch", "Sketch", sp::Signal::Picture, In, Some(vec![sp::CarriedKind::Still]), Many);
    sketch.optional = Some(true);
    let [line, hold] = ink_items();
    let mut look = item(FRAME_LOOK, "Look", sp::Signal::Address, In, None, One);
    look.optional = Some(true);
    look.text = Some(deck_space::story::SceneLook::Blocking.word().into());
    let mut preset = item(RENDER_PRESET, "Preset", sp::Signal::Address, In, None, One);
    preset.optional = Some(true);
    preset.text = Some(RENDER_PRESET_DEFAULT.into());
    vec![
        item("start", "Start", sp::Signal::Event, In, None, Many),
        item("scene", "Scene", sp::Signal::Scene, In, Some(vec![sp::CarriedKind::Scene]), One),
        sketch,
        look,
        preset,
        line,
        hold,
        item("out", "Video", sp::Signal::Picture, Out, Some(vec![sp::CarriedKind::Video]), One),
    ]
}

/// What preset a Render spore makes its file with: its preset item's text, else the default; a Render stored before it
/// had the item renders the default. The name is checked by deck-video, the one place that knows the presets.
pub fn render_preset(spore: &sp::Spore) -> String {
    spore
        .interface
        .as_ref()
        .and_then(|interface| interface.items.iter().find(|item| item.id == RENDER_PRESET))
        .and_then(|item| item.text.clone())
        .unwrap_or_else(|| RENDER_PRESET_DEFAULT.into())
}

/// Ink's Line and Hold (deck-space `look::ink`) as control items of Frame's and Render's Interface: their range and
/// default from the look, their value the canvas's; an instance's value is an overwrite (MASTERS.md rule 7).
fn ink_items() -> [sp::InterfaceItem; 2] {
    use deck_space::look::ink;
    let control = |id: &str, label: &str, (min, max, default): (f64, f64, f64)| {
        let mut control = item(id, label, sp::Signal::Control, sp::Direction::In, None, sp::InterfaceAccepts::One);
        (control.min, control.max, control.default, control.optional) = (Some(min), Some(max), Some(default), Some(true));
        control
    };
    [
        control(ink::LINE, "Line", (0.0, f64::from(ink::LINE_MAX), f64::from(ink::LINE_DEFAULT))),
        control(ink::HOLD, "Hold", (1.0, f64::from(ink::HOLD_MAX), f64::from(ink::HOLD_DEFAULT))),
    ]
}

/// The Line and Hold a Frame or Render spore draws Ink with: each item's value, else its default; a spore stored before
/// it had them draws the defaults.
pub fn ink_controls(spore: &sp::Spore) -> deck_space::look::ink::Controls {
    use deck_space::look::ink;
    let value = |id: &str| {
        spore.interface.as_ref()?.items.iter().find(|item| item.id == id).and_then(|item| item.value.or(item.default))
    };
    let line = value(ink::LINE).map_or(ink::LINE_DEFAULT, |v| v as f32);
    let hold = value(ink::HOLD).map_or(ink::HOLD_DEFAULT, |v| v.round().max(0.0) as u32);
    ink::Controls::new(line, hold)
}

/// The driver spore's kind (MASTERS.md rule 10, U18): what makes a scene outside the app – the member's own AI over the
/// MCP (decision 2, RULES G2), whose result a run by hand hands in (`results::story::driver::drive`). No model is called
/// by the app.
pub const DRIVER: &str = "driver";

/// The instructions spore's kind (rule 10): a brief for a designer, whose upload lands on the canvas as a version.
pub const INSTRUCTIONS: &str = "instructions";

/// The driver's Interface: the run's start, the canon, the sketches (optional, rule 9), the prompts, a scene out.
pub(crate) fn driver_items() -> Vec<sp::InterfaceItem> {
    use sp::{CarriedKind as K, Direction::*, InterfaceAccepts::*};
    let mut sketches = item("sketches", "Sketches", sp::Signal::Picture, In, Some(vec![K::Still]), Many);
    sketches.optional = Some(true);
    vec![
        item("start", "Start", sp::Signal::Event, In, None, Many),
        item("canon", "Canon", sp::Signal::Address, In, Some(vec![K::Reference]), One),
        sketches,
        item("prompts", "Prompts", sp::Signal::Address, In, Some(vec![K::Text]), Many),
        item("out", "Scene", sp::Signal::Scene, Out, Some(vec![K::Scene]), One),
    ]
}

/// The instructions' Interface: the run's start, the brief's texts, the designer's scene out.
pub(crate) fn instructions_items() -> Vec<sp::InterfaceItem> {
    use sp::{CarriedKind as K, Direction::*, InterfaceAccepts::*};
    vec![
        item("start", "Start", sp::Signal::Event, In, None, Many),
        item("brief", "Brief", sp::Signal::Address, In, Some(vec![K::Text]), Many),
        item("out", "Scene", sp::Signal::Scene, Out, Some(vec![K::Scene]), One),
    ]
}

/// The driver of a still (U17, MASTERS.md rule 10): the member's own AI over the MCP makes a picture from the shot's frame,
/// its references and the prompts. A driver makes one kind; this one a still, `DRIVER` a scene.
pub const STILL_DRIVER: &str = "driver:still";

/// The instructions for a still: a brief for a designer, whose picture lands on the canvas as a version.
pub const STILL_INSTRUCTIONS: &str = "instructions:still";

/// The driver of a video (#1121, H3): the member's own AI over the MCP makes a video from a captured stretch of the
/// previs – the video a Render made on this canvas – its references and the prompts. No model is called by the app
/// (decision 2); what it hands in lands as a version of the slot, a video like any other (TRANSFORMS §2: one kind, one lane).
pub const VIDEO_DRIVER: &str = "driver:video";

/// the video driver's Interface: the run's start, the captured video, references (optional, rule 9), the prompts, a
/// video out
pub(crate) fn video_driver_items() -> Vec<sp::InterfaceItem> {
    use sp::{CarriedKind as K, Direction::*, InterfaceAccepts::*};
    let mut references = item("references", "References", sp::Signal::Address, In, Some(vec![K::Text]), Many);
    references.optional = Some(true);
    vec![
        item("start", "Start", sp::Signal::Event, In, None, Many),
        item("video", "Video", sp::Signal::Picture, In, Some(vec![K::Video]), One),
        references,
        item("prompts", "Prompts", sp::Signal::Address, In, Some(vec![K::Text]), Many),
        item("out", "Video", sp::Signal::Picture, Out, Some(vec![K::Video]), One),
    ]
}

/// The built-in Frame (U17): one frame of a scene through a camera, made in the app with no driver – the shot's camera in
/// its story scene's blocking (`results::story::frame`).
pub const FRAME: &str = "frame";

/// the still driver's Interface: the run's start, the frame, references (optional, rule 9), the prompts, a still out
pub(crate) fn still_driver_items() -> Vec<sp::InterfaceItem> {
    use sp::{CarriedKind as K, Direction::*, InterfaceAccepts::*};
    let mut references = item("references", "References", sp::Signal::Address, In, Some(vec![K::Text]), Many);
    references.optional = Some(true);
    vec![
        item("start", "Start", sp::Signal::Event, In, None, Many),
        item("frame", "Frame", sp::Signal::Picture, In, Some(vec![K::Still]), One),
        references,
        item("prompts", "Prompts", sp::Signal::Address, In, Some(vec![K::Text]), Many),
        item("out", "Still", sp::Signal::Picture, Out, Some(vec![K::Still]), One),
    ]
}

/// the still instructions' Interface: the run's start, the brief's texts, the designer's still out
pub(crate) fn still_instructions_items() -> Vec<sp::InterfaceItem> {
    use sp::{CarriedKind as K, Direction::*, InterfaceAccepts::*};
    vec![
        item("start", "Start", sp::Signal::Event, In, None, Many),
        item("brief", "Brief", sp::Signal::Address, In, Some(vec![K::Text]), Many),
        item("out", "Still", sp::Signal::Picture, Out, Some(vec![K::Still]), One),
    ]
}

/// The Frame's look item: its text is the look the still is drawn in, a built-in word or a Library look's address. A
/// look set on an instance is an overwrite of this text, not a copy (MASTERS.md rule 7).
pub const FRAME_LOOK: &str = "look";

/// the Frame's Interface: the run's start, a scene seen through a camera, the look it is drawn in, Ink's Line and Hold,
/// a still out
pub(crate) fn frame_items() -> Vec<sp::InterfaceItem> {
    use sp::{CarriedKind as K, Direction::*, InterfaceAccepts::*};
    let mut look = item(FRAME_LOOK, "Look", sp::Signal::Address, In, None, One);
    look.optional = Some(true);
    look.text = Some(deck_space::story::SceneLook::Blocking.word().into());
    let [line, hold] = ink_items();
    vec![
        item("start", "Start", sp::Signal::Event, In, None, Many),
        item("scene", "Scene", sp::Signal::Scene, In, Some(vec![K::Scene]), One),
        look,
        line,
        hold,
        item("out", "Still", sp::Signal::Picture, Out, Some(vec![K::Still]), One),
    ]
}

/// The look a Frame spore draws in: its look item's text; a Frame stored before it had one draws in the blocking.
pub fn frame_look(spore: &sp::Spore) -> Result<deck_space::story::Look, String> {
    let text = spore
        .interface
        .as_ref()
        .and_then(|interface| interface.items.iter().find(|item| item.id == FRAME_LOOK))
        .and_then(|item| item.text.as_deref());
    match text {
        None => Ok(deck_space::story::SceneLook::Blocking.into()),
        Some(word) => deck_space::story::Look::parse(word).ok_or_else(|| format!("Frame: its look {word:?} is no look.")),
    }
}

/// The prompt spore's kind (#1177, MASTERS rule 6): its one interface item holds the prompt as text (`InterfaceItem.text`),
/// with variables in braces read through the core's text engine in its `PROMPT` dialect (`deck_story::variables`).
/// Its outlet carries the evaluated prompt, a text.
pub const PROMPT: &str = "prompt";

/// the prompt spore's item id: the outlet that holds the prompt text
pub const PROMPT_ITEM: &str = "prompt";

/// the prompt spore's one item: an outlet carrying a text, the prompt as its `text`
pub(crate) fn prompt_item(text: &str) -> sp::InterfaceItem {
    let mut item = item(
        PROMPT_ITEM,
        "Prompt",
        sp::Signal::Address,
        sp::Direction::Out,
        Some(vec![sp::CarriedKind::Text]),
        sp::InterfaceAccepts::Many,
    );
    item.text = Some(text.into());
    item
}

/// The prompt text a spore holds: a prompt spore's item text (`None` for any other spore, or one without its item).
pub fn prompt_text(spore: &sp::Spore) -> Option<&str> {
    (spore.kind == PROMPT).then_some(())?;
    spore
        .interface
        .as_ref()?
        .items
        .iter()
        .find(|item| item.id == PROMPT_ITEM)?
        .text
        .as_deref()
}

/// The condition spore's kind (#1199): an expression, OSCT's `when`, read through the core's text engine in its
/// `CONDITION` dialect (`deck_story::variables::holds`); an event passes through it while the expression holds.
pub const CONDITION: &str = protocol::event_rules::CONDITION;

/// the condition spore's inlet: the event it decides on
pub const CONDITION_IN: &str = "event";

/// the condition spore's outlet, which holds the expression as its `text`: the event, when it holds
pub const CONDITION_ITEM: &str = "when";

/// The condition spore's items: an event in, the same event out while `text` holds.
pub(crate) fn condition_items(text: &str) -> Vec<sp::InterfaceItem> {
    use sp::{Direction::*, InterfaceAccepts::*};
    let mut when = item(CONDITION_ITEM, "When", sp::Signal::Event, Out, None, Many);
    when.text = Some(text.into());
    vec![item(CONDITION_IN, "Event", sp::Signal::Event, In, None, Many), when]
}

/// A condition spore with the expression `text`, under `id` on the canvas `canvas`.
pub fn condition(id: &str, canvas: &str, text: &str) -> sp::Spore {
    spore(
        id,
        CONDITION,
        sp::Family::Rule,
        ("Condition", None),
        format!("{canvas}/{id}"),
        sp::Driver::Deck,
        condition_items(text),
    )
}

/// Where the engine first stops on a wrong expression, as a range of characters of `text` (the problem's own place,
/// counted in the editor's UTF-16 units there): `None` for a text that reads.
pub fn condition_wrong_span(text: &str) -> Option<(usize, usize)> {
    let problem = deck_space::variables::condition_syntax_problems(text).into_iter().next()?;
    let (mut units, mut chars, mut found) = (0usize, 0usize, (None, None));
    for (index, c) in text.chars().enumerate() {
        if found.0.is_none() && units >= problem.span.start {
            found.0 = Some(index);
        }
        if found.1.is_none() && units >= problem.span.end {
            found.1 = Some(index);
        }
        units += c.len_utf16();
        chars = index + 1;
    }
    let from = found.0.unwrap_or(chars);
    let to = found.1.unwrap_or(chars).max(from + usize::from(from < chars));
    Some((from, to.min(chars.max(from))))
}

/// The expression a spore holds: a condition spore's outlet text (`None` for any other spore, or one without it).
pub fn condition_text(spore: &sp::Spore) -> Option<&str> {
    (spore.kind == CONDITION).then_some(())?;
    spore
        .interface
        .as_ref()?
        .items
        .iter()
        .find(|item| item.id == CONDITION_ITEM)?
        .text
        .as_deref()
}

/// The loop spore's kind (#1198): the one way to loop on purpose. A chain through it may run again where the
/// trail would stop it, for as many rounds as its outlet's text says, or without an end when the text is empty.
pub const LOOP: &str = protocol::event_rules::LOOP;

/// the loop spore's inlet: the event it lets through
pub const LOOP_IN: &str = "event";

/// the loop spore's outlet, which holds the rounds as its `text` (empty = without an end)
pub const LOOP_ITEM: &str = "round";

/// The loop spore's items: an event in, the same event out each round, `rounds` as the outlet's text.
pub(crate) fn loop_items(rounds: &str) -> Vec<sp::InterfaceItem> {
    use sp::{Direction::*, InterfaceAccepts::*};
    let mut round = item(LOOP_ITEM, "Round", sp::Signal::Event, Out, None, Many);
    round.text = Some(rounds.into());
    vec![item(LOOP_IN, "Event", sp::Signal::Event, In, None, Many), round]
}

/// A loop spore of `rounds` (a number; empty for no end), under `id` on the canvas `canvas`.
pub fn loop_spore(id: &str, canvas: &str, rounds: &str) -> sp::Spore {
    spore(
        id,
        LOOP,
        sp::Family::Rule,
        ("Loop", None),
        format!("{canvas}/{id}"),
        sp::Driver::Deck,
        loop_items(rounds),
    )
}

/// The rounds text a loop spore holds (`None` for any other spore, or one without it).
pub fn loop_text(spore: &sp::Spore) -> Option<&str> {
    (spore.kind == LOOP).then_some(())?;
    spore.interface.as_ref()?.items.iter().find(|item| item.id == LOOP_ITEM)?.text.as_deref()
}

/// The spores one round of the loop `id` runs: what its event outlet reaches along the canvas's event wires,
/// each spore's outlets followed, conditions and nested loops passing. `None`: `id` is no loop on `weave`.
fn loop_body<'a>(weave: &'a sp::Weave, id: &str) -> Option<Vec<&'a str>> {
    let spore = weave.spores.iter().find(|spore| spore.id == id && spore.kind == LOOP)?;
    let mut body: Vec<&str> = Vec::new();
    let mut todo: Vec<sp::End> = event_outlets(spore).collect();
    while let Some(end) = todo.pop() {
        for thread in &weave.threads {
            if thread.from != end || thread.signal != sp::Signal::Event {
                continue;
            }
            if body.contains(&thread.to.spore.as_str()) {
                continue;
            }
            let Some(next) = weave.spores.iter().find(|spore| spore.id == thread.to.spore) else { continue };
            body.push(&next.id);
            todo.extend(event_outlets(next));
        }
    }
    Some(body)
}

fn event_outlets(spore: &sp::Spore) -> impl Iterator<Item = sp::End> + '_ {
    spore
        .ports
        .iter()
        .filter(|port| port.signal == sp::Signal::Event && port.dir == sp::Direction::Out)
        .map(|port| sp::End { spore: spore.id.clone(), port: port.id.clone() })
}

/// The paid spore (#1147) one round of the loop `id` runs, if one is on its chain: the spores its outlet reaches
/// are the loop's body, so a paid spore there would cost again every round. `None`: the loop holds none.
pub fn paid_in_loop<'a>(weave: &'a sp::Weave, id: &str) -> Option<&'a sp::Spore> {
    let body = loop_body(weave, id)?;
    weave.spores.iter().find(|spore| spore.clearance.is_some() && body.contains(&spore.id.as_str()))
}

/// The Stop control a running loop spore's card offers (#1198, unit 3): the interface item a press names. It is the
/// projection's own, as "By hand"'s choice rows are: a stored canvas has no such item.
pub const LOOP_STOP: &str = "loop:stop";

/// The Stop row on a running loop's card (#1198): the projection adds it while the loop runs, the host draws the button
/// and a press comes back as `Gesture::Fire { spore, item: LOOP_STOP }`, which the app answers with `story::stop_loop`.
/// Idempotent: a second projection of the same weave leaves the one row.
pub fn show_stop(spore: &mut sp::Spore) {
    let interface = spore.interface.get_or_insert_with(|| sp::Interface { items: Vec::new() });
    if interface.items.iter().any(|item| item.id == LOOP_STOP) {
        return;
    }
    let mut face: Vec<sp::FaceEntry> = interface
        .items
        .iter()
        .map(|item| sp::FaceEntry { item: item.id.clone(), port: true, control: None, anchor: None })
        .collect();
    interface.items.push(item(LOOP_STOP, "Stop", sp::Signal::Event, sp::Direction::In, None, sp::InterfaceAccepts::Many));
    face.push(sp::FaceEntry { item: LOOP_STOP.into(), port: false, control: Some(sp::Control::Button), anchor: None });
    spore.faces = Some(sp::Faces { spore: Some(face), inspector: None, body: Vec::new() });
}

/// Whether the card `spore` shows carries the Stop row: a running loop, as the projection put it.
pub fn stop_offered(spore: &sp::Spore) -> bool {
    spore.kind == LOOP
        && spore
            .faces
            .as_ref()
            .and_then(|face| face.spore.as_ref())
            .is_some_and(|rows| rows.iter().any(|row| row.item == LOOP_STOP && row.control == Some(sp::Control::Button)))
}

/// The candidate id prefix of an addressed event (#1151): `event:address:<address>` makes an
/// `event:address` spore whose `address` is the listened one (as the source spore's is its base's).
pub const ADDRESSED: &str = "event:address:";

/// The candidate id prefix and stored address of a Library source from another toon (#1208):
/// `library:<toon>/<item>`, where `<item>` is the item's key in that toon's Library (`scene:nave`).
pub const LIBRARY: &str = "library:";

/// what a Library source's card says it does
pub const LIBRARY_SOURCE_DETAIL: &str = "fires when the other toon's Library item says so; the play starts the run by hand";

/// An addressed event the Chapter scope offers (#1151, TRANSFORMS §7): `address` is the listened
/// event (`results::story::listen_address`), `label` what the row and the spore show.
pub fn address_candidate(address: &str, label: &str) -> spore_checks::Candidate {
    event(&format!("{ADDRESSED}{address}"), label)
}

/// The spore an add row makes on the canvas `canvas` under `id` (`free_spore_id` picked it): the
/// candidate's declaration, addressed under the canvas's – an addressed event keeps the listened
/// address instead (`address_candidate`).
pub fn candidate_spore(candidate: &spore_checks::Candidate, id: &str, canvas: &str) -> sp::Spore {
    if let Some(address) = candidate.id.strip_prefix(ADDRESSED) {
        // a printed target's found, lost or tap (#1140, `results::story::target_address`)
        let detail = if address.contains("/targets/") && address.contains("#target.") {
            "fires when the listened target is found, lost or tapped; the play starts the run by hand"
        } else {
            "fires when the listened canvas's run says so; the play starts the run by hand"
        };
        return spore(
            id,
            "event:address",
            candidate.family,
            (&candidate.label, Some(detail)),
            address.into(),
            sp::Driver::Deck,
            candidate.items.clone(),
        );
    }
    if candidate.id.starts_with(LIBRARY) {
        // a Library source names the source item as its address, like an addressed event names the
        // listened one: the canvas-local `<canvas>/<id>` would hide what is heard (A14)
        return spore(
            id,
            spore_checks::LIBRARY_SOURCE,
            candidate.family,
            (&candidate.label, Some(LIBRARY_SOURCE_DETAIL)),
            candidate.id.clone(),
            sp::Driver::Server,
            candidate.items.clone(),
        );
    }
    if let Some(wildcard) = crate::wildcard::Wildcard::ALL
        .into_iter()
        .find(|wildcard| wildcard.kind() == candidate.id)
    {
        // a wildcard keeps its `this:<what>` address: the use resolves it, never the canvas
        return wildcard.spore(id);
    }
    let detail = match candidate.id.as_str() {
        HAND => Some("the run starts here by hand"),
        "event:changed" => Some(
            "fires when the base's version moves past what this use last ran or reviewed; the play starts the run by hand",
        ),
        id if id.starts_with(protocol::canvas_events::KIND) => Some(
            "the canvas's own event – fires when this canvas's run says so; the play starts the run by hand",
        ),
        "render" => Some(RENDER_DETAIL),
        DRIVER | STILL_DRIVER | VIDEO_DRIVER => Some("your own AI, over the MCP"),
        INSTRUCTIONS | STILL_INSTRUCTIONS => Some("a designer makes it; the upload lands as a version"),
        FRAME => Some(FRAME_DETAIL),
        PROMPT => Some("its text takes variables in braces: {action} and {view} from the slot, the master's own from each use"),
        CONDITION => Some("passes the event on while its expression holds"),
        LOOP => Some("lets a chain run again, for its rounds or without an end; the one way to loop on purpose"),
        id if id.starts_with(CAMERA) => Some(CAMERA_DETAIL),
        MOTION => Some(MOTION_DETAIL),
        _ => None,
    };
    let mut made = spore(
        id,
        &candidate.id,
        candidate.family,
        (&candidate.label, detail),
        format!("{canvas}/{id}"),
        sp::Driver::Deck,
        candidate.items.clone(),
    );
    // a paid spore's clearance (#1147) stays on it, so a run can say what one costs
    made.clearance = candidate.clearance.clone();
    made
}

/// What a representation's slot takes its canvas's required output to be, by the stored `kind`
/// (`results::story::weave_for_slot`, the Library pick's "what fits"): the output inlet's signal and
/// carried kind. `None` = the slot takes no canvas (a script). A scene slot's canvas makes a scene (a blocking, U18).
pub(crate) fn takes(kind: &str) -> Option<(sp::Signal, Option<sp::CarriedKind>)> {
    match kind {
        "scene" => Some((sp::Signal::Scene, Some(sp::CarriedKind::Scene))),
        "video" => Some((sp::Signal::Picture, Some(sp::CarriedKind::Video))),
        "still" | "sketch" => Some((sp::Signal::Picture, Some(sp::CarriedKind::Still))),
        "song" => Some((sp::Signal::Audio, None)),
        _ => None,
    }
}

/// whether a built-in spore makes that output from that source (TRANSFORMS §6, U11b: the fresh canvas
/// then starts as the default): the built-in Render renders a scene base to a video.
pub(crate) fn renders(takes: &(sp::Signal, Option<sp::CarriedKind>), base: Option<&Base>) -> bool {
    takes.1 == Some(sp::CarriedKind::Video) && base.is_some_and(|b| b.kind == "scene")
}

/// The stored spores and threads of a canvas a slot's "Weave" makes (TRANSFORMS §6): the "by hand"
/// event spore, the pick spore before it and the required output spore locked to `takes`. `render`
/// (a built-in spore makes that output from the slot's source, U11b) places the built-in Render as the
/// default: by-hand → render, source → render, render → pick, pick → output. The stored "source" wire
/// is the one `authoring::author` injects the slot's own source spore at – the source is never stored.
pub(crate) fn fresh(
    canvas: &str,
    output: &str,
    takes: (sp::Signal, Option<sp::CarriedKind>),
    render: bool,
) -> (Vec<sp::Spore>, Vec<sp::Thread>) {
    use sp::{Direction::*, InterfaceAccepts::*};
    let (signal, kind) = takes;
    let wire = kind.map_or(WireKind::Signal(signal), WireKind::Carried);
    // the "by hand" event spore: its outlet is the run's play (`weave::event_outlet` needs a Deck-driven world spore)
    let mut spores = vec![spore(
        "by-hand",
        "world",
        sp::Family::Event,
        ("By hand", Some("the run starts here by hand")),
        format!("{canvas}/by-hand"),
        sp::Driver::Deck,
        vec![item("events", "Events", sp::Signal::Event, Out, None, Many)],
    )];
    let mut threads = Vec::new();
    if render {
        spores.push(spore(
            "render",
            "render",
            sp::Family::Action,
            ("Render", Some(RENDER_DETAIL)),
            canvas.into(),
            sp::Driver::Deck,
            render_items(),
        ));
        threads.push(thread("start", ("by-hand", "events"), ("render", "start"), sp::Signal::Event));
        threads.push(thread("source", ("source", "out"), ("render", "scene"), sp::Signal::Scene));
    }
    // the pick spore before the output: the default takes the latest (`results` projects the policy card beside it)
    if let Some(pick) = pick::spore("pick".into(), format!("{canvas}/pick"), signal, wire) {
        if render {
            threads.push(thread("takes", ("render", "out"), ("pick", pick::TAKES), signal));
        }
        threads.push(thread("picked", ("pick", pick::OUTPUT), (OUTPUT, "in"), signal));
        spores.push(pick);
    }
    // the output the slot is locked to
    let inlet = kind.map_or_else(|| signal.as_str().to_string(), |k| k.as_str().to_string());
    spores.push(spore(
        OUTPUT,
        "output",
        sp::Family::Entity,
        (output, Some("the slot's asset: whichever version the pick names")),
        format!("{canvas}/output"),
        sp::Driver::Editor,
        vec![item("in", &inlet, signal, In, kind.map(|k| vec![k]), One)],
    ));
    (spores, threads)
}

/// A shipped canvas's stored spores and threads for a slot requiring `requires`: never its source spore (the use
/// injects it), and the "source" wire only when the slot has a source (without one there is nothing to weave in).
pub(crate) fn shipped(canvas: &str, requires: &[sp::Required]) -> (Vec<sp::Spore>, Vec<sp::Thread>) {
    let output = crate::startup::required(requires, OUTPUT).map_or(OUTPUT, |output| output.label.as_str());
    let video = (sp::Signal::Picture, Some(sp::CarriedKind::Video));
    let still = (sp::Signal::Picture, Some(sp::CarriedKind::Still));
    let (spores, mut threads) = if canvas == INK {
        // Ink's master is the inked still: the slot's scene through Frame in this look, picked into the one still output.
        let (mut spores, mut threads) = fresh(canvas, output, still, false);
        let mut frame = spore(
            "frame",
            FRAME,
            sp::Family::Action,
            ("Frame", Some(FRAME_DETAIL)),
            format!("{canvas}/frame"),
            sp::Driver::Deck,
            frame_items(),
        );
        if let Some(look) = frame.interface.as_mut().and_then(|interface| interface.items.iter_mut().find(|item| item.id == FRAME_LOOK)) {
            look.text = Some(INK.into());
        }
        let at = spores.iter().position(|spore| spore.id == "pick").unwrap_or(spores.len());
        spores.insert(at, frame);
        threads.push(thread("start", ("by-hand", "events"), ("frame", "start"), sp::Signal::Event));
        threads.push(thread("source", ("source", "out"), ("frame", "scene"), sp::Signal::Scene));
        threads.push(thread("takes", ("frame", "out"), ("pick", pick::TAKES), sp::Signal::Picture));
        (spores, threads)
    } else {
        fresh(canvas, output, video, true)
    };
    if crate::startup::required(requires, SOURCE).is_none() {
        threads.retain(|t| t.id != "source");
    }
    (spores, threads)
}

/// The canvas the slot's `ref` names, authored into `weave`: the shipped canvas's spores, threads and problems.
/// `requires` are the slot's required spores (`startup::slot`): its source (none: the representation is based on
/// nothing) and its output, whose label the output spore shows. A `generator:<id>` that ships no canvas yet keeps its
/// results and gets an honest warning.
pub fn author(weave: &mut sp::Weave, canvas: &str, requires: &[sp::Required]) {
    let source = crate::startup::required(requires, SOURCE);
    if canvas != RENDER && canvas != INK {
        weave.problems.push(sp::Problem {
            at: weave.context.clone(),
            severity: sp::Severity::Warning,
            text: format!("{canvas} is no shipped canvas yet: only the slot's results show."),
        });
        return;
    }
    let machine = if canvas == INK { "frame" } else { "render" };
    let (mut spores, threads) = shipped(canvas, requires);
    // the source: the slot's base, feeding the drawing spore's scene inlet
    let mut fed = false;
    if let Some(source) = source {
        let (spore, feeds) = required_spore(source);
        fed = feeds;
        let at = spores.iter().position(|s| s.id == machine).unwrap_or(spores.len());
        spores.insert(at, spore);
    } else {
        weave.problems.push(sp::Problem {
            at: machine.into(),
            severity: sp::Severity::Warning,
            text: "the canvas has no source: the representation is not based on another one".into(),
        });
    }
    weave.spores.extend(spores);
    weave.threads.extend(threads);
    if source.is_some() && !fed {
        weave.problems.push(sp::Problem {
            at: "source".into(),
            severity: sp::Severity::Warning,
            text: "the canvas's drawing spore takes a scene; this base cannot feed it yet".into(),
        });
    }
}
