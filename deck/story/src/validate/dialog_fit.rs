//! How a text box is sized (@scutoons/content dialog-fit.ts, owner 2026-10-17, Figma's three modes): `width` = auto
//! width (hugs the text, `rect.width` a max), `height` = auto height, `fixed` = fixed size. No `fit` = what boxes
//! always did: a `rect.height` = fixed size, none = auto height (no migration).

use crate::json::Json;

/// the three sizing modes (dialog-fit.ts DIALOG_FITS)
pub const DIALOG_FITS: [&str; 3] = ["width", "height", "fixed"];

/// `isDialogFit` (dialog-fit.ts)
pub fn is_dialog_fit(value: &Json) -> bool {
    value.as_str().is_some_and(|s| DIALOG_FITS.contains(&s))
}

/// `dialogFit` (dialog-fit.ts): the mode a text box is in – its `fit`, else today's rule (a height = fixed size,
/// none = auto height)
pub fn dialog_fit(d: &Json) -> &'static str {
    if let Some(fit) = d.get("fit").and_then(Json::as_str).filter(|s| DIALOG_FITS.contains(s)) {
        return match fit {
            "width" => "width",
            "fixed" => "fixed",
            _ => "height",
        };
    }
    if d.get("rect").and_then(|r| r.get("height")).is_some_and(|h| matches!(h, Json::Number(_))) {
        "fixed"
    } else {
        "height"
    }
}
