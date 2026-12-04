//! Item kinds as content: what each kind is called, its footprint, and how many of it stack where.
//! They are read from JSON so a mod retunes sizes and limits without a code change, and checked
//! here, where the server would check them too, so the rules never meet a kind they cannot hold.

use core::ffi::c_char;
use serde_json::{Map, Value};

/// The largest footprint or interior side, in cells.
pub const MAX_SIDE: i64 = 16;

/// One kind, as the host keeps it. Strings are NUL-terminated and cut to fit.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct MorkKind {
    /// What intents and scripts call it.
    pub key: [c_char; 16],
    pub name: [c_char; 24],
    pub category: [c_char; 12],
    /// The worn slot it goes in, or empty.
    pub worn: [c_char; 8],
    /// Its footprint upright, in cells.
    pub w: i32,
    pub h: i32,
    /// The most one stack of it holds in a grid cell footprint; 0 when each is unique.
    pub stack: i32,
    /// The most a pile pocket holds of it: at least `stack`; 0 when unique.
    pub pile: i32,
    /// The grid it opens, for a container; 0 by 0 for none.
    pub interior_w: i32,
    pub interior_h: i32,
    /// Of one, in kg.
    pub weight: f32,
}

impl Default for MorkKind {
    fn default() -> Self {
        MorkKind {
            key: [0; 16],
            name: [0; 24],
            category: [0; 12],
            worn: [0; 8],
            w: 0,
            h: 0,
            stack: 0,
            pile: 0,
            interior_w: 0,
            interior_h: 0,
            weight: 0.0,
        }
    }
}

/// Where in the content a check failed, and why.
pub type Refusal = String;

fn copy_text(to: &mut [c_char], text: &str, at: &str) -> Result<(), Refusal> {
    if text.is_empty() || text.len() >= to.len() || text.contains('\0') {
        return Err(format!("{at}: needs 1 to {} bytes", to.len() - 1));
    }
    for (slot, byte) in to.iter_mut().zip(text.bytes()) {
        *slot = byte as c_char;
    }
    Ok(())
}

fn text<'a>(fields: &'a Map<String, Value>, key: &str, at: &str) -> Result<Option<&'a str>, Refusal> {
    match fields.get(key) {
        None => Ok(None),
        Some(Value::String(s)) => Ok(Some(s)),
        Some(_) => Err(format!("{at}.{key}: is a string")),
    }
}

fn required_text<'a>(fields: &'a Map<String, Value>, key: &str, at: &str) -> Result<&'a str, Refusal> {
    text(fields, key, at)?.ok_or_else(|| format!("{at}.{key}: is required"))
}

fn whole(fields: &Map<String, Value>, key: &str, min: i64, max: i64, at: &str) -> Result<Option<i32>, Refusal> {
    match fields.get(key) {
        None => Ok(None),
        Some(value) => match value.as_i64() {
            Some(n) if (min..=max).contains(&n) => Ok(Some(n as i32)),
            _ => Err(format!("{at}.{key}: is a whole number from {min} to {max}")),
        },
    }
}

fn sides(fields: &Map<String, Value>, key: &str, at: &str) -> Result<Option<(i32, i32)>, Refusal> {
    let Some(value) = fields.get(key) else { return Ok(None) };
    let pair = value.as_array().filter(|pair| pair.len() == 2);
    let side = |v: &Value| v.as_i64().filter(|n| (1..=MAX_SIDE).contains(n));
    match pair.map(|pair| (side(&pair[0]), side(&pair[1]))) {
        Some((Some(w), Some(h))) => Ok(Some((w as i32, h as i32))),
        _ => Err(format!("{at}.{key}: is [w h], each from 1 to {MAX_SIDE}")),
    }
}

fn kind(value: &Value, at: &str) -> Result<MorkKind, Refusal> {
    let fields = value.as_object().ok_or_else(|| format!("{at}: is an object"))?;
    let mut kind = MorkKind::default();
    copy_text(&mut kind.key, required_text(fields, "key", at)?, &format!("{at}.key"))?;
    copy_text(&mut kind.name, required_text(fields, "name", at)?, &format!("{at}.name"))?;
    copy_text(&mut kind.category, required_text(fields, "category", at)?, &format!("{at}.category"))?;
    if let Some(worn) = text(fields, "worn", at)? {
        copy_text(&mut kind.worn, worn, &format!("{at}.worn"))?;
    }
    (kind.w, kind.h) = sides(fields, "size", at)?.ok_or_else(|| format!("{at}.size: is required"))?;
    if let Some((w, h)) = sides(fields, "interior", at)? {
        (kind.interior_w, kind.interior_h) = (w, h);
    }
    // A stack of one is a unique item; say so by leaving the limit out.
    kind.stack = whole(fields, "stack", 2, 9999, at)?.unwrap_or(0);
    kind.pile = whole(fields, "pile", 2, 9999, at)?.unwrap_or(kind.stack);
    if kind.stack == 0 && kind.pile != 0 {
        return Err(format!("{at}.pile: only a kind that stacks lies in a pile"));
    }
    if kind.pile < kind.stack {
        return Err(format!("{at}.pile: a pile holds no fewer than a stack"));
    }
    kind.weight = match fields.get("weight").map(Value::as_f64) {
        Some(Some(w)) if (0.0..=1000.0).contains(&w) => w as f32,
        _ => return Err(format!("{at}.weight: is required, in kg from 0 to 1000")),
    };
    Ok(kind)
}

/// Reads `{"kinds": [...]}`: every kind, checked, in order, keys unique.
pub fn parse(json: &[u8]) -> Result<Vec<MorkKind>, Refusal> {
    let root: Value = serde_json::from_slice(json).map_err(|e| format!("not JSON: {e}"))?;
    let list = root.get("kinds").and_then(Value::as_array).ok_or("kinds: is a list")?;
    let mut kinds = Vec::with_capacity(list.len());
    for (index, value) in list.iter().enumerate() {
        let kind = kind(value, &format!("kinds[{index}]"))?;
        if kinds.iter().any(|other: &MorkKind| other.key == kind.key) {
            return Err(format!("kinds[{index}].key: another kind has it"));
        }
        kinds.push(kind);
    }
    Ok(kinds)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refusal(json: &str) -> String {
        parse(json.as_bytes()).unwrap_err()
    }

    #[test]
    fn a_kind_reads_with_its_pile_limit_defaulting_to_its_stack() {
        let kinds = parse(br#"{"kinds": [{"key": "shell", "name": "Shells", "category": "ammo",
            "size": [1, 1], "stack": 24, "weight": 0.03}]}"#)
        .unwrap();
        assert_eq!((kinds[0].w, kinds[0].h, kinds[0].stack, kinds[0].pile), (1, 1, 24, 24));
    }

    #[test]
    fn content_checks_refuse_what_the_rules_cannot_hold() {
        let base = r#""name": "N", "category": "c", "weight": 1"#;
        assert!(refusal(&format!(r#"{{"kinds": [{{"key": "a", {base}, "size": [0, 1]}}]}}"#)).contains("size"));
        assert!(refusal(&format!(r#"{{"kinds": [{{"key": "a", {base}, "size": [1, 1], "stack": 10, "pile": 5}}]}}"#))
            .contains("no fewer"));
        assert!(refusal(&format!(r#"{{"kinds": [{{"key": "a", {base}, "size": [1, 1], "pile": 5}}]}}"#))
            .contains("only a kind that stacks"));
        assert!(refusal(&format!(
            r#"{{"kinds": [{{"key": "a", {base}, "size": [1, 1]}}, {{"key": "a", {base}, "size": [1, 1]}}]}}"#
        ))
        .contains("another kind"));
    }
}
