//! Media quality levels (@scutoons/content media-quality.ts, owner 2026-10-01): a reader setting, three levels +
//! `auto`. Only the level check is a validator leaf.

use crate::json::Json;

/// the quality levels, lowest first (media-quality.ts MEDIA_QUALITIES)
pub const MEDIA_QUALITIES: [&str; 3] = ["low", "medium", "high"];

/// `isMediaQuality` (media-quality.ts)
pub fn is_media_quality(value: &Json) -> bool {
    value.as_str().is_some_and(|s| MEDIA_QUALITIES.contains(&s))
}
