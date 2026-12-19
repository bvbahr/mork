//! The keys content binds to controls, by name. A key's code is the one `sokol_app` gives it, which
//! for a digit or a letter is the name's character, as the windowed client's `static_assert` holds
//! (`client/src/window_main.c`), and for a function key sokol's own run of codes from F1's, which
//! another `static_assert` there holds.

/// What the names a control may be bound to are, for a refusal to tell.
pub const KEY_NAMES: &str = "a digit 0 to 9, a capital letter A to Z or a function key F1 to F12";

/// The room the client keeps for a key's name as content states it, its NUL included.
pub const MORK_KEY_NAME_BYTES: usize = 16;

/// The code `sokol_app` gives F1; F2 to F12 follow it in order (`SAPP_KEYCODE_F1`).
const F1_CODE: u32 = 290;
/// The function keys a control may be bound to: those every keyboard has.
const FUNCTION_KEYS: u32 = 12;

/// The keys the windowed client holds for controls of its own, which no content control may be bound
/// to, by the code `sokol_app` gives each: the walk's, and the one that frees the pointer. A devtools
/// tool's key is no such control: it may share the walk's bindable keys, since the open panel takes
/// the press, but never Escape (D-UHPSJ722ZYLIDYK3). The client names those keys by these (`KEYS` in
/// `client/src/walk.c` and `FREE_POINTER_KEY` in `client/src/window_main.c`), and asserts that it holds
/// them all, so that the two cannot drift; they become content later (B-VXMLRC5DXCKQLQL7).
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MorkHeldKey {
    Space = 32,
    A = 65,
    C = 67,
    D = 68,
    F = 70,
    S = 83,
    W = 87,
    Escape = 256,
    Right = 262,
    Left = 263,
    Down = 264,
    Up = 265,
}

/// Every key the client holds, each once.
pub const HELD_KEYS: [MorkHeldKey; 12] = {
    use MorkHeldKey::{A, C, D, Down, Escape, F, Left, Right, S, Space, Up, W};
    [W, A, S, D, Left, Right, Up, Down, Space, C, F, Escape]
};

impl MorkHeldKey {
    /// Whose the key is, for a refusal to tell.
    pub fn holder(self) -> &'static str {
        match self {
            Self::Escape => "the pointer's",
            Self::Space
            | Self::A
            | Self::C
            | Self::D
            | Self::F
            | Self::S
            | Self::W
            | Self::Right
            | Self::Left
            | Self::Down
            | Self::Up => "the walk's",
        }
    }
}

/// The key of `code` if the client holds it.
pub fn held_key(code: u32) -> Option<MorkHeldKey> {
    HELD_KEYS.iter().copied().find(|&key| key as u32 == code)
}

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

    /// Every held key is listed once: a key added to the enum stops `holder`'s match compiling, and
    /// the count below names the enum's keys, so the list is looked at again with it.
    #[test]
    fn every_key_the_client_holds_is_listed_once() {
        for (at, key) in HELD_KEYS.iter().enumerate() {
            assert!(!HELD_KEYS[..at].contains(key), "{key:?} twice");
        }
        assert_eq!(HELD_KEYS.len(), 12, "as many as the enum has");
        assert_eq!(held_key(87), Some(MorkHeldKey::W));
        assert_eq!(held_key(67), Some(MorkHeldKey::C));
        assert_eq!(held_key(32), Some(MorkHeldKey::Space));
        assert_eq!(held_key(70), Some(MorkHeldKey::F), "the key that grabs a ladder and lets go of it");
        assert_eq!(held_key(256), Some(MorkHeldKey::Escape), "the key that frees the pointer, sokol's Escape");
        assert_eq!(held_key(340), None, "not Left Shift");
        assert_eq!(held_key(81), None, "not Q");
        assert_eq!(
            (MorkHeldKey::W.holder(), MorkHeldKey::C.holder(), MorkHeldKey::Escape.holder()),
            ("the walk's", "the walk's", "the pointer's")
        );
    }
}
