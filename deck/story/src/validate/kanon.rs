//! The Kanon subject segment (`kanon:<subject>[:<locale>]`, @scutoons/content kanon.ts `KANON_SUBJECT` /
//! `parseKanonSubject`) – what a Kanon text is about; entities.rs' `parse_entity_key` reads it.

/// the subject of a subject segment (`character.catpope.human` → character + persona), `None` when it is none
#[derive(Clone, Debug, PartialEq)]
pub enum KanonSubject {
    Toon { toon: String },
    Character { character: String, persona: Option<String>, look: Option<String> },
    Place { place: String },
}

/// `[a-z0-9][a-z0-9_-]{0,63}` (a slug: ids are stable forever once published)
fn is_slug(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && (s.as_bytes()[0].is_ascii_lowercase() || s.as_bytes()[0].is_ascii_digit())
        && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

/// `[a-z0-9][a-z0-9-]{0,63}` (a persona / look part: no underscore)
fn is_part(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && (s.as_bytes()[0].is_ascii_lowercase() || s.as_bytes()[0].is_ascii_digit())
        && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// `[a-z0-9_-]{1,64}` (the toon subject's whole segment)
fn is_toon_segment(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

/// `parseKanonSubject` (kanon.ts): `toon.<x>` / `place.<slug>` / `character.<slug>[.<part>[.<part>]]`
pub fn parse_kanon_subject(segment: &str) -> Option<KanonSubject> {
    let parts: Vec<&str> = segment.split('.').collect();
    match parts[0] {
        "toon" if parts.len() == 2 && is_toon_segment(parts[1]) => {
            if parts[1] == "scutoons" {
                None
            } else {
                Some(KanonSubject::Toon { toon: parts[1].to_string() })
            }
        }
        "place" if parts.len() == 2 && is_slug(parts[1]) => Some(KanonSubject::Place { place: parts[1].to_string() }),
        "character" if parts.len() >= 2 && parts.len() <= 4 && is_slug(parts[1]) && parts[2..].iter().all(|p| is_part(p)) => Some(KanonSubject::Character {
            character: parts[1].to_string(),
            persona: parts.get(2).map(|s| s.to_string()),
            look: parts.get(3).map(|s| s.to_string()),
        }),
        _ => None,
    }
}
