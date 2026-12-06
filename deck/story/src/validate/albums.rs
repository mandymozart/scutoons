//! A season's `related_items` check (@scutoons/content albums.ts `checkRelatedItems`): catalog item ids, ordered,
//! language-neutral (the same list in every locale). The rest of albums.ts is reader logic, not the validator's.

use crate::json::{Json, Seg};
use super::Problem;

/**
 * `checkRelatedItems` (albums.ts): the problems of a season's `related_items` – not a list of ids is an error, a
 * duplicate or an unknown catalog id a warning. `known` = the catalog's item ids (`None` = no check).
 */
pub fn check_related_items(value: Option<&Json>, known: Option<&[String]>) -> Vec<Problem> {
    let mut out = Vec::new();
    let Some(value) = value else { return out };
    let Some(list) = value.as_array() else {
        out.push(Problem::new("error", vec!["related_items".into()], "related_items must be a list of item ids".to_string()));
        return out;
    };
    if list.iter().any(|id| id.as_str().is_none_or(|s| s.is_empty())) {
        out.push(Problem::new("error", vec!["related_items".into()], "related_items must be a list of item ids".to_string()));
        return out;
    }
    for (i, id) in list.iter().enumerate() {
        let id = id.as_str().unwrap();
        let path: Vec<Seg> = vec!["related_items".into(), i.into()];
        if list[..i].iter().any(|v| v.as_str() == Some(id)) {
            out.push(Problem::new("warning", path, format!("\"{id}\" is listed twice")));
        } else if known.is_some_and(|ids| !ids.iter().any(|k| k == id)) {
            out.push(Problem::new("warning", path, format!("\"{id}\" is not in the item catalog")));
        }
    }
    out
}
