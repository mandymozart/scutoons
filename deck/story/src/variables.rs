//! A prompt's variables (MASTERS.md rule 6, #1177): a prompt spore's text takes names in braces, read by the core's
//! one text engine (`expr`, the `PROMPT` dialect) – the same parser and evaluator as text boxes, no second one.
//!
//! A name comes from one of two places. The slot's context gives some (`CONTEXT`: `{action}` is the shot's action,
//! `{view}` its view, MASTERS.md §7 decision 3); deck-spores reads them through the wildcard `Context` (#1176) and
//! hands them in as [`ContextValues`]. Every other name is the master's own (`{extra}`): the master declares it
//! ([`Declared`], deck-spores' `CanvasDoc.variables`), and each use of the master sets its value as an [`OwnValues`]
//! entry on the instance, kept by the variable's name, and stays an instance (rule 7: a value is an overwrite, not a
//! copy; taking it back gives the master's again). Where the output has parts, a value is set for each part – one for
//! each shot, keyed by the shot's id.
//!
//! A text that reads a name nobody answers here does not evaluate: [`evaluate`] gives the problems instead, and a run
//! is refused on them. A declared name (or a context name) without a value for this part is `missing-value`: a fresh
//! use that has not set `{extra}` yet. A name neither the context gives nor the master declares is `unknown-variable`
//! – a typo, with did-you-mean against the names that are known. An own value the master no longer declares is not
//! read. An empty text that was set is a value.
//!
//! A condition spore's expression (#1199) reads the same names the same way through [`holds`]: a bare
//! expression whose truth the engine itself decides; a problem in it refuses the run, as a prompt's does.
use crate::expr::analyse::did_you_mean;
use crate::expr::evaluate::{evaluate_parsed, evaluate_text_in, is_truthy, ExprResolver};
use crate::expr::parse::parse_expression;
use crate::expr::{ExprProblem, Span, Value, CONDITION, PROMPT};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// the names a slot's context gives, in the order they are offered
pub const CONTEXT: [&str; 2] = ["action", "view"];

/// whether `name` is one the slot's context gives
pub fn is_context(name: &str) -> bool {
    CONTEXT.contains(&name)
}

/// The master's own variable names: what its prompts may read besides the context's.
pub type Declared = BTreeSet<String>;

/// Whether a master may declare `name` as its own: a plain name the engine reads, and none the context gives.
pub fn declarable(name: &str) -> Result<(), String> {
    if is_context(name) {
        return Err(format!("{{{name}}} comes from the slot: it has no own value"));
    }
    if !valid_name(name) {
        return Err(format!("'{name}' is no variable name (a letter or _, then letters, digits, _)"));
    }
    Ok(())
}

/// What the slot's context gives here: name → value. A context name without a value here (a slot for no shot, a
/// shot with no view) is absent.
pub type ContextValues = BTreeMap<String, String>;

/// One own variable's value on an instance: one text for the whole output, or one for each part (each shot's id).
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Own {
    /// one value, for an output without parts or for every part alike
    One(String),
    /// a value for each part: the part's id (the shot's) → its text
    Parts(BTreeMap<String, String>),
}

/// An instance's own values, kept by the variable's name.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct OwnValues(pub BTreeMap<String, Own>);

impl OwnValues {
    /// Overwrite the value of `name`: for the whole output (`part` = `None`), or for one part. Setting one part over a
    /// single value replaces it with one per part, this part's only. A context name has no own value.
    pub fn set(&mut self, name: &str, part: Option<&str>, text: &str) -> Result<(), String> {
        declarable(name)?;
        match part {
            None => {
                self.0.insert(name.into(), Own::One(text.into()));
            }
            Some(part) => match self.0.get_mut(name) {
                Some(Own::Parts(parts)) => {
                    parts.insert(part.into(), text.into());
                }
                _ => {
                    self.0.insert(name.into(), Own::Parts(BTreeMap::from([(part.into(), text.into())])));
                }
            },
        }
        Ok(())
    }

    /// Take a value back (the master's again): the whole variable (`part` = `None`) or one part. `true` = changed.
    pub fn clear(&mut self, name: &str, part: Option<&str>) -> bool {
        match (part, self.0.get_mut(name)) {
            (None, Some(_)) => self.0.remove(name).is_some(),
            (Some(part), Some(Own::Parts(parts))) => {
                let changed = parts.remove(part).is_some();
                if parts.is_empty() {
                    self.0.remove(name);
                }
                changed
            }
            _ => false,
        }
    }

    /// whether the instance holds `name` at all, for any part
    pub fn holds(&self, name: &str) -> bool {
        self.0.contains_key(name)
    }

    /// the value of `name` for `part` (`None` = the whole output); a single value serves every part
    pub fn value(&self, name: &str, part: Option<&str>) -> Option<&str> {
        match (self.0.get(name)?, part) {
            (Own::One(text), _) => Some(text),
            (Own::Parts(parts), Some(part)) => parts.get(part).map(String::as_str),
            (Own::Parts(_), None) => None,
        }
    }
}

/// a variable's name, as the engine reads a plain name: a letter or `_`, then letters, digits, `_`
fn valid_name(name: &str) -> bool {
    let mut c = name.chars();
    matches!(c.next(), Some(f) if f.is_ascii_alphabetic() || f == '_') && c.all(|x| x.is_ascii_alphanumeric() || x == '_')
}

/// Why a prompt does not evaluate here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    /// the engine's code: `unknown-variable`, `missing-value`, or one of the parser's
    pub code: String,
    /// the name it is about, when it is about one
    pub name: Option<String>,
    /// where in the text (UTF-16 units, as the editor counts)
    pub span: Span,
    /// what the canvas shows
    pub text: String,
}

/// the engine's view of one use: the context's values, then the instance's own the master declares, for this part
struct Scope<'a> {
    context: &'a ContextValues,
    own: &'a OwnValues,
    declared: &'a Declared,
    part: Option<&'a str>,
}

impl ExprResolver for Scope<'_> {
    fn name(&self, path: &[String]) -> Value {
        let [name] = path else { return Value::Missing };
        let got = if is_context(name) {
            self.context.get(name).map(String::as_str)
        } else if self.declared.contains(name) {
            self.own.value(name, self.part)
        } else {
            None
        };
        got.map_or(Value::Missing, |text| Value::Text(text.into()))
    }
    fn call(&self, _: &str, _: &[Value]) -> Value {
        Value::Missing
    }
    fn visit(&self, _: usize) -> f64 {
        0.0
    }
    fn seed(&self) -> String {
        String::new()
    }
    fn language(&self) -> String {
        "en".into()
    }
}

/// The names `text` reads besides the context's, each once in the text's order – what a master declares, or a mistake.
pub fn reads(text: &str) -> Vec<String> {
    let (_, problems) = run(text, &ContextValues::new(), &OwnValues::default(), &Declared::new(), None);
    let mut names = Vec::new();
    for p in problems {
        if let Some(name) = p.name.filter(|n| !names.contains(n) && !is_context(n)) {
            names.push(name);
        }
    }
    names
}

/// What the engine refuses in `text` whatever the values: a broken brace, a function, a list, a dotted name – the
/// problems that are no name's. A prompt spore's text is refused on them when it is set.
pub fn syntax_problems(text: &str) -> Vec<Problem> {
    let (_, problems) = run(text, &ContextValues::new(), &OwnValues::default(), &Declared::new(), None);
    problems.into_iter().filter(|p| p.name.is_none()).collect()
}

fn run(text: &str, context: &ContextValues, own: &OwnValues, declared: &Declared, part: Option<&str>) -> (String, Vec<Problem>) {
    let scope = Scope { context, own, declared, part };
    let result = evaluate_text_in(text, &scope, &PROMPT);
    (result.text, problems(result.problems, declared, part))
}

/// the engine's problems as this module's [`Problem`]s: a missing name becomes `missing-value` (a name known
/// here without a value for this part) or `unknown-variable` (a typo, with did-you-mean), the others keep the
/// engine's own sentence
fn problems(list: Vec<ExprProblem>, declared: &Declared, part: Option<&str>) -> Vec<Problem> {
    list.into_iter()
        .map(|p| {
            if p.code != "missing-value" {
                let text = crate::expr::analyse::expr_message(&p.code, &p.args, p.suggestion.as_deref());
                return Problem { code: p.code, name: None, span: p.span, text };
            }
            let name = p.args.first().cloned().unwrap_or_default();
            let known = is_context(&name) || declared.contains(&name);
            let (code, text) = if known {
                let whose = if is_context(&name) { "the slot" } else { "this use" };
                let here = part.map_or(String::new(), |part| format!(" for {part}"));
                ("missing-value", format!("{{{name}}} has no value{here}: {whose} gives none"))
            } else {
                let known = CONTEXT.into_iter().chain(declared.iter().map(String::as_str));
                let mean = did_you_mean(&name, known).map_or(String::new(), |m| format!(" Did you mean {{{m}}}?"));
                ("unknown-variable", format!("{{{name}}} is no variable here: the slot does not give it and the master declares no such name.{mean}"))
            };
            Problem { code: code.into(), name: Some(name), span: p.span, text }
        })
        .collect()
}

/// The prompt `text` for one use and, where the output has parts, one part (the shot's id): the context's values and
/// the instance's own, through the one engine. Any problem refuses the run: `Err` holds them all.
pub fn evaluate(
    text: &str,
    context: &ContextValues,
    own: &OwnValues,
    declared: &Declared,
    part: Option<&str>,
) -> Result<String, Vec<Problem>> {
    match run(text, context, own, declared, part) {
        (text, problems) if problems.is_empty() => Ok(text),
        (_, problems) => Err(problems),
    }
}

/// A condition spore's expression for one use (#1199): a bare expression (`view == "belief" && extra != ""`),
/// the same names a prompt reads through the same `Scope`, under the `CONDITION` dialect – the engine's own
/// rule decides what is true (`is_truthy`, the `{cond:…}` rule: a boolean is itself, a text is true when not
/// empty, a number when not zero). Any problem refuses the run: `Err` holds them all, the caller shows
/// `Problem.text` (the #1177 pattern: a wrong expression says what is wrong).
pub fn holds(
    text: &str,
    context: &ContextValues,
    own: &OwnValues,
    declared: &Declared,
    part: Option<&str>,
) -> Result<bool, Vec<Problem>> {
    let scope = Scope { context, own, declared, part };
    let (expr, parsed) = parse_expression(text);
    let Some(expr) = expr else { return Err(problems(parsed, declared, part)) };
    let (_, value, found) = evaluate_parsed(&expr, &scope, &CONDITION);
    if found.is_empty() {
        Ok(is_truthy(&value))
    } else {
        Err(problems(found, declared, part))
    }
}

/// The names a condition's expression reads, each once in the text's order: the slot's, the master's own or a mistake.
/// Empty while the expression does not parse.
pub fn condition_reads(text: &str) -> Vec<String> {
    fn walk(expr: &crate::expr::Expr, names: &mut Vec<String>) {
        use crate::expr::ExprKind;
        match &expr.kind {
            ExprKind::Name(path) => {
                if let [name] = path.as_slice() {
                    if !names.contains(name) {
                        names.push(name.clone());
                    }
                }
            }
            ExprKind::Call { args, .. } => args.iter().for_each(|arg| walk(arg, names)),
            ExprKind::Unary { arg, .. } => walk(arg, names),
            ExprKind::Binary { left, right, .. } => {
                walk(left, names);
                walk(right, names);
            }
            ExprKind::Num(_) | ExprKind::Str(_) | ExprKind::Bool(_) => {}
        }
    }
    let mut names = Vec::new();
    if let (Some(expr), _) = parse_expression(text) {
        walk(&expr, &mut names);
    }
    names
}

/// What the engine refuses in a condition's expression whatever the values: `=` for `==`, a function, a list, a dotted
/// name, a text that does not parse – the problems that are no name's, each with where it sits in the text.
pub fn condition_syntax_problems(text: &str) -> Vec<Problem> {
    match holds(text, &ContextValues::new(), &OwnValues::default(), &Declared::new(), None) {
        Ok(_) => Vec::new(),
        Err(problems) => problems.into_iter().filter(|p| p.name.is_none()).collect(),
    }
}

/// every part's prompt `(part, prompt)`, or every part's problems `(part, problem)`
pub type PartPrompts = Result<Vec<(String, String)>, Vec<(String, Problem)>>;

/// The prompt for each part of an output – each shot with its context and its own values. `Err` lists every part's
/// problems with the part's id; the run of the whole output is refused on any.
pub fn evaluate_parts<'a>(
    text: &str,
    parts: impl IntoIterator<Item = (&'a str, &'a ContextValues)>,
    own: &OwnValues,
    declared: &Declared,
) -> PartPrompts {
    let (mut done, mut problems) = (Vec::new(), Vec::new());
    for (part, context) in parts {
        match evaluate(text, context, own, declared, Some(part)) {
            Ok(prompt) => done.push((part.to_string(), prompt)),
            Err(found) => problems.extend(found.into_iter().map(|p| (part.to_string(), p))),
        }
    }
    if problems.is_empty() {
        Ok(done)
    } else {
        Err(problems)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// the master's own names in these cases: `{extra}`
    fn declared() -> Declared {
        Declared::from(["extra".to_string()])
    }

    fn context(action: &str, view: Option<&str>) -> ContextValues {
        let mut c = ContextValues::from([("action".to_string(), action.to_string())]);
        if let Some(view) = view {
            c.insert("view".into(), view.into());
        }
        c
    }

    #[test]
    fn a_prompt_evaluates_for_each_of_five_shots_with_its_action_and_its_own_extra_line() {
        let shots = ["25-1", "25-2", "25-3", "25-4", "25-5"];
        let contexts: Vec<ContextValues> = shots.iter().map(|s| context(&format!("Action {s}"), Some("real"))).collect();
        let mut own = OwnValues::default();
        for shot in shots {
            own.set("extra", Some(shot), &format!("extra line {shot}")).unwrap();
        }
        let prompts = evaluate_parts("{action}. {extra}", shots.iter().copied().zip(contexts.iter()), &own, &declared()).unwrap();
        assert_eq!(prompts.len(), 5);
        for ((part, prompt), shot) in prompts.iter().zip(shots) {
            assert_eq!(part, shot);
            assert_eq!(prompt, &format!("Action {shot}. extra line {shot}"));
        }
        // one shot gets a new line: an overwrite on the instance, the other four keep theirs
        own.set("extra", Some("25-3"), "rain").unwrap();
        assert_eq!(evaluate("{action}. {extra}", &contexts[2], &own, &declared(), Some("25-3")).unwrap(), "Action 25-3. rain");
        assert_eq!(evaluate("{action}. {extra}", &contexts[1], &own, &declared(), Some("25-2")).unwrap(), "Action 25-2. extra line 25-2");
    }

    #[test]
    fn the_view_comes_from_the_context_and_reads_in_a_condition() {
        let here = context("Walks.", Some("belief"));
        let own = OwnValues::default();
        assert_eq!(evaluate("{view}: {action}", &here, &own, &declared(), None).unwrap(), "belief: Walks.");
        assert_eq!(
            evaluate("{view == \"belief\": as PLF sees it|as it is}", &here, &own, &declared(), None).unwrap(),
            "as PLF sees it"
        );
    }

    #[test]
    fn a_condition_holds_or_stops_on_the_same_names_a_prompt_reads() {
        let here = context("Walks.", Some("belief"));
        let mut own = OwnValues::default();
        own.set("extra", Some("25-1"), "rain").unwrap();
        // the engine's own truth: a comparison, a disjunction, a bare name's value
        assert!(holds("view == \"belief\"", &here, &own, &declared(), Some("25-1")).unwrap());
        assert!(!holds("view == \"other\" || extra == \"snow\"", &here, &own, &declared(), Some("25-1")).unwrap());
        assert!(holds("extra", &here, &own, &declared(), Some("25-1")).unwrap(), "a non-empty text is true");
        own.set("extra", Some("25-2"), "").unwrap();
        assert!(!holds("extra", &here, &own, &declared(), Some("25-2")).unwrap(), "an empty text is false");
        // a wrong expression says what is wrong, with the engine's own sentence
        let p = holds("view = \"belief\"", &here, &own, &declared(), None).unwrap_err();
        assert_eq!(p[0].code, "single-equals");
        assert!(p[0].text.contains("write `==`"), "{}", p[0].text);
        let p = holds("view ==", &here, &own, &declared(), None).unwrap_err();
        assert_eq!(p[0].code, "expected-value");
        // a name nobody gives: unknown, with did-you-mean
        let p = holds("hasKey && tries > 2", &here, &own, &declared(), Some("25-1")).unwrap_err();
        assert_eq!(p[0].code, "unknown-variable");
        assert!(p[0].text.contains("{hasKey} is no variable here"), "{}", p[0].text);
        // a declared name without a value for this part: missing
        let p = holds("extra == \"rain\"", &here, &own, &declared(), Some("25-9")).unwrap_err();
        assert_eq!(p[0].code, "missing-value");
        assert!(p[0].text.contains("for 25-9"), "{}", p[0].text);
        // functions and dotted names are refused, as in a prompt
        let p = holds("upper(view) == \"BELIEF\"", &here, &own, &declared(), None).unwrap_err();
        assert_eq!(p[0].code, "unknown-function");
        let p = holds("map.total > 1", &here, &own, &declared(), None).unwrap_err();
        assert_eq!(p[0].code, "unknown-variable");
        assert!(p[0].text.contains("{map.total}"), "{}", p[0].text);
    }

    #[test]
    fn a_missing_or_unknown_name_is_a_problem_and_refuses() {
        let no_view = context("Walks.", None);
        let mut own = OwnValues::default();
        own.set("extra", Some("25-1"), "rain").unwrap();
        // the slot gives no view here
        let p = evaluate("{view}", &no_view, &own, &declared(), Some("25-1")).unwrap_err();
        assert_eq!((p[0].code.as_str(), p[0].name.as_deref()), ("missing-value", Some("view")));
        assert_eq!((p[0].span.start, p[0].span.end), (1, 5));
        // this use set extra for another shot only
        let p = evaluate("{action} {extra}", &no_view, &own, &declared(), Some("25-2")).unwrap_err();
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].code, "missing-value");
        assert!(p[0].text.contains("25-2"), "{}", p[0].text);
        // a name nobody gives: an error with did-you-mean
        let p = evaluate("{acton}", &no_view, &own, &declared(), Some("25-1")).unwrap_err();
        assert_eq!(p[0].code, "unknown-variable");
        assert!(p[0].text.contains("Did you mean {action}?"), "{}", p[0].text);
        // what the engine refuses in a prompt: functions, lists
        assert!(evaluate("{upper(action)}", &no_view, &own, &declared(), None).is_err());
        assert_eq!(reads("{action}. {extra} {extra}"), ["extra"]);
    }

    #[test]
    fn a_declared_name_without_a_value_is_missing_and_an_undeclared_one_is_unknown() {
        let here = context("Walks.", None);
        let fresh = OwnValues::default();
        let p = evaluate("{extra}", &here, &fresh, &declared(), None).unwrap_err();
        assert_eq!(p[0].code, "missing-value", "a fresh use of a master that declares extra");
        let p = evaluate("{extra}", &here, &fresh, &Declared::new(), None).unwrap_err();
        assert_eq!(p[0].code, "unknown-variable", "nobody declares it: a typo");
        let mut stale = OwnValues::default();
        stale.set("mood", None, "noir").unwrap();
        assert!(evaluate("{mood}", &here, &stale, &declared(), None).is_err(), "a value the master no longer declares is not read");
        assert!(declarable("action").is_err() && declarable("2x").is_err() && declarable("extra").is_ok());
        assert!(syntax_problems("{action}. {extra}").is_empty());
        assert!(!syntax_problems("{upper(action)}").is_empty());
        assert_eq!(reads("{action}. {extra} {view} {mood}"), ["extra", "mood"]);
    }

    #[test]
    fn own_values_overwrite_and_take_back_by_name() {
        let mut own = OwnValues::default();
        assert!(own.set("action", None, "x").is_err(), "a context name has no own value");
        assert!(own.set("no good", None, "x").is_err());
        own.set("extra", None, "all").unwrap();
        assert_eq!(own.value("extra", Some("25-1")), Some("all"), "one value serves every part");
        own.set("extra", Some("25-1"), "one").unwrap();
        assert_eq!(own.value("extra", Some("25-1")), Some("one"));
        assert_eq!(own.value("extra", Some("25-2")), None);
        own.set("extra", Some("25-2"), "").unwrap();
        assert_eq!(evaluate("[{extra}]", &ContextValues::new(), &own, &declared(), Some("25-2")).unwrap(), "[]", "an empty text is a value");
        assert!(own.clear("extra", Some("25-1")));
        assert!(own.clear("extra", Some("25-2")));
        assert!(!own.holds("extra"), "the last part taken back takes the variable back");
        let json = serde_json::to_value(OwnValues(BTreeMap::from([
            ("extra".into(), Own::Parts(BTreeMap::from([("25-1".into(), "rain".into())]))),
            ("mood".into(), Own::One("noir".into())),
        ])))
        .unwrap();
        assert_eq!(json, serde_json::json!({ "extra": { "25-1": "rain" }, "mood": "noir" }));
        assert_eq!(serde_json::from_value::<OwnValues>(json).unwrap().value("mood", None), Some("noir"));
    }

    #[test]
    fn a_condition_names_what_it_reads_and_what_it_refuses_whatever_the_values() {
        assert_eq!(condition_reads(r#"view == "wide" && mood != "calm" && view != """#), ["view", "mood"]);
        assert!(condition_reads("view =").is_empty());
        assert!(condition_syntax_problems(r#"view == "wide" && mood != "calm""#).is_empty());
        let wrong = condition_syntax_problems(r#"view = "wide""#);
        assert_eq!(wrong.len(), 1, "{wrong:?}");
        assert!(wrong[0].text.contains("=="), "{}", wrong[0].text);
        assert_eq!(wrong[0].name, None);
        assert!(!condition_syntax_problems("upper(view)").is_empty());
    }
}
