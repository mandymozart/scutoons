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
        accepts,
    }
}

fn spore(
    id: &str,
    kind: &str,
    family: sp::Family,
    label: &str,
    detail: Option<&str>,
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
        &base.label,
        Some("the base"),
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

/// The spore kinds a stored canvas's add menu offers (TRANSFORMS §7, the start; the list is open and
/// grows with what the platform has): "By hand" starts a run by hand, Render turns the scene into a
/// video, Pick sends a version on. Each candidate carries the declaration the created spore keeps.
pub fn candidates() -> Vec<spore_checks::Candidate> {
    use sp::{Direction::*, InterfaceAccepts::*, Signal::*};
    let candidate = |id: &str, label: &str, family: sp::Family, items| {
        spore_checks::Candidate {
            id: id.into(),
            label: label.into(),
            family,
            items,
        }
    };
    vec![
        candidate(
            "event:hand",
            "By hand",
            sp::Family::Event,
            vec![item("events", "Events", Event, Out, None, Many)],
        ),
        candidate(
            "render",
            "Render",
            sp::Family::Action,
            vec![
                item("start", "Start", Event, In, None, Many),
                item("scene", "Scene", Scene, In, Some(vec![sp::CarriedKind::Scene]), One),
                item("out", "Video", Picture, Out, Some(vec![sp::CarriedKind::Video]), One),
            ],
        ),
        candidate(
            "pick",
            "Pick",
            sp::Family::Action,
            pick::spore(
                "pick".into(),
                String::new(),
                Picture,
                WireKind::Carried(sp::CarriedKind::Video),
            )
            .and_then(|spore| spore.interface)
            .map(|interface| interface.items)
            .unwrap_or_default(),
        ),
    ]
}

/// The spore an add row makes on the canvas `canvas` under `id` (`free_spore_id` picked it): the
/// candidate's declaration, addressed under the canvas's.
pub fn candidate_spore(candidate: &spore_checks::Candidate, id: &str, canvas: &str) -> sp::Spore {
    let detail = match candidate.id.as_str() {
        "event:hand" => Some("the run starts here by hand"),
        "render" => Some(NOT_WIRED),
        _ => None,
    };
    spore(
        id,
        &candidate.id,
        candidate.family,
        &candidate.label,
        detail,
        format!("{canvas}/{id}"),
        sp::Driver::Deck,
        candidate.items.clone(),
    )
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
    use sp::{Direction::*, InterfaceAccepts::*};
    // the "by hand" event spore: its outlet is the run's play (`weave::event_outlet` needs a Deck-driven world spore)
    weave.spores.push(spore(
        "by-hand",
        "world",
        sp::Family::Event,
        "By hand",
        Some("the run starts here by hand"),
        format!("{canvas}/by-hand"),
        sp::Driver::Deck,
        vec![item("events", "Events", sp::Signal::Event, Out, None, Many)],
    ));
    // the source: the slot's base, feeding Render's scene inlet
    let mut fed = false;
    if let Some(base) = base {
        let (spore, feeds) = source(base);
        fed = feeds;
        weave.spores.push(spore);
    } else {
        weave.problems.push(sp::Problem {
            at: "render".into(),
            severity: sp::Severity::Warning,
            text: "the canvas has no source: the representation is not based on another one".into(),
        });
    }
    // the built-in Render spore: a scene in a look, through the shots' cameras, a stretch, to a video
    weave.spores.push(spore(
        "render",
        "render",
        sp::Family::Action,
        "Render",
        Some(NOT_WIRED),
        canvas.into(),
        sp::Driver::Deck,
        vec![
            item("start", "Start", sp::Signal::Event, In, None, Many),
            item("scene", "Scene", sp::Signal::Scene, In, Some(vec![sp::CarriedKind::Scene]), One),
            item("out", "Video", sp::Signal::Picture, Out, Some(vec![sp::CarriedKind::Video]), One),
        ],
    ));
    // the pick spore before the output: the default takes the latest (`results` projects the policy card beside it)
    if let Some(pick) = pick::spore(
        "pick".into(),
        format!("{canvas}/pick"),
        sp::Signal::Picture,
        WireKind::Carried(sp::CarriedKind::Video),
    ) {
        weave.spores.push(pick);
    }
    // the output the slot is locked to: a video
    weave.spores.push(spore(
        OUTPUT,
        "output",
        sp::Family::Entity,
        output,
        Some("the slot's asset: whichever version the pick names"),
        format!("{canvas}/output"),
        sp::Driver::Editor,
        vec![item("in", "Video", sp::Signal::Picture, In, Some(vec![sp::CarriedKind::Video]), One)],
    ));
    weave.threads.push(thread("start", ("by-hand", "events"), ("render", "start"), sp::Signal::Event));
    if base.is_some() {
        weave.threads.push(thread("source", ("source", "out"), ("render", "scene"), sp::Signal::Scene));
        if !fed {
            weave.problems.push(sp::Problem {
                at: "source".into(),
                severity: sp::Severity::Warning,
                text: "the built-in Render takes a scene; this base cannot feed it yet".into(),
            });
        }
    }
    weave.threads.push(thread("takes", ("render", "out"), ("pick", pick::TAKES), sp::Signal::Picture));
    weave.threads.push(thread("picked", ("pick", pick::OUTPUT), ("output", "in"), sp::Signal::Picture));
}
