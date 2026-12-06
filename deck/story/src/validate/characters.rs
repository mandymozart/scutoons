//! Generated-shape table from server/schema/tables/legacy-character-ids.json – kept in step by the drift test below
//! (the same relation languages.rs has to languages.json, kept by its vectors test).
//! Former characters that are personas now (owner 2026-09-30): an old VN / deck character id resolves to the registry
//! character and the persona its art went to (@scutoons/content characters.ts `LEGACY_CHARACTER_IDS`, #477).

/// the id of a character's base persona (characters.ts REGULAR_PERSONA)
pub const REGULAR_PERSONA: &str = "regular";

/// `LEGACY_CHARACTER_IDS[id]` (characters.ts): the registry character + persona a legacy id became, if any
pub fn legacy_character_id(id: &str) -> Option<(&'static str, &'static str)> {
    match id {
        "plf" => Some(("catpope", "human")),
        "cat" => Some(("catpope", "cat")),
        "mountain-tiger" => Some(("catpope", "mountaintiger")),
        _ => None,
    }
}

/// the `resolveCharacterId` answer (characters.ts): the current character + persona
#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedCharacter {
    pub character: String,
    pub persona: String,
}

/// `resolveCharacterId` (characters.ts): a character id (maybe a legacy one) + persona → the current character +
/// persona
pub fn resolve_character_id(id: &str, persona: Option<&str>) -> ResolvedCharacter {
    if let Some((character, legacy_persona)) = legacy_character_id(id) {
        return ResolvedCharacter {
            character: character.to_string(),
            persona: match persona {
                Some(p) if !p.is_empty() && p != REGULAR_PERSONA => p.to_string(),
                _ => legacy_persona.to_string(),
            },
        };
    }
    ResolvedCharacter {
        character: id.to_string(),
        persona: persona.filter(|p| !p.is_empty()).unwrap_or(REGULAR_PERSONA).to_string(),
    }
}

#[cfg(test)]
mod tests {
    use crate::json::Json;

    /// the table is server/schema/tables/legacy-character-ids.json's (the TS and PHP generators' source)
    #[test]
    fn the_table_is_the_source_json() {
        let file = Json::parse(include_str!("../../../../server/schema/tables/legacy-character-ids.json")).unwrap();
        let ids = file.get("ids").unwrap().entries().unwrap();
        assert_eq!(ids.len(), 3, "new legacy ids: extend legacy_character_id");
        for (id, target) in ids {
            let want = (target.get("character").unwrap().as_str().unwrap(), target.get("persona").unwrap().as_str().unwrap());
            assert_eq!(super::legacy_character_id(id), Some(want), "{id}");
        }
    }
}
