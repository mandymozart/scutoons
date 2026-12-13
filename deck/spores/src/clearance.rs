//! Clearance (#1247, epic #1147): the rules an admin sets on the account (`GET /api/me/clearances`) that let a paid
//! spore run – a service registered through a driver (a gen-AI service, a rented GPU) carries `clearance: "paid"`. The
//! host holds what the server answered for the member signed in; a run (`results::story`'s `run_once`) and the add
//! menu read it here. It starts empty and the host empties it when the answer says so or cannot be had: without the rule
//! a paid spore does not run and says why. Free and local spores (the built-in Render, the Frame) carry none and need
//! none. Process-wide: one editor or deck runs for the one member signed in.
use protocol::spore_network as sp;
use std::sync::RwLock;

/// The clearance a paid spore carries: may run paid driver services (`user_clearances.clearance = 'paid'`).
pub const PAID: &str = "paid";

static HELD: RwLock<Option<crate::menu::Access>> = RwLock::new(None);

pub fn access() -> crate::menu::Access {
    HELD.read().unwrap_or_else(|poisoned| poisoned.into_inner()).clone().unwrap_or_default()
}

pub fn hold_access(access: crate::menu::Access) {
    *HELD.write().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(access);
}

/// What the server answered for the member running here (replaces what was held; empty = none, also signed out).
pub fn hold(cleared: Vec<String>) {
    hold_access(crate::menu::Access { cleared, ..Default::default() });
}

/// The clearances held now.
pub fn held() -> Vec<String> {
    access().cleared
}

/// Why `spore` may not run for the member now, as the one line its card shows; `None` = it needs no clearance or the
/// member holds it.
pub fn refusal(spore: &sp::Spore) -> Option<String> {
    let needed = spore.clearance.as_deref()?;
    if held().iter().any(|have| have == needed) {
        return None;
    }
    let label = if spore.label.trim().is_empty() { spore.id.as_str() } else { spore.label.as_str() };
    Some(if needed == PAID {
        format!("{label} is a paid service: it runs only for an account an admin cleared for paid services.")
    } else {
        format!("{label} needs the clearance {needed} to run.")
    })
}

#[cfg(test)]
pub(crate) static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
