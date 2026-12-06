//! Expressions in texts (@scutoons/content expr/registry.ts): THE registry – every function a text can call and
//! every name a reader resolver answers. Functions are defined here only (owner 2026-10-06: no author-defined
//! functions); the builder lists them, the analyser, the evaluator and the server check read them.
//!
//! Locale notes (documented divergences, std-only): `upper` / `lower` / `capitalize` use Unicode case mapping,
//! not the language's `toLocale*` (Turkish dotted i and friends would differ); `number` formats the `de` and `en`
//! grouping/decimal styles and takes the `en` style for any other language, where `Intl.NumberFormat` has a
//! locale for it.

use super::{unit, utf16, utf16_len, Value};

/// `ExprType` (registry.ts)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExprType {
    Number,
    String,
    Boolean,
    Any,
}

impl ExprType {
    pub fn as_str(self) -> &'static str {
        match self {
            ExprType::Number => "number",
            ExprType::String => "string",
            ExprType::Boolean => "boolean",
            ExprType::Any => "any",
        }
    }
}

/// `ExprParam` (registry.ts)
#[derive(Clone, Copy, Debug)]
pub struct ExprParam {
    pub name: &'static str,
    pub ty: ExprType,
}

/// `ExprText` (registry.ts): a de/en pair
#[derive(Clone, Copy, Debug)]
pub struct ExprText {
    pub de: &'static str,
    pub en: &'static str,
}

/// `ExprFunction` (registry.ts)
#[derive(Clone, Copy, Debug)]
pub struct ExprFunction {
    pub name: &'static str,
    pub params: &'static [ExprParam],
    /// the last parameter repeats (`min(a, b, c)`)
    pub variadic: bool,
    pub result: ExprType,
    /// reads the reader's state: answered by the resolver's `call`, not by `impl_for`
    pub state: bool,
    pub description: ExprText,
    pub example: &'static str,
}

/// `ExprMember` (registry.ts): a value (`map.total`) or a function (`inventory.has("x")`)
#[derive(Clone, Copy, Debug)]
pub struct ExprMember {
    /// the member's name inside its namespace (`total` of `map.total`)
    pub name: &'static str,
    pub kind: MemberKind,
    pub ty: ExprType,
    /// `None` on values and on functions without declared params (TS `params?`; the golden export emits `[]`)
    pub params: Option<&'static [ExprParam]>,
    pub description: ExprText,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemberKind {
    Value,
    Function,
}

/// `ExprNamespace` (registry.ts)
#[derive(Clone, Copy, Debug)]
pub struct ExprNamespace {
    pub name: &'static str,
    pub description: ExprText,
    pub members: &'static [ExprMember],
}

const fn n(name: &'static str) -> ExprParam {
    ExprParam { name, ty: ExprType::Number }
}
const fn s(name: &'static str) -> ExprParam {
    ExprParam { name, ty: ExprType::String }
}
const fn a(name: &'static str) -> ExprParam {
    ExprParam { name, ty: ExprType::Any }
}

/// `EXPR_FUNCTIONS` (registry.ts)
pub static EXPR_FUNCTIONS: &[ExprFunction] = &[
    ExprFunction { name: "clock", params: &[n("minutes")], variadic: false, result: ExprType::String, state: false, description: ExprText { de: "Minuten seit Mitternacht als Uhrzeit", en: "Minutes since midnight as a time of day" }, example: "{clock(330)} → 5:30" },
    ExprFunction { name: "upper", params: &[a("text")], variadic: false, result: ExprType::String, state: false, description: ExprText { de: "In Großbuchstaben", en: "In capital letters" }, example: "{upper(\"hey\")} → HEY" },
    ExprFunction { name: "lower", params: &[a("text")], variadic: false, result: ExprType::String, state: false, description: ExprText { de: "In Kleinbuchstaben", en: "In small letters" }, example: "{lower(\"HEY\")} → hey" },
    ExprFunction { name: "capitalize", params: &[a("text")], variadic: false, result: ExprType::String, state: false, description: ExprText { de: "Erster Buchstabe groß", en: "First letter capital" }, example: "{capitalize(reader.name)} → Mia" },
    ExprFunction { name: "number", params: &[n("value")], variadic: false, result: ExprType::String, state: false, description: ExprText { de: "Zahl im Format der Textsprache", en: "A number in the text language’s format" }, example: "{number(1234.5)} → 1,234.5 (en) / 1.234,5 (de)" },
    ExprFunction { name: "min", params: &[n("a"), n("b")], variadic: true, result: ExprType::Number, state: false, description: ExprText { de: "Die kleinste Zahl", en: "The smallest number" }, example: "{min(coins, 10)}" },
    ExprFunction { name: "max", params: &[n("a"), n("b")], variadic: true, result: ExprType::Number, state: false, description: ExprText { de: "Die größte Zahl", en: "The largest number" }, example: "{max(0, coins - 5)}" },
    ExprFunction { name: "round", params: &[n("value")], variadic: false, result: ExprType::Number, state: false, description: ExprText { de: "Gerundet auf eine ganze Zahl", en: "Rounded to a whole number" }, example: "{round(2.5)} → 3" },
    ExprFunction { name: "floor", params: &[n("value")], variadic: false, result: ExprType::Number, state: false, description: ExprText { de: "Abgerundet auf eine ganze Zahl", en: "Rounded down to a whole number" }, example: "{floor(minutes / 60)}" },
    ExprFunction { name: "random", params: &[n("min"), n("max")], variadic: false, result: ExprType::Number, state: false, description: ExprText { de: "Eine ganze Zufallszahl von min bis max – je Leser und Text fest", en: "A whole random number from min to max – fixed per reader and text" }, example: "{random(1, 6)}" },
    ExprFunction { name: "has", params: &[s("item")], variadic: false, result: ExprType::Boolean, state: true, description: ExprText { de: "Hat der Leser das Item?", en: "Does the reader have the item?" }, example: "{has(\"cucumber\"): You smell of cucumber.}" },
    ExprFunction { name: "count_of", params: &[s("item")], variadic: false, result: ExprType::Number, state: true, description: ExprText { de: "Wie viele des Items der Leser hat", en: "How many of the item the reader has" }, example: "{count_of(\"coin\")} coins" },
    ExprFunction { name: "read_chapter", params: &[n("chapter")], variadic: false, result: ExprType::Boolean, state: true, description: ExprText { de: "Hat der Leser das Kapitel gelesen?", en: "Has the reader read the chapter?" }, example: "{read_chapter(2): Remember the lake?}" },
    ExprFunction { name: "resolved", params: &[s("event")], variadic: false, result: ExprType::Boolean, state: true, description: ExprText { de: "Ist das Ereignis schon passiert?", en: "Has the event happened yet?" }, example: "{resolved(event): Welcome back.}" },
    ExprFunction { name: "count", params: &[s("event")], variadic: false, result: ExprType::Number, state: true, description: ExprText { de: "Wie oft das Ereignis passiert ist", en: "How often the event has happened" }, example: "{count(event)} times" },
];

const fn v(name: &'static str, ty: ExprType, de: &'static str, en: &'static str) -> ExprMember {
    ExprMember { name, kind: MemberKind::Value, ty, params: None, description: ExprText { de, en } }
}
const fn f(name: &'static str, params: &'static [ExprParam], ty: ExprType, de: &'static str, en: &'static str) -> ExprMember {
    ExprMember { name, kind: MemberKind::Function, ty, params: Some(params), description: ExprText { de, en } }
}

/// `EXPR_NAMESPACES` (registry.ts): the reader state a text can read (EXPRESSIONS.md §2) – never email, codes,
/// account ids or anything about other readers
pub static EXPR_NAMESPACES: &[ExprNamespace] = &[
    ExprNamespace {
        name: "reader",
        description: ExprText { de: "Der Leser", en: "The reader" },
        members: &[
            v("name", ExprType::String, "Name des Lesers (askText, SCUTOONS-weit)", "The reader’s name (askText, SCUTOONS-wide)"),
            v("signedIn", ExprType::Boolean, "Angemeldet?", "Signed in?"),
            v("member", ExprType::Boolean, "Mitglied?", "A member?"),
            v("memberDays", ExprType::Number, "Tage als Mitglied", "Days as a member"),
            v("since", ExprType::String, "Mitglied seit (Datum)", "Member since (date)"),
            v("gifts", ExprType::Number, "Erhaltene Geschenke", "Gifts received"),
            v("language", ExprType::String, "Lesesprache", "Reading language"),
            v("daysSinceStart", ExprType::Number, "Tage seit dem ersten Lesen", "Days since first reading"),
        ],
    },
    ExprNamespace {
        name: "read",
        description: ExprText { de: "Lesefortschritt", en: "Reading progress" },
        members: &[
            f("chapter", &[n("chapter")], ExprType::Boolean, "Kapitel gelesen?", "Chapter read?"),
            v("chapters", ExprType::Number, "Gelesene Kapitel", "Chapters read"),
            v("finished", ExprType::Boolean, "Toon zu Ende gelesen?", "Toon read to the end?"),
            f("position", &[n("chapter")], ExprType::Number, "Wie weit im Kapitel (Slice)", "How far into the chapter (slice)"),
        ],
    },
    ExprNamespace {
        name: "inventory",
        description: ExprText { de: "Inventar", en: "Inventory" },
        members: &[
            f("has", &[s("item")], ExprType::Boolean, "Hat das Item?", "Has the item?"),
            f("count", &[s("item")], ExprType::Number, "Anzahl des Items", "Count of the item"),
            v("items", ExprType::Number, "Anzahl verschiedener Items", "Number of different items"),
            f("edition", &[s("item")], ExprType::Number, "Editionsnummer des Items", "The item’s edition number"),
        ],
    },
    ExprNamespace {
        name: "avatar",
        description: ExprText { de: "Avatar", en: "Avatar" },
        members: &[
            v("character", ExprType::String, "Gewählte Figur", "Chosen character"),
            v("look", ExprType::String, "Aktueller Look", "Current look"),
            f("wears", &[s("item")], ExprType::Boolean, "Trägt das Item?", "Wears the item?"),
            v("unlocked", ExprType::Number, "Freigeschaltete Figuren", "Unlocked characters"),
        ],
    },
    ExprNamespace {
        name: "stats",
        description: ExprText { de: "Werte", en: "Stats" },
        members: &[v("testo", ExprType::Number, "Testo", "Testo"), v("appetite", ExprType::Number, "Appetit", "Appetite")],
    },
    ExprNamespace {
        name: "effects",
        description: ExprText { de: "Wirkungen", en: "Effects" },
        members: &[f("active", &[s("effect")], ExprType::Boolean, "Wirkung aktiv?", "Effect active?"), v("count", ExprType::Number, "Aktive Wirkungen", "Active effects")],
    },
    ExprNamespace {
        name: "map",
        description: ExprText { de: "Karte", en: "Map" },
        members: &[
            v("unlocked", ExprType::Number, "Freigeschaltete Orte", "Unlocked places"),
            v("seen", ExprType::Number, "Gesehene Orte", "Places seen"),
            v("total", ExprType::Number, "Orte insgesamt", "Places in total"),
            f("place", &[s("place")], ExprType::Boolean, "Ort freigeschaltet?", "Place unlocked?"),
            v("here", ExprType::String, "Aktueller Ort", "Current place"),
        ],
    },
    ExprNamespace {
        name: "now",
        description: ExprText { de: "Jetzt (Leserzeit)", en: "Now (reader’s time)" },
        members: &[
            v("hour", ExprType::Number, "Stunde 0–23", "Hour 0–23"),
            v("weekday", ExprType::Number, "Wochentag 1 (Mo) – 7 (So)", "Weekday 1 (Mon) – 7 (Sun)"),
            v("night", ExprType::Boolean, "Nacht?", "Night?"),
            v("date", ExprType::String, "Datum JJJJ-MM-TT", "Date YYYY-MM-DD"),
        ],
    },
];

/// `clock` (registry.ts): minutes since midnight as a clock: 330 → "5:30", 1445 → "0:05"
/// (as vn-script formatClock)
fn clock(minutes: f64) -> String {
    // Math.round (half up, via js_round) and the wrap in f64 space – |minutes| ≥ 9.2e18 doesn't saturate
    let m = ((js_round(minutes) % 1440.0) + 1440.0) % 1440.0;
    format!("{}:{:02}", (m / 60.0).floor() as i64, (m % 60.0) as i64)
}

/// `ExprImplContext` (registry.ts): the impl's helpers – the language, the per-call-site seeded `random`, the
/// ink printing `show`
pub struct ImplContext<'a> {
    pub language: &'a str,
    /// the `${seed}:${call-start}` key the TS builds in `runner` (`unit` in evaluate.ts)
    pub seed: &'a str,
    pub at: usize,
    /// `showValue` (evaluate.ts) as a function pointer – impls show values
    pub show: fn(&Value) -> String,
}

impl ImplContext<'_> {
    /// `ctx.random()`: a number in [0, 1) – fixed per resolver seed and call site
    pub fn random(&self) -> f64 {
        unit(&format!("{}:{}", self.seed, self.at))
    }
}

/// `ExprImpl` (registry.ts): the pure functions' implementations – `Missing` = can't use these arguments
pub type ExprImpl = fn(&[Value], &ImplContext) -> Value;

/// `num` (registry.ts): a number arg (a boolean counts as 1 / 0)
fn num(x: &Value) -> Option<f64> {
    match x {
        Value::Number(v) => Some(*v),
        Value::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
        _ => None,
    }
}

/// `nums` (registry.ts): all args as numbers, `None` when none or any isn't one
fn nums(args: &[Value]) -> Option<Vec<f64>> {
    if args.is_empty() {
        return None;
    }
    args.iter().map(num).collect()
}

/// `Intl.NumberFormat(language)` for the text languages: `de` groups `.` / decimal `,`, everything else takes
/// the `en` style (documented divergence – the TS has a real locale for every BCP 47 tag). Max 3 fraction
/// digits, trailing zeros trimmed, groups of three. Gaps vs `Intl.NumberFormat` (documented): `format!("{:.3}")`
/// rounds half-to-even where `Intl` uses halfExpand; |v| ≥ 1e21 prints the full digits instead of exponential;
/// ±Infinity/NaN print Rust's `inf`/`NaN`, not `Intl`'s `∞`/local form.
fn intl_number(language: &str, value: f64) -> String {
    let (group, decimal) = if language.split('-').next() == Some("de") { ('.', ',') } else { (',', '.') };
    let mut s = format!("{value:.3}");
    let negative = s.starts_with('-');
    if negative {
        s.remove(0);
    }
    let (int, frac) = match s.split_once('.') {
        Some((i, f)) => (i.to_string(), f.trim_end_matches('0')),
        None => (s, ""),
    };
    let mut grouped = String::new();
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            grouped.push(group);
        }
        grouped.push(c);
    }
    let mut out = String::new();
    if negative {
        out.push('-');
    }
    out.push_str(&grouped);
    if !frac.is_empty() {
        out.push(decimal);
        out.push_str(frac);
    }
    out
}

/// `Math.round` the JS way: half up (towards +∞, `-2.5` → `-2`), unlike `f64::round` (half away from zero)
fn js_round(x: f64) -> f64 {
    let r = (x + 0.5).floor();
    // Math.round(-0.5 … 0) keeps -0; the display side prints "0" either way
    if r == 0.0 && x < 0.0 { -0.0 } else { r }
}

fn impl_clock(args: &[Value], _c: &ImplContext) -> Value {
    match num(args.first().unwrap_or(&Value::Missing)) {
        Some(t) => Value::Text(clock(t)),
        None => Value::Missing,
    }
}
fn impl_upper(args: &[Value], c: &ImplContext) -> Value {
    let _ = c.language;
    Value::Text((c.show)(args.first().unwrap_or(&Value::Missing)).to_uppercase())
}
fn impl_lower(args: &[Value], c: &ImplContext) -> Value {
    let _ = c.language;
    Value::Text((c.show)(args.first().unwrap_or(&Value::Missing)).to_lowercase())
}
fn impl_capitalize(args: &[Value], c: &ImplContext) -> Value {
    let t = (c.show)(args.first().unwrap_or(&Value::Missing));
    // `String.fromCodePoint(t.codePointAt(0) ?? 32).trim()` – the first code point, trimmed (a leading space
    // leaves the text untouched because the trimmed first is empty and `t.slice(0)` is the whole text)
    let first: String = t.chars().next().unwrap_or(' ').to_string().trim().to_string();
    let upper: String = first.chars().flat_map(char::to_uppercase).collect();
    // `+ t.slice(first.length)` – the tail after the (trimmed) first code point's UTF-16 length
    Value::Text(upper + &String::from_utf16_lossy(&utf16(&t)[utf16_len(&first)..]))
}
fn impl_number(args: &[Value], c: &ImplContext) -> Value {
    match num(args.first().unwrap_or(&Value::Missing)) {
        Some(value) => Value::Text(intl_number(c.language, value)),
        None => Value::Missing,
    }
}
fn impl_min(args: &[Value], _c: &ImplContext) -> Value {
    match nums(args) {
        Some(all) => Value::Number(all.iter().copied().fold(f64::INFINITY, f64::min)),
        None => Value::Missing,
    }
}
fn impl_max(args: &[Value], _c: &ImplContext) -> Value {
    match nums(args) {
        Some(all) => Value::Number(all.iter().copied().fold(f64::NEG_INFINITY, f64::max)),
        None => Value::Missing,
    }
}
fn impl_round(args: &[Value], _c: &ImplContext) -> Value {
    match num(args.first().unwrap_or(&Value::Missing)) {
        Some(x) => Value::Number(js_round(x)),
        None => Value::Missing,
    }
}
fn impl_floor(args: &[Value], _c: &ImplContext) -> Value {
    match num(args.first().unwrap_or(&Value::Missing)) {
        Some(x) => Value::Number(x.floor()),
        None => Value::Missing,
    }
}
fn impl_random(args: &[Value], c: &ImplContext) -> Value {
    let Some(all) = nums(args) else { return Value::Missing };
    // a single arg leaves all[1] undefined in the TS: min/max with it is NaN → can't use these arguments
    if all.len() < 2 {
        return Value::Missing;
    }
    let lo = all[0].min(all[1]).ceil();
    let hi = all[0].max(all[1]).floor();
    if hi < lo {
        return Value::Missing;
    }
    Value::Number(lo + (c.random() * (hi - lo + 1.0)).floor())
}

/// `EXPR_IMPLS` (registry.ts): the pure functions' implementations (`Object.hasOwn(EXPR_IMPLS, name)` in
/// evaluate.ts – a state function is answered by the reader's resolver instead)
pub fn impl_for(name: &str) -> Option<ExprImpl> {
    Some(match name {
        "clock" => impl_clock,
        "upper" => impl_upper,
        "lower" => impl_lower,
        "capitalize" => impl_capitalize,
        "number" => impl_number,
        "min" => impl_min,
        "max" => impl_max,
        "round" => impl_round,
        "floor" => impl_floor,
        "random" => impl_random,
        _ => return None,
    })
}

