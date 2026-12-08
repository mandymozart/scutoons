//! A stored JSON value whose object keys keep their document order – serde_json's own `Map` sorts keys, but the
//! locale maps' key order is stored data (a document's locales in their stored order) and a merged document's key
//! order is what the TS / PHP writers produced. Only what the neutral-document port needs: parse, the
//! `JSON.stringify` form, ordered object access and `deepEqual` (@scutoons/content paths.ts).

use serde::de::{self, MapAccess, SeqAccess, Visitor};
use serde::Deserialize;
use serde_json::Number;
use std::fmt;

/// a JSON value; objects are their entries in document order (a stored order is kept, never sorted)
#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Number(Number),
    String(String),
    Array(Vec<Json>),
    Object(Vec<(String, Json)>),
}

impl Json {
    /// the parsed JSON text, object keys in document order
    pub fn parse(text: &str) -> Result<Json, String> {
        serde_json::from_str(text).map_err(|why| why.to_string())
    }

    pub fn is_object(&self) -> bool {
        matches!(self, Json::Object(_))
    }

    /// the object's entries in their order (anything else: none)
    pub fn entries(&self) -> Option<&[(String, Json)]> {
        match self {
            Json::Object(entries) => Some(entries),
            _ => None,
        }
    }

    /// the object's value at `key` (anything else: none)
    pub fn get(&self, key: &str) -> Option<&Json> {
        self.entries()?.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    /// `Object.hasOwn` on the object (anything else: false)
    pub fn has(&self, key: &str) -> bool {
        self.get(key).is_some()
    }

    /// `obj[key] = value`: an existing key keeps its place, a new one goes last (JS object semantics)
    pub fn set(&mut self, key: &str, value: Json) {
        if let Json::Object(entries) = self {
            set(entries, key, value);
        }
    }

    /// `delete obj[key]`
    pub fn remove(&mut self, key: &str) {
        if let Json::Object(entries) = self {
            entries.retain(|(k, _)| k != key);
        }
    }

    /// the number as f64 (a stored integer reads as f64 like JS; anything else: none)
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Json::Number(number) => number.as_f64(),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::String(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[Json]> {
        match self {
            Json::Array(items) => Some(items),
            _ => None,
        }
    }

    /// the strings of a JSON string list (anything else skipped), `[]` when it is no list
    pub fn strings(&self) -> Vec<String> {
        self.as_array().map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect()).unwrap_or_default()
    }

    fn write(&self, out: &mut String) {
        match self {
            Json::Null => out.push_str("null"),
            Json::Bool(true) => out.push_str("true"),
            Json::Bool(false) => out.push_str("false"),
            Json::Number(number) => write_number(number, out),
            Json::String(text) => write_string(text, out),
            Json::Array(items) => {
                out.push('[');
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    item.write(out);
                }
                out.push(']');
            }
            Json::Object(entries) => {
                out.push('{');
                for (i, (key, value)) in entries.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    write_string(key, out);
                    out.push(':');
                    value.write(out);
                }
                out.push('}');
            }
        }
    }
}

/// a path segment (@scutoons/content paths.ts `Path = (string | number)[]`): an object key or an array index
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Seg {
    Key(String),
    Index(usize),
}

impl From<&str> for Seg {
    fn from(key: &str) -> Seg {
        Seg::Key(key.to_string())
    }
}

impl From<String> for Seg {
    fn from(key: String) -> Seg {
        Seg::Key(key)
    }
}

impl From<usize> for Seg {
    fn from(index: usize) -> Seg {
        Seg::Index(index)
    }
}

/**
 * `getAt` (@scutoons/content paths.ts): the value at `path`, `None` where a step hits `null` / a missing key / an
 * index out of range. A key segment on an array resolves the JS way (`array["0"]` is the element), an index segment
 * on an object reads the key of its text (`object[0]` → `object["0"]`); anything else is absent.
 *
 * Known JS-quirk divergences (the TS `node[key]` does live property access, the port does not): scalar indexing –
 * `"abc"[0]` is `"a"` in JS, `None` here; an array's pseudo-properties – `array["length"]` is a number in JS,
 * absent here (as is `"abc"["length"]`); a non-index key text on an array that JS still resolves – `array["-1"]` /
 * `array["01"]` are `undefined` in JS too, so only `"length"` and friends differ.
 */
pub fn get_at<'a>(value: &'a Json, path: &[Seg]) -> Option<&'a Json> {
    let mut node = value;
    for seg in path {
        node = match (node, seg) {
            (Json::Null, _) => return None,
            (Json::Object(entries), Seg::Key(key)) => entries.iter().find(|(k, _)| k == key).map(|(_, v)| v)?,
            (Json::Object(entries), Seg::Index(index)) => entries.iter().find(|(k, _)| k == &index.to_string()).map(|(_, v)| v)?,
            (Json::Array(items), Seg::Index(index)) => items.get(*index)?,
            (Json::Array(items), Seg::Key(key)) => {
                // JS array["0"] is the element; anything else ("x", "00", "length") is not an index property here
                let index = key.parse::<usize>().ok().filter(|i| i.to_string() == *key);
                items.get(index?)?
            }
            _ => return None,
        };
    }
    Some(node)
}

/// the object's entries as a mutable list (anything else: none)
pub fn entries_mut(value: &mut Json) -> Option<&mut Vec<(String, Json)>> {
    match value {
        Json::Object(entries) => Some(entries),
        _ => None,
    }
}

/// `entries[key] = value` keeping the JS order semantics (replace in place, else append)
pub fn set(entries: &mut Vec<(String, Json)>, key: &str, value: Json) {
    if let Some(slot) = entries.iter_mut().find(|(k, _)| k == key) {
        slot.1 = value;
    } else {
        entries.push((key.to_string(), value));
    }
}

fn write_number(number: &Number, out: &mut String) {
    if let Some(i) = number.as_i64() {
        out.push_str(&i.to_string());
    } else if let Some(u) = number.as_u64() {
        out.push_str(&u.to_string());
    } else if let Some(f) = number.as_f64() {
        if f.is_finite() && f.fract() == 0.0 && f.abs() < 9_007_199_254_740_992.0 {
            out.push_str(&(f as i64).to_string());
        } else {
            out.push_str(&f.to_string());
        }
    }
}

/// `JSON.stringify` string escaping: the short escapes, `\u00xx` for the other controls, the rest raw
fn write_string(text: &str, out: &mut String) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{9}' => out.push_str("\\t"),
            '\u{a}' => out.push_str("\\n"),
            '\u{c}' => out.push_str("\\f"),
            '\u{d}' => out.push_str("\\r"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

/// `deepEqual` (@scutoons/content paths.ts): same shape and values; object key order does not count, `1` equals `1.0`
pub fn deep_equal(a: &Json, b: &Json) -> bool {
    match (a, b) {
        (Json::Null, Json::Null) => true,
        (Json::Bool(x), Json::Bool(y)) => x == y,
        (Json::Number(x), Json::Number(y)) => x.as_f64() == y.as_f64(),
        (Json::String(x), Json::String(y)) => x == y,
        (Json::Array(x), Json::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(v, w)| deep_equal(v, w)),
        (Json::Object(x), Json::Object(y)) => {
            x.len() == y.len()
                && x.iter().all(|(key, value)| y.iter().find(|(k, _)| k == key).is_some_and(|(_, other)| deep_equal(value, other)))
        }
        _ => false,
    }
}

/// the `JSON.stringify` form (compact; an integral number writes without the `.0`, like JS) – `to_string()`
impl fmt::Display for Json {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut out = String::new();
        self.write(&mut out);
        f.write_str(&out)
    }
}

impl<'de> Deserialize<'de> for Json {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Json, D::Error> {
        deserializer.deserialize_any(JsonVisitor)
    }
}

struct JsonVisitor;

impl<'de> Visitor<'de> for JsonVisitor {
    type Value = Json;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("a JSON value")
    }

    fn visit_bool<E>(self, v: bool) -> Result<Json, E> {
        Ok(Json::Bool(v))
    }

    fn visit_i64<E>(self, v: i64) -> Result<Json, E> {
        Ok(Json::Number(v.into()))
    }

    fn visit_u64<E>(self, v: u64) -> Result<Json, E> {
        Ok(Json::Number(v.into()))
    }

    fn visit_f64<E>(self, v: f64) -> Result<Json, E> {
        Ok(Json::Number(Number::from_f64(v).unwrap_or(Number::from(0))))
    }

    fn visit_str<E: de::Error>(self, v: &str) -> Result<Json, E> {
        Ok(Json::String(v.to_string()))
    }

    fn visit_string<E>(self, v: String) -> Result<Json, E> {
        Ok(Json::String(v))
    }

    fn visit_none<E>(self) -> Result<Json, E> {
        Ok(Json::Null)
    }

    fn visit_unit<E>(self) -> Result<Json, E> {
        Ok(Json::Null)
    }

    fn visit_some<D: serde::Deserializer<'de>>(self, d: D) -> Result<Json, D::Error> {
        Json::deserialize(d)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Json, A::Error> {
        let mut items = Vec::new();
        while let Some(item) = seq.next_element()? {
            items.push(item);
        }
        Ok(Json::Array(items))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Json, A::Error> {
        let mut entries: Vec<(String, Json)> = Vec::new();
        // a repeated key: JSON.parse keeps the last value in the first position
        while let Some((key, value)) = map.next_entry::<String, Json>()? {
            set(&mut entries, &key, value);
        }
        Ok(Json::Object(entries))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_object_order_and_stringify_form_are_the_documents() {
        let doc = Json::parse(r#"{"b":1,"a":{"de":"x","en":"y"},"n":1.0,"s":"a\nb"}"#).unwrap();
        assert_eq!(doc.entries().unwrap().iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>(), ["b", "a", "n", "s"]);
        assert_eq!(doc.to_string(), r#"{"b":1,"a":{"de":"x","en":"y"},"n":1,"s":"a\nb"}"#);
    }

    #[test]
    fn deep_equal_is_shape_not_order() {
        assert!(deep_equal(&Json::parse(r#"{"a":1,"b":[true,null]}"#).unwrap(), &Json::parse(r#"{"b":[true,null],"a":1.0}"#).unwrap()));
        assert!(!deep_equal(&Json::parse(r#"{"a":1}"#).unwrap(), &Json::parse(r#"{"a":1,"b":null}"#).unwrap()));
    }

    /// `getAt` (paths.ts): objects by key, arrays by index, a missing step or a scalar is absent
    #[test]
    fn get_at_walks_keys_and_indexes() {
        let doc = Json::parse(r#"{"groups":[{"slices":[{"rect":{"x":1}}]}],"o":{"0":"zero"}}"#).unwrap();
        let path = [Seg::from("groups"), Seg::from(0usize), Seg::from("slices"), Seg::from(0usize), Seg::from("rect"), Seg::from("x")];
        assert_eq!(get_at(&doc, &path), Some(&Json::Number(1.into())));
        // a key segment that is an index text resolves on arrays, an index segment keys objects ("0")
        assert_eq!(get_at(&doc, &[Seg::from("groups"), Seg::from("0")]), get_at(&doc, &[Seg::from("groups"), Seg::from(0usize)]));
        assert_eq!(get_at(&doc, &[Seg::from("o"), Seg::from(0usize)]), Some(&Json::String("zero".into())));
        // the empty path is the root, an absent step or a scalar mid-path is None (undefined)
        assert_eq!(get_at(&doc, &[]), Some(&doc));
        assert!(get_at(&doc, &[Seg::from("groups"), Seg::from(1usize)]).is_none());
        assert!(get_at(&doc, &[Seg::from("missing"), Seg::from("x")]).is_none());
        assert!(get_at(&doc, &[Seg::from("groups"), Seg::from(0usize), Seg::from("slices"), Seg::from(0usize), Seg::from("rect"), Seg::from("x"), Seg::from("deep")]).is_none());
        assert!(get_at(&Json::Null, &[Seg::from("a")]).is_none());
        // not an index text on an array ("00", "length", "x") stays absent
        assert!(get_at(&doc, &[Seg::from("groups"), Seg::from("x")]).is_none());
        assert!(get_at(&doc, &[Seg::from("groups"), Seg::from("00")]).is_none());
        assert!(get_at(&doc, &[Seg::from("groups"), Seg::from("length")]).is_none());
    }
}
