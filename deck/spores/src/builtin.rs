//! The spore canvases the platform ships (#1114, TRANSFORMS §6): the authored spores and threads a built-in canvas
//! projects into a slot's canvas until stored canvas documents arrive (TRANSFORMS §6a). "Scene to video"
//! (`generator:render`) is the built-in Render canvas: the slot's base spore feeds Render, whose takes the pick
//! spore sends on to the output the slot is locked to; a "by hand" event spore carries the run's play. The render
//! backend is not wired yet – a run leaves a failed, honestly marked version (`results::story::run`).
use crate::results::pick;
use protocol::spore_checks::{self, WireKind};
use protocol::spore_network as sp;

/// the built-in Render canvas's Library address – the shipped "Scene to video" example (TRANSFORMS §6)
pub const RENDER: &str = "generator:render";

/// why a shipped canvas's run cannot render yet: the honest mark a stubbed run's version carries
pub const NOT_WIRED: &str = "the render backend is not wired yet (#1114)";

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
        address,
        driver,
        interface: Some(sp::Interface { items }),
        faces: None,
        ports,
        enter: None,
        can_open_editor: None,
        picture: None,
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

/// the spore id the authored weave reserves for the slot's own source (TRANSFORMS §6a.1: "Its own are:
/// the source (this slot's)") – never stored in a canvas document, injected per slot
pub(crate) const SOURCE: &str = "source";

/// the spore id of the output the slot is locked to: its label is the slot's, so a stored canvas's
/// output spore is relabelled per use
pub(crate) const OUTPUT: &str = "output";

/// does the platform ship a canvas under this `generator:<id>` (its document then comes from `author`)
pub fn ships(canvas: &str) -> bool {
    canvas == RENDER
}

/// The slot's own source spore: the base representation's id, address (`ref`) and kind, feeding Render's
/// scene inlet. `fed` says the base's kind can feed the built-in Render; the caller warns when it cannot.
pub(crate) fn source(base: &Base) -> (sp::Spore, bool) {
    let (signal, kinds) = carried(&base.kind);
    let fed = base.kind == "scene";
    let spore = spore(
        SOURCE,
        SOURCE,
        sp::Family::Entity,
        (&base.label, Some("the base")),
        base.address.clone(),
        sp::Driver::Deck,
        vec![item("out", "Base", signal, sp::Direction::Out, kinds, sp::InterfaceAccepts::One)],
    );
    (spore, fed)
}

/// what a base of `kind` carries on the source spore's outlet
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

/// A DMX input spore's entry in the add list: its threshold crossings and its channel level as a control outlet.
pub(crate) fn dmx_event(id: &str, label: &str) -> spore_checks::Candidate {
    let events = item("events", "Threshold", sp::Signal::Event, sp::Direction::Out, None, sp::InterfaceAccepts::Many);
    let value = item("value", "Value", sp::Signal::Control, sp::Direction::Out, None, sp::InterfaceAccepts::One);
    spore_checks::Candidate::new(id, label, sp::Family::Event, vec![events, value])
}

/// the built-in Render's Interface: a scene and optional hand-drawn sketches in, a video out
pub(crate) fn render_items() -> Vec<sp::InterfaceItem> {
    use sp::{Direction::*, InterfaceAccepts::*};
    let mut sketch = item("sketch", "Sketch", sp::Signal::Picture, In, Some(vec![sp::CarriedKind::Still]), Many);
    sketch.optional = Some(true);
    vec![
        item("start", "Start", sp::Signal::Event, In, None, Many),
        item("scene", "Scene", sp::Signal::Scene, In, Some(vec![sp::CarriedKind::Scene]), One),
        sketch,
        item("out", "Video", sp::Signal::Picture, Out, Some(vec![sp::CarriedKind::Video]), One),
    ]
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

/// The candidate id prefix of an addressed event (#1151): `event:address:<address>` makes an
/// `event:address` spore whose `address` is the listened one (as the source spore's is its base's).
pub const ADDRESSED: &str = "event:address:";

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
        "render" => Some(NOT_WIRED),
        DRIVER => Some("your own AI, over the MCP"),
        INSTRUCTIONS => Some("a designer makes it; the upload lands as a version"),
        PROMPT => Some("its text takes variables in braces: {action} and {view} from the slot, the master's own from each use"),
        _ => None,
    };
    spore(
        id,
        &candidate.id,
        candidate.family,
        (&candidate.label, detail),
        format!("{canvas}/{id}"),
        sp::Driver::Deck,
        candidate.items.clone(),
    )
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
            ("Render", Some(NOT_WIRED)),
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

/// The canvas the slot's `ref` names, authored into `weave`: the shipped canvas's spores, threads and problems.
/// `base` is the representation's `based.on` resolved (none: the source is missing); `output` is the label the
/// output spore shows (the representation's name). A `generator:<id>` that ships no canvas yet keeps its results
/// and gets an honest warning.
pub fn author(weave: &mut sp::Weave, canvas: &str, base: Option<&Base>, output: &str) {
    if canvas != RENDER {
        weave.problems.push(sp::Problem {
            at: weave.context.clone(),
            severity: sp::Severity::Warning,
            text: format!("{canvas} is no shipped canvas yet: only the slot's results show."),
        });
        return;
    }
    let (mut spores, mut threads) = fresh(canvas, output, (sp::Signal::Picture, Some(sp::CarriedKind::Video)), true);
    // the source: the slot's base, feeding Render's scene inlet; without a base no source spore is injected and
    // the stored "source" wire goes with it (there is nothing to weave in)
    let mut fed = false;
    if let Some(base) = base {
        let (spore, feeds) = source(base);
        fed = feeds;
        let at = spores.iter().position(|s| s.id == "render").unwrap_or(spores.len());
        spores.insert(at, spore);
    } else {
        threads.retain(|t| t.id != "source");
        weave.problems.push(sp::Problem {
            at: "render".into(),
            severity: sp::Severity::Warning,
            text: "the canvas has no source: the representation is not based on another one".into(),
        });
    }
    weave.spores.extend(spores);
    weave.threads.extend(threads);
    if base.is_some() && !fed {
        weave.problems.push(sp::Problem {
            at: "source".into(),
            severity: sp::Severity::Warning,
            text: "the built-in Render takes a scene; this base cannot feed it yet".into(),
        });
    }
}
