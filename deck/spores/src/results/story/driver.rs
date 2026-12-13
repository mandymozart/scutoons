//! The driver's seam (#1186, MASTERS.md §7 decision 2): the owner's own AI, outside the app, drives a slot's canvas
//! over the MCP – no model is called by the app. It reads what the canvas is and what a run would get, writes what a
//! driver writes (own values, a run by hand with its result as a new version, the pick, a master taken as an instance,
//! a clone, a weave change, an instance's overwrites and their take-back), and every rule is the one the editor runs: the
//! same refusals as `run_for`, the same pick spore, the same events delivered. One JSON request in, one JSON answer out
//! (`request`); a write answers with the changed chapter document, which the caller saves as a new draft. Unit 2 adds
//! what lives beside the chapter: a Library master's weave edited at its home, a master added to or taken out of a
//! bundle (deck-story `masters`), and a run for one shot of a blocked scene merged into the picked version
//! (deck-space `shot_run::write_shot`) – each answering with the changed document the caller saves as its new draft.
use serde::{Deserialize, Serialize};
use serde_json::Value;

use protocol::canvas_events;
use protocol::spore_network::{self as sp, End, Point};

use super::{authored, base, canvas, deliver, first_trail, frame, owner, parts, published, read, record_based, store, Slot};
use super::super::canvas::key;
use super::super::pick::{self, PickSpore, Rule};
use super::super::{Artifact, Finish, ItemId, Part, Results, RunSpec, Take};
use crate::authoring::edit::Command;
use crate::authoring::review::Answers;
use crate::authoring::{self, CanvasDoc, Over, Use};
use crate::{builtin, wildcard};
use deck_space::masters::{self, Bundle};
use deck_space::rig::content::Pin;
use deck_space::scene_document::SceneDocument;
use deck_space::story::MadeBy;
use deck_space::variables::OwnValues;

/// the "by hand" event spore's play every canvas a slot weaves carries (`builtin::fresh`)
pub const BY_HAND: (&str, &str) = ("by-hand", "events");

/// One slot of the chapter that holds a canvas: the scene, the representation path and the canvas's address.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SlotRef {
    pub scene: String,
    pub representation: String,
    pub canvas: String,
}

/// The representation the slot's source spore stands for (`based.on`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BaseView {
    pub label: String,
    pub address: String,
    pub kind: String,
}

/// One prompt spore's text, evaluated for one part (`None` = the whole output).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PromptView {
    pub spore: String,
    pub part: Option<String>,
    pub text: String,
}

/// Why a prompt spore's text does not evaluate for one part: the engine's code, the name and its sentence.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ProblemView {
    pub spore: String,
    pub part: Option<String>,
    pub code: String,
    pub name: Option<String>,
    pub text: String,
}

/// A wildcard spore that stands for nothing in this slot.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WildcardView {
    pub spore: String,
    pub why: String,
}

/// One version (a run, a take of it) the slot's results hold.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct VersionView {
    /// the id the pick names: `result.<run>` or `result.<run>.<take>`
    pub id: String,
    pub run: u32,
    pub take: Option<u32>,
    pub made_by: MadeBy,
    pub producer: String,
    pub result: Take,
    pub part: Option<Part>,
    pub picked: bool,
}

/// One overwrite the slot's use holds over its master (MASTERS.md rule 7, #1180): where (`at`, field names from the
/// canvas document's top, a spore by its id), the spore it is on, its value, the master's value it saw, and its mark –
/// `changed` (the master's value moved under it since, `now`; the overwrite holds) or `gone` (its spore left the master).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OverwriteView {
    pub at: Vec<String>,
    pub spore: Option<String>,
    pub value: Value,
    pub seen: Option<Value>,
    pub mark: Option<&'static str>,
    pub now: Option<Value>,
}

/// One spore or wire the slot's use adds over its master (MASTERS.md rule 7, #1180): its id (`spore` or `thread`), the
/// thing itself (`value`), and its mark – `clash` (the master took its id since: kept by the use, not laid over) or
/// `broken` (a wire with an end that left the master).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AdditionView {
    pub spore: Option<String>,
    pub thread: Option<String>,
    pub value: Value,
    pub mark: Option<&'static str>,
}

/// The slot's review mark (`story::review`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ReviewView {
    pub base: Option<String>,
    pub seen: Option<u32>,
    pub made_from: Option<u32>,
    pub waiting: bool,
    pub orphaned: bool,
}

/// What a slot's canvas is (#1186): the canvas its ref names and how the slot holds it, the document (stored, or the
/// shipped canvas's authored weave), what it outputs, its own values and prompts, and its versions with the pick.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct View {
    pub scene: String,
    pub representation: String,
    pub canvas: Option<String>,
    /// `home` (the slot changes the weave itself) or `instance` (it shares the master's: a parameter or a place is its
    /// overwrite, a weave change makes it a copy)
    #[serde(rename = "use")]
    pub holds: Option<&'static str>,
    /// "Instance of <name>" / "copy of <name> v<n>"
    pub label: Option<String>,
    pub document: Option<CanvasDoc>,
    /// the master's version the instance took; `document` is the master at that version
    pub pin: Option<Pin>,
    /// the kind word its required output yields (`scene`, `video`, `still` …): a `scene` is made of parts, the shots
    pub output: Option<String>,
    pub base: Option<BaseView>,
    /// the slot's story scene's shots, by id: the parts a prompt is evaluated for
    pub shots: Vec<String>,
    /// the names the master declares as its own (each use sets a value)
    pub declared: Vec<String>,
    pub own: OwnValues,
    /// an instance's overwrites over its master, with their marks (empty at home)
    pub overwrites: Vec<OverwriteView>,
    /// the spores and wires an instance adds over its master, spores first, with their marks (empty at home);
    /// `document` is the master's and does not hold them
    pub additions: Vec<AdditionView>,
    /// the master's spores and wires this instance left out when it took the version, by id (`take_back` brings one back)
    pub left_out: Vec<String>,
    pub prompts: Vec<PromptView>,
    pub problems: Vec<ProblemView>,
    pub wildcards: Vec<WildcardView>,
    pub versions: Vec<VersionView>,
    pub picked: Option<String>,
    /// a run's number while one is open
    pub running: Option<u32>,
    pub review: Option<ReviewView>,
}

/// Whether one shot's prompt evaluates (#1182): a run for that shot needs only its own values (MASTERS.md rule 11), so
/// a shot is `ready` when none of its prompts has a problem; `problems` says what each one lacks. Slot-wide refusals – no
/// producer, a wildcard that stands for nothing, nothing picked to take the rest from – are `Inputs.refusals`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ShotReady {
    pub shot: String,
    pub ready: bool,
    pub problems: Vec<ProblemView>,
}

/// One spore wired into an input of the run's producer, and the address it carries here: a wildcard what it stands for
/// in this slot, a Frame the still it makes (the shot through its camera), a Render the video it made here (#1121); a
/// prompt's text is in `Inputs.prompts`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FromView {
    pub spore: String,
    pub label: String,
    pub address: String,
}

/// One input of the run's producer and what reaches it (empty `from`: an optional input left empty).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FedView {
    pub item: String,
    pub optional: bool,
    pub from: Vec<FromView>,
}

/// What a run by hand would get (#1186 `read_run`): the producer the fired event starts when it is exactly one,
/// the provenance its version records, the prompt text it reads per shot, the version a run for one shot takes the
/// rest from – and every reason it refuses, as sentences (empty: it runs). Fan-out is the event's rule, but this
/// seam drives one run, so `producer` is none and `refusals` says why for more than one.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Inputs {
    pub canvas: String,
    pub fire: End,
    pub producer: Option<String>,
    /// the canvas's version and the base's version the run is made from
    pub version: u32,
    pub from: u32,
    pub shot: Option<String>,
    pub base: Option<BaseView>,
    /// the producer's inputs and what reaches each (none while the event starts no single producer)
    pub fed: Vec<FedView>,
    pub prompts: Vec<PromptView>,
    /// every shot of the slot's story scene with whether its own prompt evaluates (empty: a scene without shots)
    pub shots: Vec<ShotReady>,
    /// for one shot: the picked version the rest comes from, and its result
    pub rest: Option<String>,
    pub rest_result: Option<Artifact>,
    pub refusals: Vec<String>,
}

/// What a run by hand wrote.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Driven {
    /// the new version's run number and the ids of its takes
    pub run: u32,
    pub versions: Vec<String>,
    pub picked: Option<String>,
    /// the canvas's own events it published (`canvas.started`, `canvas.succeeded` / `canvas.failed`, `canvas.picked`)
    pub events: Vec<&'static str>,
}

/// One request of the driver's seam. The slot is a story scene's id and a representation path, as everywhere.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    Slots,
    View { scene: String, representation: String },
    Inputs { scene: String, representation: String, fire: Option<End>, shot: Option<String> },
    SetOwn { scene: String, representation: String, name: String, part: Option<String>, text: String },
    ClearOwn { scene: String, representation: String, name: String, part: Option<String> },
    Drive { scene: String, representation: String, fire: Option<End>, shot: Option<String>, takes: Vec<Take> },
    Pick { scene: String, representation: String, run: u32, take: Option<u32> },
    /// a master's unpublished draft as the slot's instance: it has no catalog version, so no pin
    TakeMaster { scene: String, representation: String, master: Box<CanvasDoc> },
    /// a master's published version (scene-content's `placements` entry) as the slot's instance, pinned to it. On a
    /// slot that follows this master already the master's changes are reviewed first: without `answers` for each the
    /// answer is the `review`, nothing changed
    TakeVersion {
        scene: String,
        representation: String,
        placement: Value,
        #[serde(default)]
        answers: Answers,
    },
    Clone { scene: String, representation: String },
    Edit { scene: String, representation: String, command: Command },
    /// what an instance lays over its master given back: the overwrite at `at`, everything of `spore` (its overwrites; an
    /// added spore with its wires), or the added wire `thread`
    TakeBack { scene: String, representation: String, at: Option<Vec<String>>, spore: Option<String>, thread: Option<String> },
    /// a Library master's weave changed at its home (the chapter is not read)
    EditMaster { master: Box<CanvasDoc>, command: Command },
    /// a master added to (`add`) or taken out of a bundle, against the universe's `others` and the `masters` there are
    BundleMaster {
        bundle: Bundle,
        master: String,
        add: bool,
        #[serde(default)]
        others: Vec<Bundle>,
        masters: Option<Vec<String>>,
    },
    /// a run for `shot` of a blocked scene merged into the picked version (`shot_run::write_shot`)
    MergeShot { picked: Box<SceneDocument>, shot: String, run: Box<SceneDocument> },
    /// a new canvas for the slot, its output locked to what the slot takes (the Library pick's Weave)
    Weave { scene: String, representation: String },
    /// the slot's canvas kept as the master `generator:<id>` in `bundle` (`tab::new_master`, rule 8): the slot is its
    /// first instance; the answer carries the master and the bundle to save as drafts
    NewMaster {
        scene: String,
        representation: String,
        id: String,
        name: String,
        bundle: Bundle,
        #[serde(default)]
        others: Vec<Bundle>,
        #[serde(default)]
        masters: Vec<String>,
    },
    /// a new bundle named `name` among the universe's `others` (the chapter is not read)
    NewBundle {
        name: String,
        #[serde(default)]
        others: Vec<Bundle>,
    },
    /// a slot that holds nothing starts as an instance of its bundle's master (`start::start`): `placement` is that
    /// master's newest published version
    Start { scene: String, representation: String, placement: Value },
    /// an event spore's play in the app, as the canvas's play button does (`by_hand::press`): a built-in producer (the
    /// Frame) makes its result here, any other run is the stub's marked version; the answer says why it was refused
    Press { scene: String, representation: String, fire: Option<End>, shot: Option<String> },
}

/// What an edit of a slot's canvas did: whether it changed the chapter and, when a weave change made an instance a copy,
/// the copy's address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edited {
    pub changed: bool,
    pub copy: Option<String>,
}

/// Every slot of the chapter that holds a canvas, in the chapter's order.
pub fn slots(doc: &Value) -> Vec<SlotRef> {
    super::slots(doc)
        .into_iter()
        .filter_map(|(scene, representation)| {
            let canvas = canvas(doc, &scene, &representation)?.to_string();
            Some(SlotRef { scene, representation, canvas })
        })
        .collect()
}

fn base_view(doc: &Value, scene: &str, representation: &str) -> Option<BaseView> {
    base(doc, scene, representation).map(|b| BaseView { label: b.label, address: b.address, kind: b.kind })
}

fn prompt_views(prompts: &super::Prompts) -> (Vec<PromptView>, Vec<ProblemView>) {
    let made = prompts.made.iter().map(|p| PromptView { spore: p.spore.clone(), part: p.part.clone(), text: p.text.clone() }).collect();
    let problems = prompts
        .problems
        .iter()
        .map(|p| ProblemView { spore: p.spore.clone(), part: p.part.clone(), code: p.problem.code.clone(), name: p.problem.name.clone(), text: p.problem.text.clone() })
        .collect();
    (made, problems)
}

fn wildcards(doc: &Value, chapter: &str, scene: &str, representation: &str, spores: &[protocol::spore_network::Spore]) -> Vec<WildcardView> {
    let here = wildcard::Context::slot(chapter, scene, representation);
    wildcard::unresolved(doc, Some(&here), spores).into_iter().map(|u| WildcardView { spore: u.spore, why: u.why }).collect()
}

fn versions(results: &Results) -> Vec<VersionView> {
    let picked = results.picked().map(|item| item.id);
    results
        .items()
        .iter()
        .map(|item| VersionView {
            id: key(item.id),
            run: item.id.run,
            take: item.id.take,
            made_by: item.made_by.clone(),
            producer: item.producer.clone(),
            result: item.take.clone(),
            part: item.part.clone(),
            picked: picked == Some(item.id),
        })
        .collect()
}

fn overwrite_views(doc: &Value, chapter: &str, scene: &str, representation: &str, over: &Over) -> Result<Vec<OverwriteView>, String> {
    Ok(super::overwrites(doc, chapter, scene, representation)?
        .into_iter()
        // the marked list leaves out the places of added spores, so each is found by its place
        .filter_map(|m| {
            let o = over.overwrites.iter().find(|o| o.at == m.at)?;
            let (mark, now) = match m.mark {
                None => (None, None),
                Some(deck_space::scene_based::Marked::Gone) => (Some("gone"), None),
                Some(deck_space::scene_based::Marked::Changed { now }) => (Some("changed"), now),
            };
            Some(OverwriteView { at: m.at, spore: m.spore, value: o.value.clone(), seen: o.seen.clone(), mark, now })
        })
        .collect())
}

fn addition_views(doc: &Value, chapter: &str, scene: &str, representation: &str, over: &Over) -> Result<Vec<AdditionView>, String> {
    super::additions(doc, chapter, scene, representation)?
        .into_iter()
        .map(|added| {
            let spore = over.spores.iter().find(|spore| added.spore.as_ref() == Some(&spore.id)).map(json).transpose()?;
            let thread = over.threads.iter().find(|thread| added.thread.as_ref() == Some(&thread.id)).map(json).transpose()?;
            let mark = if added.clash { Some("clash") } else { added.broken.then_some("broken") };
            Ok(AdditionView { spore: added.spore, thread: added.thread, value: spore.or(thread).unwrap_or_default(), mark })
        })
        .collect()
}

/// What the slot's canvas is (`View`). A slot without a canvas answers with an empty view; a slot that is none is
/// refused.
pub fn view(doc: &Value, chapter: &str, scene: &str, representation: &str) -> Result<View, String> {
    if super::rep_of(doc, scene, representation).is_none() {
        return Err(format!("{scene}/{representation} is no slot of this chapter."));
    }
    let canvas = canvas(doc, scene, representation).map(str::to_string);
    let based = base_view(doc, scene, representation);
    let results = read(doc, chapter, &super::level(scene, representation))?;
    let mut view = View {
        scene: scene.into(),
        representation: representation.into(),
        canvas: canvas.clone(),
        holds: None,
        label: None,
        document: None,
        pin: None,
        output: None,
        base: based,
        shots: parts(doc, scene, representation),
        declared: Vec::new(),
        own: super::own_values(doc, scene, representation)?,
        overwrites: Vec::new(),
        additions: Vec::new(),
        left_out: Vec::new(),
        prompts: Vec::new(),
        problems: Vec::new(),
        wildcards: Vec::new(),
        versions: results.as_ref().map(versions).unwrap_or_default(),
        picked: results.as_ref().and_then(Results::picked).map(|item| key(item.id)),
        running: results.as_ref().and_then(Results::running).map(|ticket| ticket.number()),
        review: super::review(doc, chapter, scene, representation)?.map(|r| ReviewView {
            base: r.base,
            seen: r.seen,
            made_from: r.made_from,
            waiting: r.waiting,
            orphaned: r.orphaned,
        }),
    };
    let Some(canvas) = canvas else { return Ok(view) };
    view.holds = super::canvas_use(doc, chapter, scene, representation)?.map(|u| match u {
        Use::Home => "home",
        Use::Instance => "instance",
    });
    view.label = super::canvas_label(doc, chapter, scene, representation)?;
    let over = results.as_ref().map(|r| r.over(&canvas)).unwrap_or_default();
    view.overwrites = overwrite_views(doc, chapter, scene, representation, &over)?;
    view.additions = addition_views(doc, chapter, scene, representation, &over)?;
    view.left_out = over.without_spores.iter().chain(&over.without_threads).cloned().collect();
    view.document = Some(super::master_of(doc, scene, representation, &canvas)?);
    view.output = view.document.as_ref().and_then(super::output_of);
    view.pin = super::pinned::pin(doc, scene, representation)?;
    view.declared = super::declared(doc, scene, representation)?.into_iter().collect();
    let (prompts, problems) = prompt_views(&super::prompts(doc, chapter, scene, representation)?);
    view.prompts = prompts;
    view.problems = problems;
    let weave = authored(doc, chapter, scene, representation, &canvas, representation)?;
    view.wildcards = wildcards(doc, chapter, scene, representation, &weave.spores);
    Ok(view)
}

/// What a run by hand of the slot's canvas would get (`Inputs`): `fire` is the event spore's outlet it fires (default
/// the "by hand" one), `shot` one shot of the slot's story scene (`None` = all of them). Read only.
pub fn inputs(doc: &Value, chapter: &str, scene: &str, representation: &str, fire: Option<&End>, shot: Option<&str>) -> Result<Inputs, String> {
    inputs_for(doc, chapter, scene, representation, fire, shot, true)
}

/// `inputs`, with `one_run` saying whether the caller is the driver's one-run seam (the editor's
/// event play is not: fan-out is its rule, so the seam's own limit is no refusal of the play).
pub(crate) fn inputs_for(doc: &Value, chapter: &str, scene: &str, representation: &str, fire: Option<&End>, shot: Option<&str>, one_run: bool) -> Result<Inputs, String> {
    let Some(canvas) = canvas(doc, scene, representation).map(str::to_string) else {
        return Err("The slot has no canvas to run.".into());
    };
    let fire = fire.cloned().unwrap_or_else(|| End { spore: BY_HAND.0.into(), port: BY_HAND.1.into() });
    let weave = authored(doc, chapter, scene, representation, &canvas, representation)?;
    let slot = Slot::new(chapter, scene, representation);
    let gate = super::condition::gate(doc, &slot, &weave, &fire, shot)?;
    let ends = &gate.ends;
    let mut producers: Vec<String> = Vec::new();
    for end in ends.iter().filter(|end| end.port != pick::EVENT) {
        if !producers.contains(&end.spore) {
            producers.push(end.spore.clone());
        }
    }
    let producer = (producers.len() == 1).then(|| producers[0].clone());
    // a broken condition on the way refuses the run with its problem
    let mut refusals = gate.refusals.clone();
    if one_run && producers.len() > 1 {
        refusals.push(format!(
            "The event starts more than one producer ({}); this driver seam cannot drive them as one run.",
            producers.join(", ")
        ));
    }
    if let Some(shot) = shot {
        if let Some(problem) = super::part_problem(doc, chapter, scene, representation, shot)? {
            refusals.push(problem);
        }
    }
    if producers.is_empty() && gate.refusals.is_empty() {
        // a condition that does not hold says so; with none, the event starts nothing
        let mut stopped: Vec<String> = Vec::new();
        for stop in &gate.stops {
            if !stopped.contains(&stop.sentence) {
                stopped.push(stop.sentence.clone());
            }
        }
        if stopped.is_empty() {
            refusals.push("The event starts nothing on this canvas.".into());
        }
        refusals.extend(stopped);
    }
    // a required input of a producer with nothing wired in refuses its run; an optional one runs empty (#1178)
    for producer in &producers {
        refusals.extend(
            crate::inputs::missing(&weave, producer).into_iter().map(|item| format!("{producer}: its required input {item} has nothing wired in.")),
        );
    }
    let unresolved = wildcards(doc, chapter, scene, representation, &weave.spores);
    let fed = match &producer {
        Some(producer) => fed(doc, chapter, scene, representation, &weave, producer),
        None => Vec::new(),
    };
    // a Frame feeding the producer that makes nothing says why, unless a wildcard behind it says so already; a Render
    // feeding it that has made no video yet says so too (#1121)
    if unresolved.is_empty() {
        for from in fed.iter().flat_map(|input| &input.from) {
            if let Some(Err(why)) = frame::made(doc, chapter, scene, representation, &weave, &from.spore) {
                refusals.push(format!("{}: {why}", from.spore));
            }
            if let Some(Err(why)) = super::render::captured(doc, chapter, scene, representation, &weave, &from.spore) {
                refusals.push(why);
            }
        }
    }
    refusals.extend(unresolved.into_iter().map(|w| format!("{}: {}", w.spore, w.why)));
    // every shot's prompt, each shot's readiness; a run for one shot refuses only for that shot's problems
    let (prompts, problems) = prompt_views(&super::prompts_in(doc, &slot, &weave, None)?);
    let ready = parts(doc, scene, representation)
        .into_iter()
        .map(|id| {
            let mine: Vec<ProblemView> = problems.iter().filter(|p| p.part.as_deref() == Some(id.as_str())).cloned().collect();
            ShotReady { ready: mine.is_empty(), shot: id, problems: mine }
        })
        .collect();
    let counted = problems.into_iter().filter(|p| shot.is_none() || p.part.is_none() || p.part.as_deref() == shot);
    refusals.extend(counted.map(|p| match &p.part {
        Some(part) => format!("{} (shot {part}): {}", p.spore, p.text),
        None => format!("{}: {}", p.spore, p.text),
    }));
    let results = read(doc, chapter, &slot.level())?;
    let rest = shot.and(results.as_ref().and_then(Results::rest));
    let version = super::canvas_version(doc, scene, representation)?;
    Ok(Inputs {
        canvas,
        fire,
        producer,
        version,
        from: super::seen(doc, scene, representation),
        shot: shot.map(str::to_string),
        base: base_view(doc, scene, representation),
        fed,
        prompts: prompts.into_iter().filter(|p| shot.is_none() || p.part.as_deref() == shot || p.part.is_none()).collect(),
        shots: ready,
        rest: rest.map(key),
        rest_result: rest.and_then(|id| results.as_ref()?.item(id)?.take.artifact().cloned()),
        refusals,
    })
}

/// The inputs `producer` reads in the slot's authored `weave` and what reaches each (`FedView`).
fn fed(doc: &Value, chapter: &str, scene: &str, representation: &str, weave: &protocol::spore_network::Weave, producer: &str) -> Vec<FedView> {
    crate::inputs::inputs(weave, producer)
        .into_iter()
        .map(|input| FedView {
            from: input
                .from
                .iter()
                .filter_map(|end| weave.spores.iter().find(|s| s.id == end.spore))
                .map(|spore| FromView {
                    spore: spore.id.clone(),
                    label: spore.label.clone(),
                    address: match frame::made(doc, chapter, scene, representation, weave, &spore.id)
                        .or_else(|| super::render::captured(doc, chapter, scene, representation, weave, &spore.id))
                    {
                        Some(Ok(made)) => made,
                        _ => spore.address.clone(),
                    },
                })
                .collect(),
            item: input.item,
            optional: input.optional,
        })
        .collect()
}

/// A run by hand (#1186): the driver ran the canvas outside the app and hands its `takes`; they land as one new
/// version of the slot – for one shot, which keeps the rest from the picked version, or for all – and the canvas's
/// pick spore picks by its rule. Refused, the document unchanged, for every reason `inputs` names.
pub fn drive(doc: &mut Value, chapter: &str, scene: &str, representation: &str, fire: Option<&End>, shot: Option<&str>, takes: Vec<Take>) -> Result<Driven, String> {
    let inputs = inputs(doc, chapter, scene, representation, fire, shot)?;
    if !inputs.refusals.is_empty() {
        return Err(inputs.refusals.join(" "));
    }
    if takes.is_empty() {
        return Err("A run by hand writes at least one take.".into());
    }
    if takes.iter().filter_map(Take::artifact).any(|a| a.work.trim().is_empty()) {
        return Err("A take's result names no work.".into());
    }
    let producer = inputs.producer.clone().unwrap_or_default();
    let weave = authored(doc, chapter, scene, representation, &inputs.canvas, representation)?;
    if frame::made_here(&weave, &producer) {
        return Err(format!("{producer} makes its still in the app, with no driver: press its event instead."));
    }
    let near = weave.canvas.as_ref().and_then(|c| c.placed.as_ref()).and_then(|placed| placed.get(&producer)).cloned().unwrap_or(Point { x: 0.0, y: 0.0 });
    let slot = Slot::new(chapter, scene, representation);
    let gate = super::condition::gate(doc, &slot, &weave, &inputs.fire, shot)?;
    super::record_conditions(doc, &slot, &gate.met)?;
    let trail = first_trail(&slot, &gate.ends, &gate.via);
    super::restart_loops(doc, &slot, &gate.via)?;
    let level = slot.level();
    let mut results = read(doc, chapter, &level)?.unwrap_or_else(|| Results::new(owner(chapter, &level)));
    let spec = RunSpec { canvas: inputs.canvas.clone(), version: inputs.version, from: inputs.from, producer, near };
    let ticket = results.restart_for_trail(Some(spec), shot.map(str::to_string), Some(trail.clone())).started.ok_or("The run could not start.")?;
    let picker = PickSpore::in_weave(&weave, "pick", Rule::Latest).unwrap_or_default();
    let count = takes.len();
    let finished = results.finish(&ticket, takes, &picker);
    record_based(doc, scene, representation, &results)?;
    store(doc, &level, &results)?;
    let mut events = vec![canvas_events::STARTED];
    match finished {
        Finish::Finished { picked, .. } => {
            events.push(canvas_events::SUCCEEDED);
            if picked.is_some() {
                events.push(canvas_events::PICKED);
            }
        }
        _ => events.push(canvas_events::FAILED),
    }
    deliver(doc, published(&slot, events.clone(), &trail))?;
    let run = ticket.number();
    let versions = (1..=count)
        .map(|index| key(ItemId { run, take: (count > 1).then_some(index as u32) }))
        .collect();
    let picked = read(doc, chapter, &level)?.and_then(|r| r.picked().map(|item| key(item.id)));
    Ok(Driven { run, versions, picked, events })
}

/// The pick by hand: version `run` (take `take` of a run with several) becomes the slot's pick. Refused on a version
/// the slot does not hold or one without a result. `true` = the document changed.
pub fn pick(doc: &mut Value, chapter: &str, scene: &str, representation: &str, run: u32, take: Option<u32>) -> Result<bool, String> {
    let id = ItemId { run, take };
    let results = read(doc, chapter, &super::level(scene, representation))?.ok_or("The slot has no versions yet.")?;
    let item = results.item(id).ok_or_else(|| format!("The slot holds no version {}.", key(id)))?;
    if item.take.artifact().is_none() {
        return Err(format!("Version {} holds no result to pick.", key(id)));
    }
    super::edit(doc, chapter, scene, representation, super::Command::Pick { id: key(id) })
}

/// A Library master's draft taken as the slot's instance, without a pin (a published version is `pinned::take_version`): the master's document lands in the chapter's
/// `canvases` as it is – its home stays the Library, so the slot shares it locked – and the slot's ref names it. Refused
/// on a canvas that is no master and while the chapter holds another version of it. `true` = the document changed.
pub fn take_master(doc: &mut Value, scene: &str, representation: &str, master: &CanvasDoc) -> Result<bool, String> {
    if master.home != authoring::LIBRARY {
        return Err(format!("{} is no master: its home is {}, not the Library.", master.id, master.home));
    }
    let mut changed = false;
    match authoring::read(doc, &master.id)? {
        Some(held) if held.version != master.version => {
            return Err(format!("The chapter holds {} v{} already: its instances stay on that version (rule 3).", master.id, held.version));
        }
        Some(_) => {}
        None => {
            let mut next = doc.clone();
            authoring::store(&mut next, master)?;
            // the stored document passes the same checks every read makes
            authoring::read(&next, &master.id)?;
            *doc = next;
            changed = true;
        }
    }
    Ok(super::use_as_instance(doc, scene, representation, &master.id)? || changed)
}

/// One change of the slot's canvas, as the editor takes it: `story::canvas_edit` decides and does it (MASTERS.md rule 7).
/// `copy` is the canvas the slot names after a change of its master's own weave.
pub fn edit(doc: &mut Value, chapter: &str, scene: &str, representation: &str, command: &Command) -> Result<Edited, String> {
    let before = canvas(doc, scene, representation).map(str::to_string);
    let changed = super::canvas_edit(doc, chapter, scene, representation, command)?;
    let copy = canvas(doc, scene, representation).filter(|now| before.as_deref() != Some(*now)).map(str::to_string);
    Ok(Edited { changed, copy })
}

/// A Library master's weave changed at its home (#1186 unit 2): the same edit as at a slot's home, checked against the
/// master's own authored weave (no slot, so no source injected), its version bumped; the changed document must still be
/// a master (deck-story `masters::master_problems`). Refused for a canvas that is no master and for a shipped one (read
/// only: change a copy). `true` = changed; refused, `master` is untouched.
pub fn edit_master(master: &mut CanvasDoc, command: &Command) -> Result<bool, String> {
    if master.home != authoring::LIBRARY {
        return Err(format!("{} is no master: its home is {}, not the Library.", master.id, master.home));
    }
    if builtin::ships(&master.id) {
        return Err(format!("{} is shipped with the platform and read only: change a copy.", master.name));
    }
    let id = masters::master_id(&master.id).ok_or_else(|| format!("'{}' is no master (generator:<id>).", master.id))?.to_string();
    let mut check = sp::Weave {
        scope: sp::Scope::Story,
        toons: None,
        context: master.id.clone(),
        levels: Vec::new(),
        spores: Vec::new(),
        threads: Vec::new(),
        stubs: Vec::new(),
        problems: Vec::new(),
        canvas: None,
        home: None,
    };
    authoring::author(&mut check, master, &crate::startup::master(master));
    let mut next = master.clone();
    if !next.edit(authoring::LIBRARY, &check, command)? {
        return Ok(false);
    }
    let problems = masters::master_problems(&id, &serde_json::to_value(&next).map_err(|why| why.to_string())?);
    if !problems.is_empty() {
        return Err(problems.join("; "));
    }
    *master = next;
    Ok(true)
}

/// A master added to (`add`) or taken out of a bundle (#1186 unit 2, deck-story `Bundle::add_master` / `remove_master`),
/// then the whole bundle checked as the catalog stores it (`Bundle::save_problems`): against the universe's `others`
/// (a master is in one bundle), the `masters` there are (`None` = not asked; the shipped ones always are) and the bundle
/// as it was. Refused with every problem, `bundle` untouched.
pub fn bundle_master(bundle: &mut Bundle, master: &str, add: bool, others: &[Bundle], known: Option<&[String]>) -> Result<(), String> {
    let mut next = bundle.clone();
    if add {
        next.add_master(master)?;
    } else {
        next.remove_master(master)?;
    }
    let known = known.map(|given| {
        let mut all = given.to_vec();
        all.extend(next.masters.iter().filter(|m| builtin::ships(m)).cloned());
        all
    });
    let problems = next.save_problems(&bundle.id, others, known.as_deref(), Some(&*bundle));
    if !problems.is_empty() {
        return Err(problems.join("; "));
    }
    *bundle = next;
    Ok(())
}

/// One driver request on the chapter document (`Request`). A read answers with its view; a write answers with
/// `{ changed, doc, … }` – the changed chapter document the caller saves as a new draft – and changes `doc` in place.
pub fn request(doc: &mut Value, chapter: &str, request: Request) -> Result<Value, String> {
    let written = |doc: &Value, changed: bool, extra: Value| -> Value {
        let mut out = serde_json::json!({ "changed": changed, "doc": doc });
        if let (Some(out), Value::Object(extra)) = (out.as_object_mut(), extra) {
            out.extend(extra);
        }
        out
    };
    Ok(match request {
        Request::Slots => json(&slots(doc))?,
        Request::View { scene, representation } => json(&view(doc, chapter, &scene, &representation)?)?,
        Request::Inputs { scene, representation, fire, shot } => json(&inputs(doc, chapter, &scene, &representation, fire.as_ref(), shot.as_deref())?)?,
        Request::SetOwn { scene, representation, name, part, text } => {
            let changed = super::set_own(doc, &scene, &representation, &name, part.as_deref(), &text)?;
            written(doc, changed, Value::Null)
        }
        Request::ClearOwn { scene, representation, name, part } => {
            let changed = super::clear_own(doc, &scene, &representation, &name, part.as_deref())?;
            written(doc, changed, Value::Null)
        }
        Request::Drive { scene, representation, fire, shot, takes } => {
            let driven = drive(doc, chapter, &scene, &representation, fire.as_ref(), shot.as_deref(), takes)?;
            written(doc, true, serde_json::json!({ "run": json(&driven)? }))
        }
        Request::Pick { scene, representation, run, take } => {
            let changed = pick(doc, chapter, &scene, &representation, run, take)?;
            written(doc, changed, Value::Null)
        }
        Request::TakeMaster { scene, representation, master } => {
            let changed = take_master(doc, &scene, &representation, &master)?;
            written(doc, changed, serde_json::json!({ "canvas": master.id }))
        }
        Request::TakeVersion { scene, representation, placement, answers } => {
            let review = super::pinned::review(doc, &scene, &representation, &placement, &answers)?;
            if let Some(waiting) = review.as_ref().filter(|review| review.waits()) {
                return Ok(written(doc, false, serde_json::json!({ "review": json(waiting)? })));
            }
            let changed = match &review {
                Some(_) => super::pinned::close_review(doc, chapter, &scene, &representation, &placement, &answers)?,
                None => super::pinned::take_version(doc, chapter, &scene, &representation, &placement)?,
            };
            let canvas = canvas(doc, &scene, &representation).map(str::to_string);
            let pin = super::pinned::pin(doc, &scene, &representation)?;
            written(doc, changed, serde_json::json!({ "canvas": canvas, "pin": pin, "kept_values": review.map(|review| review.dropped) }))
        }
        Request::Clone { scene, representation } => {
            let clone = super::clone_for_slot(doc, chapter, &scene, &representation)?.ok_or("The slot has no canvas to clone.")?;
            written(doc, true, serde_json::json!({ "canvas": clone }))
        }
        Request::Edit { scene, representation, command } => {
            let edited = edit(doc, chapter, &scene, &representation, &command)?;
            let extra = match edited.copy {
                Some(copy) => serde_json::json!({ "copy": copy }),
                None => Value::Null,
            };
            written(doc, edited.changed, extra)
        }
        Request::TakeBack { scene, representation, at, spore, thread } => {
            let which = match (at, spore, thread) {
                (Some(at), None, None) => super::TakeBack::At(at),
                (None, Some(spore), None) => super::TakeBack::Spore(spore),
                (None, None, Some(thread)) => super::TakeBack::Thread(thread),
                _ => return Err("Take back one overwrite (at), everything of a spore (spore) or an added wire (thread).".into()),
            };
            let changed = super::take_back(doc, chapter, &scene, &representation, &which)?;
            written(doc, changed, Value::Null)
        }
        Request::EditMaster { mut master, command } => {
            let changed = edit_master(&mut master, &command)?;
            serde_json::json!({ "changed": changed, "doc": json(&master)? })
        }
        Request::BundleMaster { mut bundle, master, add, others, masters } => {
            bundle_master(&mut bundle, &master, add, &others, masters.as_deref())?;
            serde_json::json!({ "changed": true, "doc": json(&bundle)? })
        }
        Request::MergeShot { picked, shot, run } => {
            let merged = deck_space::shot_run::write_shot(&picked, &shot, &run)?;
            serde_json::json!({ "changed": true, "doc": json(&merged)? })
        }
        Request::Weave { scene, representation } => {
            let made = super::weave_for_slot(doc, chapter, &scene, &representation)?;
            written(doc, made.is_some(), serde_json::json!({ "canvas": made }))
        }
        Request::NewMaster { scene, representation, id, name, bundle, others, masters } => {
            let made = super::tab::new_master(doc, chapter, (&scene, &representation), (&id, &name), &bundle, &others, &masters)?;
            written(doc, true, serde_json::json!({ "master": json(&made.master)?, "bundle": json(&made.bundle)? }))
        }
        Request::NewBundle { name, others } => {
            let made = deck_space::masters::new_bundle(&others, &name)?;
            serde_json::json!({ "changed": true, "doc": json(&made)? })
        }
        Request::Press { scene, representation, fire, shot } => {
            let before = doc.clone();
            let fire = fire.unwrap_or_else(|| End { spore: BY_HAND.0.into(), port: BY_HAND.1.into() });
            let refusals = super::by_hand::press(doc, chapter, &scene, &representation, &fire, Point { x: 0.0, y: 0.0 }, shot.as_deref())?;
            let picked = read(doc, chapter, &super::level(&scene, &representation))?.and_then(|r| r.picked().map(|item| key(item.id)));
            let shown = super::shown(doc, chapter, &scene, &representation)?;
            let changed = *doc != before;
            written(doc, changed, serde_json::json!({ "refusals": refusals, "picked": picked, "shown": shown }))
        }
        Request::Start { scene, representation, placement } => {
            let changed = super::start::start(doc, chapter, &scene, &representation, &placement)?;
            let pin = super::pinned::pin(doc, &scene, &representation)?;
            written(doc, changed, serde_json::json!({ "canvas": canvas(doc, &scene, &representation), "pin": pin }))
        }
    })
}

/// a serializable answer as JSON, its error as text
fn json<T: Serialize>(value: &T) -> Result<Value, String> {
    serde_json::to_value(value).map_err(|why| why.to_string())
}
