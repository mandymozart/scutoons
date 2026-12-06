//! When a picked-up item is back on its slice (@scutoons/content respawn.ts, agents/ITEMS.md "Placed items" →
//! "Respawn"): the ITEM (catalog) says whether it can reappear at all and the range a placement may choose; the
//! placed item (`SliceItem.respawn`) may override within it. Here the placement's check against the item's rule.

use super::recurrence::{interval_minutes, RECURRENCE_MAX_MINUTES};
use crate::json::Json;

/// the item's respawn rule the way `placementRespawnProblem` sees it (respawn.ts: `rule` undefined = the catalog is
/// not known, `null` = it never reappears)
pub enum CatalogRule<'a> {
    /// catalog not known: only the shape is checked
    Unknown,
    /// the item never reappears (no rule / `respawn: null`)
    Never,
    /// the item's rule (`ItemRespawn`)
    Rule(&'a Json),
}

/// `respawnRange` (respawn.ts): the range (minutes) a placement may choose from an item rule
pub fn respawn_range(rule: &Json) -> (i64, i64) {
    let d = rule.get("default").and_then(interval_minutes).unwrap_or(0);
    let min = match rule.get("min") {
        None => d,
        Some(v) => interval_minutes(v).unwrap_or(d),
    };
    let max = match rule.get("max") {
        None => RECURRENCE_MAX_MINUTES,
        Some(v) => interval_minutes(v).unwrap_or(RECURRENCE_MAX_MINUTES),
    };
    (min, max)
}

/// `placementRespawnProblem` (respawn.ts): problems of a placement's choice against the item's rule
/// (`choice` `None` = none = the item's default). The messages are the validator's contract, verbatim.
pub fn placement_respawn_problem(choice: Option<&Json>, rule: CatalogRule) -> Option<String> {
    let choice = choice?;
    if choice.as_str() == Some("never") {
        return None;
    }
    let Some(minutes) = interval_minutes(choice) else {
        return Some("respawn must be \"never\", \"visit\" or { minutes | hours | days: n }".to_string());
    };
    let rule = match rule {
        CatalogRule::Unknown => return None,
        CatalogRule::Never => return Some("this item never reappears (catalog) – use \"never\" or remove respawn".to_string()),
        CatalogRule::Rule(rule) => rule,
    };
    let (min, max) = respawn_range(rule);
    if minutes < min {
        return Some("shorter than the item allows (catalog respawn.min)".to_string());
    }
    if minutes > max {
        return Some("longer than the item allows (catalog respawn.max)".to_string());
    }
    None
}
