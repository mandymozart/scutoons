//! The Library's canvases by bundle (#1179 unit 5, U19): each bundle of the universe with its masters in its order –
//! what each makes, how many slots of the open chapter use it, which kind of new slot starts with it – which toons use
//! the bundle and whether the open level does; then the masters no bundle holds. A shipped bundle is shown read only.
//! What a bundle is and how a level's uses inherit are deck-story's (`masters`); this only lays them out.
use std::collections::BTreeMap;

use deck_space::masters::{self, Bundle, Uses};
use serde::Serialize;
use serde_json::Value;

use super::{canvas, slots};

/// One master on the shelf.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Row {
    /// `generator:<id>`
    pub address: String,
    pub name: String,
    /// the kind word its output yields (`scene`, `still`, `video`)
    pub makes: Option<String>,
    /// the kind of slot that starts with it in its bundle
    pub starts: Option<String>,
    /// how many slots of the open chapter use it
    pub uses: usize,
}

/// One bundle on the shelf.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Group {
    pub id: String,
    pub name: String,
    pub factory: bool,
    pub masters: Vec<Row>,
    /// the toons that use it, the universe's uses inherited
    pub used_by: Vec<String>,
    /// the open level (the chapter, else the toon) uses it
    pub here: bool,
    /// the universe uses it
    pub universe: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Shelf {
    pub groups: Vec<Group>,
    /// masters no bundle holds
    pub loose: Vec<Row>,
}

/// What the Library knows of a master: its address, its name, the kind its output yields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Known {
    pub address: String,
    pub name: String,
    pub makes: Option<String>,
}

/// How many slots of the chapter use each canvas, by its address.
pub fn uses_in(doc: &Value) -> BTreeMap<String, usize> {
    let mut count = BTreeMap::new();
    for (scene, representation) in slots(doc) {
        if let Some(address) = canvas(doc, &scene, &representation) {
            *count.entry(address.to_string()).or_insert(0) += 1;
        }
    }
    count
}

/// The shelf: `bundles` in their order, `masters` the Library's, `uses` per address (`uses_in`), `universe` and `toons`
/// the levels' uses (a toon by its id), `open` the levels down to the one the Library is opened on (universe first).
pub fn shelf(bundles: &[Bundle], masters: &[Known], uses: &BTreeMap<String, usize>, universe: &Uses, toons: &[(String, Uses)], open: &[&Uses]) -> Shelf {
    let row = |address: &str, starts: Option<String>| {
        let known = masters.iter().find(|m| m.address == address);
        Row {
            address: address.into(),
            name: known.map_or_else(|| masters::master_id(address).unwrap_or(address).to_string(), |m| m.name.clone()),
            makes: known.and_then(|m| m.makes.clone()),
            starts,
            uses: uses.get(address).copied().unwrap_or(0),
        }
    };
    let here = masters::used(open);
    let groups = bundles
        .iter()
        .map(|bundle| Group {
            id: bundle.id.clone(),
            name: bundle.name.clone(),
            factory: bundle.factory,
            masters: bundle
                .masters
                .iter()
                .map(|address| row(address, bundle.starts.iter().find(|(_, m)| *m == address).map(|(kind, _)| kind.clone())))
                .collect(),
            used_by: toons.iter().filter(|(_, toon)| masters::used(&[universe, toon]).contains(&bundle.id)).map(|(id, _)| id.clone()).collect(),
            here: here.contains(&bundle.id),
            universe: masters::used(&[universe]).contains(&bundle.id),
        })
        .collect();
    let loose = masters.iter().filter(|m| !bundles.iter().any(|b| b.masters.contains(&m.address))).map(|m| row(&m.address, None)).collect();
    Shelf { groups, loose }
}

/// The master `master` set as where new slots of its kind start in its bundle (`on`), or no longer: the kind is what
/// its output yields. `true` = the bundle changed.
pub fn start_here(bundle: &mut Bundle, master: &Known, on: bool) -> Result<bool, String> {
    let kind = master.makes.as_deref().ok_or_else(|| format!("{} has no output: no slot starts with it.", master.name))?;
    if !on && bundle.starts.get(kind) != Some(&master.address) {
        return Ok(false);
    }
    bundle.set_start(kind, on.then_some(master.address.as_str()))
}
