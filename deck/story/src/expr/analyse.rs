//! Static diagnostics and ordered reads for expressions and inline texts.
use super::{parse::{parse_expression, parse_text}, registry::*, *};
use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ExprDiagnostic {
    pub code: String,
    pub severity: &'static str,
    pub start: usize,
    pub end: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub args: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suggestion: Option<String>,
    pub message: String,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FunctionRead { pub name: String, pub literal_args: Vec<serde_json::Value> }
#[derive(Default, Debug, Serialize)]
pub struct ExprReads { pub names: Vec<Vec<String>>, pub functions: Vec<FunctionRead>, pub sequences: usize }
#[derive(Default, Debug, Serialize)]
pub struct ExprAnalysis { pub errors: Vec<ExprDiagnostic>, pub reads: ExprReads, pub constructs: usize }
#[derive(Default)]
pub struct AnalyseOptions<'a> {
    pub functions: Option<&'a [ExprFunction]>,
    pub namespaces: Option<&'a [ExprNamespace]>,
    pub known_names: Option<&'a [String]>,
    pub known_items: Option<&'a [String]>,
}

pub fn expr_message(code: &str, args: &[String], suggestion: Option<&str>) -> String {
    let template = match code {
        "missing-close" => "missing `}`",
        "missing-paren" => "missing `)`",
        "empty-braces" => "empty `{}` – to show a brace, write `\\{`",
        "unexpected" => "unexpected `{0}`",
        "unexpected-char" => "unexpected character `{0}`",
        "expected-value" => "expected a value",
        "single-equals" => "`=` doesn’t compare – write `==`",
        "unsupported-operator" => "`{0}` isn’t supported (ink lists aren’t)",
        "unterminated-string" => "missing closing `\"`",
        "unsupported-list" => "`{0}` isn’t a list type – use `&` (cycle), `~` (shuffle), `!` (once only), `~!` or `~$`",
        "conditional-too-many" => "conditional text has one `|` at most: `{condition: then|else}`",
        "stray-close" => "unmatched `}` – to show it, write `\\}`",
        "too-long" => "expression too long (more than 500 characters)",
        "too-deep" => "nested too deeply (more than 32 levels)",
        "too-many-nodes" => "expression too complex (more than 64 parts)",
        "too-many-constructs" => "too many `{…}` in one text (more than {0})",
        "text-too-long" => "text too long for `{…}` (more than {0} characters)",
        "unknown-name" => "unknown name `{0}`",
        "unknown-variable" => "unknown variable `{0}`",
        "unknown-item" => "`{0}` is not in the item catalog",
        "item-as-variable" => "`{0}` is a catalog item, not a story variable (this only counts in the story)",
        "unknown-function" => "unknown function `{0}`",
        "function-needs-call" => "`{0}` is a function – write `{0}(…)`",
        "not-a-function" => "`{0}` isn’t a function – write `{0}` without `(…)`",
        "namespace-needs-member" => "`{0}` needs a name after it, e.g. `{1}`",
        "argument-count" => "`{0}` expects {1}",
        "argument-type" => "`{0}` expects a {1} as argument {2}",
        "old-clock-syntax" => "`{{0}:clock}` is the old form – write `{clock({0})}`",
        "or-in-list" => "`||` here splits a list (as in ink) – for “or”, write `or`",
        "not-in-list" => "`{!…}` is a once-only list (as in ink) – for “not”, write `not`",
        "missing-value" => "`{0}` has no value",
        "not-a-number" => "`{0}` needs numbers",
        "compare-text" => "`{0}` can’t compare texts – only `==` and `!=` can",
        "division-by-zero" => "division by zero",
        "bad-arguments" => "`{0}` can’t use these arguments",
        _ => code,
    };
    let mut text = fill(template, args);
    if let Some(s) = suggestion.filter(|s| !s.is_empty()) { text.push_str(&format!(" – did you mean `{s}`?")); }
    text
}
/// A message's `{0}` … filled with its arguments.
pub(crate) fn fill(template: &str, args: &[String]) -> String {
    // Substitute once, so braces in an argument never become template placeholders.
    let mut text = String::new();
    let chars: Vec<char> = template.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '{' && i + 2 < chars.len() && chars[i+1].is_ascii_digit() && chars[i+2] == '}' {
            text.push_str(args.get(chars[i+1] as usize - '0' as usize).map(String::as_str).unwrap_or(""));
            i += 3;
        } else { text.push(chars[i]); i += 1; }
    }
    text
}
pub fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<u16> = a.encode_utf16().collect();
    let b: Vec<u16> = b.encode_utf16().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut row = vec![i];
        for j in 1..=b.len() { row.push((prev[j]+1).min(row[j-1]+1).min(prev[j-1]+usize::from(a[i-1] != b[j-1]))); }
        prev = row;
    }
    prev[b.len()]
}
pub fn did_you_mean<'a>(word: &str, candidates: impl IntoIterator<Item=&'a str>) -> Option<String> {
    let len = utf16_len(word);
    let limit = 2.min(len / 3);
    if limit == 0 { return None; }
    let mut best = None;
    let mut best_d = usize::MAX;
    for c in candidates {
        if utf16_len(c).abs_diff(len) > limit { continue; }
        let d = edit_distance(&word.to_lowercase(), &c.to_lowercase());
        if d <= limit && d < best_d { best = Some(c.to_string()); best_d = d; }
    }
    best
}
struct Analyser<'a> { opts: &'a AnalyseOptions<'a>, src: Vec<u16>, result: ExprAnalysis }
impl<'a> Analyser<'a> {
    fn spaces(&self) -> &[ExprNamespace] { self.opts.namespaces.unwrap_or(EXPR_NAMESPACES) }
    fn fns(&self) -> &[ExprFunction] { self.opts.functions.unwrap_or(EXPR_FUNCTIONS) }
    fn paths(&self, kind: MemberKind) -> Vec<String> {
        self.spaces().iter().flat_map(|ns| ns.members.iter().filter(move |m| m.kind == kind).map(move |m| format!("{}.{}", ns.name, m.name))).collect()
    }
    fn member(&self, full: &str) -> (Option<ExprNamespace>, Option<ExprMember>) {
        let Some((head, rest)) = full.split_once('.') else { return (None, None); };
        let ns = self.spaces().iter().find(|ns| ns.name == head).copied();
        (ns, ns.and_then(|ns| ns.members.iter().find(|m| m.name == rest).copied()))
    }
    fn add(&mut self, p: ExprProblem, args_present: bool) {
        let message = expr_message(&p.code, &p.args, p.suggestion.as_deref());
        self.result.errors.push(ExprDiagnostic { code: p.code, severity: p.severity, start: p.span.start, end: p.span.end, args: args_present.then_some(p.args), suggestion: p.suggestion, message });
    }
    fn problem(&mut self, code: &str, span: Span, args: Vec<String>, suggestion: Option<String>, warning: bool) {
        self.add(ExprProblem { code: code.into(), severity: if warning { "warning" } else { "error" }, span, args, suggestion }, true);
    }
    fn expr(&mut self, e: &Expr) {
        match &e.kind {
            ExprKind::Name(path) => self.name(e.span, path),
            ExprKind::Call { name, args } => { for a in args { self.expr(a); } self.call(e.span, name, args); }
            ExprKind::Unary { arg, .. } => self.expr(arg),
            ExprKind::Binary { left, right, .. } => { self.expr(left); self.expr(right); }
            _ => {}
        }
    }
    fn name(&mut self, span: Span, path: &[String]) {
        let full = path.join(".");
        if path.len() == 1 {
            if let Some(ns) = self.spaces().iter().find(|ns| ns.name == full) {
                return self.problem("namespace-needs-member", span, vec![full.clone(), format!("{full}.{}", ns.members.first().map(|m| m.name).unwrap_or("name"))], None, false);
            }
            if self.fns().iter().any(|f| f.name == full) { return self.problem("function-needs-call", span, vec![full], None, false); }
            if self.opts.known_items.is_some_and(|items| items.contains(&full)) {
                self.problem("item-as-variable", span, vec![full.clone()], Some(format!("inventory.{full}")), true);
            } else { self.variable(span, &full); }
        } else if path.len() == 2 && !self.spaces().iter().any(|ns| ns.name == path[0]) {
            self.variable(span, &full);
        } else {
            let (ns, m) = self.member(&full);
            if m.is_some_and(|m| m.kind == MemberKind::Function) { return self.problem("function-needs-call", span, vec![full], None, false); }
            if m.is_none() && ns.is_some_and(|ns| ns.name == "inventory") && path.len() == 2 {
                if let Some(items) = self.opts.known_items.filter(|items| !items.contains(&path[1])) {
                    let suggestion = did_you_mean(&path[1], items.iter().map(String::as_str)).map(|s| format!("inventory.{s}"));
                    self.problem("unknown-item", span, vec![full.clone()], suggestion, true);
                }
            } else if m.is_none() {
                let paths = ns.map(|ns| ns.members.iter().filter(|m| m.kind == MemberKind::Value).map(|m| format!("{}.{}", ns.name, m.name)).collect()).unwrap_or_else(|| self.paths(MemberKind::Value));
                return self.problem("unknown-name", span, vec![full.clone()], did_you_mean(&full, paths.iter().map(String::as_str)), false);
            }
        }
        if !self.result.reads.names.iter().any(|p| p.join(".") == full) { self.result.reads.names.push(path.to_vec()); }
    }
    fn variable(&mut self, span: Span, full: &str) {
        if let Some(known) = self.opts.known_names.filter(|k| !k.iter().any(|s| s == full)) {
            self.problem("unknown-variable", span, vec![full.into()], did_you_mean(full, known.iter().map(String::as_str)), true);
        }
    }
    fn call(&mut self, span: Span, name: &str, args: &[Expr]) {
        let (params, variadic) = if let Some(f) = self.fns().iter().find(|f| f.name == name) { (f.params, f.variadic) } else {
            let (ns, m) = self.member(name);
            if m.is_some_and(|m| m.kind == MemberKind::Value) { return self.problem("not-a-function", span, vec![name.into()], None, false); }
            let Some(m) = m else {
                let paths: Vec<String> = ns.map(|ns| ns.members.iter().filter(|m| m.kind == MemberKind::Function).map(|m| format!("{}.{}", ns.name, m.name)).collect()).unwrap_or_else(|| self.fns().iter().map(|f| f.name.to_string()).chain(self.paths(MemberKind::Function)).collect());
                return self.problem("unknown-function", span, vec![name.into()], did_you_mean(name, paths.iter().map(String::as_str)), false);
            };
            (m.params.unwrap_or(&[]), false)
        };
        if if variadic { args.len() < params.len() } else { args.len() != params.len() } {
            return self.problem("argument-count", span, vec![name.into(), format!("{}{} argument{}", if variadic { "at least " } else { "" }, params.len(), if params.len() == 1 { "" } else { "s" })], None, false);
        }
        for (i, a) in args.iter().enumerate() {
            if params.get(i).or_else(|| params.last()).is_some_and(|p| p.ty == ExprType::Number) && matches!(a.kind, ExprKind::Str(_) | ExprKind::Bool(_)) {
                self.problem("argument-type", a.span, vec![name.into(), "number".into(), (i+1).to_string()], None, false);
            }
        }
        let read = FunctionRead { name: name.into(), literal_args: args.iter().map(|a| match &a.kind {
            ExprKind::Num(n) => serde_json::from_str(&super::evaluate::show_value(&Value::Number(*n))).unwrap_or(serde_json::Value::Null), ExprKind::Str(s) => serde_json::json!(s), ExprKind::Bool(b) => serde_json::json!(b), _ => serde_json::Value::Null,
        }).collect() };
        if !self.result.reads.functions.contains(&read) { self.result.reads.functions.push(read); }
    }
    fn content(&mut self, c: &Content) { for n in &c.nodes { self.node(n); } }
    fn node(&mut self, n: &TextNode) {
        match &n.kind {
            NodeKind::Print(e) => self.expr(e),
            NodeKind::Cond { cond, then, otherwise } => {
                self.expr(cond);
                if let ExprKind::Name(path) = &cond.kind {
                    if otherwise.is_none() && then.nodes.len() == 1 && matches!(&then.nodes[0].kind, NodeKind::Text(s) if s == "clock") {
                        self.problem("old-clock-syntax", n.span, vec![path.join(".")], None, true);
                    }
                }
                self.content(then);
                if let Some(c) = otherwise { self.content(c); }
            }
            NodeKind::List { kind, items, .. } => {
                if *kind == ListKind::Sequence && items.iter().any(|c| c.nodes.is_empty() && c.span.start > 0 && self.src.get(c.span.start-1..c.span.start+1) == Some(&[124,124])) {
                    self.problem("or-in-list", n.span, vec![], None, true);
                }
                if *kind == ListKind::Once && items.len() == 1 { self.problem("not-in-list", n.span, vec![], None, true); }
                for c in items { self.content(c); }
            }
            _ => {}
        }
    }
}
pub fn analyse_text(text: &str, opts: &AnalyseOptions<'_>) -> ExprAnalysis {
    let parsed = parse_text(text);
    let mut a = Analyser { opts, src: text.encode_utf16().collect(), result: ExprAnalysis::default() };
    for p in parsed.problems { let has_args = !p.args.is_empty(); a.add(p, has_args); }
    for n in &parsed.nodes { a.node(n); }
    a.result.errors.sort_by_key(|p| (p.start, p.end));
    a.result.constructs = parsed.constructs;
    a.result.reads.sequences = parsed.lists;
    a.result
}
pub fn analyse_expression(text: &str, opts: &AnalyseOptions<'_>) -> ExprAnalysis {
    let parsed = parse_expression(text);
    let mut a = Analyser { opts, src: vec![], result: ExprAnalysis::default() };
    for p in parsed.1 { let has_args = !p.args.is_empty(); a.add(p, has_args); }
    if let Some(e) = parsed.0 { a.expr(&e); }
    a.result
}
