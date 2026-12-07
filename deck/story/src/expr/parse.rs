//! Expressions in texts (@scutoons/content expr/parse.ts): a text is literal runs and `{…}` constructs – `{x}`
//! print, `{cond: a|b}` conditional, `{a|b}` / `{&…}` / `{~…}` / `{!…}` lists – parsed the way ink's InnerLogic
//! does: an explicit list mark (`& ~ ! $`) → a list; an expression followed by `:` → a conditional; two or more
//! `|`-separated elements → a sequence; otherwise the whole inside must be one expression → print. Expressions
//! are a Pratt parser with ink's operator table (`&& || and or` 1, comparisons 2, `+` 4, `-` 5, `*` 6, `/` 7,
//! `% mod` 8, prefix `- ! not`). Never panics: problems come back with codes and spans; bounded by `limits`.
//!
//! Everything is indexed in UTF-16 code units – the source is `utf16(text)` once and every span matches the TS.

use super::{decode16, limits as L, utf16, BinaryOp, Content, Dialect, Expr, ExprKind, ExprProblem, ListKind, NodeKind, ParsedText, Span, TextNode, UnaryOp, STORY};

/// the parse-time failure the TS throws as `{fail:true,…}` – here the `Err` of a `PResult`
#[derive(Debug)]
pub(crate) struct Fail {
    pub code: &'static str,
    pub start: usize,
    pub end: usize,
    pub args: Option<Vec<String>>,
}

type PResult<T> = Result<T, Fail>;

fn fail<T>(code: &'static str, start: usize, end: usize, args: Option<Vec<String>>) -> PResult<T> {
    Err(Fail { code, start, end, args })
}

impl Fail {
    /// `problemOf` (parse.ts): the Fail as an `ExprProblem`
    fn problem(&self) -> ExprProblem {
        ExprProblem::error(self.code, self.start, self.end, self.args.clone())
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
enum K {
    Num,
    Str,
    Id,
    Op,
    P,
    Eof,
}

/// `Tok` (parse.ts)
#[derive(Clone)]
struct Tok {
    k: K,
    v: String,
    start: usize,
    end: usize,
}

/// a single-quoted char as a code unit (`b'"'` is u8; the source is UTF-16)
const fn u(c: char) -> u16 {
    c as u16
}

const OPS2: [&str; 6] = ["==", "!=", "<=", ">=", "&&", "||"];
const WORD_OPS: [&str; 4] = ["and", "or", "not", "mod"];

/// `PREC` (parse.ts): ink's operator table
fn prec(op: &str) -> u8 {
    match op {
        "||" | "or" | "&&" | "and" => 1,
        "==" | "!=" | "<" | "<=" | ">" | ">=" => 2,
        "+" => 4,
        "-" => 5,
        "*" => 6,
        "/" => 7,
        "%" | "mod" => 8,
        _ => 0,
    }
}

/// `NORM` (parse.ts): the word forms normalize to the symbol ops
fn norm(op: &str) -> BinaryOp {
    match op {
        "or" | "||" => BinaryOp::Or,
        "and" | "&&" => BinaryOp::And,
        "==" => BinaryOp::Eq,
        "!=" => BinaryOp::Ne,
        "<" => BinaryOp::Lt,
        "<=" => BinaryOp::Le,
        ">" => BinaryOp::Gt,
        ">=" => BinaryOp::Ge,
        "+" => BinaryOp::Add,
        "-" => BinaryOp::Sub,
        "*" => BinaryOp::Mul,
        "/" => BinaryOp::Div,
        "mod" | "%" => BinaryOp::Rem,
        _ => unreachable!("norm({op})"),
    }
}

/// `ID`'s first char: `[\p{L}_]` – `is_alphabetic` is the Alphabetic property (⊋ \p{L}: it also takes Nl and
/// Other_Alphabetic; the divergence only shows for letter-number / combining-mark identifiers)
fn is_id_start(c: char) -> bool {
    c == '_' || c.is_alphabetic()
}

/// `ID`'s continuing char: `[\p{L}\p{N}_]` (`is_numeric` = \p{N} exactly)
fn is_id_char(c: char) -> bool {
    c == '_' || c.is_alphabetic() || c.is_numeric()
}

/// `WS = /[ \t\r\n]*\/` at `i`
fn skip_ws(s: &[u16], mut i: usize) -> usize {
    while i < s.len() && matches!(s[i], 0x20 | 0x09 | 0x0D | 0x0A) {
        i += 1;
    }
    i
}

/// `NUM = /\d+(?:\.\d+)?/` at `i` (JS `\d` is ASCII-only); the matched length in units (0 = no match)
fn match_num(s: &[u16], i: usize) -> usize {
    let mut j = i;
    while j < s.len() && (s[j] as u8 as char).is_ascii_digit() && s[j] < 128 {
        j += 1;
    }
    if j > i && j + 1 < s.len() && s[j] == u('.') && s[j + 1] < 128 && (s[j + 1] as u8 as char).is_ascii_digit() {
        j += 1;
        while j < s.len() && s[j] < 128 && (s[j] as u8 as char).is_ascii_digit() {
            j += 1;
        }
    }
    j - i
}

/// `ID` at `i` (unicode-aware: code points, not units); the matched length in units (0 = no match)
fn match_id(s: &[u16], i: usize) -> usize {
    if i >= s.len() {
        return 0;
    }
    let (c, n) = decode16(s, i);
    if !is_id_start(c) {
        return 0;
    }
    let mut j = i + n;
    while j < s.len() {
        let (c, n) = decode16(s, j);
        if !is_id_char(c) {
            break;
        }
        j += n;
    }
    j - i
}

fn slice(s: &[u16], start: usize, end: usize) -> String {
    String::from_utf16_lossy(&s[start..end])
}

/// `lex` (parse.ts): the next token at `i` (whitespace skipped); the lex errors (`single-equals`,
/// `unsupported-operator`, `unexpected-char`, `unterminated-string`) are Fails
fn lex(s: &[u16], i: usize) -> PResult<Tok> {
    let i = skip_ws(s, i);
    if i >= s.len() {
        return Ok(Tok { k: K::Eof, v: String::new(), start: i, end: i });
    }
    let n = match_num(s, i);
    if n > 0 {
        return Ok(Tok { k: K::Num, v: slice(s, i, i + n), start: i, end: i + n });
    }
    let n = match_id(s, i);
    if n > 0 {
        let mut end = i + n;
        // a dotted name: `map.total` – the dot only joins two identifiers, no spaces
        while s.get(end) == Some(&u('.')) {
            let m = match_id(s, end + 1);
            if m == 0 {
                break;
            }
            end += 1 + m;
        }
        let v = slice(s, i, end);
        return Ok(Tok { k: if WORD_OPS.contains(&v.as_str()) { K::Op } else { K::Id }, v, start: i, end });
    }
    let c = s[i];
    if c == u('"') {
        let mut v: Vec<u16> = Vec::new();
        let mut j = i + 1;
        while j < s.len() {
            let ch = s[j];
            if ch == u('"') {
                return Ok(Tok { k: K::Str, v: String::from_utf16_lossy(&v), start: i, end: j + 1 });
            }
            if ch == u('\\') && j + 1 < s.len() {
                j += 1;
                v.push(s[j]);
            } else {
                v.push(ch);
            }
            j += 1;
        }
        return fail("unterminated-string", i, s.len(), None);
    }
    if c < 128 && i + 1 < s.len() && s[i + 1] < 128 {
        let two: String = [c as u8 as char, s[i + 1] as u8 as char].iter().collect();
        if OPS2.contains(&two.as_str()) {
            return Ok(Tok { k: K::Op, v: two, start: i, end: i + 2 });
        }
    }
    if c < 128 && b"<>+-*/%!".contains(&(c as u8)) {
        return Ok(Tok { k: K::Op, v: (c as u8 as char).to_string(), start: i, end: i + 1 });
    }
    if c < 128 && b"(),:|}{".contains(&(c as u8)) {
        return Ok(Tok { k: K::P, v: (c as u8 as char).to_string(), start: i, end: i + 1 });
    }
    if c == u('=') {
        return fail("single-equals", i, i + 1, None);
    }
    if c == u('?') || c == u('^') {
        return fail("unsupported-operator", i, i + 1, Some(vec![(c as u8 as char).to_string()]));
    }
    let (ch, n) = decode16(s, i);
    fail("unexpected-char", i, i + n, Some(vec![ch.to_string()]))
}

/// the `peek` / `next` cursor pair (parse.ts's closures, as a small struct so the recursive fns can share it)
struct Cursor<'a> {
    s: &'a [u16],
    pos: usize,
    peeked: Option<Tok>,
    from: usize,
}

impl<'a> Cursor<'a> {
    fn peek(&mut self) -> PResult<&Tok> {
        if self.peeked.is_none() {
            self.peeked = Some(lex(self.s, self.pos)?);
        }
        Ok(self.peeked.as_ref().unwrap())
    }

    /// `next` (parse.ts): take the peeked token; the 500-character limit is measured from the expression's start
    fn next(&mut self) -> PResult<Tok> {
        let end = self.peek()?.end;
        if end - self.from > L::LENGTH {
            return fail("too-long", self.from, end, None);
        }
        self.pos = end;
        Ok(self.peeked.take().unwrap())
    }
}

/// `exprAt` (parse.ts): one expression starting at `start` (stops before the first token that can't continue it)
pub(crate) fn expr_at(s: &[u16], start: usize) -> PResult<(Expr, usize)> {
    let mut cur = Cursor { s, pos: start, peeked: None, from: skip_ws(s, start) };
    let mut count = 0usize;

    fn expr(cur: &mut Cursor, count: &mut usize, min: u8, d: usize) -> PResult<Expr> {
        if d > L::DEPTH {
            let t = cur.peek()?;
            return fail("too-deep", t.start, t.end, None);
        }
        let mut left = unary(cur, count, d)?;
        loop {
            let (p, v) = {
                let t = cur.peek()?;
                (if t.k == K::Op { prec(&t.v) } else { 0 }, t.v.clone())
            };
            if p == 0 || p <= min {
                return Ok(left);
            }
            cur.next()?;
            let right = expr(cur, count, p, d + 1)?;
            *count += 1;
            if *count > L::NODES {
                return fail("too-many-nodes", left.span.start, right.span.end, None);
            }
            left = Expr {
                span: Span { start: left.span.start, end: right.span.end },
                kind: ExprKind::Binary { op: norm(&v), left: Box::new(left), right: Box::new(right) },
            };
        }
    }

    fn unary(cur: &mut Cursor, count: &mut usize, d: usize) -> PResult<Expr> {
        let t = cur.peek()?;
        if t.k == K::Op && (t.v == "-" || t.v == "!" || t.v == "not") {
            if d + 1 > L::DEPTH {
                return fail("too-deep", t.start, t.end, None);
            }
            let t = cur.next()?;
            let arg = unary(cur, count, d + 1)?;
            *count += 1;
            if *count > L::NODES {
                return fail("too-many-nodes", t.start, arg.span.end, None);
            }
            return Ok(Expr {
                span: Span { start: t.start, end: arg.span.end },
                kind: ExprKind::Unary { op: if t.v == "-" { UnaryOp::Neg } else { UnaryOp::Not }, arg: Box::new(arg) },
            });
        }
        primary(cur, count, d)
    }

    fn primary(cur: &mut Cursor, count: &mut usize, d: usize) -> PResult<Expr> {
        let t = cur.next()?;
        match t.k {
            K::Num => {
                *count += 1;
                if *count > L::NODES {
                    return fail("too-many-nodes", t.start, t.end, None);
                }
                Ok(Expr { span: Span { start: t.start, end: t.end }, kind: ExprKind::Num(t.v.parse::<f64>().unwrap_or(f64::NAN)) })
            }
            K::Str => {
                *count += 1;
                if *count > L::NODES {
                    return fail("too-many-nodes", t.start, t.end, None);
                }
                Ok(Expr { span: Span { start: t.start, end: t.end }, kind: ExprKind::Str(t.v) })
            }
            K::Id => {
                if t.v == "true" || t.v == "false" {
                    *count += 1;
                    if *count > L::NODES {
                        return fail("too-many-nodes", t.start, t.end, None);
                    }
                    return Ok(Expr { span: Span { start: t.start, end: t.end }, kind: ExprKind::Bool(t.v == "true") });
                }
                let is_call = {
                    let p = cur.peek()?;
                    p.v == "(" && p.k == K::P
                };
                if is_call {
                    cur.next()?;
                    let mut args: Vec<Expr> = Vec::new();
                    let close_end;
                    let empty_call = {
                        let close = cur.peek()?;
                        close.k == K::P && close.v == ")"
                    };
                    if empty_call {
                        close_end = cur.next()?.end;
                    } else {
                        loop {
                            if d + 1 > L::DEPTH {
                                let t = cur.peek()?;
                                return fail("too-deep", t.start, t.end, None);
                            }
                            args.push(expr(cur, count, 0, d + 1)?);
                            let close = cur.next()?;
                            if close.k == K::P && close.v == "," {
                                continue;
                            }
                            if close.k == K::P && close.v == ")" {
                                close_end = close.end;
                                break;
                            }
                            return fail(
                                if close.k == K::Eof || close.k == K::P { "missing-paren" } else { "unexpected" },
                                close.start,
                                close.end,
                                Some(vec![slice(cur.s, close.start, close.end)]),
                            );
                        }
                    }
                    *count += 1;
                    if *count > L::NODES {
                        return fail("too-many-nodes", t.start, close_end, None);
                    }
                    return Ok(Expr { span: Span { start: t.start, end: close_end }, kind: ExprKind::Call { name: t.v, args } });
                }
                *count += 1;
                if *count > L::NODES {
                    return fail("too-many-nodes", t.start, t.end, None);
                }
                Ok(Expr { span: Span { start: t.start, end: t.end }, kind: ExprKind::Name(t.v.split('.').map(String::from).collect()) })
            }
            K::P if t.v == "(" => {
                if d + 1 > L::DEPTH {
                    let t = cur.peek()?;
                    return fail("too-deep", t.start, t.end, None);
                }
                let inner = expr(cur, count, 0, d + 1)?;
                let close = cur.next()?;
                if close.k != K::P || close.v != ")" {
                    return fail(
                        if close.k == K::Eof || close.k == K::P { "missing-paren" } else { "unexpected" },
                        close.start,
                        close.end,
                        Some(vec![slice(cur.s, close.start, close.end)]),
                    );
                }
                Ok(inner)
            }
            _ => {
                if t.k == K::Eof || (t.k == K::P && t.v != "{") {
                    fail("expected-value", t.start, t.end, None)
                } else {
                    fail("unexpected", t.start, t.end, Some(vec![slice(cur.s, t.start, t.end)]))
                }
            }
        }
    }

    let e = expr(&mut cur, &mut count, 0, 1)?;
    Ok((e, cur.pos))
}

/// `parseExpression` (parse.ts): a whole source as one expression (event conditions, the builder);
/// `expr` none when it doesn't parse
pub fn parse_expression(source: &str) -> (Option<Expr>, Vec<ExprProblem>) {
    let src = utf16(source);
    match expr_at(&src, 0) {
        Err(f) => (None, vec![f.problem()]),
        Ok((expr, end)) => match lex(&src, end) {
            Err(f) => (None, vec![f.problem()]),
            Ok(t) if t.k != K::Eof => (None, vec![ExprProblem::error("unexpected", t.start, t.end, Some(vec![slice(&src, t.start, t.end)]))]),
            _ => (Some(expr), vec![]),
        },
    }
}

/// `KINDS` (parse.ts): the list marks
fn list_kind(mark: &str) -> Option<ListKind> {
    Some(match mark {
        "$" => ListKind::Sequence,
        "&" => ListKind::Cycle,
        "~" => ListKind::Shuffle,
        "!" => ListKind::Once,
        "~!" | "!~" => ListKind::ShuffleOnce,
        "~$" | "$~" => ListKind::ShuffleStopping,
        _ => return None,
    })
}

/// `parseText` (parse.ts) – a struct for the shared cursor (`i`) and the counters the TS closures mutate
struct TextParser<'a> {
    s: &'a [u16],
    dialect: &'a Dialect,
    i: usize,
    problems: Vec<ExprProblem>,
    constructs: usize,
    lists: usize,
}

impl<'a> TextParser<'a> {
    /// the capped `problem` helper: at most 100 problems a text
    fn problem(&mut self, code: &str, start: usize, end: usize, args: Option<Vec<String>>, severity: &'static str) {
        if self.problems.len() < 100 {
            self.problems.push(ExprProblem { code: code.to_string(), severity, span: Span { start, end }, args: args.unwrap_or_default(), suggestion: None });
        }
    }

    /// `content` (parse.ts): literal text and constructs up to the end – or, inside a construct, up to its
    /// `|` / `}` (not consumed)
    fn content(&mut self, inside: bool, depth: usize) -> Content {
        let n = self.s.len();
        let start = self.i;
        let mut nodes: Vec<TextNode> = Vec::new();
        let mut buf: Vec<u16> = Vec::new();
        let mut from = self.i;
        macro_rules! flush {
            () => {
                if !buf.is_empty() {
                    nodes.push(TextNode { span: Span { start: from, end: self.i }, kind: NodeKind::Text(String::from_utf16_lossy(&buf)) });
                    buf.clear();
                }
            };
        }
        while self.i < n {
            let c = self.s[self.i];
            if buf.is_empty() {
                from = self.i;
            }
            if c == u('\\') {
                let next = self.s.get(self.i + 1).copied();
                if self.dialect.markdown && next.is_some_and(|c| c != u('{') && c != u('}') && c != u('|')) {
                    buf.push(c);
                }
                buf.push(next.unwrap_or(c));
                self.i += 2;
                if self.i > n {
                    self.i = n;
                }
            } else if c == u('{') {
                flush!();
                nodes.push(self.construct(depth));
            } else if c == u('}') && !inside {
                self.problem("stray-close", self.i, self.i + 1, None, "warning");
                buf.push(c);
                self.i += 1;
            } else if (c == u('}') || c == u('|')) && inside {
                break;
            } else {
                buf.push(c);
                self.i += 1;
            }
        }
        flush!();
        Content { span: Span { start, end: self.i }, nodes }
    }

    /// `items` (parse.ts): the elements of a list from `i`: `a|b|c}` – `closed` when its `}` was there
    /// (then consumed)
    fn items(&mut self, depth: usize) -> (Vec<Content>, bool) {
        let mut all = vec![self.content(true, depth + 1)];
        while self.s.get(self.i) == Some(&u('|')) {
            self.i += 1;
            all.push(self.content(true, depth + 1));
        }
        let closed = self.s.get(self.i) == Some(&u('}'));
        if closed {
            self.i += 1;
        }
        (all, closed)
    }

    /// `skipToClose` (parse.ts): past the `}` that closes the construct whose inside starts at `from`
    /// (n when there is none)
    fn skip_to_close(&self, from: usize) -> usize {
        let n = self.s.len();
        let mut level = 0u32;
        let mut j = from;
        while j < n {
            let c = self.s[j];
            if c == u('\\') {
                j += 1;
            } else if c == u('{') {
                level += 1;
            } else if c == u('}') {
                if level == 0 {
                    return j + 1;
                }
                level -= 1;
            }
            j += 1;
        }
        n
    }

    fn bad(&self, start: usize) -> TextNode {
        TextNode { span: Span { start, end: self.i }, kind: NodeKind::Bad }
    }

    /// `{x}`: the expression tried at the construct's start, when its `}` follows at `q` (then consumed)
    fn print(&mut self, s: usize, attempt: &Option<(Expr, usize)>, q: Option<usize>) -> Option<TextNode> {
        let ((expr, _), q) = (attempt.as_ref()?, q?);
        if self.s.get(q) != Some(&u('}')) {
            return None;
        }
        self.i = q + 1;
        Some(TextNode { span: Span { start: s, end: self.i }, kind: NodeKind::Print(expr.clone()) })
    }

    /// `construct` (parse.ts): one `{…}` at `i`
    fn construct(&mut self, depth: usize) -> TextNode {
        let s = self.i;
        let n = self.s.len();
        self.constructs += 1;
        if self.constructs > L::CONSTRUCTS {
            self.problem("too-many-constructs", s, n, Some(vec![L::CONSTRUCTS.to_string()]), "error");
            self.i = n;
            return self.bad(s);
        }
        if depth >= L::DEPTH {
            self.i = self.skip_to_close(s + 1);
            self.problem("too-deep", s, self.i, Some(vec![L::DEPTH.to_string()]), "error");
            return self.bad(s);
        }
        self.i = skip_ws(self.s, s + 1);
        if !self.dialect.lists && self.s.get(self.i).is_some_and(|&c| [u('!'), u('&'), u('~'), u('$')].contains(&c)) {
            self.i = self.skip_to_close(s + 1);
            self.problem("unsupported-list", s, self.i, None, "error");
            return self.bad(s);
        }
        let mut mark = String::new();
        while self.s.get(self.i).is_some_and(|&c| c < 128 && b"!&~$".contains(&(c as u8))) && mark.len() < 3 {
            mark.push(self.s[self.i] as u8 as char);
            self.i += 1;
        }
        if !mark.is_empty() {
            let kind = list_kind(&mark);
            let index = self.lists;
            self.lists += 1;
            let (items, closed) = self.items(depth);
            if !closed {
                self.problem("missing-close", s, n, None, "error");
                return self.bad(s);
            }
            let Some(kind) = kind else {
                self.problem("unsupported-list", s, s + 1 + mark.len(), Some(vec![mark]), "error");
                return self.bad(s);
            };
            return TextNode { span: Span { start: s, end: self.i }, kind: NodeKind::List { kind, index, items } };
        }
        let p = self.i;
        let mut attempt: Option<(Expr, usize)> = None;
        let mut failure: Option<Fail> = None;
        match expr_at(self.s, p) {
            Ok(a) => attempt = Some(a),
            Err(f) => failure = Some(f),
        }
        let q = attempt.as_ref().map(|(_, end)| skip_ws(self.s, *end));
        if let (Some((expr, _)), Some(q)) = (&attempt, q) {
            if self.s.get(q) == Some(&u(':')) {
                self.i = q + 1;
                let then = self.content(true, depth + 1);
                let mut otherwise: Option<Content> = None;
                if self.s.get(self.i) == Some(&u('|')) {
                    self.i += 1;
                    otherwise = Some(self.content(true, depth + 1));
                    if self.s.get(self.i) == Some(&u('|')) {
                        self.problem("conditional-too-many", self.i, self.i + 1, None, "error");
                        while self.s.get(self.i) == Some(&u('|')) {
                            self.i += 1;
                            self.content(true, depth + 1);
                        }
                        if self.s.get(self.i) == Some(&u('}')) {
                            self.i += 1;
                        } else {
                            self.problem("missing-close", s, n, None, "error");
                        }
                        return self.bad(s);
                    }
                }
                if self.s.get(self.i) != Some(&u('}')) {
                    self.problem("missing-close", s, n, None, "error");
                    return self.bad(s);
                }
                self.i += 1;
                let span = Span { start: s, end: self.i };
                return TextNode { span, kind: NodeKind::Cond { cond: expr.clone(), then, otherwise } };
            }
        }
        if !self.dialect.lists {
            // without lists a `|` inside quotes splits nothing: `{"a|b"}` prints
            if let Some(print) = self.print(s, &attempt, q) {
                return print;
            }
        }
        // a sequence when there are two or more elements – otherwise its parse is thrown away again
        let before = (self.problems.len(), self.constructs, self.lists);
        let index = self.lists;
        self.lists += 1;
        self.i = p;
        let (items, closed) = self.items(depth);
        let list = closed && items.len() >= 2;
        if list && self.dialect.lists {
            return TextNode { span: Span { start: s, end: self.i }, kind: NodeKind::List { kind: ListKind::Sequence, index, items } };
        }
        self.problems.truncate(before.0);
        self.constructs = before.1;
        self.lists = before.2;
        if list {
            self.problem("unsupported-list", s, self.i, None, "error");
            return self.bad(s);
        }
        if let Some(print) = self.print(s, &attempt, q) {
            return print;
        }
        if !closed {
            self.problem("missing-close", s, n, None, "error");
        } else if slice(self.s, s + 1, self.i - 1).trim().is_empty() {
            self.problem("empty-braces", s, self.i, None, "error");
        } else if let Some(f) = &failure {
            self.problem(f.code, f.start, f.end, f.args.clone(), "error");
        } else {
            // `lex(text, q)` – q is always `Some` here (a failed attempt fills `failure`), but the TS -1
            // fallback scans from 0, which `0` reproduces
            match lex(self.s, q.unwrap_or(0)) {
                Ok(t) => self.problem("unexpected", t.start, t.end, Some(vec![slice(self.s, t.start, t.end)]), "error"),
                Err(e) => self.problem(e.code, e.start, e.end, e.args.clone(), "error"),
            }
        }
        self.bad(s)
    }
}

/// `parseText` (parse.ts): a text → its literal runs and `{…}` constructs (escapes: `\{` `\}` `\|` `\\` –
/// a backslash keeps the next character)
pub fn parse_text(input: &str) -> ParsedText {
    parse_text_in(input, &STORY)
}

/// `parse_text` in a dialect
pub fn parse_text_in(input: &str, dialect: &Dialect) -> ParsedText {
    let s = utf16(input);
    let n = s.len();
    let mut t = TextParser { s: &s, dialect, i: 0, problems: vec![], constructs: 0, lists: 0 };
    if n > dialect.text && input.contains('{') {
        t.problem("text-too-long", 0, n, Some(vec![dialect.text.to_string()]), if dialect.shows_overlong { "warning" } else { "error" });
        let kind = if dialect.shows_overlong { NodeKind::Text(input.to_string()) } else { NodeKind::Bad };
        return ParsedText { nodes: vec![TextNode { span: Span { start: 0, end: n }, kind }], problems: t.problems, constructs: 0, lists: 0 };
    }
    let top = t.content(false, 0);
    ParsedText { nodes: top.nodes, problems: t.problems, constructs: t.constructs, lists: t.lists }
}
