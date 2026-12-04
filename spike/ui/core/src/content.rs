//! Item kinds and handling times as content: what each kind is called, its footprint, how many of
//! it stack where, and how long moving things takes. They are read from JSON so a mod retunes
//! sizes, limits and times without a code change, and checked here, where the server would check
//! them too, so the rules never meet a kind or a time they cannot hold.

use core::ffi::c_char;
use serde_json::{Map, Value};

use crate::handling::{MAX_PLACES, MorkHandling, MorkReach};

/// The largest footprint or interior side, in cells.
pub const MAX_SIDE: i64 = 16;

/// The longest any handling time may be, in seconds.
const MAX_SECONDS: f64 = 60.0;

/// One kind, as the host keeps it. Strings are NUL-terminated and cut to fit.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct MorkKind {
    /// What intents and scripts call it.
    pub key: [c_char; 16],
    pub name: [c_char; 24],
    /// A label for where the name does not fit, such as a one-cell tile; empty for none.
    pub short_name: [c_char; 8],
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
            short_name: [0; 8],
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
    if let Some(short) = text(fields, "short", at)? {
        copy_text(&mut kind.short_name, short, &format!("{at}.short"))?;
    }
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

fn seconds(value: Option<&Value>, at: &str) -> Result<f32, Refusal> {
    match value.map(Value::as_f64) {
        Some(Some(s)) if (0.0..=MAX_SECONDS).contains(&s) => Ok(s as f32),
        _ => Err(format!("{at}: is required, in seconds from 0 to {MAX_SECONDS}")),
    }
}

/// Reads `{"per_cell": s, "reach": {"<place>": s, ...}}`: what a cell of footprint adds to a
/// move, and what reaching into each place adds.
fn handling(value: Option<&Value>) -> Result<MorkHandling, Refusal> {
    let fields = value.and_then(Value::as_object).ok_or("handling: is an object")?;
    let mut handling = MorkHandling { per_cell: seconds(fields.get("per_cell"), "handling.per_cell")?, ..Default::default() };
    let reach = fields.get("reach").and_then(Value::as_object).ok_or("handling.reach: is an object")?;
    if reach.len() > MAX_PLACES {
        return Err(format!("handling.reach: names at most {MAX_PLACES} places"));
    }
    for (index, (place, time)) in reach.iter().enumerate() {
        let at = format!("handling.reach.{place}");
        let mut entry = MorkReach { seconds: seconds(Some(time), &at)?, ..Default::default() };
        copy_text(&mut entry.place, place, &at)?;
        handling.places[index] = entry;
    }
    handling.place_count = reach.len() as i32;
    Ok(handling)
}

/// Everything the content says: the kinds and the handling times.
pub struct Content {
    pub kinds: Vec<MorkKind>,
    pub handling: MorkHandling,
}

/// Reads `{"handling": {...}, "kinds": [...]}`: every kind, checked, in order, keys unique.
pub fn parse(json: &[u8]) -> Result<Content, Refusal> {
    let root: Value = serde_json::from_slice(json).map_err(|e| format!("not JSON: {e}"))?;
    let handling = handling(root.get("handling"))?;
    let list = root.get("kinds").and_then(Value::as_array).ok_or("kinds: is a list")?;
    let mut kinds = Vec::with_capacity(list.len());
    for (index, value) in list.iter().enumerate() {
        let kind = kind(value, &format!("kinds[{index}]"))?;
        if kinds.iter().any(|other: &MorkKind| other.key == kind.key) {
            return Err(format!("kinds[{index}].key: another kind has it"));
        }
        kinds.push(kind);
    }
    Ok(Content { kinds, handling })
}

#[cfg(test)]
mod tests {
    use super::*;

    const HANDLING: &str = r#""handling": {"per_cell": 0.1, "reach": {"pockets": 0.5, "floor": 1.2}}"#;

    fn with_kinds(kinds: &str) -> String {
        format!(r#"{{{HANDLING}, "kinds": [{kinds}]}}"#)
    }

    fn refusal(json: &str) -> String {
        parse(json.as_bytes()).err().unwrap()
    }

    #[test]
    fn a_kind_reads_with_its_pile_limit_defaulting_to_its_stack() {
        let content = parse(
            with_kinds(r#"{"key": "shell", "name": "Shells", "short": "Shell", "category": "ammo",
                "size": [1, 1], "stack": 24, "weight": 0.03}"#)
            .as_bytes(),
        )
        .unwrap();
        let kind = &content.kinds[0];
        assert_eq!((kind.w, kind.h, kind.stack, kind.pile), (1, 1, 24, 24));
        assert_eq!(kind.short_name[..6].iter().map(|&c| c as u8).collect::<Vec<_>>(), b"Shell\0");
    }

    #[test]
    fn handling_reads_each_places_reach() {
        let handling = parse(with_kinds("").as_bytes()).unwrap().handling;
        assert_eq!((handling.per_cell, handling.place_count), (0.1, 2));
        let floor = handling.place(b"floor").unwrap();
        assert_eq!(handling.places[floor].seconds, 1.2);
        assert_eq!(handling.place(b"crate"), None);
    }

    #[test]
    fn content_checks_refuse_what_the_rules_cannot_hold() {
        let base = r#""name": "N", "category": "c", "weight": 1"#;
        assert!(refusal(&with_kinds(&format!(r#"{{"key": "a", {base}, "size": [0, 1]}}"#))).contains("size"));
        assert!(refusal(&with_kinds(&format!(r#"{{"key": "a", {base}, "size": [1, 1], "stack": 10, "pile": 5}}"#)))
            .contains("no fewer"));
        assert!(refusal(&with_kinds(&format!(r#"{{"key": "a", {base}, "size": [1, 1], "pile": 5}}"#)))
            .contains("only a kind that stacks"));
        assert!(refusal(&with_kinds(&format!(r#"{{"key": "a", {base}, "size": [1, 1]}}, {{"key": "a", {base}, "size": [1, 1]}}"#)))
            .contains("another kind"));
        assert!(refusal(r#"{"kinds": []}"#).contains("handling"));
        assert!(refusal(r#"{"handling": {"per_cell": -1, "reach": {}}, "kinds": []}"#).contains("per_cell"));
    }
}
