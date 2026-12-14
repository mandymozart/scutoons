//! The one landing of a spore add: every canvas turns the picked candidate into the same
//! stored shape – a spore addressed under its canvas, a free id of the candidate's label, the place the menu stood and
//! the let-go wire's join. A host then lands that shape in its document. The rig's driver still compiles the kind into
//! its instrument and keeps dormant spores in the level's authored canvas.
use std::rc::Rc;

use protocol::spore_checks::{Candidate, SporeAddition, SporeJoin, WireRefusal};
use protocol::spore_network as sp;
use protocol::spore_text::Language;

use crate::menu::{self, AddList};
use crate::{authoring, builtin};

/// The add menu a canvas asks its editor to open: the rows (`menu::add_rows`, the one list), the screen place it opens
/// at and the canvas-rem place a chosen spore lands (`near`). Every host builds it with `offer`, none its own.
#[derive(Debug, Clone)]
pub struct Offer {
    pub at: (f32, f32),
    pub near: sp::Point,
    pub list: Rc<AddList>,
}

impl Offer {
    /// The kit's typeahead over the rows where the menu was asked; `show_all` and `query` carry over when it opens again.
    #[cfg(feature = "widget")]
    pub fn typeahead(&self, show_all: bool, query: &str) -> deck_kit::editor::typeahead::Typeahead {
        self.list.typeahead(self.at.0, self.at.1, show_all, query)
    }
}

/// The add menu at the screen place `at` (`near` in canvas rems) over `weave`: every candidate a row, wired to `from`'s
/// outlet when a let-go wire asked for them. The one place the rows are asked for.
pub fn offer(weave: &sp::Weave, from: Option<&sp::End>, candidates: &[Candidate], language: Language, at: (f32, f32), near: sp::Point) -> Result<Offer, WireRefusal> {
    let list = menu::add_rows(weave, from, candidates, language, &crate::clearance::access())?;
    Ok(Offer { at, near, list: Rc::new(list) })
}

/// The canvas facts an add needs: the address new spores are addressed under and the spore ids already taken there.
#[derive(Debug, Clone, Copy)]
pub struct Place<'a> {
    pub canvas: &'a str,
    pub spore_ids: &'a [String],
}

/// What a picked add row lands on its canvas: the stored spore (whose id is the free id), its place and optional join.
#[derive(Debug, Clone, PartialEq)]
pub struct Landing {
    pub spore: Box<sp::Spore>,
    /// the free id `spore` carries, named separately because the one entry point answers it as part of the add
    pub id: String,
    pub at: sp::Point,
    pub join: Option<SporeJoin>,
    /// the candidate's own kind key: what a compiled driver reads, also when the stored spore has a canonical kind
    candidate_id: String,
}

impl Landing {
    /// What a compiled driver takes of the landing: the candidate's kind key and the join. A rig compiles this into
    /// its instrument; it does not store the landing's canvas spore, id or place.
    pub fn compiled_addition(&self) -> SporeAddition {
        SporeAddition { spore_kind: self.candidate_id.clone(), wire: self.join.clone() }
    }
}

/// A spore id free among `taken`: the name's slug, numbered `-2`, `-3` … when taken.
pub fn free_spore_id(name: &str, taken: &[String]) -> String {
    let base = authoring::slug(name);
    let base = if base.is_empty() {
        "spore"
    } else {
        base.as_str()
    };
    let mut n = 1;
    loop {
        let id = if n == 1 {
            base.to_string()
        } else {
            format!("{base}-{n}")
        };
        if !taken.iter().any(|known| known == &id) {
            return id;
        }
        n += 1;
    }
}

/// Land `candidate` at `at`, joined to the wire `join` carries. This is the one conversion every host shares; how the
/// landing is persisted remains the host document's own edit (or, on a rig, the driver's compiled part).
pub fn land(
    place: &Place,
    candidate: &Candidate,
    at: sp::Point,
    join: Option<SporeJoin>,
) -> Landing {
    let id = free_spore_id(&candidate.label, place.spore_ids);
    let spore = builtin::candidate_spore(candidate, &id, place.canvas);
    Landing {
        spore: Box::new(spore),
        id,
        at,
        join,
        candidate_id: candidate.id.clone(),
    }
}

/// Land a choice from the rig's add menu in its instrument or in the level's stored canvas.
pub fn land_on_rig(
    bundle: &deck_space::rig::Bundle,
    context: &str,
    canvas: &str,
    candidate: &Candidate,
    at: sp::Point,
    join: Option<SporeJoin>,
) -> Result<deck_space::rig::Bundle, String> {
    let ids = bundle.rig.spore_canvas.get(context).into_iter().flat_map(|level| &level.spores)
        .map(|spore| spore.id.clone()).collect::<Vec<_>>();
    let landing = land(&Place { canvas, spore_ids: &ids }, candidate, at, join);
    if candidate.runs_here {
        return bundle.add_spore(context, &landing.compiled_addition());
    }
    if landing.join.is_some() {
        return Err("This spore can be placed here, but it does not run on this rig.".into());
    }
    let mut next = bundle.clone();
    let level = next.rig.spore_canvas.entry(context.into()).or_default();
    level.placed.insert(landing.id, landing.at);
    level.spores.push(*landing.spore);
    Ok(next)
}

#[cfg(test)]
mod tests {
    use protocol::spore_checks::Candidate;
    use protocol::spore_network::{End, Family, Point};

    use super::{free_spore_id, land, Place};

    #[test]
    fn the_free_id_slugs_and_numbers_the_candidates_label() {
        let taken = vec![
            "by-hand".to_string(),
            "by-hand-2".to_string(),
            "source".to_string(),
        ];
        assert_eq!(free_spore_id("By hand", &taken), "by-hand-3");
        assert_eq!(free_spore_id(" · ", &taken), "spore");
    }

    #[test]
    fn a_candidate_lands_as_one_spore_place_and_join() {
        let candidate = Candidate::new("event:hand", "By hand", Family::Event, Vec::new());
        let taken = vec!["by-hand".to_string()];
        let place = Place {
            canvas: "show:main/row",
            spore_ids: &taken,
        };
        let join = protocol::spore_checks::SporeJoin {
            from: End {
                spore: "out".into(),
                port: "events".into(),
            },
            inlet: "events".into(),
        };
        let landed = land(
            &place,
            &candidate,
            Point { x: 4.0, y: 2.0 },
            Some(join.clone()),
        );
        assert_eq!(landed.id, "by-hand-2");
        assert_eq!(landed.spore.id, landed.id);
        assert_eq!(landed.spore.kind, "event:hand");
        assert_eq!(landed.spore.address, "show:main/row/by-hand-2");
        assert_eq!(landed.at, Point { x: 4.0, y: 2.0 });
        assert_eq!(landed.join, Some(join));
        let compiled = landed.compiled_addition();
        assert_eq!(compiled.spore_kind, "event:hand");
        assert_eq!(compiled.wire, landed.join);
    }

    #[test]
    fn the_compiled_part_keeps_the_candidates_key_when_the_spores_kind_is_canonical() {
        let candidate = Candidate::new(
            "library:catpope/scene:nave",
            "catpope · Nave",
            Family::Event,
            Vec::new(),
        );
        let place = Place { canvas: "show:main/row", spore_ids: &[] };
        let landed = land(&place, &candidate, Point { x: 0.0, y: 0.0 }, None);
        assert_eq!(landed.spore.kind, protocol::spore_checks::LIBRARY_SOURCE);
        assert_eq!(landed.compiled_addition().spore_kind, candidate.id);
    }

    #[test]
    fn every_canvas_asks_the_same_rows_for_the_same_candidates() {
        let candidates = [
            Candidate::new("event:hand", "By hand", Family::Event, Vec::new()),
            Candidate::new("library:catpope/scene:nave", "catpope · Nave", Family::Event, Vec::new()),
        ];
        let weave = protocol::spore_network::Weave {
            scope: protocol::spore_network::Scope::Story,
            toons: None,
            context: "test".into(),
            levels: Vec::new(),
            spores: Vec::new(),
            threads: Vec::new(),
            stubs: Vec::new(),
            problems: Vec::new(),
            canvas: None,
            home: None,
        };
        let near = Point { x: 3.0, y: 4.0 };
        let story = super::offer(&weave, None, &candidates, protocol::spore_text::Language::English, (10.0, 20.0), near.clone()).unwrap();
        let row = super::offer(&weave, None, &candidates, protocol::spore_text::Language::English, (50.0, 60.0), Point { x: 9.0, y: 9.0 }).unwrap();
        let labels = |offer: &super::Offer| offer.list.rows.iter().map(|r| (r.candidate.id.clone(), r.label.clone())).collect::<Vec<_>>();
        assert_eq!(labels(&story), labels(&row), "the rows and their order do not depend on who asks");
        assert_eq!(story.list.rows.len(), candidates.len());
        assert_eq!((story.at, story.near.clone()), ((10.0, 20.0), near));
        assert!(story.typeahead(false, "nave").query() == "nave", "the query carries over when the menu opens again");
    }
}
