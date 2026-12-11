//! The one landing of a spore add: every canvas turns the picked candidate into the same
//! stored shape – a spore addressed under its canvas, a free id of the candidate's label, the place the menu stood and
//! the let-go wire's join. A host then lands that shape in its document. The rig's driver still compiles the kind into
//! its instrument; using this entry point keeps the host's candidate interpretation and join the same as every other
//! canvas without making the compiled node a stored canvas spore (the stored-only id and place are not persisted there).
use protocol::spore_checks::{Candidate, SporeAddition, SporeJoin};
use protocol::spore_network as sp;

use crate::{authoring, builtin};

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
    /// What a compiled driver takes of the landing: the canonical spore kind and the join. A rig compiles this into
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
}
