//! Clearance (#1247): the editor asks the server's one check (`GET /api/me/clearances`) for the member signed in and
//! hands the answer to the core (`deck_spores::clearance::hold`), which refuses a paid spore's run without it. Asked at
//! the start and every minute, so a rule an admin switches off stops the next run within a minute. No answer (signed
//! out, offline, a server before the migration) holds nothing: a paid spore does not run and says why.
use crate::sign_in::Auth;
use std::time::Duration;

const EVERY: Duration = Duration::from_secs(60);

/// the clearances in the server's answer; `None` = no answer to go by
fn ask(api: &str, auth: &Auth) -> Option<deck_spores::menu::Access> {
    let token = auth.token()?;
    let url = format!("{}/me/clearances", api.trim_end_matches('/'));
    let answer: serde_json::Value = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(4))
        .build()
        .get(&url)
        .set("Authorization", &format!("Bearer {token}"))
        .call()
        .ok()?
        .into_json()
        .ok()?;
    Some(deck_spores::menu::Access {
        cleared: answer["clearances"].as_array()?.iter().filter_map(|c| c.as_str().map(str::to_string)).collect(),
        toon_scope: serde_json::from_value(answer["toon_scope"].clone()).unwrap_or_default(),
        ..Default::default()
    })
}

/// Ask now and every minute on a thread, for as long as the editor runs.
pub fn watch(api: &str, auth: Auth) {
    let api = api.to_string();
    let _ = std::thread::Builder::new().name("clearance".into()).spawn(move || loop {
        deck_spores::clearance::hold_access(ask(&api, &auth).unwrap_or_default());
        std::thread::sleep(EVERY);
    });
}
