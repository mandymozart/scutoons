//! What the catalog says for the open canvas (#1180): the newest version of each master the chapter follows, the bundles,
//! the masters there are and which bundles the universe and each toon use, read when a canvas opens or the Library shows
//! its bundles. A newer version is taken through the review beside the canvas (deck-ui `review`), its answers held here
//! until it closes; New master saves the master and its bundle as drafts. A slot opened that holds nothing starts as an
//! instance of its bundle's master (#1179). What a change is, what closes a review, what a new master is and where a slot
//! starts are deck-spores' (`results::story::pinned`, `tab`, `start`).
use super::{mpsc, show, App, Native, Receiver, TryRecvError};
use deck_space::masters::{Bundle, Uses, KIND};
use deck_space::placement_edit::Entries;
use deck_spores::authoring::review::{self, Answers, Fate, What};
use deck_spores::results::story::{self as result_story, pinned, start, tab};
use deck_ui::story_editor::{CanvasSlot, ReviewAction, ReviewFate, ReviewOf, ReviewRow, ReviewSaid, ReviewSection, Story};
use serde_json::Value;
use std::collections::BTreeMap;

mod bundles;

#[derive(Debug, Clone, Default, serde::Deserialize)]
struct Found {
    /// scene-content's `placements` by their selector
    #[serde(default)]
    placements: Entries,
    #[serde(default)]
    bundles: Vec<Bundle>,
    /// the masters' addresses, drafts included
    #[serde(default)]
    masters: Vec<String>,
    /// each master's name and the kind its output yields, by its address
    #[serde(default)]
    known: Vec<(String, String, Option<String>)>,
    /// the bundles the universe uses (the catalog's meta entry `canvases`)
    #[serde(default)]
    universe: Uses,
    /// the bundles each toon uses, by its id
    #[serde(default)]
    toons: BTreeMap<String, Uses>,
    /// whether the levels' uses were read: only then the shelf offers their switches
    #[serde(default)]
    levels: bool,
}

/// the id of the Library scene a new scene starts from for `toon`: the nearest bundle in use (the toon's, then the universe's)
/// that names a starter. `None` = none does, or the catalog could not be read: the Library's own Starter stands.
pub(crate) fn nearest_starter(api: &show::api::Api, toon: Option<&str>) -> Option<String> {
    let docs = |kind: &str| -> Vec<Value> {
        let answer: Option<Value> = api.catalog(kind).ok().and_then(|text| serde_json::from_str(&text).ok());
        answer.and_then(|a| a["entries"].as_array().cloned()).unwrap_or_default().into_iter().filter(|entry| entry["removed"] != true).collect()
    };
    let bundles: Vec<Bundle> = docs("canvas-bundles").into_iter().filter_map(|mut entry| serde_json::from_value(entry["content"].take()).ok()).collect();
    if bundles.iter().all(|bundle| bundle.starter.is_none()) {
        return None;
    }
    let levels = Levels::read(api).unwrap_or_default();
    let own = toon.and_then(|toon| levels.toons.get(toon)).cloned().unwrap_or_default();
    starter_of(&bundles, &[&levels.universe, &own])
}

/// the bundles each level above a chapter uses, read from the catalog rows the API keeps for an admin: the meta entry
/// `canvases` for the universe, a toon's own row for a toon
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Levels {
    pub universe: Uses,
    pub toons: BTreeMap<String, Uses>,
}

/// the bundles a catalog row says its level uses
pub(crate) fn uses_of(row: &Value) -> Uses {
    serde_json::from_value(row["bundles"].clone()).unwrap_or_default()
}

/// `row` with `uses` as its bundles, or with none when `uses` is empty
pub(crate) fn with_uses(mut row: Value, uses: &Uses) -> Result<Value, String> {
    let place = row.as_object_mut().ok_or("The catalog row is no object")?;
    match uses.is_empty() {
        true => place.remove("bundles"),
        false => place.insert("bundles".into(), serde_json::to_value(uses).map_err(|why| why.to_string())?),
    };
    Ok(row)
}

impl Levels {
    /// `Err` = the member may not read them (the API decides): the shelf then offers no switch for these levels
    pub(crate) fn read(api: &show::api::Api) -> Result<Levels, String> {
        let universe = api.admin_rows("meta")?.into_iter().find(|(id, _)| id == UNIVERSE).map(|(_, row)| uses_of(&row)).unwrap_or_default();
        let toons = api.admin_rows("toons")?.into_iter().map(|(id, row)| (id, uses_of(&row))).collect();
        Ok(Levels { universe, toons })
    }
}

/// the meta entry that holds the universe's uses
const UNIVERSE: &str = "canvases";

/// the scene id of the nearest starter among `bundles` for these `levels`
fn starter_of(bundles: &[Bundle], levels: &[&Uses]) -> Option<String> {
    deck_space::masters::starter(bundles, levels).and_then(|(_, address)| address.strip_prefix("scene:")).map(str::to_string)
}

impl Found {
    fn read(api: &show::api::Api, selectors: &[String]) -> Result<Found, String> {
        let docs = |kind: &str| -> Result<Vec<Value>, String> {
            let answer: Value = serde_json::from_str(&api.catalog(kind)?).map_err(|why| format!("{kind}: {why}"))?;
            let entries = answer["entries"].as_array().cloned().unwrap_or_default();
            Ok(entries.into_iter().filter(|entry| entry["removed"] != true).collect())
        };
        let bundles: Vec<Bundle> = docs("canvas-bundles")?.into_iter().filter_map(|mut entry| serde_json::from_value(entry["content"].take()).ok()).collect();
        let canvases = docs("canvases")?;
        let mut known: Vec<(String, String, Option<String>)> = canvases
            .iter()
            .filter_map(|entry| {
                let master: deck_spores::authoring::CanvasDoc = serde_json::from_value(entry["content"].clone()).ok()?;
                Some((entry["key"].as_str()?.to_string(), master.name.clone(), result_story::output_of(&master)))
            })
            .collect();
        // the platform's shipped canvases are no catalog entries; the deck knows them itself, versionless
        for shipped in [
            (deck_spores::builtin::RENDER, deck_spores::builtin::RENDER_NAME, Some("video".to_string())),
            (deck_spores::builtin::INK, deck_spores::builtin::INK_NAME, Some("still".to_string())),
        ] {
            if !known.iter().any(|(address, ..)| address == shipped.0) {
                known.push((shipped.0.to_string(), shipped.1.to_string(), shipped.2));
            }
        }
        // a member the API does not let read the levels sees no inherited bundles, the chapter's own still count
        let (levels, read) = match Levels::read(api) {
            Ok(levels) => (levels, true),
            Err(why) => {
                tracing::info!("The bundles in use: {why}");
                (Levels::default(), false)
            }
        };
        // the masters new slots start with come along, so a slot that holds nothing can start at once
        let mut wanted: Vec<String> = selectors.to_vec();
        wanted.extend(bundles.iter().flat_map(|bundle| bundle.starts.values().cloned()).filter(|master| !deck_spores::builtin::ships(master)));
        wanted.sort();
        wanted.dedup();
        Ok(Found {
            placements: api.placements(&wanted)?,
            bundles,
            masters: known.iter().map(|(address, ..)| address.clone()).collect(),
            known,
            universe: levels.universe,
            toons: levels.toons,
            levels: read,
        })
    }
}

/// the open review: the slot, the version it would take, the answers so far
struct Open {
    slot: CanvasSlot,
    placement: Value,
    answers: Answers,
}

#[derive(Default)]
pub(crate) struct Masters {
    found: Found,
    /// the canvas opening the catalog was last asked for
    asked: Option<u64>,
    reading: Option<Receiver<Result<Found, String>>>,
    review: Option<Open>,
    /// the slot and the bundle New master's prompt is open for
    making: Option<(CanvasSlot, String)>,
    /// the Library shows the bundles: the catalog is read with no canvas open too
    wanted: bool,
    /// the canvas opening a slot that holds nothing was last started on
    started: Option<u64>,
}

impl Masters {
    /// a check run's catalog: the Story fixture's `catalog`
    pub(super) fn load_fixture(&mut self, text: &str) -> Result<(), String> {
        let fixture: Value = serde_json::from_str(text).map_err(|why| why.to_string())?;
        if let Some(catalog) = fixture.get("catalog") {
            self.found = serde_json::from_value(catalog.clone()).map_err(|why| format!("catalog: {why}"))?;
        }
        Ok(())
    }

    /// the bundles that take a new master, by id and name
    pub(super) fn bundles(&self) -> Vec<(String, String)> {
        self.found.bundles.iter().filter(|bundle| bundle.may_change().is_ok()).map(|bundle| (bundle.id.clone(), bundle.name.clone())).collect()
    }

    /// the version of its master the open slot may take
    pub(super) fn newer(&self, story: &Story) -> Option<pinned::Update> {
        let (slot, doc) = (story.canvas_slot()?, story.canvas_doc()?);
        pinned::update(doc, &slot.scene, &slot.representation, &self.found.placements).ok()?
    }

    fn ask(&mut self, story: &Story, api: &str) {
        if let Some(reading) = &self.reading {
            match reading.try_recv() {
                Ok(Ok(found)) => self.found = found,
                Ok(Err(why)) => tracing::warn!("The masters' catalog: {why}"),
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {}
            }
            self.reading = None;
        }
        let Some(doc) = story.canvas_doc().filter(|_| story.canvas_slot().is_some() || self.wanted) else { return };
        // the chapter is walked on an opening or after the catalog was let go, not on every frame
        if self.asked == Some(story.canvas_serial()) {
            return;
        }
        let selectors = pinned::selectors(doc);
        self.asked = Some(story.canvas_serial());
        let api = show::api::Api::new(api.into());
        let (send, receive) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = send.send(Found::read(&api, &selectors));
        });
        self.reading = Some(receive);
    }
}

/// the core's review as the Inspector's one review section shows it
fn section(review: &pinned::Review) -> ReviewSection {
    let words = |value: &Option<Value>| value.as_ref().map(|value| Value::String(review::said(value)));
    let group = |fate: Fate, shown: ReviewFate| {
        let changes = review.changes.iter().filter(|change| change.fate == fate);
        changes
            .map(|change| ReviewRow {
                at: change.at.clone(),
                kind: deck_space::story::FollowKind::Pieces,
                fate: shown,
                was: words(&change.was),
                now: words(&change.now),
                said: Some(ReviewSaid {
                    what: match change.what {
                        What::Added => "added",
                        What::Removed => "taken out",
                        What::Changed => "changed",
                    },
                    place: change.label.clone(),
                    yours: words(&change.yours),
                }),
            })
            .collect()
    };
    let dropped = (!review.dropped.is_empty()).then(|| format!("Kept, no longer read: {}", review.dropped.join(", ")));
    ReviewSection {
        of: ReviewOf::Master,
        base: format!("{} v{}", review.name, review.version),
        seen: None,
        follow: None,
        waiting: group(Fate::Waiting, ReviewFate::Waiting),
        not_taken: group(Fate::Left, ReviewFate::NotTaken),
        taken: group(Fate::Taken, ReviewFate::Taken),
        picked: None,
        notes: review.problem.iter().cloned().chain(dropped).collect(),
    }
}

impl Native {
    /// Each frame: the catalog read for the open canvas, the review's answers written down, its changes shown again.
    pub(super) fn poll_masters(&mut self, api: &str) {
        if !self.fixture {
            self.masters.ask(&self.story, api);
        }
        let asked = self.story.take_canvas_review();
        if self.masters.review.as_ref().is_some_and(|open| self.story.canvas_slot() != Some(&open.slot)) {
            self.masters.review = None;
        }
        for action in asked {
            let Some(open) = self.masters.review.as_mut() else { break };
            match action {
                ReviewAction::Take { at } => open.answers.set(&at, true),
                ReviewAction::Keep { at } => open.answers.set(&at, false),
                ReviewAction::TakeAll => self.close_master_review(true, api),
                ReviewAction::Reviewed => self.close_master_review(false, api),
                ReviewAction::Follow { .. } => {}
            }
        }
        let shown = self.masters.review.as_ref().and_then(|open| {
            let doc = self.story.canvas_doc()?;
            match pinned::review(doc, &open.slot.scene, &open.slot.representation, &open.placement, &open.answers) {
                Ok(review) => review,
                Err(why) => {
                    tracing::debug!("The master's review: {why}");
                    None
                }
            }
        });
        // the canvas moved on under it (a copy, another master): nothing left to review
        if shown.is_none() {
            self.masters.review = None;
        }
        self.story.show_canvas_review(shown.as_ref().map(section));
        self.canvas.newer = self.masters.newer(&self.story).filter(|_| self.masters.review.is_none());
        self.canvas.bundles = self.masters.bundles();
        self.start_slot(api);
    }

    /// A slot opened that holds nothing starts as an instance of the nearest master for its kind, pinned to its newest
    /// version (#1179 unit 4); once per opening, after the catalog answered for it. Without one it stays empty.
    fn start_slot(&mut self, api: &str) {
        let (Some(slot), Some(doc), Some(chapter)) = (self.story.canvas_slot().cloned(), self.story.canvas_doc(), self.story.chapter_key().map(|key| key.address())) else { return };
        let serial = self.story.canvas_serial();
        let answered = self.fixture || (self.masters.asked == Some(serial) && self.masters.reading.is_none());
        if !answered || self.masters.started == Some(serial) {
            return;
        }
        self.masters.started = Some(serial);
        let found = &self.masters.found;
        let toon = self.story.chapter_toon().and_then(|toon| found.toons.get(toon)).cloned().unwrap_or_default();
        let Ok(Some((_, master))) = start::master_for(doc, &slot.scene, &slot.representation, &found.bundles, &[&found.universe, &toon]) else { return };
        let placement = found.placements.get(&master).cloned();
        let shipped = placement.is_none() && deck_spores::builtin::ships(&master);
        if placement.is_none() && !shipped {
            self.story.status = Some(format!("{master} has no published version: the slot stays empty"));
            return;
        }
        let started = (|| {
            if !shipped && !self.fixture {
                let (pin, _) = pinned::version(placement.as_ref().ok_or("The master's entry is missing.")?)?;
                show::api::Api::new(api.into()).retain_placement(&pin.selector(KIND))?;
            }
            let mut why = None;
            let took = self.story.edit_chapter("Start with the bundle's master", |doc| {
                let started = match (&placement, shipped) {
                    (Some(placement), false) => start::start(doc, &chapter, &slot.scene, &slot.representation, placement),
                    (_, true) => start::start_shipped(doc, &slot.scene, &slot.representation, &master),
                    _ => unreachable!("a master without a placement is shipped"),
                };
                match started {
                    Ok(true) => Some(()),
                    Ok(false) => None,
                    Err(refused) => {
                        why = Some(refused);
                        None
                    }
                }
            });
            match why {
                Some(why) => Err(why),
                None => Ok(took),
            }
        })();
        self.story.status = match started {
            Ok(true) => Some(format!("The slot starts as an instance of {}", self.masters.found.known.iter().find(|(address, ..)| *address == master).map_or(master.as_str(), |(_, name, _)| name.as_str()))),
            Ok(false) => None,
            Err(why) => Some(why),
        };
    }

    /// The review of `placement` opened beside the open slot's canvas; where the master changed nothing that is listed,
    /// the version is taken at once.
    pub(crate) fn review_master(&mut self, placement: Value, api: &str) {
        let (Some(slot), Some(doc)) = (self.story.canvas_slot().cloned(), self.story.canvas_doc()) else { return };
        let review = pinned::review(doc, &slot.scene, &slot.representation, &placement, &Answers::default());
        self.masters.review = Some(Open { slot, placement, answers: Answers::default() });
        match review {
            Ok(Some(review)) if review.changes.is_empty() => self.close_master_review(false, api),
            Ok(Some(_)) => {
                self.canvas.select_nothing();
                self.story.canvas_selected(&[]);
            }
            Ok(None) => self.masters.review = None,
            Err(why) => {
                self.masters.review = None;
                self.story.status = Some(why);
            }
        }
    }

    /// The review closes: what still waits is taken or left, the server keeps the version, the pin moves. Refused, it
    /// stays open with its answers.
    fn close_master_review(&mut self, rest: bool, api: &str) {
        let (Some(open), Some(chapter)) = (self.masters.review.take(), self.story.chapter_key().map(|key| key.address())) else { return };
        let answers = Answers { rest: Some(rest), ..open.answers.clone() };
        let closed = (|| {
            let (pin, master) = pinned::version(&open.placement)?;
            let doc = self.story.canvas_doc().ok_or("No chapter draft")?;
            let mut next = doc.clone();
            pinned::close_review(&mut next, &chapter, &open.slot.scene, &open.slot.representation, &open.placement, &answers)?;
            if !self.fixture {
                show::api::Api::new(api.into()).retain_placement(&pin.selector(KIND))?;
            }
            let took = self.story.edit_chapter("Take the master's version", move |doc| {
                *doc = next;
                Some(())
            });
            took.then(|| format!("{} v{} taken", master.name, master.version)).ok_or_else(|| "the chapter draft cannot take it now".to_string())
        })();
        self.story.status = Some(match closed {
            Ok(done) => done,
            Err(why) => {
                self.masters.review = Some(open);
                why
            }
        });
    }
}

impl App {
    /// What the open canvas's head and tab asked of the host.
    pub(super) fn canvas_asked(&mut self, ask: super::canvas::Ask) {
        match ask {
            super::canvas::Ask::Newer(placement) => self.story_editor.review_master(placement, &self.args.api),
            super::canvas::Ask::NewMaster { bundle, name } => {
                let Some(slot) = self.story_editor.story.canvas_slot().cloned() else { return };
                let masters = &mut self.story_editor.masters;
                let taken = masters.found.masters.iter().filter_map(|master| master.strip_prefix("generator:").map(str::to_string)).collect();
                masters.making = Some((slot, bundle));
                self.scene_prompt = Some(crate::scene_prompt::ScenePrompt::of(crate::scene_prompt::Made::Master, taken).named(&name));
            }
        }
    }

    /// New master's prompt answered: the master and its bundle saved as drafts, then the slot is its first instance.
    pub(crate) fn make_master(&mut self, id: &str, name: &str) {
        let made = self.story_editor.new_master(id, name, &self.args.api);
        self.story_editor.story.status = Some(made.unwrap_or_else(|why| why));
    }
}

impl Native {
    fn new_master(&mut self, id: &str, name: &str, api: &str) -> Result<String, String> {
        let (slot, bundle) = self.masters.making.take().ok_or("New master starts from a canvas's tab")?;
        let chapter = self.story.chapter_key().ok_or("No chapter is open")?.address();
        let api = (!self.fixture).then(|| show::api::Api::new(api.into()));
        let key = format!("canvas-bundle:{bundle}");
        let known = || self.masters.found.bundles.iter().find(|known| known.id == bundle).cloned().ok_or_else(|| format!("{key} is gone"));
        let (held, base) = match &api {
            Some(api) => {
                let draft = api.draft(&key)?.ok_or_else(|| format!("{key} is gone"))?;
                (serde_json::from_value(draft.content).map_err(|why| format!("{key}: {why}"))?, draft.version)
            }
            None => (known()?, None),
        };
        let others: Vec<Bundle> = self.masters.found.bundles.iter().filter(|other| other.id != bundle).cloned().collect();
        let mut next = self.story.canvas_doc().ok_or("No chapter draft")?.clone();
        let made = tab::new_master(&mut next, &chapter, (&slot.scene, &slot.representation), (id, name), &held, &others, &self.masters.found.masters)?;
        if let Some(api) = &api {
            let json = |value: Result<Value, serde_json::Error>| value.map_err(|why| why.to_string());
            api.save_draft(&made.master.id, &json(serde_json::to_value(&made.master))?, None, "New master").map_err(|why| why.to_string())?;
            api.save_draft(&key, &json(serde_json::to_value(&made.bundle))?, base, &format!("{} added", made.master.id))
                .map_err(|why| format!("{} is saved as a draft, but not in {}: {why}", made.master.id, made.bundle.name))?;
        }
        let words = format!("{name} is a new master in {}; this canvas is its first instance", made.bundle.name);
        self.masters.found.bundles.retain(|known| known.id != bundle);
        self.masters.found.bundles.push(made.bundle);
        self.masters.found.masters.push(made.master.id.clone());
        self.masters.asked = None;
        let took = self.story.edit_chapter("New master", move |doc| {
            *doc = next;
            Some(())
        });
        took.then_some(words).ok_or_else(|| format!("{} is saved as a draft; the chapter draft cannot take it now", made.master.id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_levels_row_keeps_its_other_fields_when_its_uses_change() {
        let row = json!({ "id": "catpope", "name": "Cat Pope", "bundles": { "add": ["cat-pope-noir"] } });
        let uses = uses_of(&row);
        assert_eq!(uses.add, ["cat-pope-noir"]);
        let mut next = uses.clone();
        assert!(next.switch("shipped", false, &["shipped".to_string()]).unwrap());
        let written = with_uses(row.clone(), &next).unwrap();
        assert_eq!(written, json!({ "id": "catpope", "name": "Cat Pope", "bundles": { "add": ["cat-pope-noir"], "leave": ["shipped"] } }));
        assert_eq!(uses_of(&written), next, "what is written reads back the same");
        assert_eq!(with_uses(written, &Uses::default()).unwrap(), json!({ "id": "catpope", "name": "Cat Pope" }), "no uses of its own: no field");
        assert!(with_uses(json!([]), &next).is_err());
    }

    #[test]
    fn a_universe_without_a_row_starts_from_nothing() {
        assert_eq!(uses_of(&json!({ "version": 1 })), Uses::default());
        assert_eq!(uses_of(&Value::Null), Uses::default());
        let mut uses = Uses::default();
        assert!(uses.switch("shipped", true, &[]).unwrap());
        assert_eq!(with_uses(json!({ "version": 1 }), &uses).unwrap(), json!({ "version": 1, "bundles": { "add": ["shipped"] } }));
    }
}
