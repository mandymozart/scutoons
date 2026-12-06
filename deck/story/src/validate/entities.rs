//! Entity keys (@scutoons/content entities.ts): how every toon-related document is addressed in the database and the
//! API – `toon:<toon>`, `chapter:<toon>:<n>[:<locale>]`, `kanon:<subject>[:<locale>]`, `<catalog-kind>:<id>` … Here only
//! the parse (`parseEntityKey`), the leaf of the validator's entity checks.

use super::kanon::{parse_kanon_subject, KanonSubject};

/// the catalog entries as versioned documents, `<kind>:<id>` (server CatalogDocs, entities.ts CATALOG_ENTITY_KINDS)
pub const CATALOG_ENTITY_KINDS: [&str; 12] =
    ["item", "recipe", "album", "product", "edition", "home-scene", "airlift-carrier", "instrument", "preset", "rig", "module", "experience"];

/// kinds addressed by an id of their own (`place:<id>`, `route:<id>` … – entities.ts ID_KINDS)
pub const ID_KINDS: [&str; 5] = ["place", "route", "region", "character", "scene"];

/// kind → (has toon, has number, localized); the catalog kinds have an id instead (entities.ts SHAPES)
const SHAPES: [(&str, bool, bool, bool); 23] = [
    ("toon", true, false, false),
    ("toon-settings", true, false, true),
    ("season", true, true, true),
    ("chapter", true, true, true),
    ("cast", true, false, false),
    ("credits", true, false, false),
    ("season-script", true, true, true),
    ("chapter-script", true, true, true),
    ("kanon", false, false, true),
    ("storyboard", true, true, false),
    ("characters", false, false, false),
    ("moods", false, false, false),
    ("asset-requests", false, false, false),
    ("people", false, false, false),
    ("roles", false, false, false),
    ("events", false, false, false),
    ("map", false, false, false),
    ("colorations", false, false, false),
    ("place", false, false, false),
    ("region", false, false, false),
    ("route", false, false, false),
    ("character", false, false, false),
    ("scene", false, false, false),
];

/// an id segment: a slug (entities.ts ENTITY_ID)
fn is_entity_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && (s.as_bytes()[0].is_ascii_lowercase() || s.as_bytes()[0].is_ascii_digit())
        && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

/// a catalog document's id (entities.ts CATALOG_ID; may hold upper case, dots for presets and rigs)
fn is_catalog_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 100
        && s.as_bytes()[0].is_ascii_alphanumeric()
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'.' || b == b'-')
}

/// the number of a season / chapter key: seasons start at 1, chapters at 0; digits only, no leading zeros
fn is_number_segment(kind: &str, raw: &str) -> bool {
    if raw.is_empty() || raw.len() > 6 {
        return false;
    }
    if !raw.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    if kind == "season" || kind == "season-script" {
        raw.as_bytes()[0] != b'0'
    } else {
        raw.len() == 1 || raw.as_bytes()[0] != b'0'
    }
}

/// a stored key split into its parts (entities.ts EntityRef)
#[derive(Clone, Debug, PartialEq)]
pub struct EntityRef {
    pub kind: String,
    pub toon: Option<String>,
    /// the season / chapter number
    pub number: Option<u64>,
    /// only on stored keys of localized kinds
    pub locale: Option<String>,
    /// the id of an ID_KINDS / catalog key or a Kanon text's subject segment
    pub id: Option<String>,
}

/// `parseEntityKey` (entities.ts): a key or entity split into its parts, `None` when it is none
/// (`chapter:catpope:2` and `chapter:catpope:2:de` both parse)
pub fn parse_entity_key(key: &str) -> Option<EntityRef> {
    let mut parts: Vec<&str> = key.split(':').collect();
    let first = parts.remove(0);
    if CATALOG_ENTITY_KINDS.contains(&first) {
        return if parts.len() == 1 && is_catalog_id(parts[0]) {
            Some(EntityRef { kind: first.to_string(), toon: None, number: None, locale: None, id: Some(parts[0].to_string()) })
        } else {
            None
        };
    }
    let (_, has_toon, has_number, localized) = SHAPES.iter().find(|(kind, ..)| *kind == first).copied()?;
    if ID_KINDS.contains(&first) {
        return if parts.len() == 1 && is_entity_id(parts[0]) {
            Some(EntityRef { kind: first.to_string(), toon: None, number: None, locale: None, id: Some(parts[0].to_string()) })
        } else {
            None
        };
    }
    if first == "kanon" {
        let subject = parse_kanon_subject(parts.first().copied().unwrap_or(""))?;
        if parts.len() > 2 || (parts.len() == 2 && !(parts[1].len() == 2 && parts[1].bytes().all(|b| b.is_ascii_lowercase()))) {
            return None;
        }
        return Some(EntityRef {
            kind: first.to_string(),
            toon: match subject {
                KanonSubject::Toon { toon } => Some(toon),
                _ => None,
            },
            number: None,
            locale: parts.get(1).map(|s| s.to_string()),
            id: Some(parts[0].to_string()),
        });
    }
    let base = usize::from(has_toon) + usize::from(has_number);
    if parts.len() != base && !(localized && parts.len() == base + 1) {
        return None;
    }
    let mut it = parts.into_iter();
    let toon = if has_toon { Some(it.next().unwrap().to_string()) } else { None };
    let number = if has_number {
        let raw = it.next().unwrap();
        if !is_number_segment(first, raw) {
            return None;
        }
        Some(raw.parse().unwrap())
    } else {
        None
    };
    let locale = if localized { it.next().map(|s| s.to_string()) } else { None };
    Some(EntityRef { kind: first.to_string(), toon, number, locale, id: None })
}
