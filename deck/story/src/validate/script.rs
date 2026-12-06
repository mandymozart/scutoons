//! `checkScript` (validate.ts): a screenplay entity (`ToonScript`, `season-script:` / `chapter-script:<toon>:<n>:<l>`)
//! – `{ text, meta? }`, the text kept exactly as typed, `meta` only the script fields of crate::script's
//! SCRIPT_META_FIELDS. Which kinds dispatch here is crate::script::is_script_kind (the caller's check, like TS).

use super::Problem;
use crate::json::{Json, Seg};
use crate::script::SCRIPT_META_FIELDS;

/// `checkScript` (validate.ts): the document of a script kind
pub fn check_script(s: &Json) -> Vec<Problem> {
    let mut out = Vec::new();
    if !s.is_object() {
        out.push(Problem::new("error", vec![], "script must be { text, meta? }".to_string()));
        return out;
    }
    if s.get("text").and_then(Json::as_str).is_none() {
        out.push(Problem::new("error", vec!["text".into()], "text must be a string (the whole screenplay)".to_string()));
    }
    // `s.meta === undefined` returns: an absent meta ends here – a present null is a value and fails isObj
    let Some(meta) = s.get("meta") else { return out };
    let Some(entries) = meta.entries() else {
        out.push(Problem::new(
            "error",
            vec!["meta".into()],
            format!("meta must be {{ {} }}", SCRIPT_META_FIELDS.map(|f| format!("{f}?")).join(", ")),
        ));
        return out;
    };
    for (key, value) in entries {
        if !SCRIPT_META_FIELDS.contains(&key.as_str()) {
            out.push(Problem::new(
                "warning",
                vec!["meta".into(), Seg::Key(key.clone())],
                format!("meta.{key} is not a script field ({})", SCRIPT_META_FIELDS.join(", ")),
            ));
        // `value !== undefined && !isStr(value)`: a stored JSON value is never undefined
        } else if value.as_str().is_none() {
            out.push(Problem::new("error", vec!["meta".into(), Seg::Key(key.clone())], format!("meta.{key} must be text")));
        }
    }
    out
}
