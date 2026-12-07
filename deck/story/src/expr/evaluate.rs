//! Expressions in texts (@scutoons/content expr/evaluate.ts): evaluation – pure, a walk over the parsed text
//! with the reader's answers from a resolver. Never throws to the caller and readers never see raw code: a
//! construct that can't be evaluated renders nothing and its problem comes back as a diagnostic. Values work
//! the ink way: `+` with a text joins texts, `==` with a text compares texts, numbers / booleans compare as
//! numbers, `and` / `or` short-circuit and give a boolean, booleans print as true / false. Missing values
//! (`undefined`) print as nothing, are false, compare equal only to another missing value, and make arithmetic
//! missing too.
//!
//! The TS `ask` wrappers (a throwing resolver falls back to `undefined`) have no equivalent: the resolver is a
//! trait and cannot throw. The `parsedText` cache (a 256-entry Map) is not ported – a text is parsed fresh.

use super::parse::{parse_expression, parse_text_in};
use super::registry::{impl_for, ImplContext};
use super::{js_number, limits as L, precision12, unit, utf16_len, utf16_take, BinaryOp, Content, Dialect, Expr, ExprKind, ExprProblem, ListKind, NodeKind, Span, TextNode, UnaryOp, Value, STORY};

/// `ExprResolver` (evaluate.ts): what the reader answers – a SCUTOONS resolver against the fixed namespaces,
/// never generic access
pub trait ExprResolver {
    /// a name's value: `['coins']`, `['map', 'total']` – `Missing` when there is none
    fn name(&self, path: &[String]) -> Value;
    /// a state function (`has`, `count`, `inventory.has` …): `Missing` when there is no answer
    fn call(&self, name: &str, args: &[Value]) -> Value;
    /// how many times the text's list `index` was shown BEFORE this showing (0 the first time)
    fn visit(&self, index: usize) -> f64;
    /// shuffles and random(): fixed per seed (reader + text) – the `${seed}` form (a number seed is its
    /// JS string)
    fn seed(&self) -> String;
    /// the text's language (BCP 47) for number() / upper() …
    fn language(&self) -> String;
}

/// `TextResult` (evaluate.ts)
#[derive(Clone, Debug, PartialEq)]
pub struct TextResult {
    pub text: String,
    pub problems: Vec<ExprProblem>,
    /// the lists shown this time (their `index`): the reader adds one visit to each
    pub visited: Vec<usize>,
}

/// the thrown `{run:true, problem}` of the TS (`stop`) – the `Err` of an eval step
struct Stop(ExprProblem);

type Eval<T> = Result<T, Stop>;

fn stop<T>(code: &str, at: Span, args: Option<Vec<String>>) -> Eval<T> {
    Err(Stop(ExprProblem::error(code, at.start, at.end, args)))
}

/// `showValue` (evaluate.ts): a value as text, the ink way – whole numbers plain, fractions without float
/// noise, booleans true / false
pub fn show_value(value: &Value) -> String {
    match value {
        Value::Missing => String::new(),
        Value::Number(v) => {
            if v.is_finite() && v.fract() == 0.0 {
                js_number(*v)
            } else {
                js_number(precision12(*v))
            }
        }
        Value::Bool(b) => b.to_string(),
        Value::Text(t) => t.clone(),
    }
}

/// `clean` (evaluate.ts): a resolver/impl answer – strings cut at `limits::STRING` (UTF-16 units), non-finite
/// numbers and anything else is `Missing`
fn clean(value: Value) -> Value {
    match value {
        Value::Text(t) => {
            if utf16_len(&t) > L::STRING {
                Value::Text(utf16_take(&t, L::STRING))
            } else {
                Value::Text(t)
            }
        }
        Value::Number(v) if v.is_finite() => Value::Number(v),
        Value::Number(_) => Value::Missing,
        other => other,
    }
}

/// `truthy` / `isTruthy` (evaluate.ts): 0, "", false, missing are false
pub fn is_truthy(v: &Value) -> bool {
    match v {
        Value::Text(t) => !t.is_empty(),
        Value::Number(n) => *n != 0.0,
        Value::Bool(b) => *b,
        Value::Missing => false,
    }
}

/// `runner` (evaluate.ts): one evaluation for a resolver
struct Runner<'a, R: ExprResolver> {
    resolver: &'a R,
    dialect: &'a Dialect,
    problems: Vec<ExprProblem>,
    visited: Vec<usize>,
    language: String,
    seed: String,
}

impl<'a, R: ExprResolver> Runner<'a, R> {
    fn missing(&mut self, e: Span, what: String) -> Value {
        self.problems.push(ExprProblem { code: "missing-value".to_string(), severity: "warning", span: e, args: vec![what], suggestion: None });
        Value::Missing
    }

    /// `value` (evaluate.ts): an expression's value, `Err(Stop)` on the run-failures
    fn value(&mut self, e: &Expr) -> Eval<Value> {
        match &e.kind {
            ExprKind::Num(v) => Ok(Value::Number(*v)),
            ExprKind::Str(v) => Ok(Value::Text(v.clone())),
            ExprKind::Bool(v) => Ok(Value::Bool(*v)),
            ExprKind::Name(path) => {
                let got = if path.len() == 1 || self.dialect.namespaces { clean(self.resolver.name(path)) } else { Value::Missing };
                match got {
                    Value::Missing => Ok(self.missing(e.span, path.join("."))),
                    got => Ok(got),
                }
            }
            ExprKind::Call { name, .. } if !self.dialect.namespaces => stop("unknown-function", e.span, Some(vec![name.clone()])),
            ExprKind::Call { name, args } => {
                let args: Vec<Value> = args.iter().map(|a| self.value(a)).collect::<Eval<_>>()?;
                if let Some(imp) = impl_for(name) {
                    let ctx = ImplContext { language: &self.language, seed: &self.seed, at: e.span.start, show: show_value };
                    let result = clean(imp(&args, &ctx));
                    return match result {
                        Value::Missing => stop("bad-arguments", e.span, Some(vec![name.clone()])),
                        result => Ok(result),
                    };
                }
                let got = clean(self.resolver.call(name, &args));
                match got {
                    Value::Missing => Ok(self.missing(e.span, format!("{name}(…)"))),
                    got => Ok(got),
                }
            }
            ExprKind::Unary { op, arg } => {
                let x = self.value(arg)?;
                match op {
                    UnaryOp::Not => Ok(Value::Bool(!is_truthy(&x))),
                    UnaryOp::Neg => match x {
                        Value::Missing => Ok(Value::Missing),
                        Value::Text(_) => stop("not-a-number", e.span, Some(vec!["-".to_string()])),
                        x => {
                            let n = match x {
                                Value::Number(v) => v,
                                Value::Bool(b) => f64::from(b as u8),
                                _ => unreachable!(),
                            };
                            Ok(Value::Number(-n))
                        }
                    },
                }
            }
            ExprKind::Binary { .. } => self.binary(e),
        }
    }

    /// `binary` (evaluate.ts)
    fn binary(&mut self, e: &Expr) -> Eval<Value> {
        let ExprKind::Binary { op, left, right } = &e.kind else { unreachable!() };
        match op {
            BinaryOp::And => {
                let a = self.value(left)?;
                if !is_truthy(&a) {
                    return Ok(Value::Bool(false));
                }
                return Ok(Value::Bool(is_truthy(&self.value(right)?)));
            }
            BinaryOp::Or => {
                let a = self.value(left)?;
                if is_truthy(&a) {
                    return Ok(Value::Bool(true));
                }
                return Ok(Value::Bool(is_truthy(&self.value(right)?)));
            }
            _ => {}
        }
        let a = self.value(left)?;
        let b = self.value(right)?;
        let text = matches!(a, Value::Text(_)) || matches!(b, Value::Text(_));
        let arith = matches!(op, BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Div | BinaryOp::Rem);
        if matches!(op, BinaryOp::Eq | BinaryOp::Ne) {
            let same = if matches!(a, Value::Missing) || matches!(b, Value::Missing) {
                a == b
            } else if text {
                show_value(&a) == show_value(&b)
            } else {
                let x = if let Value::Bool(x) = a { f64::from(x as u8) } else if let Value::Number(x) = a { x } else { f64::NAN };
                let y = if let Value::Bool(x) = b { f64::from(x as u8) } else if let Value::Number(x) = b { x } else { f64::NAN };
                x == y
            };
            return Ok(Value::Bool(if *op == BinaryOp::Eq { same } else { !same }));
        }
        if *op == BinaryOp::Add && text {
            return Ok(Value::Text(utf16_take(&(show_value(&a) + &show_value(&b)), L::STRING)));
        }
        if text {
            return stop(if arith { "not-a-number" } else { "compare-text" }, e.span, Some(vec![op.as_str().to_string()]));
        }
        if matches!(a, Value::Missing) || matches!(b, Value::Missing) {
            return Ok(if arith { Value::Missing } else { Value::Bool(false) });
        }
        let num = |v: &Value| match v {
            Value::Number(x) => *x,
            Value::Bool(b) => f64::from(*b as u8),
            _ => f64::NAN,
        };
        let x = num(&a);
        let y = num(&b);
        match op {
            BinaryOp::Lt => return Ok(Value::Bool(x < y)),
            BinaryOp::Le => return Ok(Value::Bool(x <= y)),
            BinaryOp::Gt => return Ok(Value::Bool(x > y)),
            BinaryOp::Ge => return Ok(Value::Bool(x >= y)),
            _ => {}
        }
        if matches!(op, BinaryOp::Div | BinaryOp::Rem) && y == 0.0 {
            return stop("division-by-zero", e.span, None);
        }
        let r = match op {
            BinaryOp::Add => x + y,
            BinaryOp::Sub => x - y,
            BinaryOp::Mul => x * y,
            BinaryOp::Div => x / y,
            BinaryOp::Rem => x % y,
            _ => unreachable!(),
        };
        if r.is_finite() {
            Ok(Value::Number(r))
        } else {
            stop("not-a-number", e.span, Some(vec![op.as_str().to_string()]))
        }
    }

    /// `guarded` (evaluate.ts): ok false plus a problem when it can't be evaluated
    fn guarded(&mut self, e: &Expr) -> (bool, Value) {
        match self.value(e) {
            Ok(v) => (true, v),
            Err(Stop(problem)) => {
                self.problems.push(problem);
                (false, Value::Missing)
            }
        }
    }

    fn content(&mut self, c: Option<&Content>) -> String {
        match c {
            None => String::new(),
            Some(c) => c.nodes.iter().map(|n| self.node(n)).collect::<Vec<_>>().join(""),
        }
    }

    /// `shuffled` (evaluate.ts): ink's shuffle – each round of `k` visits shows every element once, in an
    /// order fixed by seed + round
    fn shuffled(&self, index: usize, count: usize, k: usize) -> usize {
        let mut order: Vec<usize> = (0..k).collect();
        let round = count / k;
        for i in (1..k).rev() {
            let j = (unit(&format!("{}:{}:{}:{}", self.seed, index, round, i)) * (i + 1) as f64).floor() as usize;
            order.swap(i, j);
        }
        order[count % k]
    }

    /// `node` (evaluate.ts)
    fn node(&mut self, n: &TextNode) -> String {
        match &n.kind {
            NodeKind::Text(t) => return t.clone(),
            NodeKind::Print(e) => {
                let (ok, v) = self.guarded(e);
                return match ok {
                    false => String::new(),
                    true if self.dialect.markdown => escape_markdown(&show_value(&v)),
                    true => show_value(&v),
                };
            }
            NodeKind::Cond { cond, then, otherwise } => {
                let (ok, v) = self.guarded(cond);
                return if !ok {
                    String::new()
                } else if is_truthy(&v) {
                    self.content(Some(then))
                } else {
                    self.content(otherwise.as_ref())
                };
            }
            NodeKind::Bad => return String::new(),
            NodeKind::List { .. } => {}
        }
        let NodeKind::List { kind, index, items } = &n.kind else { unreachable!() };
        let (kind, index, items) = (*kind, *index, items);
        // `Math.max(0, Math.floor(Number(visit(index)) || 0))`
        let count = {
            let v = self.resolver.visit(index);
            let v = if v.is_nan() { 0.0 } else { v };
            (v.floor().max(0.0)) as usize
        };
        self.visited.push(index);
        let len = items.len();
        let pick: Option<usize> = match kind {
            ListKind::Sequence => Some(count.min(len - 1)),
            ListKind::Cycle => Some(count % len),
            ListKind::Once => {
                if count < len {
                    Some(count)
                } else {
                    None
                }
            }
            ListKind::Shuffle => Some(self.shuffled(index, count, len)),
            ListKind::ShuffleOnce => {
                if count < len {
                    Some(self.shuffled(index, count, len))
                } else {
                    None
                }
            }
            ListKind::ShuffleStopping => {
                if count < len - 1 {
                    Some(self.shuffled(index, count, len - 1))
                } else {
                    Some(len - 1)
                }
            },
        };
        match pick {
            None => String::new(),
            Some(p) => self.content(Some(&items[p])),
        }
    }
}

/// a value as Markdown source that shows exactly the value
fn escape_markdown(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if r"\*_[]()<>`".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// `tidy` (evaluate.ts): ink's output clean-up – runs of spaces collapse to one, no spaces at the start / end
/// of a line
fn tidy(text: &str) -> String {
    text.split('\n')
        .map(|line| {
            let mut out = String::with_capacity(line.len());
            let mut run = false;
            for c in line.chars() {
                if c == ' ' || c == '\t' {
                    run = true;
                } else {
                    if run {
                        out.push(' ');
                        run = false;
                    }
                    out.push(c);
                }
            }
            // `.replace(/^ | $/g, '')` – the collapsed run shows as one leading space; trailing runs drop
            out.strip_prefix(' ').map(str::to_string).unwrap_or(out)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// `runner(resolver)` (evaluate.ts): the TS `language || 'en'` / `seed ?? ''` defaults included
fn runner<'a, R: ExprResolver>(resolver: &'a R, dialect: &'a Dialect) -> Runner<'a, R> {
    let language = resolver.language();
    Runner {
        resolver,
        dialect,
        problems: vec![],
        visited: vec![],
        language: if language.is_empty() { "en".to_string() } else { language },
        seed: resolver.seed(),
    }
}

/// `evaluateText` (evaluate.ts): a text with its `{…}` evaluated for this reader; a text without `{ } \`
/// comes back as it is
pub fn evaluate_text(text: &str, resolver: &impl ExprResolver) -> TextResult {
    evaluate_text_in(text, resolver, &STORY)
}

/// `evaluate_text` in a dialect
pub fn evaluate_text_in(text: &str, resolver: &impl ExprResolver, dialect: &Dialect) -> TextResult {
    if !text.contains('{') && !text.contains('}') && !text.contains('\\') {
        return TextResult { text: text.to_string(), problems: vec![], visited: vec![] };
    }
    let parsed = parse_text_in(text, dialect);
    let mut run = runner(resolver, dialect);
    let out = parsed.nodes.iter().map(|n| run.node(n)).collect::<Vec<_>>().join("");
    let mut problems: Vec<ExprProblem> = parsed.problems.into_iter().filter(|p| dialect.warnings || p.severity == "error").collect();
    problems.extend(run.problems);
    TextResult { text: if parsed.constructs > 0 { tidy(&out) } else { out }, problems, visited: run.visited }
}

/// `evaluateExpression` (evaluate.ts): one expression's value (event conditions): `Missing` plus problems
/// when it doesn't parse / evaluate
pub fn evaluate_expression(source: &str, resolver: &impl ExprResolver) -> (Value, Vec<ExprProblem>) {
    let (expr, problems) = parse_expression(source);
    let Some(expr) = expr else { return (Value::Missing, problems) };
    let (_, value, problems) = evaluate_parsed(&expr, resolver, &STORY);
    (value, problems)
}

/// a parsed expression's value; `false` (and the problem) when it can't be evaluated
pub fn evaluate_parsed(expr: &Expr, resolver: &impl ExprResolver, dialect: &Dialect) -> (bool, Value, Vec<ExprProblem>) {
    let mut run = runner(resolver, dialect);
    let (ok, value) = run.guarded(expr);
    (ok, value, run.problems)
}
