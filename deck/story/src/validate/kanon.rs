//! The Kanon subject segment (`kanon:<subject>[:<locale>]`, @scutoons/content kanon.ts `KANON_SUBJECT` /
//! `parseKanonSubject`) – what a Kanon text is about; entities.rs' `parse_entity_key` reads it. The entity check
//! (`checkKanon`, validate.ts) composes the leaves below.

use super::entities::parse_entity_key;
use super::Problem;
use crate::json::Json;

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

/// the rules a text follows (kanon.ts KanonRole) – a character's subject is a character, a persona or a look
pub type KanonRole = &'static str;

/// `kanonRole` (kanon.ts): which rules a subject's text follows
pub fn kanon_role(s: &KanonSubject) -> KanonRole {
    match s {
        KanonSubject::Toon { .. } => "toon",
        KanonSubject::Place { .. } => "place",
        KanonSubject::Character { persona, look, .. } => {
            if look.is_some() {
                "look"
            } else if persona.is_some() {
                "persona"
            } else {
                "character"
            }
        }
    }
}

/// one section of a role: its id and its heading per language (kanon.ts KanonSectionDef)
pub struct KanonSectionDef {
    pub id: &'static str,
    pub en: &'static str,
    pub de: &'static str,
}

const fn section(id: &'static str, en: &'static str, de: &'static str) -> KanonSectionDef {
    KanonSectionDef { id, en, de }
}
const BACKSTORY: KanonSectionDef = section("backstory", "Backstory", "Vorgeschichte");
const LOOK: KanonSectionDef = section("look", "Look", "Aussehen");
const RULES: KanonSectionDef = section("rules", "Rules", "Regeln");

/// the sections of each role, in their order (kanon.ts KANON_SECTIONS, KANON.md §4)
pub fn kanon_sections(role: &str) -> &'static [KanonSectionDef] {
    const TOON: &[KanonSectionDef] = &[section("premise", "Premise", "Prämisse"), section("tone", "Tone", "Ton"), section("world", "World rules", "Weltregeln")];
    const CHARACTER: &[KanonSectionDef] = &[BACKSTORY, section("who", "Who", "Wer"), LOOK, RULES];
    const PERSONA: &[KanonSectionDef] = &[section("what", "What", "Was"), section("why", "Why different", "Warum anders"), LOOK, RULES];
    const LOOK_S: &[KanonSectionDef] = &[LOOK, section("when", "When", "Wann")];
    const PLACE: &[KanonSectionDef] = &[BACKSTORY, section("scenery", "Scenery", "Szenerie"), RULES];
    match role {
        "toon" => TOON,
        "persona" => PERSONA,
        "look" => LOOK_S,
        "place" => PLACE,
        // divergence (accepted): TS `KANON_SECTIONS[role]` is undefined for an unknown role and crashes on `.map`;
        // the port falls back to the character sections instead of reproducing the crash
        _ => CHARACTER,
    }
}

/// a `## ` heading in a text (kanon.ts KanonHeading)
#[derive(Clone, Debug, PartialEq)]
pub struct KanonHeading {
    /// 1-based line
    pub line: usize,
    /// the heading as written
    pub heading: String,
    /// the section it opens (None: not one of the role's)
    pub id: Option<&'static str>,
}

fn norm(s: &str) -> String {
    s.trim().to_lowercase()
}

/// `kanonSectionId` (kanon.ts): the section id of a heading in any language, None when the role has no such section
pub fn kanon_section_id(role: &str, heading: &str) -> Option<&'static str> {
    let h = norm(heading);
    kanon_sections(role).iter().find(|s| norm(s.en) == h || norm(s.de) == h).map(|s| s.id)
}

/// the heading of a `## ` line (HEADING `/^## +(.+?)\s*$/`): `## ` + at least one more character of content
fn heading_of(line: &str) -> Option<String> {
    let rest = line.strip_prefix("##")?;
    if !rest.starts_with(' ') {
        return None;
    }
    let content = rest.trim_start_matches(' ');
    if content.is_empty() {
        // "##  " (spaces only): the regex backtracks so `.+?` takes one space
        return (rest.len() >= 2).then(|| " ".to_string());
    }
    Some(content.trim_end().to_string())
}

/// `kanonHeadings` (kanon.ts): every `## ` heading of a text, in order (the editor's outline)
pub fn kanon_headings(text: &str, role: &str) -> Vec<KanonHeading> {
    let mut out = Vec::new();
    for (i, line) in text.split('\n').enumerate() {
        if let Some(heading) = heading_of(line) {
            out.push(KanonHeading { line: i + 1, id: kanon_section_id(role, &heading), heading });
        }
    }
    out
}

/// `kanonProblems` (kanon.ts): warnings of a text against its role's rules – unknown headings, a section twice,
/// sections out of order; `(line, message)` rows, the messages verbatim
pub fn kanon_problems(text: &str, role: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let sections = kanon_sections(role);
    let order: Vec<&str> = sections.iter().map(|s| s.id).collect();
    let names = sections.iter().map(|s| s.en).collect::<Vec<_>>().join(" · ");
    let mut seen: Vec<&str> = Vec::new();
    let mut last: i64 = -1;
    for h in kanon_headings(text, role) {
        let Some(id) = h.id else {
            out.push((h.line, format!("\"## {}\" is not a {} section ({})", h.heading, role, names)));
            continue;
        };
        if seen.contains(&id) {
            out.push((h.line, format!("\"## {}\" comes twice", h.heading)));
        }
        let i = order.iter().position(|o| *o == id).unwrap() as i64;
        if i < last {
            out.push((h.line, format!("\"## {}\" is out of order ({})", h.heading, names)));
        }
        last = last.max(i);
        seen.push(id);
    }
    out
}

/// `checkKanon` (validate.ts): a Kanon text entity (`KanonText`, `{ text }`) – the text a string, its headings by the
/// rules of the role the entity key's subject segment picks (`file` is the entity key, e.g. `kanon:toon.catpope:de`)
pub fn check_kanon(k: &Json, file: &str) -> Vec<Problem> {
    let mut out = Vec::new();
    if !k.is_object() {
        out.push(Problem::new("error", vec![], "a Kanon text must be { text }".to_string()));
        return out;
    }
    let Some(text) = k.get("text").and_then(Json::as_str) else {
        out.push(Problem::new("error", vec!["text".into()], "text must be a string (the whole Kanon text)".to_string()));
        return out;
    };
    let subject = parse_entity_key(file)
        .filter(|r| r.kind == "kanon")
        .and_then(|r| r.id)
        .and_then(|id| parse_kanon_subject(&id));
    let Some(subject) = subject else { return out };
    for (line, message) in kanon_problems(text, kanon_role(&subject)) {
        out.push(Problem::new("warning", vec!["text".into()], format!("line {line}: {message}")));
    }
    out
}
