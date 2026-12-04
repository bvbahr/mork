//! Runs rog1's shared grid cases through the C ABI, as a host would. `rog1_cases.json` is a copy of
//! `inventory-grid/cases.json` from the owner's rog1 repository at commit 8dab63de; the port keeps
//! its semantics and codes, so the cases hold unchanged.

use mork_ui_core::ffi::*;
use serde_json::Value;

const CASES: &str = include_str!("rog1_cases.json");

/// rog1's code names, by value.
const CODES: [(&str, i32); 9] = [
    ("invalid_grid", -1),
    ("invalid_footprint", -2),
    ("invalid_id", -3),
    ("out_of_bounds", -4),
    ("blocked", -5),
    ("not_found", -6),
    ("duplicate", -7),
    ("corrupt", -8),
    ("null_output", -9),
];

fn rows(value: &Value) -> Vec<String> {
    value.as_array().unwrap().iter().map(|row| row.as_str().unwrap().to_owned()).collect()
}

fn cells_of(rows: &[String]) -> Vec<u32> {
    rows.iter().flat_map(|row| row.bytes().map(|ch| if ch == b'.' { 0 } else { (ch - b'0') as u32 })).collect()
}

fn int(op: &Value, key: &str, default: i64) -> i64 {
    op.get(key).and_then(Value::as_i64).unwrap_or(default)
}

fn flag(op: &Value, key: &str) -> i32 {
    op.get(key).and_then(Value::as_bool).unwrap_or(false) as i32
}

fn call(case: &Value, cells: &mut [u32], width: i32, destination: &mut [u32], out: &mut [i32; 4], fixed: &mut [i64; 2]) -> i32 {
    let op = &case["op"];
    let kind = op["kind"].as_str().unwrap();
    let (id, x, y) = (int(op, "id", 0) as u32, int(op, "x", 0) as i32, int(op, "y", 0) as i32);
    let (fw, fh) = (int(op, "fw", 1) as i32, int(op, "fh", 1) as i32);
    let (rotated, allow) = (flag(op, "rotated"), flag(op, "allow_rotation"));
    let (ptr, len) = (cells.as_mut_ptr(), cells.len() as i32);
    let destination_width = case.get("destination_rows").map(|r| rows(r)[0].len() as i32).unwrap_or(0);
    let (dptr, dlen) = (destination.as_mut_ptr(), destination.len() as i32);
    let [o0, o1, o2, o3] = out.each_mut();
    let [f0, f1] = fixed.each_mut();
    unsafe {
        match kind {
            "centered" => {
                mork_inv_centered(int(op, "center_x", 0), int(op, "center_y", 0), fw, fh, rotated, f0, f1, o0, o1, o2, o3)
            }
            "turn_rect" => mork_inv_turn_rect(x, y, fw, fh, o0, o1, o2, o3),
            "preview_move" => mork_inv_preview_move(ptr, len, width, id, x, y, fw, fh, rotated),
            "fits" => mork_inv_fits(ptr, len, width, x, y, fw, fh, rotated),
            "place" => mork_inv_place(ptr, len, width, id, x, y, fw, fh, rotated),
            "take" => mork_inv_take(ptr, len, width, id),
            "move" => mork_inv_move(ptr, len, width, id, x, y, fw, fh, rotated),
            "rotate" => mork_inv_rotate(ptr, len, width, id),
            "transfer" => mork_inv_transfer(ptr, len, width, dptr, dlen, destination_width, id, x, y, fw, fh, rotated),
            "preview_transfer" => {
                mork_inv_preview_transfer(ptr, len, width, dptr, dlen, destination_width, id, x, y, fw, fh, rotated)
            }
            "quick_transfer" => mork_inv_quick_transfer(ptr, len, width, dptr, dlen, destination_width, id, allow),
            "find_free" => mork_inv_find_free(ptr, len, width, fw, fh, allow, o0, o1, o2),
            "grow" => mork_inv_grow(ptr, len, width, fw, fh, allow, o0, o1),
            "locate" => mork_inv_locate(ptr, len, width, id, o0, o1, o2, o3),
            other => panic!("case '{}': unknown op '{other}'", case["name"]),
        }
    }
}

#[test]
fn the_shared_cases_hold() {
    let file: Value = serde_json::from_str(CASES).unwrap();
    let cases = file["cases"].as_array().unwrap();
    assert!(!cases.is_empty());
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let start = rows(&case["rows"]);
        let mut cells = cells_of(&start);
        let destination_start = case.get("destination_rows").map(rows);
        let mut destination = destination_start.as_deref().map(cells_of).unwrap_or_default();
        let (mut out, mut fixed) = ([-1; 4], [-1; 2]);
        let got = call(case, &mut cells, start[0].len() as i32, &mut destination, &mut out, &mut fixed);

        let expect = &case["expect"];
        match expect["result"].as_str().unwrap() {
            "ok" => assert!(got >= 0, "case '{name}': got {got}"),
            result => {
                let code = CODES.iter().find(|(n, _)| *n == result).unwrap_or_else(|| panic!("unknown result {result}"));
                assert_eq!(got, code.1, "case '{name}'");
            }
        }
        if let Some(value) = expect.get("value").and_then(Value::as_i64) {
            assert_eq!(got as i64, value, "case '{name}': value");
        }
        if let Some(want) = expect.get("out").and_then(Value::as_array) {
            let actual = [out[0] as i64, out[1] as i64, out[2] as i64, out[3] as i64, fixed[0], fixed[1]];
            let want: Vec<i64> = want.iter().map(|v| v.as_i64().unwrap()).collect();
            assert_eq!(&actual[..want.len()], &want[..], "case '{name}': outputs");
        }
        // A refusal changes nothing, and a case that names no rows expects the same grid back.
        let after = expect.get("rows").map(rows).unwrap_or(start);
        assert_eq!(cells, cells_of(&after), "case '{name}': cells");
        if let Some(destination_start) = destination_start {
            let after = expect.get("destination_rows").map(rows).unwrap_or(destination_start);
            assert_eq!(destination, cells_of(&after), "case '{name}': destination cells");
        }
    }
}
