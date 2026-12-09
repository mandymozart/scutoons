//! Expressions in texts: ink's inline syntax, parsing, analysis, evaluation and registry.
//! Every span is a UTF-16 code-unit offset into the text (what JS strings and the creator's editor count): the
//! parser walks `&[u16]`, so positions are byte-exact with the TS `exprAt` diagnostics.
//!
//! The canonical cases live in server/schema/tables/expr.vectors.json (scripts/gen-expr-vectors.ts), run by the
//! test at the bottom of expr/tests.rs and by shared/content's expr-vectors test; the golden fixtures
//! (shared/content/test/fixtures/expr/*.json) assert parse/eval, errors and reads.

pub mod analyse;
pub mod evaluate;
pub mod json;
pub mod parse;
pub mod registry;
pub mod xr;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod xr_tests;

/// What one use of the language allows – one parser and one evaluator read it
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dialect {
    /// a text with `{…}` longer than this (UTF-16 units) isn't evaluated …
    pub text: usize,
    /// … and is then shown as it is, with a warning (else: shows nothing, an error)
    pub shows_overlong: bool,
    /// `{a|b}`, `{&…}`, `{~…}`, `{!…}`, `{$…}`
    pub lists: bool,
    /// functions and dotted names
    pub namespaces: bool,
    /// the text is Markdown source: only `\{` `\}` `\|` are escapes here, a printed value is escaped
    pub markdown: bool,
    /// an evaluated text also reports the parser's warnings
    pub warnings: bool,
}

/// the texts and conditions of a story
pub const STORY: Dialect = Dialect { text: limits::TEXT, shows_overlong: false, lists: true, namespaces: true, markdown: false, warnings: false };

/// the texts and rules of an XR experience: plain variables only
pub const XR: Dialect = Dialect { text: 50000, shows_overlong: true, lists: false, namespaces: false, markdown: true, warnings: true };

/// a prompt spore's text (MASTERS.md rule 6, #1177): plain variables only, printed as they are – no lists, no
/// functions, no dotted names; a name without a value is the caller's error (`crate::variables`)
pub const PROMPT: Dialect = Dialect { text: limits::TEXT, shows_overlong: false, lists: false, namespaces: false, markdown: false, warnings: false };

/// a condition spore's expression (#1199): OSCT's `when` – a bare expression (`hasKey && tries > 2`) that
/// decides whether an event goes on, read through `crate::variables::holds` with the same names a prompt
/// reads; plain variables only, like `PROMPT`
pub const CONDITION: Dialect = Dialect { text: limits::TEXT, shows_overlong: false, lists: false, namespaces: false, markdown: false, warnings: false };

/// `Span` (ast.ts): UTF-16 offsets, `end` exclusive
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

/// `ExprValue` (ast.ts): `Missing` is JS `undefined` – no value (a name the reader has no answer for)
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Missing,
    Text(String),
    Number(f64),
    Bool(bool),
}

/// `BinaryOp` (ast.ts)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinaryOp {
    Or,
    And,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Add,
    Sub,
    Mul,
    Div,
    Rem,
}

impl BinaryOp {
    pub const ALL: [BinaryOp; 13] = [
        BinaryOp::Or,
        BinaryOp::And,
        BinaryOp::Eq,
        BinaryOp::Ne,
        BinaryOp::Lt,
        BinaryOp::Le,
        BinaryOp::Gt,
        BinaryOp::Ge,
        BinaryOp::Add,
        BinaryOp::Sub,
        BinaryOp::Mul,
        BinaryOp::Div,
        BinaryOp::Rem,
    ];

    /// the op as ink writes it (`or` is normalized to `||` at parse time)
    pub fn as_str(self) -> &'static str {
        match self {
            BinaryOp::Or => "||",
            BinaryOp::And => "&&",
            BinaryOp::Eq => "==",
            BinaryOp::Ne => "!=",
            BinaryOp::Lt => "<",
            BinaryOp::Le => "<=",
            BinaryOp::Gt => ">",
            BinaryOp::Ge => ">=",
            BinaryOp::Add => "+",
            BinaryOp::Sub => "-",
            BinaryOp::Mul => "*",
            BinaryOp::Div => "/",
            BinaryOp::Rem => "%",
        }
    }
}

/// the `Expr` union (ast.ts); every node carries its source span
#[derive(Clone, Debug, PartialEq)]
pub struct Expr {
    pub span: Span,
    pub kind: ExprKind,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ExprKind {
    Num(f64),
    Str(String),
    Bool(bool),
    /// a name: `coins` (story variable) or `map.total` (a namespace's member)
    Name(Vec<String>),
    /// a registered function: `clock(t)`, `inventory.has("x")` (dotted name joined with `.`)
    Call { name: String, args: Vec<Expr> },
    Unary { op: UnaryOp, arg: Box<Expr> },
    Binary { op: BinaryOp, left: Box<Expr>, right: Box<Expr> },
}

/// the `unary` ops (ast.ts `'-' | '!'` – `not` normalizes to `!`)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnaryOp {
    Neg,
    Not,
}

impl UnaryOp {
    pub fn as_str(self) -> &'static str {
        match self {
            UnaryOp::Neg => "-",
            UnaryOp::Not => "!",
        }
    }
}

/// `ListKind` (ast.ts): ink's sequence kinds
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListKind {
    Sequence,
    Cycle,
    Shuffle,
    Once,
    ShuffleOnce,
    ShuffleStopping,
}

impl ListKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ListKind::Sequence => "sequence",
            ListKind::Cycle => "cycle",
            ListKind::Shuffle => "shuffle",
            ListKind::Once => "once",
            ListKind::ShuffleOnce => "shuffle-once",
            ListKind::ShuffleStopping => "shuffle-stopping",
        }
    }
}

/// `Content` (ast.ts): a run of text nodes (a branch of a conditional, an element of a list)
#[derive(Clone, Debug, PartialEq)]
pub struct Content {
    pub span: Span,
    pub nodes: Vec<TextNode>,
}

/// the `TextNode` union (ast.ts)
#[derive(Clone, Debug, PartialEq)]
pub struct TextNode {
    pub span: Span,
    pub kind: NodeKind,
}

#[derive(Clone, Debug, PartialEq)]
pub enum NodeKind {
    Text(String),
    /// `{x}`
    Print(Expr),
    /// `{cond: then|else}`
    Cond { cond: Expr, then: Content, otherwise: Option<Content> },
    /// `{a|b}`, `{&a|b}` … – `index` = the list's number in the text (document order, from 0)
    List { kind: ListKind, index: usize, items: Vec<Content> },
    /// a construct that didn't parse: renders nothing (its problem is in `problems`)
    Bad,
}

/// `ExprProblem` (ast.ts): a problem with a stable `code` (messages: exprMessage); `args` fill the message,
/// `suggestion` = "did you mean"
#[derive(Clone, Debug, PartialEq)]
pub struct ExprProblem {
    pub code: String,
    pub severity: &'static str,
    pub span: Span,
    pub args: Vec<String>,
    pub suggestion: Option<String>,
}

impl ExprProblem {
    pub fn error(code: &str, start: usize, end: usize, args: Option<Vec<String>>) -> ExprProblem {
        ExprProblem { code: code.to_string(), severity: "error", span: Span { start, end }, args: args.unwrap_or_default(), suggestion: None }
    }
}

/// `ParsedText` (ast.ts)
#[derive(Clone, Debug, PartialEq)]
pub struct ParsedText {
    pub nodes: Vec<TextNode>,
    pub problems: Vec<ExprProblem>,
    /// how many `{…}` constructs (nested ones included)
    pub constructs: usize,
    /// how many lists – their `index` runs 0 … lists-1
    pub lists: usize,
}

/// `EXPR_LIMITS` (ast.ts): per expression 500 characters, depth 32, 64 nodes; per text 50 constructs
pub mod limits {
    pub const LENGTH: usize = 500;
    pub const DEPTH: usize = 32;
    pub const NODES: usize = 64;
    pub const CONSTRUCTS: usize = 50;
    /// a text with `{…}` longer than this isn't evaluated
    pub const TEXT: usize = 10000;
    /// strings (values, results) are cut here
    pub const STRING: usize = 2000;
}

// ── UTF-16 helpers (JS strings count code units; every span and `charCodeAt` is in units) ─────────────────────

/// the source as UTF-16 code units – the parser's working form (indices = JS string offsets)
pub(crate) fn utf16(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// `text.length` (UTF-16 units)
pub(crate) fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}

/// `text.slice(0, n)` in UTF-16 units (a cut inside a surrogate pair comes back as U+FFFD – JS would keep the
/// lone half; a `String` can't hold one)
pub(crate) fn utf16_take(text: &str, n: usize) -> String {
    String::from_utf16_lossy(&utf16(text)[..utf16_len(text).min(n)])
}

/// the code point at UTF-16 offset `i` and its length in units (a lone surrogate reads as U+FFFD, length 1)
pub(crate) fn decode16(s: &[u16], i: usize) -> (char, usize) {
    let u = s[i];
    if (0xD800..0xDC00).contains(&u) && i + 1 < s.len() && (0xDC00..0xE000).contains(&s[i + 1]) {
        let c = 0x10000 + (((u as u32 - 0xD800) << 10) | (s[i + 1] as u32 - 0xDC00));
        (char::from_u32(c).unwrap_or('\u{FFFD}'), 2)
    } else {
        (char::from_u32(u as u32).unwrap_or('\u{FFFD}'), 1)
    }
}

// ── JS number printing (evaluate.ts showValue / String(number)) ─────────────────────────────────────────────

/// `String(number)` the JS way: the shortest round-trip decimal, plain notation for exponents −6 … 20,
/// `d[.d]e±x` outside (`1e+21`, `1e-7`); integral values print without a point, `-0` as `0`
pub fn js_number(value: f64) -> String {
    if !value.is_finite() {
        return if value.is_nan() { "NaN".to_string() } else if value < 0.0 { "-Infinity".to_string() } else { "Infinity".to_string() };
    }
    if value == 0.0 {
        return "0".to_string();
    }
    // Rust's `{:e}` is the shortest round-trip form as `<digits>e<exp>` – reuse its digit string
    let sci = format!("{value:e}");
    let (mantissa, exp) = sci.split_once('e').unwrap();
    let exp: i32 = exp.parse().unwrap();
    let negative = mantissa.starts_with('-');
    let digits: String = mantissa.chars().filter(|c| c.is_ascii_digit()).collect();
    let sign = if negative { "-" } else { "" };
    if (-6..21).contains(&exp) {
        let len = digits.len() as i32;
        if exp >= len - 1 {
            // point at or past the last digit: digits then zeros (1e3 → 1000)
            format!("{sign}{digits}{}", "0".repeat((exp - len + 1) as usize))
        } else if exp >= 0 {
            format!("{sign}{}.{}", &digits[..exp as usize + 1], &digits[exp as usize + 1..])
        } else {
            format!("{sign}0.{}{digits}", "0".repeat((-exp - 1) as usize))
        }
    } else {
        let rest = &digits[1..];
        if rest.is_empty() {
            format!("{sign}{}e{exp:+}", &digits[..1])
        } else {
            format!("{sign}{}.{rest}e{exp:+}", &digits[..1])
        }
    }
}

/// `Number.parseFloat(value.toPrecision(12))` (evaluate.ts): the float-noise cut – 12 significant digits, then back
pub(crate) fn precision12(value: f64) -> f64 {
    if value == 0.0 || !value.is_finite() {
        return value;
    }
    format!("{value:.11e}").parse().unwrap_or(value)
}

// ── the seeded hash / unit interval (evaluate.ts hash + unit) ────────────────────────────────────────────────

/// a 32-bit hash of a text (FNV-1a over UTF-16 units, `Math.imul`)
pub(crate) fn hash(text: &str) -> u32 {
    let mut h: i32 = 0x811c9dc5u32 as i32;
    for u in text.encode_utf16() {
        h = (h ^ u as i32).wrapping_mul(0x01000193);
    }
    h as u32
}

/// a number in [0, 1) from a key (mulberry32 step)
pub(crate) fn unit(key: &str) -> f64 {
    let mut t = hash(key).wrapping_add(0x6d2b79f5) as i32;
    t = (t ^ ((t as u32) >> 15) as i32).wrapping_mul(t | 1);
    t ^= t.wrapping_add((t ^ ((t as u32) >> 7) as i32).wrapping_mul(t | 61));
    (((t ^ ((t as u32) >> 14) as i32) as u32) as f64) / 4294967296.0
}
