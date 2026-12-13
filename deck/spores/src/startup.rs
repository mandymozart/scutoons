//! The startup context a canvas is opened with (#1204, ONE-CANVAS.md part 3): the address it is opened on, the in
//! and out spores it requires, the home that stores it and the member's rights (the contract's `Startup`). Nothing
//! past opening asks what kind of canvas it is; who runs a spore stays the spore's own `driver`.
use protocol::spore_network as sp;

use crate::builtin::{self, Base};

/// The spores a slot's canvas requires, both locked: its source (the base, when the representation is based on one)
/// feeding the canvas, and its output, labelled as the slot and carrying what a slot of `kind` holds.
pub fn slot(base: Option<&Base>, output: &str, kind: &str) -> Vec<sp::Required> {
    base.map(builtin::required_source).into_iter().chain([builtin::required_output(output, kind)]).collect()
}

/// The spores a master opened with no slot requires: only its output, carrying what its stored output spore takes.
pub fn master(doc: &crate::authoring::CanvasDoc) -> Vec<sp::Required> {
    let mut output = builtin::required_output(builtin::OUTPUT, "");
    let stored = doc.spores.iter().find(|spore| spore.id == builtin::OUTPUT)
        .and_then(|spore| spore.interface.as_ref()?.items.iter().find(|item| item.dir == sp::Direction::In));
    if let Some(item) = stored {
        output.item = item.clone();
    }
    vec![output]
}

/// The required spore of this id.
pub fn required<'a>(requires: &'a [sp::Required], id: &str) -> Option<&'a sp::Required> {
    requires.iter().find(|required| required.id == id)
}

/// Opened read only on the weave's own level and home: what a host that names no rights opens.
pub fn read_only(weave: &sp::Weave) -> sp::Startup {
    sp::Startup {
        on: weave.context.clone(),
        requires: Vec::new(),
        home: weave.home.clone().unwrap_or(sp::Home { doc: String::new(), path: String::new() }),
        instance: None,
        who: sp::Who { edit: false },
    }
}

/// Resolve the runtime from the opening address and its document.
pub fn runtime(startup: &sp::Startup) -> Option<sp::Driver> {
    let on = startup.on.as_str();
    if on.starts_with("generator:") {
        None
    } else if startup.home.doc.starts_with("chapter:") {
        Some(sp::Driver::Server)
    } else if on == "rig" || on.starts_with("rig/") || on.starts_with("rig:") {
        Some(sp::Driver::Deck)
    } else if on.starts_with("show:") {
        Some(sp::Driver::Conductor)
    } else {
        None
    }
}

/// Whether the member may change what `weave` shows here: the startup's home stores it and the rights allow it.
pub fn edits(startup: &sp::Startup, weave: &sp::Weave) -> bool {
    startup.who.edit && weave.home.as_ref().is_some_and(|home| home.doc == startup.home.doc)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base(kind: &str) -> Base {
        Base { label: "storyboard".into(), address: "asset:board".into(), kind: kind.into() }
    }

    #[test]
    fn a_slot_requires_its_source_and_its_output_both_locked() {
        let requires = slot(Some(&base("scene")), "Video", "video");
        let ids: Vec<_> = requires.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, [builtin::SOURCE, builtin::OUTPUT]);
        assert!(requires.iter().all(|r| r.locked == Some(true)));
        let source = required(&requires, builtin::SOURCE).unwrap();
        assert_eq!((source.label.as_str(), source.address.as_deref()), ("storyboard", Some("asset:board")));
        assert_eq!((source.item.dir, source.item.signal), (sp::Direction::Out, sp::Signal::Scene));
        let output = required(&requires, builtin::OUTPUT).unwrap();
        assert_eq!((output.label.as_str(), output.item.dir), ("Video", sp::Direction::In));
        assert_eq!(output.item.kinds, Some(vec![sp::CarriedKind::Video]));
    }

    #[test]
    fn a_slot_based_on_nothing_requires_only_its_output() {
        let requires = slot(None, "Still", "still");
        assert_eq!(requires.len(), 1);
        assert!(required(&requires, builtin::SOURCE).is_none());
    }

    fn level(context: &str, home: &str) -> sp::Weave {
        serde_json::from_value(serde_json::json!({
            "scope": "rig", "context": context, "levels": [], "spores": [], "threads": [], "stubs": [], "problems": [],
            "home": { "doc": home, "path": "" },
        })).unwrap()
    }

    #[test]
    fn a_canvas_is_authored_from_its_required_spores() {
        let doc = crate::authoring::resolve(&serde_json::json!({}), builtin::RENDER, Some(&base("scene")), "output").unwrap();
        assert!(doc.spores.iter().all(|spore| spore.id != builtin::SOURCE), "the source is never stored");
        let mut weave = level("scene-1/video", "chapter:t:1");
        crate::authoring::author(&mut weave, &doc, &slot(Some(&base("scene")), "Video", "video"));
        let source = weave.spores.iter().find(|spore| spore.id == builtin::SOURCE).unwrap();
        assert_eq!((source.label.as_str(), source.address.as_str()), ("storyboard", "asset:board"));
        assert_eq!(weave.spores.iter().find(|spore| spore.id == builtin::OUTPUT).unwrap().label, "Video");
        assert!(weave.problems.is_empty(), "{:?}", weave.problems);

        let mut unbased = level("scene-1/video", "chapter:t:1");
        crate::authoring::author(&mut unbased, &doc, &slot(None, "Video", "video"));
        assert!(unbased.spores.iter().all(|spore| spore.id != builtin::SOURCE));
        assert!(unbased.problems.iter().any(|p| p.at == builtin::SOURCE && p.text.contains("not based on another one")));
    }

    #[test]
    fn rights_and_home_decide_what_may_change() {
        let mut weave = level("rig", "rig:crow");
        let mut startup = read_only(&weave);
        assert_eq!((startup.on.as_str(), startup.home.doc.as_str()), ("rig", "rig:crow"));
        assert!(!edits(&startup, &weave), "read only");
        startup.who.edit = true;
        assert!(edits(&startup, &weave));
        weave.home = Some(sp::Home { doc: "rig:other".into(), path: String::new() });
        assert!(!edits(&startup, &weave), "another document");
        weave.home = None;
        assert!(!edits(&startup, &weave), "no document stores it");
    }
}
