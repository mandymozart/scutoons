//! Motion input event vocabulary (`#1214` U6). The motion adapter that emits these events is the later half;
//! the one name is fixed here so a world node and the adapter cannot drift apart.

/// a shake of the device, rate-capped by deck-core's sensor rules
pub const SHAKE: &str = "motion.shake";
