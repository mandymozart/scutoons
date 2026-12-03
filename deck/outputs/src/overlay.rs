use crate::config::{parse_layer, DmxByte, Fixtures, Loader, Plan, Wire};

/// Parse the two namespaces separately so a venue fixture can have the same
/// name as a scene fixture. Overlay their resolved physical DMX channels.
pub fn scene_plan(
    scene: Option<(&toml::Table, Loader<'_>)>,
    venue: Option<(&toml::Table, Loader<'_>)>,
    known: &[String],
) -> Result<(Plan, Option<String>), String> {
    let venue_dmx = venue.and_then(|(table, _)| table.get("dmx")?.as_str());
    let (mut plan, fixtures) = match scene {
        Some((table, load)) => parse_layer(table, Some(known), load, venue_dmx, Fixtures::new())
            .map_err(|errs| format!("the scene's [outputs]:\n  {}", errs.join("\n  ")))?,
        None => (Plan::default(), Fixtures::new()),
    };
    let Some((table, load)) = venue else {
        return Ok((plan, None));
    };
    let mut table = table.clone();
    if let Some(dmx) = &plan.dmx {
        table.entry("dmx").or_insert_with(|| {
            if dmx.is_empty() {
                "auto".into()
            } else {
                dmx.clone().into()
            }
        });
    }
    if let Some(midi) = &plan.midi {
        table.entry("midi").or_insert_with(|| midi.clone().into());
    }
    let mut missing = Vec::new();
    if let Some(rows) = table.get_mut("map").and_then(toml::Value::as_array_mut) {
        rows.retain(|row| {
            let Some(path) = row.get("from").and_then(toml::Value::as_str) else {
                return true;
            };
            if known.iter().any(|p| p == path) {
                return true;
            }
            missing.push(path.to_string());
            false
        });
    }
    let mut patch = match parse_layer(&table, Some(known), load, None, fixtures) {
        Ok((patch, _)) => patch,
        Err(errors) => {
            return Ok((
                plan,
                Some(format!("Skipped venue outputs: {}", errors.join("; "))),
            ))
        }
    };

    let venue_channels: std::collections::HashSet<_> = patch.targets.iter()
        .flat_map(|target| target.wire.dmx_channels())
        .chain(patch.strobes.iter().map(|strobe| strobe.flash))
        .chain(patch.rest.iter().map(|&(ch, _)| ch))
        .collect();
    plan.targets.retain_mut(|target| {
        if let Wire::Dmx { ch, fine: Some(fine) } = target.wire {
            target.wire = match (venue_channels.contains(&ch), venue_channels.contains(&fine)) {
                (true, true) => return false,
                (false, true) => Wire::Dmx16Byte { ch, byte: DmxByte::Coarse },
                (true, false) => Wire::Dmx16Byte { ch: fine, byte: DmxByte::Fine },
                (false, false) => target.wire,
            };
            return true;
        }
        !target.wire.dmx_channels().any(|ch| venue_channels.contains(&ch))
    });
    plan.strobes.retain(|strobe| !venue_channels.contains(&strobe.flash));
    plan.rest.retain(|(ch, _)| !venue_channels.contains(ch));
    plan.rest.extend(patch.rest);

    let offset = plan.paths.len();
    for target in &mut patch.targets {
        target.source += offset;
        for gain in &mut target.gains {
            gain.source += offset;
        }
    }
    for strobe in &mut patch.strobes {
        for input in [
            &mut strobe.rate_in,
            &mut strobe.level_in,
            &mut strobe.trigger,
        ]
        .into_iter()
        .flatten()
        {
            input.source += offset;
        }
    }
    plan.paths.extend(patch.paths);
    plan.targets.extend(patch.targets);
    plan.strobes.extend(patch.strobes);
    plan.dmx = patch.dmx.or(plan.dmx);
    plan.midi = patch.midi.or(plan.midi);
    if scene.is_none() || table.contains_key("lead") {
        plan.lead = patch.lead;
    }

    let note =
        (!missing.is_empty()).then(|| format!("Skipped venue outputs: {}", missing.join(", ")));
    Ok((plan, note))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inherited_fixtures_keep_their_defining_documents_profile() {
        let scene = "dmx='auto'\nfixture=[{id='wash',profile='lamp.toml',address=2}]".parse().unwrap();
        let venue = "fixture=[{id='other',profile='lamp.toml',address=10}]\nmap=[{from='level.out',to=[{dmx='wash.dim'},{dmx='other.dim'}]}]".parse().unwrap();
        let scene_load = |_: &str| Ok("name='scene'\nchannels={dim=1}".into());
        let venue_load = |_: &str| Ok("name='venue'\nchannels={dim=3}".into());
        let (plan, note) = scene_plan(Some((&scene, &scene_load)), Some((&venue, &venue_load)), &["level.out".into()]).unwrap();
        assert_eq!(note, None);
        let channels: Vec<_> = plan.targets.iter().flat_map(|target| target.wire.dmx_channels()).collect();
        assert_eq!(channels, [2, 12]);
    }

    #[test]
    fn overriding_the_flash_keeps_the_other_channels_at_rest() {
        let scene = "dmx='auto'\nfixture=[{id='s',profile='lamp.toml',address=1}]\nstrobe=[{fixture='s',trigger='level.out'}]".parse().unwrap();
        let venue = "map=[{from='level.out',to=[{dmx=1}]}]".parse().unwrap();
        let profile = |_: &str| Ok("name='lamp'\nchannels={lamp=1,speed=2}\nstrobe={flash='lamp',rest={speed=37}}".into());
        let (plan, note) = scene_plan(Some((&scene, &profile)), Some((&venue, &|_| unreachable!())), &["level.out".into()]).unwrap();
        assert_eq!(note, None);
        assert!(plan.strobes.is_empty());
        assert_eq!(plan.rest, [(2, 37)]);
    }

    #[test]
    fn venue_wins_by_physical_channel() {
        let scene = r#"
    dmx = 'auto'
    fixture = [{id='wash',profile='dimmer',address=2}]
    map = [{from='scene.level',to=[{dmx=12},{dmx='wash.dimmer'},{dmx=13}]}]
    "#
        .parse()
        .unwrap();
        let venue = r#"
    fixture = [{id='wash',profile='dimmer',address=12}]
    map = [{from='venue.level',to=[{dmx='wash.dimmer'}]},{from='missing.level',to=[{dmx=13}]}]
    "#
        .parse()
        .unwrap();
        let known = vec!["scene.level".into(), "venue.level".into()];
        let load = |_: &str| Err("no file".into());
        let (plan, note) =
            scene_plan(Some((&scene, &load)), Some((&venue, &load)), &known).unwrap();
        assert!(note.unwrap().contains("missing.level"));
        let targets: Vec<_> = plan
            .targets
            .iter()
            .map(|target| (&plan.paths[target.source], target.wire))
            .collect();
        assert_eq!(
            targets,
            vec![
                (&known[0], Wire::Dmx { ch: 2, fine: None }),
                (&known[0], Wire::Dmx { ch: 13, fine: None }),
                (&known[1], Wire::Dmx { ch: 12, fine: None }),
            ]
        );
    }
}
