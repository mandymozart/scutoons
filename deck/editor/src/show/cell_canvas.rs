//! #1211: a show cell is a slot – it holds a scene, a file or a spore canvas. A canvas card of the Library let go on a
//! cell (the one add: the same drop that gives a cell its scene) makes the cell hold that canvas as an instance; a fire of
//! its row plays what the canvas picked (deck-show's conductor). The use is written by deck-spores' show-cell slot ops
//! (`use_as_instance`, a stored master through `pinned::take_version`) and checked by deck-show's validator; this file
//! hands the drop in and shows the answer (RULES A1, A2).
use super::Host;
use deck_show::OutletKind;
use deck_spores::results::show as cell;

impl Host {
    /// The canvas `canvas` let go on the cell `row`/`column`: the cell holds it as an instance – a shipped canvas or one
    /// the show holds as it stands, a stored Library master pinned to its newest published version. A cell that held
    /// no play cell yet becomes one first; a device column takes none. False = refused (the status says why).
    pub(super) fn cell_canvas(&mut self, row: &str, column: &str, canvas: &str) -> bool {
        let shown = self.shown();
        if !shown.outlet(column).is_some_and(|o| o.kind == OutletKind::Stage) {
            self.refuse(format!("{column} is no stage outlet – a canvas plays a picture or a scene on a stage"));
            return false;
        }
        let mut doc = match serde_json::to_value(shown) {
            Ok(doc) => doc,
            Err(why) => {
                self.refuse(why.to_string());
                return false;
            }
        };
        play_cell(&mut doc, row, column);
        let held = deck_spores::builtin::ships(canvas) || deck_spores::authoring::read(&doc, canvas).ok().flatten().is_some();
        let taken = if held {
            cell::use_as_instance(&mut doc, row, column, canvas)
        } else {
            self.master(canvas).and_then(|entry| cell::pinned::take_version(&mut doc, row, column, &entry))
        };
        match taken.and_then(|changed| Ok((changed, stamped(doc)?))) {
            Ok((false, _)) => {
                self.status = format!("{row} {column} holds {canvas} already");
                true
            }
            Ok((true, show)) => {
                self.status = format!("{canvas} in {row} {column}, as an instance: a fire plays what it picks");
                self.changed(show);
                true
            }
            Err(why) => {
                self.refuse(why);
                false
            }
        }
    }

    /// a stored Library master's newest published version (its scene-content entry), kept by the server before the cell
    /// pins it – as the story's pick does
    fn master(&self, canvas: &str) -> Result<serde_json::Value, String> {
        let api = self.api();
        let entry = api.placements(&[canvas.to_string()])?.remove(canvas).ok_or_else(|| format!("{canvas} is no canvas of the Library"))?;
        let (pin, _) = cell::pinned::version(&entry)?;
        api.retain_placement(&pin.selector(deck_space::masters::KIND))?;
        Ok(entry)
    }
}

/// the edited document as a show: the reader it needs written (a canvas use needs reader 4), then checked by the core
fn stamped(doc: serde_json::Value) -> Result<deck_show::Show, String> {
    let mut show: deck_show::Show = serde_json::from_value(doc).map_err(|why| why.to_string())?;
    show.stamp();
    let problems = deck_show::validate(&show);
    match problems.first() {
        None => Ok(show),
        Some(_) => Err(problems.iter().map(ToString::to_string).collect::<Vec<_>>().join("; ")),
    }
}

/// the cell as a play cell before a canvas lands on it: an empty, kept or black cell plays from now on
fn play_cell(doc: &mut serde_json::Value, row: &str, column: &str) {
    let Some(cells) = doc
        .get_mut("rows")
        .and_then(serde_json::Value::as_array_mut)
        .and_then(|rows| rows.iter_mut().find(|r| r.get("id").and_then(serde_json::Value::as_str) == Some(row)))
        .and_then(|r| {
            let object = r.as_object_mut()?;
            object.entry("cells").or_insert_with(|| serde_json::json!({})).as_object_mut()
        })
    else {
        return;
    };
    let plays = cells.get(column).and_then(|c| c.get("mode")).and_then(serde_json::Value::as_str) == Some("play");
    if !plays {
        cells.insert(column.to_string(), serde_json::json!({ "mode": "play" }));
    }
}
