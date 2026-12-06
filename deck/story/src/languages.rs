// GENERATED from server/schema/tables/languages.json by server/schema/generate.ts – edit the source, run `npm run generate`.
//! Content languages (a toon's `languages`); ISO 639-1. Korean is `ko` (2026-10-02, was the unused country code `kr`).

/// every content language's ISO 639-1 code, in the enum's order
pub const LANGUAGES: [&str; 5] = ["de", "en", "jp", "ko", "es"];

/// the source language an entry without any language fields falls back to
pub const DEFAULT_SOURCE_LANGUAGE: &str = "de";

/// whether `code` is a content language (one of LANGUAGES; any other locale – a region like `en-US`, an unknown
/// code – stays a stored locale, not a toon's language)
pub fn is_language(code: &str) -> bool {
    LANGUAGES.contains(&code)
}

#[cfg(test)]
mod tests {
    /// the cases every language runs (server/schema/tables/languages.vectors.json)
    #[test]
    fn the_shared_cases() {
        let file: serde_json::Value = serde_json::from_str(include_str!("../../../server/schema/tables/languages.vectors.json")).unwrap();
        assert_eq!(Vec::from(super::LANGUAGES), file["languages"].as_array().unwrap().iter().map(|l| l.as_str().unwrap()).collect::<Vec<_>>(),
            "LANGUAGES drifts from languages.json's list");
        assert_eq!(super::DEFAULT_SOURCE_LANGUAGE, file["default"].as_str().unwrap());
        for case in file["isLanguage"].as_array().unwrap() {
            assert_eq!(super::is_language(case["code"].as_str().unwrap()), case["expect"].as_bool().unwrap(), "{case}");
        }
    }
}
