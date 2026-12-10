//! The keys content binds to controls, by name. A key's code is the one `sokol_app` gives it, which
//! for a digit or a letter is the name's character, as the windowed client's `static_assert` holds
//! (`client/src/window_main.c`), and for a function key sokol's own run of codes from F1's, which
//! another `static_assert` there holds.

/// What the names a control may be bound to are, for a refusal to tell.
pub const KEY_NAMES: &str = "a digit 0 to 9, a capital letter A to Z or a function key F1 to F12";

/// The code `sokol_app` gives F1; F2 to F12 follow it in order (`SAPP_KEYCODE_F1`).
const F1_CODE: u32 = 290;
/// The function keys a control may be bound to: those every keyboard has.
const FUNCTION_KEYS: u32 = 12;

/// The code of the key `name` names, `None` for a name that is no key's.
pub fn key_code(name: &str) -> Option<u32> {
    match name.as_bytes() {
        [byte @ (b'0'..=b'9' | b'A'..=b'Z')] => Some(u32::from(*byte)),
        // A number from 1 written plainly: no sign, no leading zero.
        [b'F', b'1'..=b'9', rest @ ..] if rest.iter().all(u8::is_ascii_digit) => {
            let number: u32 = name[1..].parse().ok()?;
            (number <= FUNCTION_KEYS).then(|| F1_CODE + number - 1)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The codes `sokol_app` gives these keys, by value.
    #[test]
    fn a_key_s_code_is_sokol_s() {
        assert_eq!(key_code("0"), Some(48));
        assert_eq!(key_code("9"), Some(57));
        assert_eq!(key_code("A"), Some(65));
        assert_eq!(key_code("Z"), Some(90));
        assert_eq!(key_code("F1"), Some(290));
        assert_eq!(key_code("F3"), Some(292));
        assert_eq!(key_code("F9"), Some(298));
        assert_eq!(key_code("F12"), Some(301));
        assert_eq!(key_code("F"), Some(70), "the letter F, not a function key");
        for name in ["", "a", "10", "F0", "F01", "F13", "f1", "F+1", "F1 ", " ", "Ä"] {
            assert_eq!(key_code(name), None, "{name:?}");
        }
    }
}
