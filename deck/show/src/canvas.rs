//! The node view's own part of a row: groups (nodes framed with a label and a colour, folded to one pill), notes (a
//! comment with its author, beside a node) and the nodes folded or opened by hand. The shapes are the contract's
//! (`protocol::spore_network::Canvas`, stored on the row); this module keeps the edits (#1206 unit 4: one canvas shape,
//! the show's own goes) and how a node comes folded. Edited like the rows (rows.rs).
use crate::document::{Cell, Show};
use crate::rows::Edited;
use protocol::spore_network as sp;

/// a group's colours, in the order new groups take them (the kit's `[groups]`)
pub fn colours() -> [String; 6] {
    deck_kit::base::tokens::Colors::default().groups.map(deck_kit::base::tokens::to_hex)
}
/// a folded group's pill in the graph: `group:<id>`
pub const GROUP: &str = deck_kit::base::graph::PILL;

/// the canvas's groups; none kept: none
pub fn groups(c: &sp::Canvas) -> &[sp::Group] {
    c.groups.as_deref().unwrap_or(&[])
}

/// the canvas's notes; none kept: none
pub fn notes(c: &sp::Canvas) -> &[sp::Note] {
    c.notes.as_deref().unwrap_or(&[])
}

/// whether the canvas holds nothing (an empty canvas is not stored on the row)
pub fn is_empty(c: &sp::Canvas) -> bool {
    c.groups.as_deref().unwrap_or(&[]).is_empty() && c.notes.as_deref().unwrap_or(&[]).is_empty() && c.folded.as_ref().is_none_or(|f| f.is_empty())
}

/// drop what an edit emptied, so an empty canvas is not stored
fn tidy(c: &mut sp::Canvas) {
    if c.groups.as_deref().is_none_or(<[sp::Group]>::is_empty) {
        c.groups = None;
    }
    if c.notes.as_deref().is_none_or(<[sp::Note]>::is_empty) {
        c.notes = None;
    }
    if c.folded.as_ref().is_none_or(|f| f.is_empty()) {
        c.folded = None;
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Edit {
    /// a node folded or opened; `group:<id>` folds or opens that group
    Fold { node: String },
    /// the nodes framed in a new group (each leaves the group it was in)
    Group { nodes: Vec<String> },
    /// the group's label; empty: the group goes, its nodes stay
    GroupLabel { group: String, to: String },
    /// the group takes the next colour
    GroupColour { group: String },
    /// a new empty note by `author`, beside `node`
    Note { node: Option<String>, author: String },
    /// the note's text; empty: the note goes
    NoteText { note: String, to: String },
}

/// whether a node stands folded when nobody folded or opened it: a kept cell (or an outlet the row leaves out)
pub fn folded_as_it_comes(show: &Show, row: &crate::document::Row, node: &str) -> bool {
    show.outlet(node).is_some() && matches!(row.cells.get(node), None | Some(Cell::Keep))
}

/// whether `node` stands folded in `row`
pub fn is_folded(show: &Show, row: &crate::document::Row, node: &str) -> bool {
    row.nodes.folded.as_ref().and_then(|f| f.get(node).copied()).unwrap_or_else(|| folded_as_it_comes(show, row, node))
}

/// the first free id `<stem>-<n>`
fn free(stem: &str, taken: impl Fn(&str) -> bool) -> String {
    (1..).map(|n| format!("{stem}-{n}")).find(|id| !taken(id)).unwrap_or_default()
}

/// Edit `e` on row `row` of `show`: the new document and what happened, in words.
pub fn edit(show: &Show, row: &str, e: &Edit) -> Result<Edited, String> {
    let mut next = show.clone();
    let at = next.rows.iter().position(|r| r.id == row).ok_or_else(|| format!("no row '{row}'"))?;
    let r = &next.rows[at].clone();
    let c = &mut next.rows[at].nodes;
    let group_at = |c: &sp::Canvas, id: &str| groups(c).iter().position(|g| g.id == id).ok_or_else(|| format!("no group '{id}'"));
    let said = match e {
        Edit::Fold { node } => match node.strip_prefix(GROUP) {
            Some(id) => {
                let i = group_at(c, id)?;
                let g = &mut c.groups.as_mut().unwrap()[i];
                g.folded = Some(!g.folded.unwrap_or(false));
                format!("group {} {}", g.label, if g.folded == Some(true) { "folded" } else { "opened" })
            }
            None => {
                let to = !is_folded(show, r, node);
                match to == folded_as_it_comes(show, r, node) {
                    true => {
                        if let Some(f) = c.folded.as_mut() {
                            f.remove(node);
                        }
                    }
                    false => {
                        c.folded.get_or_insert_with(Default::default).insert(node.clone(), to);
                    }
                }
                format!("{node} {}", if to { "folded" } else { "opened" })
            }
        },
        Edit::Group { nodes } => {
            if nodes.is_empty() {
                return Err("no node selected to group".into());
            }
            let c_groups = c.groups.get_or_insert_with(Vec::new);
            for g in c_groups.iter_mut() {
                g.spores.retain(|n| !nodes.contains(n));
            }
            c_groups.retain(|g| !g.spores.is_empty());
            let id = free("group", |id| c_groups.iter().any(|g| g.id == id));
            let all = colours();
            let colour = all.iter().find(|k| !c_groups.iter().any(|g| g.colour.as_deref() == Some(k.as_str()))).unwrap_or(&all[c_groups.len() % all.len()]).clone();
            let label = format!("group {}", c_groups.len() + 1);
            c_groups.push(sp::Group { id, label: label.clone(), colour: Some(colour), spores: nodes.clone(), folded: Some(false) });
            format!("{label}: {} grouped", nodes.len())
        }
        Edit::GroupLabel { group, to } => {
            let i = group_at(c, group)?;
            match to.trim() {
                "" => format!("{} ungrouped", c.groups.as_mut().unwrap().remove(i).label),
                to => {
                    c.groups.as_mut().unwrap()[i].label = to.into();
                    format!("group named {to}")
                }
            }
        }
        Edit::GroupColour { group } => {
            let i = group_at(c, group)?;
            let g = &mut c.groups.as_mut().unwrap()[i];
            let all = colours();
            let k = g.colour.as_deref().and_then(|c| all.iter().position(|k| *k == c)).map_or(0, |k| (k + 1) % all.len());
            g.colour = Some(all[k].clone());
            format!("{} recoloured", g.label)
        }
        Edit::Note { node, author } => {
            let id = free("note", |id| notes(c).iter().any(|n| n.id == id));
            c.notes.get_or_insert_with(Vec::new).push(sp::Note { id, text: String::new(), author: (!author.is_empty()).then(|| author.clone()), near: node.clone() });
            "note added".into()
        }
        Edit::NoteText { note, to } => {
            let i = notes(c).iter().position(|n| n.id == *note).ok_or_else(|| format!("no note '{note}'"))?;
            match to.trim() {
                "" => {
                    c.notes.as_mut().unwrap().remove(i);
                    "note removed".into()
                }
                to => {
                    c.notes.as_mut().unwrap()[i].text = to.into();
                    "note written".into()
                }
            }
        }
    };
    tidy(c);
    Ok(Edited { show: next, said, row: Some(row.into()) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::parse;
    use crate::far::tests::SHOW;

    fn show() -> (Show, String) {
        let s = parse(SHOW).unwrap();
        let row = s.rows[0].id.clone();
        (s, row)
    }

    #[test]
    fn a_node_folds_and_opens_and_only_a_change_is_written() {
        let (s, row) = show();
        let kept = s.outlets.iter().find(|o| !s.rows[0].cells.contains_key(&o.id)).map(|o| o.id.clone());
        let e = edit(&s, &row, &Edit::Fold { node: "row".into() }).unwrap();
        assert_eq!(e.show.rows[0].nodes.folded.as_ref().unwrap().get("row"), Some(&true));
        let back = edit(&e.show, &row, &Edit::Fold { node: "row".into() }).unwrap();
        assert!(is_empty(&back.show.rows[0].nodes), "opened again: as it comes, nothing kept");
        if let Some(k) = kept {
            assert!(is_folded(&s, &s.rows[0], &k), "a kept cell comes folded");
            let open = edit(&s, &row, &Edit::Fold { node: k.clone() }).unwrap();
            assert_eq!(open.show.rows[0].nodes.folded.as_ref().unwrap().get(&k), Some(&false));
        }
    }

    #[test]
    fn a_group_takes_its_nodes_from_another_and_a_colour_of_its_own() {
        let (s, row) = show();
        let a = edit(&s, &row, &Edit::Group { nodes: vec!["reader".into(), "clock".into()] }).unwrap();
        let b = edit(&a.show, &row, &Edit::Group { nodes: vec!["clock".into(), "row".into()] }).unwrap();
        let c = &b.show.rows[0].nodes;
        assert_eq!(groups(c).len(), 2);
        assert_eq!(groups(c)[0].spores, ["reader"], "the clock left the first group");
        assert_ne!(groups(c)[0].colour, groups(c)[1].colour);
        assert_ne!(groups(c)[0].id, groups(c)[1].id);
        let gone = edit(&b.show, &row, &Edit::Group { nodes: vec!["reader".into()] }).unwrap();
        assert_eq!(groups(&gone.show.rows[0].nodes).len(), 2, "an emptied group goes");
        assert!(edit(&s, &row, &Edit::Group { nodes: vec![] }).is_err());
    }

    #[test]
    fn a_group_folds_is_named_recoloured_and_ungrouped_by_an_empty_name() {
        let (s, row) = show();
        let a = edit(&s, &row, &Edit::Group { nodes: vec!["reader".into()] }).unwrap().show;
        let id = groups(&a.rows[0].nodes)[0].id.clone();
        let f = edit(&a, &row, &Edit::Fold { node: format!("{GROUP}{id}") }).unwrap().show;
        assert_eq!(groups(&f.rows[0].nodes)[0].folded, Some(true));
        let n = edit(&f, &row, &Edit::GroupLabel { group: id.clone(), to: " sources ".into() }).unwrap().show;
        assert_eq!(groups(&n.rows[0].nodes)[0].label, "sources");
        let k = edit(&n, &row, &Edit::GroupColour { group: id.clone() }).unwrap().show;
        assert_eq!(groups(&k.rows[0].nodes)[0].colour.as_deref(), Some(colours()[1].as_str()));
        assert_eq!(colours()[0], "#5fb3ff", "the stored form stays the hex the documents hold");
        let u = edit(&k, &row, &Edit::GroupLabel { group: id, to: "".into() }).unwrap().show;
        assert!(is_empty(&u.rows[0].nodes));
    }

    #[test]
    fn a_note_keeps_its_author_and_goes_when_emptied() {
        let (s, row) = show();
        let a = edit(&s, &row, &Edit::Note { node: Some("row".into()), author: "Tilman".into() }).unwrap().show;
        let id = notes(&a.rows[0].nodes)[0].id.clone();
        let w = edit(&a, &row, &Edit::NoteText { note: id.clone(), to: "louder here".into() }).unwrap().show;
        let n = &notes(&w.rows[0].nodes)[0];
        assert_eq!((n.text.as_str(), n.author.as_deref(), n.near.as_deref()), ("louder here", Some("Tilman"), Some("row")));
        let e = edit(&w, &row, &Edit::NoteText { note: id, to: " ".into() }).unwrap().show;
        assert!(is_empty(&e.rows[0].nodes));
    }

    #[test]
    fn the_canvas_is_stored_with_the_row() {
        let (s, row) = show();
        let a = edit(&s, &row, &Edit::Group { nodes: vec!["reader".into()] }).unwrap().show;
        let a = edit(&a, &row, &Edit::Note { node: None, author: "me".into() }).unwrap().show;
        let json = serde_json::to_string(&a).unwrap();
        assert!(json.contains("\"nodes\":{\"groups\""), "{json}");
        assert_eq!(parse(&json).unwrap(), a, "read back the same");
        assert!(!serde_json::to_string(&s).unwrap().contains("\"nodes\":"), "an empty canvas is not written");
        let bad = json.replacen("\"cells\"", "\"cels\"", 1);
        assert!(parse(&bad).is_err(), "an unknown field on the row is refused");
        let shared = json.replacen("\"folded\":false", "\"folded\":false,\"extra\":1", 1);
        assert_eq!(parse(&shared).unwrap(), a, "the canvas keeps the contract's shared shape: an unknown field inside it is ignored, not refused");
    }
}
