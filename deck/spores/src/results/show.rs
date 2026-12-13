//! A show cell's canvas use (#1211): the same use core a story slot has, with the show's stable cell-slot id as the
//! results level. The show document is the home document: cell canvases live in its `canvases` map, results in
//! `spore_results` and prompt values in `own_values`, all keyed by that stable slot id. Row and column only locate the
//! cell for the edit; renaming them never rewrites the use.
use deck_space::rig::content::Pin;
use deck_space::variables;
use protocol::spore_network as sp;
use serde_json::Value;
use std::collections::HashSet;

use super::Results;
use crate::authoring::{self, Use};
use crate::builtin;

pub mod pinned;

use pinned::{master, master_of};

/// A show cell located for a canvas operation. `level` is the stable slot id stored on the cell; it is the key of the
/// show's `spore_results` and `own_values` maps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slot {
    pub row: String,
    pub column: String,
    pub level: String,
}

/// The use's level inside the show document. For a show cell this is the stable slot id itself, unlike a story slot's
/// positional `<scene>/<representation>` path.
pub fn level(slot: &str) -> String {
    slot.into()
}

/// Who owns the cell's results: `show:<show id>/<slot>` – as `story:<chapter>/<level>` does on a chapter.
pub fn owner(show: &str, level: &str) -> String {
    format!("show:{show}/{level}")
}

fn show_id(doc: &Value) -> Result<&str, String> {
    doc.get("id")
        .and_then(Value::as_str)
        .filter(|id| !id.is_empty())
        .ok_or("The show document has no id.".into())
}

fn row_of<'a>(doc: &'a Value, row: &str) -> Option<&'a Value> {
    doc.get("rows")?
        .as_array()?
        .iter()
        .find(|r| r.get("id").and_then(Value::as_str) == Some(row))
}

fn row_of_mut<'a>(doc: &'a mut Value, row: &str) -> Option<&'a mut Value> {
    doc.get_mut("rows")?
        .as_array_mut()?
        .iter_mut()
        .find(|r| r.get("id").and_then(Value::as_str) == Some(row))
}

fn cell_of<'a>(doc: &'a Value, row: &str, column: &str) -> Option<&'a Value> {
    row_of(doc, row)?.get("cells")?.as_object()?.get(column)
}

fn cell_of_mut<'a>(doc: &'a mut Value, row: &str, column: &str) -> Option<&'a mut Value> {
    row_of_mut(doc, row)?
        .get_mut("cells")?
        .as_object_mut()?
        .get_mut(column)
}

fn play_cell_of<'a>(doc: &'a Value, row: &str, column: &str) -> Option<&'a Value> {
    cell_of(doc, row, column)
        .filter(|cell| cell.get("mode").and_then(Value::as_str) == Some("play"))
}

fn play_cell_of_mut<'a>(doc: &'a mut Value, row: &str, column: &str) -> Option<&'a mut Value> {
    cell_of_mut(doc, row, column)
        .filter(|cell| cell.get("mode").and_then(Value::as_str) == Some("play"))
}

fn play_cell<'a>(doc: &'a Value, row: &str, column: &str) -> Result<&'a Value, String> {
    play_cell_of(doc, row, column).ok_or("The cell is no play cell of this show row.".into())
}

fn play_cell_mut<'a>(doc: &'a mut Value, row: &str, column: &str) -> Result<&'a mut Value, String> {
    play_cell_of_mut(doc, row, column).ok_or("The cell is no play cell of this show row.".into())
}

fn canvas_slot_of(cell: &Value) -> Result<Option<String>, String> {
    let Some(canvas) = cell.get("canvas") else {
        return Ok(None);
    };
    let slot = canvas
        .get("slot")
        .and_then(Value::as_str)
        .ok_or("The cell canvas has no slot id.")?;
    if !deck_space::masters::valid_id(slot) {
        return Err(format!("'{slot}' is no cell-slot id."));
    }
    Ok(Some(slot.into()))
}

/// The cell's stable canvas slot, if it holds a canvas use.
pub fn slot(doc: &Value, row: &str, column: &str) -> Result<Option<Slot>, String> {
    let Some(cell) = play_cell_of(doc, row, column) else {
        return Ok(None);
    };
    Ok(canvas_slot_of(cell)?.map(|level| Slot {
        row: row.into(),
        column: column.into(),
        level,
    }))
}

/// The cell's stable canvas slot; an error in the words the edit's caller shows when it is no canvas play cell.
fn slot_of(doc: &Value, row: &str, column: &str) -> Result<Slot, String> {
    play_cell(doc, row, column)?;
    slot(doc, row, column)?.ok_or("The cell has no canvas.".into())
}

/// The cell's canvas address: its `piece` when that is a `generator:<id>`.
pub fn canvas<'a>(doc: &'a Value, row: &str, column: &str) -> Option<&'a str> {
    play_cell_of(doc, row, column)?
        .get("piece")?
        .as_str()
        .filter(|piece| piece.starts_with("generator:"))
}

fn source_of(cell: &Value) -> Option<&str> {
    cell.get("canvas")?.get("source")?.as_str()
}

/// The slot's source as the canvas's source spore draws it: the direct piece or file the cell held when the canvas was
/// woven (`CellCanvas.source`, decision 4 of the #1211 inventory). A picture file is a still; every other address keeps
/// its scheme's word (`scene` for `scene:<id>`).
pub fn base(doc: &Value, row: &str, column: &str) -> Option<builtin::Base> {
    let cell = play_cell_of(doc, row, column)?;
    let address = source_of(cell)?;
    let kind = match address.split_once(':').map(|(kind, _)| kind) {
        Some("image") => "still",
        Some(kind) => kind,
        None => return None,
    };
    Some(builtin::Base {
        label: format!("{row} {column}"),
        address: address.into(),
        kind: kind.into(),
    })
}

fn read(doc: &Value, level: &str) -> Result<Option<Results>, String> {
    let Some(text) = doc
        .get("spore_results")
        .and_then(|map| map.get(level))
        .and_then(Value::as_str)
    else {
        return Ok(None);
    };
    read_text(show_id(doc)?, level, text).map(Some)
}

/// One stored results document of show `show`'s slot `level`, its owner checked.
fn read_text(show: &str, level: &str, text: &str) -> Result<Results, String> {
    let results: Results = serde_json::from_str(text).map_err(|why| why.to_string())?;
    if results.owner() != owner(show, level) {
        return Err("The results belong to a different canvas use.".into());
    }
    Ok(results)
}

/// The work of the artifact a cell's canvas has picked, read from the stored results document `text` (the show's
/// `spore_results[level]`): what a fired row plays for a canvas cell (#1211, rule 11). The conductor reads it from its
/// typed show document; `shown` reads it from the JSON one. `None`: nothing picked yet.
pub fn picked_work(show: &str, level: &str, text: &str) -> Result<Option<String>, String> {
    let results = read_text(show, level, text)?;
    Ok(results
        .picked()
        .and_then(|item| item.take.artifact())
        .map(|artifact| artifact.work.clone()))
}

/// The results document the cell's canvas holds, if any.
pub fn results(doc: &Value, row: &str, column: &str) -> Result<Option<Results>, String> {
    let Some(slot) = slot(doc, row, column)? else {
        return Ok(None);
    };
    read(doc, &slot.level)
}

/// What the cell plays where the conductor reads it (rule 11): a canvas cell its picked artifact's work, any other play
/// cell the direct piece it names. `None`: a canvas cell with nothing picked yet, or no such play cell.
pub fn shown(doc: &Value, row: &str, column: &str) -> Result<Option<String>, String> {
    let Some(cell) = play_cell_of(doc, row, column) else {
        return Ok(None);
    };
    if canvas(doc, row, column).is_none() {
        return Ok(cell
            .get("piece")
            .and_then(Value::as_str)
            .map(str::to_string));
    }
    let slot = slot_of(doc, row, column)?;
    match doc
        .get("spore_results")
        .and_then(|map| map.get(&slot.level))
        .and_then(Value::as_str)
    {
        Some(text) => picked_work(show_id(doc)?, &slot.level, text),
        None => Ok(None),
    }
}

fn store(doc: &mut Value, level: &str, results: &Results) -> Result<(), String> {
    let mut document = serde_json::to_value(results).map_err(|why| why.to_string())?;
    document.sort_all_objects();
    let map = doc
        .as_object_mut()
        .ok_or("The show document is no object.")?
        .entry("spore_results")
        .or_insert_with(|| Value::Object(Default::default()));
    map.as_object_mut()
        .ok_or("The show's spore_results is no object.")?
        .insert(level.into(), Value::String(document.to_string()));
    Ok(())
}

/// What the cell's use lays over `canvas` (MASTERS.md rule 7): its overwrites and additions; nothing when it lays
/// nothing, or lays it over another canvas.
pub(super) fn use_over(doc: &Value, level: &str, canvas: &str) -> Result<authoring::Over, String> {
    Ok(read(doc, level)?
        .map(|results| results.over(canvas))
        .unwrap_or_default())
}

/// The cell's canvas as its use reads it: the master the cell names – at its pin, stored or shipped – with what the use
/// lays over it. `None` when the cell names no canvas.
pub fn use_canvas(
    doc: &Value,
    row: &str,
    column: &str,
) -> Result<Option<authoring::CanvasDoc>, String> {
    let Some(canvas) = canvas(doc, row, column) else {
        return Ok(None);
    };
    let Some(master) = master(doc, row, column)? else {
        return Ok(None);
    };
    let slot = slot_of(doc, row, column)?;
    let own = use_over(doc, &slot.level, canvas)?;
    authoring::overlaid(&master, &own).map(Some)
}

/// Open a canvas by its `generator:<id>` ref: the stored document the show's `canvases` map holds, or none.
pub fn canvas_doc(doc: &Value, canvas: &str) -> Result<Option<authoring::CanvasDoc>, String> {
    authoring::read(doc, canvas)
}

/// How the cell holds the canvas it names (TRANSFORMS §6a.1): `Use::Home` when the stored canvas's home is this cell,
/// `Use::Instance` when it shares its master's. `None` when the cell names no canvas.
pub fn canvas_use(doc: &Value, row: &str, column: &str) -> Result<Option<Use>, String> {
    let Some(slot) = slot(doc, row, column)? else {
        return Ok(None);
    };
    let owner = owner(show_id(doc)?, &slot.level);
    Ok(master(doc, row, column)?.map(|held| held.use_at(&owner)))
}

fn slug(words: &str) -> String {
    let mut slug = String::new();
    let mut dash = true;
    for c in words.chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c.to_ascii_lowercase());
            dash = false;
        } else if !slug.is_empty() && !dash {
            slug.push('-');
            dash = true;
        }
    }
    slug.trim_end_matches('-').into()
}

fn slot_ids(doc: &Value) -> HashSet<String> {
    let mut ids: HashSet<String> = doc
        .get("spore_results")
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(|map| map.keys().cloned())
        .chain(
            doc.get("own_values")
                .and_then(Value::as_object)
                .into_iter()
                .flat_map(|map| map.keys().cloned()),
        )
        .collect();
    for row in doc
        .get("rows")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        for cell in row
            .get("cells")
            .and_then(Value::as_object)
            .into_iter()
            .flat_map(|cells| cells.values())
        {
            if let Ok(Some(slot)) = canvas_slot_of(cell) {
                ids.insert(slot);
            }
        }
    }
    ids
}

/// a stable id a first canvas use of this cell may take, collision-free in this show
fn free_slot_id(doc: &Value, row: &str, column: &str) -> String {
    let mut base = slug(&format!("cell-{row}-{column}"));
    if base.is_empty() {
        base = "cell".into();
    }
    if base.len() > 56 {
        base.truncate(56);
        while base.ends_with('-') {
            base.pop();
        }
    }
    let used = slot_ids(doc);
    let mut n = 1;
    loop {
        let id = if n == 1 {
            base.clone()
        } else {
            format!("{base}-{n}")
        };
        if deck_space::masters::valid_id(&id) && !used.contains(&id) {
            return id;
        }
        n += 1;
    }
}

/// Point the cell at `canvas`, keeping its stable slot when it already has one and preserving the direct piece or file
/// it replaces as the use's source. `pin` is the exact master version it takes, gone with `None`.
fn point_at(
    doc: &mut Value,
    row: &str,
    column: &str,
    canvas: &str,
    pin: Option<&Pin>,
) -> Result<bool, String> {
    let (old_slot, old_source, old_piece, old_use) = {
        let cell = play_cell(doc, row, column)?;
        (
            canvas_slot_of(cell)?,
            cell.get("canvas")
                .and_then(|use_| use_.get("source"))
                .and_then(Value::as_str)
                .map(str::to_string),
            cell.get("piece")
                .and_then(Value::as_str)
                .map(str::to_string),
            cell.get("canvas").cloned(),
        )
    };
    let slot = old_slot.unwrap_or_else(|| free_slot_id(doc, row, column));
    let source = old_source.or_else(|| {
        old_piece.filter(|piece| !piece.starts_with("generator:") && !piece.is_empty())
    });
    let pin_value = pin
        .map(serde_json::to_value)
        .transpose()
        .map_err(|why| why.to_string())?;
    let mut use_ = old_use
        .and_then(|value| value.as_object().cloned())
        .unwrap_or_default();
    use_.insert("slot".into(), Value::String(slot));
    match source {
        Some(source) => use_.insert("source".into(), Value::String(source)),
        None => use_.remove("source"),
    };
    match pin_value {
        Some(pin) => use_.insert("pin".into(), pin),
        None => use_.remove("pin"),
    };
    let use_ = Value::Object(use_);
    let cell = play_cell_mut(doc, row, column)?;
    let object = cell.as_object_mut().ok_or("The cell is no object.")?;
    if object.get("piece").and_then(Value::as_str) == Some(canvas)
        && object.get("canvas") == Some(&use_)
    {
        return Ok(false);
    }
    object.insert("piece".into(), Value::String(canvas.into()));
    object.insert("canvas".into(), use_);
    Ok(true)
}

/// A slot pointed at a canvas anew is a fresh use of it: its listener switches and its overwrites go.
fn reset_use(doc: &mut Value, level: &str) -> Result<(), String> {
    if let Some(text) = doc
        .get_mut("spore_results")
        .and_then(|map| map.get_mut(level))
    {
        let mut results: Results =
            serde_json::from_str(text.as_str().ok_or("The results are not text.")?)
                .map_err(|why| why.to_string())?;
        results.switched.clear();
        results.over = None;
        *text = Value::String(serde_json::to_string(&results).map_err(|why| why.to_string())?);
    }
    Ok(())
}

/// A Library file picked or uploaded for the cell: `piece` names the file (`image:<path>` / `video:<path>`) and a canvas
/// use leaves the cell. The canvas document, results and own values stay in the show as orphans until an explicit archive
/// or delete act. `true` = the document changed.
pub fn use_file(doc: &mut Value, row: &str, column: &str, address: &str) -> Result<bool, String> {
    let file = ["image:", "video:"].iter().any(|kind| {
        address
            .strip_prefix(kind)
            .is_some_and(|path| !path.is_empty() && !path.contains(char::is_whitespace))
    });
    if !file {
        return Err(format!("{address} is no picture or clip of the Library."));
    }
    let cell = play_cell_mut(doc, row, column)?;
    let object = cell.as_object_mut().ok_or("The cell is no object.")?;
    if object.get("piece").and_then(Value::as_str) == Some(address)
        && !object.contains_key("canvas")
    {
        return Ok(false);
    }
    object.insert("piece".into(), Value::String(address.into()));
    object.remove("canvas");
    pinned::prune(doc);
    Ok(true)
}

/// Use a canvas as the cell's instance (TRANSFORMS §6a.1): the cell's `piece` names the same `generator:<id>`, the weave
/// stays shared and locked. A canvas the show holds and a shipped one have no catalog version, so the cell has no pin; a
/// stored Library master comes in through `pinned::take_version`. A direct piece or file the cell held is preserved as
/// the canvas source. `true` = the document changed.
pub fn use_as_instance(
    doc: &mut Value,
    row: &str,
    column: &str,
    canvas: &str,
) -> Result<bool, String> {
    play_cell(doc, row, column)?;
    if authoring::read(doc, canvas)?.is_none() && !builtin::ships(canvas) {
        return Err(format!("{canvas} is no canvas."));
    }
    let changed = point_at(doc, row, column, canvas, None)?;
    if changed {
        if let Some(slot) = slot(doc, row, column)? {
            reset_use(doc, &slot.level)?;
        }
        if let Some(mut stored) = authoring::read(doc, canvas)? {
            if stored.archived {
                stored.archived = false;
                authoring::store(doc, &stored)?;
            }
        }
        pinned::prune(doc);
    }
    Ok(changed)
}

/// Make the cell's canvas a copy for the cell (TRANSFORMS §6a.1/§6a.3): the weave copied as the use reads it, its
/// overwrites and additions folded in – never the source, runs, versions or pick – stored in the show under a
/// collision-safe `generator:<id>`, its home this cell, and the cell pointed at it. The cell's results stay. Returns the
/// copy's address; `None` when the cell names no canvas.
pub fn clone_for_slot(doc: &mut Value, row: &str, column: &str) -> Result<Option<String>, String> {
    let Some(canvas) = canvas(doc, row, column).map(str::to_string) else {
        return Ok(None);
    };
    let slot = slot_of(doc, row, column)?;
    let master = master_of(doc, row, column, &canvas)?;
    let mut results = read(doc, &slot.level)?;
    let own = results
        .as_ref()
        .map(|results| results.over(&canvas))
        .unwrap_or_default();
    let source = authoring::overlaid(&master, &own)?;
    let label = format!("{row} {column}");
    let name = authoring::free_name(doc, &label);
    let id = authoring::free_id(doc, &label);
    let home = owner(show_id(doc)?, &slot.level);
    let clone = authoring::clone(&source, &name, &id, &home)?;
    authoring::store(doc, &clone)?;
    if let Some(results) = results.as_mut().filter(|_| !own.is_empty()) {
        results.set_over(&canvas, Default::default());
        store(doc, &slot.level, results)?;
    }
    point_at(doc, row, column, &clone.id, None)?;
    pinned::prune(doc);
    Ok(Some(clone.id))
}

/// Weave a fresh still canvas owned by this play cell and return its address. The direct piece or file
/// becomes the slot's source, which the authoring projector injects per use. Any former owned canvas
/// stays in the show as an orphan.
pub fn weave_for_slot(doc: &mut Value, row: &str, column: &str) -> Result<String, String> {
    let cell = play_cell(doc, row, column)?;
    let level = canvas_slot_of(cell)?.unwrap_or_else(|| free_slot_id(doc, row, column));
    let home = owner(show_id(doc)?, &level);
    let label = format!("{row} {column}");
    let name = authoring::free_name(doc, &label);
    let mut id_seed = slug(&label);
    id_seed.truncate(56); // leave room for the collision suffix within a master's 64-byte id
    let id = authoring::free_id(doc, &id_seed);
    let takes = (sp::Signal::Picture, Some(sp::CarriedKind::Still));
    let (spores, threads) = builtin::fresh(&id, &label, takes, false);
    let fresh = authoring::CanvasDoc {
        canvas: authoring::FORMAT,
        id: id.clone(),
        name,
        home,
        version: 1,
        clone_of: None,
        archived: false,
        listeners_off: Default::default(),
        variables: Default::default(),
        spores,
        threads,
        stubs: Vec::new(),
        layout: None,
    };
    authoring::store(doc, &fresh)?;
    point_at(doc, row, column, &id, None)?;
    pinned::prune(doc);
    Ok(id)
}

/// The kind word the canvas's required output yields, for the Library pick's "what fits" (TRANSFORMS §6): the carried
/// kind of the output spore's inlet (`still`, `video`), else its signal (`audio`). `None` when it carries no output
/// spore; an error when `canvas` names no canvas at all.
pub fn canvas_output(doc: &Value, canvas: &str) -> Result<Option<String>, String> {
    Ok(output_of(&authoring::resolve(doc, canvas, None, canvas)?))
}

/// `canvas_output` of a canvas document at hand: a master before it is taken, a cell's at its pin.
pub fn output_of(canvas: &authoring::CanvasDoc) -> Option<String> {
    super::story::output_of(canvas)
}

/// Every canvas use of the show as `(row, column)`.
pub(super) fn slots(doc: &Value) -> Vec<(String, String)> {
    let mut found = Vec::new();
    for row in doc
        .get("rows")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let Some(row_id) = row.get("id").and_then(Value::as_str) else {
            continue;
        };
        for (column, cell) in row
            .get("cells")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
        {
            if cell.get("mode").and_then(Value::as_str) == Some("play")
                && cell
                    .get("piece")
                    .and_then(Value::as_str)
                    .is_some_and(|piece| piece.starts_with("generator:"))
                && matches!(canvas_slot_of(cell), Ok(Some(_)))
            {
                found.push((row_id.into(), column.clone()));
            }
        }
    }
    found
}

/// the show's map of each use's own prompt values (`Show.own_values`), keyed by the stable slot id
pub const OWN_VALUES: &str = "own_values";

/// The own values the cell's use holds (MASTERS.md rule 6): empty when it set none. A broken entry is refused.
pub fn own_values(doc: &Value, row: &str, column: &str) -> Result<variables::OwnValues, String> {
    let Some(slot) = slot(doc, row, column)? else {
        return Ok(variables::OwnValues::default());
    };
    match doc.get(OWN_VALUES).and_then(|map| map.get(&slot.level)) {
        None => Ok(variables::OwnValues::default()),
        Some(stored) => serde_json::from_value(stored.clone())
            .map_err(|why| format!("The cell's own values are broken: {why}")),
    }
}

fn store_own(doc: &mut Value, level: &str, own: &variables::OwnValues) -> Result<(), String> {
    let holder = doc
        .as_object_mut()
        .ok_or("The show document is no object.")?;
    if own.0.is_empty() {
        if let Some(map) = holder.get_mut(OWN_VALUES).and_then(Value::as_object_mut) {
            map.remove(level);
            if map.is_empty() {
                holder.remove(OWN_VALUES);
            }
        }
        return Ok(());
    }
    let value = serde_json::to_value(own).map_err(|why| why.to_string())?;
    holder
        .entry(OWN_VALUES)
        .or_insert_with(|| Value::Object(Default::default()))
        .as_object_mut()
        .ok_or("The show's own_values is no object.")?
        .insert(level.into(), value);
    Ok(())
}

/// The names the cell's canvas declares as the master's own (`CanvasDoc.variables`), as its use reads them – an
/// instance's overwrite of them included; a shipped canvas declares none of its own.
pub fn declared(doc: &Value, row: &str, column: &str) -> Result<variables::Declared, String> {
    if canvas(doc, row, column).is_none() {
        return Err("The cell has no canvas.".into());
    }
    Ok(use_canvas(doc, row, column)?
        .map(|read| read.variables)
        .unwrap_or_default())
}

/// Set one own value on the cell's use (MASTERS.md rule 7: an overwrite on the instance, never a copy of the canvas):
/// the variable `name` the cell's master declares. A show cell is one output, so `part` must be `None`. `true` = the
/// document changed.
pub fn set_own(
    doc: &mut Value,
    row: &str,
    column: &str,
    name: &str,
    part: Option<&str>,
    text: &str,
) -> Result<bool, String> {
    if part.is_some() {
        return Err(format!(
            "A show cell is one output: set {{{name}}} without a part."
        ));
    }
    if !declared(doc, row, column)?.contains(name) {
        variables::declarable(name)?;
        return Err(format!("The master declares no {{{name}}}."));
    }
    let slot = slot_of(doc, row, column)?;
    let mut own = own_values(doc, row, column)?;
    let before = own.clone();
    own.set(name, None, text)?;
    if own == before {
        return Ok(false);
    }
    store_own(doc, &slot.level, &own)?;
    Ok(true)
}

/// Take one own value back on the cell's use (the master's again). `true` = the document changed.
pub fn clear_own(
    doc: &mut Value,
    row: &str,
    column: &str,
    name: &str,
    part: Option<&str>,
) -> Result<bool, String> {
    if part.is_some() {
        return Err("A show cell is one output: clear it without a part.".into());
    }
    let slot = slot_of(doc, row, column)?;
    let mut own = own_values(doc, row, column)?;
    if !own.clear(name, None) {
        return Ok(false);
    }
    store_own(doc, &slot.level, &own)?;
    Ok(true)
}
