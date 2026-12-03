use crate::spore_network::{Problem, Severity, Signal, Spore};

/// Validate a spore's Interface and the choices its faces make from it.
pub fn interface_problems(spore: &Spore) -> Vec<Problem> {
    let mut problems = Vec::new();
    let mut report = |text| problems.push(Problem { at: spore.id.clone(), severity: Severity::Error, text });
    let items = spore.interface.as_ref().map_or(&[][..], |interface| interface.items.as_slice());
    for item in items {
        if matches!((item.min, item.max), (Some(min), Some(max)) if min > max) {
            report(format!("{}: minimum is above maximum.", item.id));
        }
        if let Some(value) = item.default {
            if item.min.is_some_and(|min| value < min) || item.max.is_some_and(|max| value > max) {
                report(format!("{}: default is outside its range.", item.id));
            }
        }
    }
    if let Some(faces) = &spore.faces {
        for entry in faces.spore.iter().flatten().chain(faces.inspector.iter().flatten()).chain(&faces.body) {
            match items.iter().find(|item| item.id == entry.item) {
                None => report(format!("{}: face item is missing from the Interface.", entry.item)),
                Some(item) if item.signal == Signal::Audio && entry.control.is_some() => {
                    report(format!("{}: audio cannot have a face control.", entry.item));
                }
                Some(_) => {}
            }
        }
    }
    problems
}
