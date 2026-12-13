//! Wildcard spores (MASTERS.md rule 5, #1176): a spore that stands for something relative to where
//! the canvas is used – this slot, this shot, this scene's canon, its sketches. A master canvas holds
//! them unresolved (`this:<what>` is their stored address, `wildcard:<what>` their kind); each use
//! resolves them from its own slot's context, so one definition works in every slot. A wildcard can
//! only point at what the slot's context has (the shot, its story scene, the chapter, the toon), and
//! a canvas with an unresolved wildcard does not run (`results::story::run` refuses it). Opened with
//! no slot (a master from the Library) every wildcard stands for nothing: `unresolved(.., None, ..)`.
//!
//! Resolution reads the chapter document the slot lives in, as `results::story` does; the projected
//! weave shows what each wildcard stands for "here", the stored canvas keeps the wildcard.
use deck_space::story::Shot;
use deck_space::variables;
use protocol::spore_checks::Candidate;
use protocol::spore_network as sp;
use serde_json::Value;

/// the stored address prefix of a wildcard spore: `this:canon`
pub const ADDRESS: &str = "this:";
/// the kind prefix of a wildcard spore and its add-menu candidate: `wildcard:canon`
pub const KIND: &str = "wildcard:";

/// What a wildcard stands for, relative to the slot the canvas is used in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Wildcard {
    /// the slot the canvas is used for (its representation, or a webtoon slice's picture)
    Slot,
    /// the shot the slot is for, seen through its camera in its story scene's blocking; a slot that is for no
    /// shot, or a shot not blocked yet, leaves it unresolved
    Shot,
    /// the slot's story scene's canon representation
    Canon,
    /// the slot's story scene's sketches; none is a resolution too (an empty set)
    Sketches,
}

impl Wildcard {
    pub const ALL: [Wildcard; 4] = [Wildcard::Slot, Wildcard::Shot, Wildcard::Canon, Wildcard::Sketches];

    /// its word in the address and the kind: `slot`, `shot`, `canon`, `sketches`
    pub const fn name(self) -> &'static str {
        match self {
            Wildcard::Slot => "slot",
            Wildcard::Shot => "shot",
            Wildcard::Canon => "canon",
            Wildcard::Sketches => "sketches",
        }
    }

    /// what the spore and the add row show
    pub const fn label(self) -> &'static str {
        match self {
            Wildcard::Slot => "This slot",
            Wildcard::Shot => "This shot",
            Wildcard::Canon => "This scene's canon",
            Wildcard::Sketches => "Its sketches",
        }
    }

    fn of_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|w| w.name() == name)
    }

    /// the stored address: `this:<name>`
    pub fn address(self) -> String {
        format!("{ADDRESS}{}", self.name())
    }

    /// the spore kind: `wildcard:<name>`
    pub fn kind(self) -> String {
        format!("{KIND}{}", self.name())
    }

    /// the wildcard a spore is, by its kind (`wildcard:<name>`); `None` for every other spore
    pub fn of(spore: &sp::Spore) -> Option<Self> {
        spore.kind.strip_prefix(KIND).and_then(Self::of_name)
    }

    /// whether it stands for a set (its sketches) rather than one thing
    pub const fn many(self) -> bool {
        matches!(self, Wildcard::Sketches)
    }

    /// what its outlet carries: a reference to the slot or the canon; the shot's scene through its camera; pictures for
    /// sketches
    fn outlet(self) -> sp::InterfaceItem {
        let (signal, kind, accepts) = match self {
            Wildcard::Sketches => (sp::Signal::Picture, sp::CarriedKind::Still, sp::InterfaceAccepts::Many),
            Wildcard::Shot => (sp::Signal::Scene, sp::CarriedKind::Scene, sp::InterfaceAccepts::One),
            _ => (sp::Signal::Address, sp::CarriedKind::Reference, sp::InterfaceAccepts::One),
        };
        sp::InterfaceItem {
            id: "out".into(),
            label: self.label().into(),
            signal,
            dir: sp::Direction::Out,
            kinds: Some(vec![kind]),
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

    /// its entry in the add list (`registry`)
    pub fn candidate(self) -> Candidate {
        Candidate::new(self.kind(), self.label(), sp::Family::Entity, vec![self.outlet()])
    }

    /// the stored spore under `id`: the wildcard unresolved, as a master holds it
    pub fn spore(self, id: &str) -> sp::Spore {
        let item = self.outlet();
        sp::Spore {
            id: id.into(),
            kind: self.kind(),
            family: sp::Family::Entity,
            label: self.label().into(),
            detail: Some("stands for what the canvas is used for; resolved from its slot".into()),
            clearance: None,
            address: self.address(),
            driver: sp::Driver::Deck,
            ports: vec![sp::Port {
                id: item.id.clone(),
                label: item.label.clone(),
                signal: item.signal,
                dir: item.dir,
                many: None,
                hidden: None,
                matter: None,
            }],
            interface: Some(sp::Interface { items: vec![item] }),
            faces: None,
            enter: None,
            can_open_editor: None,
            picture: None,
            home: None,
        }
    }
}

/// Where a canvas is used: the slot's chapter, story scene and level, and the shot when the slot is
/// for one. The toon is the chapter address's (`chapter:<toon>:<n>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Context {
    /// the chapter's address, `chapter:<toon>:<n>`
    pub chapter: String,
    /// the story scene's id
    pub scene: String,
    /// the slot's representation, or `<representation>/slices/<index>/image`
    pub slot: String,
    /// the shot's id when the slot is for one shot
    pub shot: Option<String>,
}

impl Context {
    /// A slot: a shot's picture (`shots/<id>/asset`) is for that shot; a representation's slot is for none (a part of
    /// it, one shot, is named with `for_shot`).
    pub fn slot(chapter: &str, scene: &str, slot: &str) -> Self {
        let shot = crate::results::story::shot_slot(slot).map(str::to_string);
        Self { chapter: chapter.into(), scene: scene.into(), slot: slot.into(), shot }
    }

    pub fn for_shot(mut self, shot: &str) -> Self {
        self.shot = Some(shot.into());
        self
    }

    /// the toon of the chapter address `chapter:<toon>:<n>`
    pub fn toon(&self) -> Option<&str> {
        let mut parts = self.chapter.strip_prefix("chapter:")?.split(':');
        parts.next().filter(|toon| !toon.is_empty())
    }

    /// the slot's representation id, without a slice's path
    fn representation(&self) -> &str {
        self.slot.split_once("/slices/").map_or(self.slot.as_str(), |(rep, _)| rep)
    }

    /// The prompt variables this use's context gives (MASTERS.md rule 6, #1177), read from the chapter document `doc`
    /// through the same slot as the wildcards: `{action}` is the shot's action along `languages` (the chapter's, first
    /// wins), `{view}` its view (§7 decision 3). A slot for no shot, a shot not in its scene or a shot without one gives
    /// none of that name – the prompt then reports it missing and the run is refused.
    pub fn variables(&self, doc: &Value, languages: &[String]) -> variables::ContextValues {
        let mut values = variables::ContextValues::new();
        let shot = self.shot_in(doc);
        let shot = shot.as_deref().and_then(|shot| {
            scene_of(doc, &self.scene)?
                .get("shots")?
                .as_array()?
                .iter()
                .find(|s| id_of(s) == Some(shot))
        });
        let Some(shot) = shot.and_then(|s| serde_json::from_value::<Shot>(s.clone()).ok()) else { return values };
        if let Some(action) = shot.action_text(languages) {
            values.insert("action".into(), action.into());
        }
        if let Some(view) = shot.view() {
            values.insert("view".into(), view.into());
        }
        values
    }

    /// The shot this use is for: the one named (`for_shot`, a shot's picture), else the shot a webtoon slice's picture
    /// lies under (#1114, `results::story::slot_shot`).
    fn shot_in(&self, doc: &Value) -> Option<String> {
        self.shot.clone().or_else(|| crate::results::story::slot_shot(doc, &self.scene, &self.slot))
    }

    /// a use's address in the one grammar (`results::story::listen_address`): `story:<chapter>/<scene>/<path>`
    fn address(&self, path: &str) -> String {
        format!("story:{}/{}/{path}", self.chapter, self.scene)
    }
}

/// What a wildcard stands for in one slot: an address in the one grammar, what it shows, its kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub address: String,
    pub label: String,
    /// a representation's kind (`script`, `scene`, `sketch` …), or `shot`
    pub kind: String,
}

/// A wildcard spore that stands for nothing here, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unresolved {
    pub spore: String,
    pub wildcard: Wildcard,
    pub why: String,
}

fn scene_of<'a>(doc: &'a Value, scene: &str) -> Option<&'a Value> {
    doc.get("scenes")?
        .as_array()?
        .iter()
        .find(|s| s.get("id").and_then(Value::as_str) == Some(scene))
}

fn representations(scene: &Value) -> impl Iterator<Item = &Value> {
    scene.get("representations").and_then(Value::as_array).into_iter().flatten()
}

fn id_of(value: &Value) -> Option<&str> {
    value.get("id").and_then(Value::as_str)
}

/// A representation as a target: its `ref` when it has one (as the source spore's address), else its
/// use address in the chapter (a webtoon scene has no `ref`).
fn rep_target(context: &Context, rep: &Value) -> Option<Target> {
    let id = id_of(rep)?;
    Some(Target {
        address: rep
            .get("ref")
            .and_then(Value::as_str)
            .map_or_else(|| context.address(id), str::to_string),
        label: id.into(),
        kind: rep.get("kind").and_then(Value::as_str).unwrap_or_default().into(),
    })
}

/// What `wildcard` stands for in the slot `context` names, read from the chapter document `doc`.
/// No context (a master opened without a slot) resolves nothing. One thing for every wildcard but
/// the sketches, which may be none.
pub fn resolve(doc: &Value, context: Option<&Context>, wildcard: Wildcard) -> Result<Vec<Target>, String> {
    let Some(context) = context else {
        return Err("The canvas is used in no slot: a wildcard stands for nothing here.".into());
    };
    let scene = scene_of(doc, &context.scene)
        .ok_or_else(|| format!("The slot's story scene {} is not in the chapter.", context.scene))?;
    let representation = context.representation();
    let missing = || format!("The slot {} is not in its story scene.", context.slot);
    let kind = match crate::results::story::shot_slot(&context.slot) {
        // a shot's picture is a still slot standing on the shot
        Some(shot) => scene
            .get("shots")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .find(|s| id_of(s) == Some(shot))
            .map(|_| "still")
            .ok_or_else(missing)?,
        None => {
            let slot = representations(scene).find(|rep| id_of(rep) == Some(representation)).ok_or_else(missing)?;
            if context.slot.contains("/slices/") {
                "still"
            } else {
                slot.get("kind").and_then(Value::as_str).unwrap_or_default()
            }
        }
    };
    match wildcard {
        Wildcard::Slot => {
            Ok(vec![Target {
                address: context.address(&context.slot),
                label: context.slot.clone(),
                kind: kind.into(),
            }])
        }
        Wildcard::Shot => {
            let shot = context.shot_in(doc).ok_or("The slot is for no shot.")?;
            let shot = shot.as_str();
            scene
                .get("shots")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .find(|s| id_of(s) == Some(shot))
                .ok_or_else(|| format!("The shot {shot} is not in the slot's story scene."))?;
            // the chain from the blocking: the shot is the scene its blocking shows, through its camera
            let framed = crate::results::story::frame::framed(doc, &context.chapter, &context.scene, shot)?;
            Ok(vec![Target {
                address: framed.address,
                label: format!("{shot}, through {}", framed.camera),
                kind: "shot".into(),
            }])
        }
        Wildcard::Canon => {
            let canon = scene
                .get("canon")
                .and_then(Value::as_str)
                .filter(|canon| !canon.is_empty())
                .ok_or("The slot's story scene has no canon.")?;
            if canon == representation {
                return Err("The slot is its scene's canon: the canon cannot feed itself.".into());
            }
            let rep = representations(scene)
                .find(|rep| id_of(rep) == Some(canon))
                .ok_or_else(|| format!("The canon {canon} is not in the slot's story scene."))?;
            Ok(rep_target(context, rep).into_iter().collect())
        }
        Wildcard::Sketches => Ok(representations(scene)
            .filter(|rep| rep.get("kind").and_then(Value::as_str) == Some("sketch"))
            .filter(|rep| id_of(rep) != Some(representation))
            .filter_map(|rep| rep_target(context, rep))
            .collect()),
    }
}

/// Every wildcard spore of `spores` that stands for nothing in `context` (none: no slot at all).
/// A canvas with any of these does not run.
pub fn unresolved(doc: &Value, context: Option<&Context>, spores: &[sp::Spore]) -> Vec<Unresolved> {
    spores
        .iter()
        .filter_map(|spore| {
            let wildcard = Wildcard::of(spore)?;
            resolve(doc, context, wildcard).err().map(|why| Unresolved {
                spore: spore.id.clone(),
                wildcard,
                why,
            })
        })
        .collect()
}

/// The word a wildcard spore's card shows in its head (#1176 unit 2): "here: …" where its slot
/// resolved it (`resolve_weave`), else "unresolved" – the why stands in the card's problem row.
/// `None` for every other spore.
pub fn word(spore: &sp::Spore) -> Option<String> {
    Wildcard::of(spore)?;
    Some(match spore.detail.as_deref() {
        Some(here) if here.starts_with(HERE) => here.into(),
        _ => UNRESOLVED.into(),
    })
}

/// the head word's start where the wildcard stands for something in its slot
pub const HERE: &str = "here: ";
/// the head word where it stands for nothing
pub const UNRESOLVED: &str = "unresolved";

/// The wildcards of a projected weave resolved for this use: one thing becomes the spore's address,
/// and the detail says what it is here ("here: script"); a set keeps the wildcard's address and lists
/// its members ("here: none"). An unresolved wildcard keeps its address, says why, and is the
/// weave's error – the run refuses it.
pub fn resolve_weave(weave: &mut sp::Weave, doc: &Value, context: Option<&Context>) {
    for spore in &mut weave.spores {
        let Some(wildcard) = Wildcard::of(spore) else { continue };
        match resolve(doc, context, wildcard) {
            Ok(targets) => {
                let names: Vec<&str> = targets.iter().map(|t| t.label.as_str()).collect();
                spore.detail = Some(if names.is_empty() {
                    format!("{HERE}none")
                } else {
                    format!("{HERE}{}", names.join(", "))
                });
                if let (false, [target]) = (wildcard.many(), targets.as_slice()) {
                    spore.address = target.address.clone();
                }
            }
            Err(why) => {
                spore.detail = Some(format!("{UNRESOLVED}: {why}"));
                weave.problems.push(sp::Problem {
                    at: spore.id.clone(),
                    severity: sp::Severity::Error,
                    text: format!("{} stands for nothing here: {why}", spore.label),
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn doc() -> Value {
        json!({ "scenes": [{
            "id": "story-25", "canon": "script",
            "representations": [
                { "kind": "script", "id": "script", "ref": "season-script:catpope:1", "scene": 25 },
                { "kind": "sketch", "id": "doodle", "ref": "image:doodle" },
                { "kind": "video", "id": "render", "ref": "generator:render" }
            ],
            "shots": [{ "id": "25-5" }]
        }] })
    }

    #[test]
    fn each_wildcard_resolves_from_the_slot_and_only_from_what_it_has() {
        let doc = doc();
        let here = Context::slot("chapter:catpope:3", "story-25", "render");
        assert_eq!(here.toon(), Some("catpope"));
        let canon = resolve(&doc, Some(&here), Wildcard::Canon).unwrap();
        assert_eq!(canon[0].address, "season-script:catpope:1");
        assert_eq!(canon[0].kind, "script");
        let slot = resolve(&doc, Some(&here), Wildcard::Slot).unwrap();
        assert_eq!(slot[0].address, "story:chapter:catpope:3/story-25/render");
        assert_eq!(resolve(&doc, Some(&here), Wildcard::Sketches).unwrap()[0].label, "doodle");
        assert_eq!(resolve(&doc, Some(&here), Wildcard::Shot), Err("The slot is for no shot.".into()));
        assert_eq!(
            resolve(&doc, Some(&here.clone().for_shot("25-5")), Wildcard::Shot),
            Err("Nothing to frame yet: shot 25-5 is not blocked. Make the Blocking first.".into()),
            "the scene has no blocking to see the shot through"
        );
        let mut blocked = doc.clone();
        blocked["scenes"][0]["representations"].as_array_mut().unwrap().push(json!({ "kind": "scene", "id": "blocking", "ref": "scene:blocking-25" }));
        let shot = resolve(&blocked, Some(&here.clone().for_shot("25-5")), Wildcard::Shot).unwrap();
        assert_eq!((shot[0].address.as_str(), shot[0].label.as_str()), ("scene:blocking-25 > shot:25-5", "25-5, through 25-5"));
        assert!(resolve(&blocked, Some(&here.clone().for_shot("9-9")), Wildcard::Shot).is_err());
        // a shot's picture slot is for its shot by itself, and a still
        let picture = Context::slot("chapter:catpope:3", "story-25", "shots/25-5/asset");
        assert_eq!(picture.shot.as_deref(), Some("25-5"));
        assert_eq!(resolve(&blocked, Some(&picture), Wildcard::Slot).unwrap()[0].kind, "still");
        assert_eq!(resolve(&blocked, Some(&picture), Wildcard::Canon).unwrap()[0].address, "season-script:catpope:1");
        assert!(resolve(&blocked, Some(&Context::slot("chapter:catpope:3", "story-25", "shots/9-9/asset")), Wildcard::Slot).is_err());
        let on_canon = Context::slot("chapter:catpope:3", "story-25", "script");
        assert!(resolve(&doc, Some(&on_canon), Wildcard::Canon).is_err(), "the canon cannot feed itself");
        for wildcard in Wildcard::ALL {
            assert!(resolve(&doc, None, wildcard).is_err(), "{wildcard:?} needs a slot");
        }
    }

    #[test]
    fn a_prompt_reads_each_shots_action_and_view_from_the_slots_context_and_its_own_extra_line() {
        use variables::{evaluate, evaluate_parts, Declared, OwnValues};
        let declared = Declared::from(["extra".to_string()]);
        let shots: Vec<Value> = (1..=5)
            .map(|n| json!({ "id": format!("25-{n}"), "action": { "de": format!("Aktion {n}"), "en": format!("Action {n}") }, "view": if n == 2 { "belief" } else { "real" } }))
            .collect();
        let doc = json!({ "scenes": [{
            "id": "story-25",
            "representations": [{ "kind": "scene", "id": "blocking" }],
            "shots": shots
        }] });
        let chain = ["en".to_string(), "de".to_string()];
        let slot = Context::slot("chapter:catpope:3", "story-25", "blocking");
        let ids: Vec<String> = (1..=5).map(|n| format!("25-{n}")).collect();
        let contexts: Vec<_> = ids.iter().map(|id| slot.clone().for_shot(id).variables(&doc, &chain)).collect();
        let mut own = OwnValues::default();
        for id in &ids {
            own.set("extra", Some(id), &format!("line {id}")).unwrap();
        }
        let prompts = evaluate_parts("{action}. {extra}", ids.iter().map(String::as_str).zip(contexts.iter()), &own, &declared).unwrap();
        assert_eq!(prompts[0], ("25-1".to_string(), "Action 1. line 25-1".to_string()));
        assert_eq!(prompts[4].1, "Action 5. line 25-5");
        assert_eq!(evaluate("{view}", &contexts[1], &own, &declared, Some("25-2")).unwrap(), "belief");
        assert_eq!(slot.clone().for_shot("25-1").variables(&doc, &["de".into()])["action"], "Aktion 1");
        // a slot for no shot gives no action: the prompt is refused
        let whole = slot.variables(&doc, &chain);
        assert!(whole.is_empty());
        let refused = evaluate("{action}. {extra}", &whole, &own, &declared, None).unwrap_err();
        assert_eq!(refused.iter().map(|p| p.code.as_str()).collect::<Vec<_>>(), ["missing-value", "missing-value"]);
    }

    #[test]
    fn a_wildcard_spore_round_trips_its_kind_and_its_candidate_is_valid() {
        for wildcard in Wildcard::ALL {
            let spore = wildcard.spore("w");
            assert_eq!(Wildcard::of(&spore), Some(wildcard));
            assert_eq!(spore.address, wildcard.address());
            assert!(protocol::spore_checks::interface_problems(&spore).is_empty());
        }
    }
}
