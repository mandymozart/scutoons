//! The Library's bundles (U19, #1179 unit 5): the shelf laid out from the catalog read, and what a press on it does – New
//! bundle, a rename, a master moved to another bundle, where new slots start, whether the universe, the open toon and chapter use
//! a bundle. A bundle's change is saved as a new draft of `canvas-bundle:<id>`; a toon's is its
//! catalog row and the universe's the meta entry `canvases`, both an admin's and live at once; the chapter's is a chapter
//! edit. The rules are deck-story's (`masters`) and deck-spores' (`results::story::shelf`, `start`).
use super::{show, App, Bundle, Native, Uses};
use crate::library::shelf::Ask;
use crate::scene_prompt::{Made, ScenePrompt};
use deck_space::masters;
use deck_spores::results::story::shelf::{self, Known, Shelf};
use deck_spores::results::story::start;

impl Native {
    /// the Library shows the bundles (`on`): the catalog is read even with no canvas open
    pub(crate) fn want_bundles(&mut self, on: bool) {
        self.masters.wanted = on;
        if on {
            self.masters.asked = None;
        }
    }

    /// whether the toons' and the universe's uses were read: only then the shelf offers their switches (a member the
    /// API does not let read the catalog rows sees none)
    pub(crate) fn levels_known(&self) -> bool {
        self.fixture || self.masters.found.levels
    }

    fn known(&self) -> Vec<Known> {
        self.masters.found.known.iter().map(|(address, name, makes)| Known { address: address.clone(), name: name.clone(), makes: makes.clone() }).collect()
    }

    fn toon_uses(&self) -> Uses {
        self.story.chapter_toon().and_then(|toon| self.masters.found.toons.get(toon)).cloned().unwrap_or_default()
    }

    /// the shelf for the open chapter: its own uses after its toon's and the universe's
    pub(crate) fn shelf(&self) -> Shelf {
        let found = &self.masters.found;
        let doc = self.story.canvas_doc();
        let uses = doc.map(shelf::uses_in).unwrap_or_default();
        let chapter = doc.and_then(|doc| start::chapter_uses(doc).ok()).unwrap_or_default();
        let toons: Vec<(String, Uses)> = found.toons.iter().map(|(id, uses)| (id.clone(), uses.clone())).collect();
        shelf::shelf(&found.bundles, &self.known(), &uses, &found.universe, &toons, &[&found.universe, &self.toon_uses(), &chapter])
    }

    /// `changed` bundles checked against the universe's others and saved as new drafts, then kept here
    fn save_bundles(&mut self, changed: Vec<Bundle>, api: &str, message: &str) -> Result<(), String> {
        // each is checked against the universe as it will be, the others changed with it
        let mut next = self.masters.found.bundles.clone();
        for bundle in &changed {
            match next.iter_mut().find(|known| known.id == bundle.id) {
                Some(known) => *known = bundle.clone(),
                None => next.push(bundle.clone()),
            }
        }
        for bundle in &changed {
            let others: Vec<Bundle> = next.iter().filter(|other| other.id != bundle.id).cloned().collect();
            let before = self.masters.found.bundles.iter().find(|known| known.id == bundle.id);
            let problems = bundle.save_problems(&bundle.id, &others, None, before);
            if !problems.is_empty() {
                return Err(problems.join("; "));
            }
        }
        if !self.fixture {
            let api = show::api::Api::new(api.into());
            for bundle in &changed {
                let key = format!("canvas-bundle:{}", bundle.id);
                let base = api.draft(&key)?.and_then(|draft| draft.version);
                let json = serde_json::to_value(bundle).map_err(|why| why.to_string())?;
                api.save_draft(&key, &json, base, message).map_err(|why| why.to_string())?;
            }
        }
        self.masters.found.bundles = next;
        Ok(())
    }

    fn bundle(&self, id: &str) -> Result<Bundle, String> {
        self.masters.found.bundles.iter().find(|bundle| bundle.id == id).cloned().ok_or_else(|| format!("canvas-bundle:{id} is gone"))
    }

    /// whether the open chapter uses `bundle` (`on`) or leaves it out, against what its toon and the universe use
    fn use_in_chapter(&mut self, bundle: &str, on: bool) -> Result<String, String> {
        let inherited = masters::used(&[&self.masters.found.universe, &self.toon_uses()]);
        let mut uses = self.story.canvas_doc().map(start::chapter_uses).transpose()?.unwrap_or_default();
        if !uses.switch(bundle, on, &inherited)? {
            return Ok(String::new());
        }
        let value = serde_json::to_value(&uses).map_err(|why| why.to_string())?;
        let took = self.story.edit_chapter("The chapter's bundles", move |doc| {
            let doc = doc.as_object_mut()?;
            match uses.is_empty() {
                true => doc.remove("bundles"),
                false => doc.insert("bundles".into(), value),
            };
            Some(())
        });
        let words = if on { "uses" } else { "leaves out" };
        took.then(|| format!("This chapter {words} {bundle}")).ok_or_else(|| "the chapter draft cannot take it now".into())
    }

    /// whether the open chapter's toon uses `bundle` (`on`) or leaves it out of the universe's; saved in the toon's
    /// catalog row, which the API lets an admin write
    fn use_in_toon(&mut self, bundle: &str, on: bool, api: &str) -> Result<String, String> {
        let toon = self.story.chapter_toon().ok_or("No chapter is open")?.to_string();
        let inherited = masters::used(&[&self.masters.found.universe]);
        let mut uses = self.toon_uses();
        if !uses.switch(bundle, on, &inherited)? {
            return Ok(String::new());
        }
        if !self.fixture {
            let api = show::api::Api::new(api.into());
            let (_, row) = api.admin_rows("toons")?.into_iter().find(|(id, _)| *id == toon).ok_or_else(|| format!("toons:{toon} is gone"))?;
            let row = super::with_uses(row, &uses)?;
            api.put_admin_row("toons", &toon, &row, &format!("bundles: {bundle} {}", if on { "used" } else { "left out" }))?;
        }
        self.masters.found.toons.insert(toon.clone(), uses);
        Ok(format!("{toon} {} {bundle}", if on { "uses" } else { "leaves out" }))
    }

    /// whether the universe uses `bundle` (`on`) or no longer does; saved in the meta entry `canvases`, which the API
    /// lets an admin write. A level below keeps leaving out what it left out.
    fn use_in_universe(&mut self, bundle: &str, on: bool, api: &str) -> Result<String, String> {
        let mut uses = self.masters.found.universe.clone();
        if !uses.switch(bundle, on, &[])? {
            return Ok(String::new());
        }
        if !self.fixture {
            let api = show::api::Api::new(api.into());
            let row = api.admin_rows("meta")?.into_iter().find(|(id, _)| id == super::UNIVERSE).map_or_else(|| serde_json::json!({ "version": 1 }), |(_, row)| row);
            let row = super::with_uses(row, &uses)?;
            api.put_admin_row("meta", super::UNIVERSE, &row, &format!("bundles: {bundle} {}", if on { "used" } else { "dropped" }))?;
        }
        self.masters.found.universe = uses;
        Ok(format!("The universe {} {bundle}", if on { "uses" } else { "drops" }))
    }
}

impl App {
    /// What a press on the Library's bundles asked.
    pub(crate) fn shelf_asked(&mut self, ask: Ask) {
        let api = self.args.api.clone();
        let native = &mut self.story_editor;
        let done: Result<String, String> = match ask {
            Ask::Choose(master) => {
                let shelf = &mut self.library.shelf;
                shelf.chosen = if shelf.chosen.as_deref() == Some(master.as_str()) { None } else { Some(master) };
                Ok(String::new())
            }
            Ask::NewBundle => {
                let taken = native.masters.found.bundles.iter().map(|bundle| bundle.id.clone()).collect();
                self.scene_prompt = Some(ScenePrompt::of(Made::Bundle, taken));
                Ok(String::new())
            }
            Ask::Rename(id) => native.bundle(&id).map(|bundle| {
                self.scene_prompt = Some(ScenePrompt::renaming(Made::Bundle, &id, &bundle.name));
                String::new()
            }),
            Ask::MoveHere { bundle, master } => (|| {
                let mut all = native.masters.found.bundles.clone();
                if !masters::move_master(&mut all, &master, &bundle)? {
                    return Ok(String::new());
                }
                let changed: Vec<Bundle> = all.into_iter().filter(|b| !native.masters.found.bundles.contains(b)).collect();
                native.save_bundles(changed, &api, &format!("{master} moved to {bundle}"))?;
                Ok(format!("{master} is in {bundle} now"))
            })(),
            Ask::StartHere { bundle, master, on } => (|| {
                let mut held = native.bundle(&bundle)?;
                let known = native.known().into_iter().find(|known| known.address == master).ok_or_else(|| format!("{master} is no master the Library knows"))?;
                if !shelf::start_here(&mut held, &known, on)? {
                    return Ok(String::new());
                }
                native.save_bundles(vec![held], &api, &format!("new slots start with {master}"))?;
                Ok(match on {
                    true => format!("New {} slots start with {} in {bundle}", known.makes.unwrap_or_default(), known.name),
                    false => format!("{} is no longer where new slots start", known.name),
                })
            })(),
            Ask::UseHere { bundle, on } => native.use_in_chapter(&bundle, on),
            Ask::UseToon { bundle, on } => native.use_in_toon(&bundle, on, &api),
            Ask::UseUniverse { bundle, on } => native.use_in_universe(&bundle, on, &api),
        };
        match done {
            Ok(words) if words.is_empty() => {}
            Ok(words) => native.story.status = Some(words),
            Err(why) => native.story.status = Some(why),
        }
        self.library.dirty = true;
    }

    /// New bundle's or a rename's prompt answered: the bundle saved as a draft.
    pub(crate) fn bundle_named(&mut self, id: &str, name: &str, renaming: bool) {
        let api = self.args.api.clone();
        let native = &mut self.story_editor;
        let done = (|| {
            let mut all = native.masters.found.bundles.clone();
            if renaming {
                if !masters::rename(&mut all, id, name)? {
                    return Ok(String::new());
                }
                let changed = all.into_iter().filter(|bundle| bundle.id == id).collect();
                native.save_bundles(changed, &api, &format!("renamed {name}"))?;
                return Ok(format!("canvas-bundle:{id} is named {name}"));
            }
            let made = masters::named_bundle(&all, id, name)?;
            native.save_bundles(vec![made], &api, &format!("New bundle {name}"))?;
            Ok(format!("{name} is a new bundle: publish it in the creator"))
        })();
        native.story.status = Some(done.unwrap_or_else(|why: String| why));
        self.library.dirty = true;
    }
}
