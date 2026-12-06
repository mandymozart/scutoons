//! The shared recurrence model (@scutoons/content recurrence.ts): the intervals (every page view, every n minutes /
//! hours / days) and the repeat rule of an event (`repeat`: every time, once per page view, once for good, every n …).
//! Only the checks the validator reads; the history / page-view decision (`isDue`) is a reader matter, not ported.

use crate::json::Json;

/// the units of a timed interval (recurrence.ts RECURRENCE_UNITS)
pub const RECURRENCE_UNITS: [&str; 3] = ["minutes", "hours", "days"];

/// the longest interval: a year, in minutes (recurrence.ts RECURRENCE_MAX_MINUTES)
pub const RECURRENCE_MAX_MINUTES: i64 = 365 * 1440;

/// `intervalMinutes` (recurrence.ts): an interval's length in minutes (`visit` = 0), `None` when it isn't one
pub fn interval_minutes(value: &Json) -> Option<i64> {
    if value.as_str() == Some("visit") {
        return Some(0);
    }
    let entries = value.entries()?;
    if entries.len() != 1 {
        return None;
    }
    let (unit, n) = &entries[0];
    let factor: i64 = match unit.as_str() {
        "minutes" => 1,
        "hours" => 60,
        "days" => 1440,
        _ => return None,
    };
    let n = n.as_f64()?;
    // Number.isInteger(n) && n >= 1
    if n.fract() != 0.0 || !n.is_finite() || n < 1.0 {
        return None;
    }
    // n > the cap fails whatever the unit (factor >= 1) – checked before the i64 cast so a huge crafted value
    // ({ hours: 1e18 }) can't overflow the multiply below; TS just fails the `minutes <= MAX` test → null
    if n > RECURRENCE_MAX_MINUTES as f64 {
        return None;
    }
    let minutes = n as i64 * factor;
    (minutes <= RECURRENCE_MAX_MINUTES).then_some(minutes)
}

/// `isRecurrenceInterval` (recurrence.ts)
pub fn is_recurrence_interval(value: &Json) -> bool {
    interval_minutes(value).is_some()
}

/// `isTimedInterval` (recurrence.ts): a timed interval, not `visit`
pub fn is_timed_interval(value: &Json) -> bool {
    interval_minutes(value).is_some_and(|m| m > 0)
}

/// how often an event runs (recurrence.ts RepeatMode / REPEAT_MODES)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RepeatMode {
    Every,
    View,
    Once,
    Interval,
}

impl RepeatMode {
    pub fn as_str(self) -> &'static str {
        match self {
            RepeatMode::Every => "every",
            RepeatMode::View => "view",
            RepeatMode::Once => "once",
            RepeatMode::Interval => "interval",
        }
    }
}

/// the rule a stored `repeat` stands for (recurrence.ts Repeat); `every` = the interval object of mode `interval`
#[derive(Clone, Debug, PartialEq)]
pub struct Repeat {
    pub mode: RepeatMode,
    pub every: Option<Json>,
}

/// `repeatProblem` (recurrence.ts): what is wrong with a stored `repeat` (`None` = fine; `None` input = absent =
/// every time). The messages are the validator's contract, verbatim.
pub fn repeat_problem(value: Option<&Json>) -> Option<String> {
    let value = value?;
    let entries = match value {
        Json::Object(entries) => entries,
        _ => return Some("repeat must be { mode: every | view | once | interval, every? }".to_string()),
    };
    let get = |key: &str| value.get(key);
    let mode = match get("mode").and_then(Json::as_str).and_then(|m| ["every", "view", "once", "interval"].into_iter().find(|k| *k == m)) {
        Some(m) => m,
        None => return Some("repeat.mode must be one of every, view, once, interval".to_string()),
    };
    for (key, _) in entries {
        if key != "mode" && key != "every" {
            return Some(format!("repeat.{key} is unknown"));
        }
    }
    if mode == "interval" {
        if !get("every").is_some_and(is_timed_interval) {
            return Some("repeat every … needs every: { minutes | hours | days: n } (n ≥ 1, at most a year)".to_string());
        }
    } else if get("every").is_some() {
        return Some("repeat.every belongs to mode interval".to_string());
    }
    None
}

/// `repeatOf` (recurrence.ts): the rule a stored `repeat` stands for – none (or one that isn't a rule) = every time
pub fn repeat_of(value: Option<&Json>) -> Repeat {
    if let Some(v) = value {
        if repeat_problem(value).is_none() {
            let mode = match v.get("mode").unwrap().as_str().unwrap() {
                "view" => RepeatMode::View,
                "once" => RepeatMode::Once,
                "interval" => RepeatMode::Interval,
                _ => RepeatMode::Every,
            };
            return Repeat { mode, every: v.get("every").cloned() };
        }
    }
    Repeat { mode: RepeatMode::Every, every: None }
}
