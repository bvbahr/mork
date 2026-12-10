//! The keys content binds to controls, by name. A key's code is the one `sokol_app` gives it, as GLFW
//! does; for the keys named here that is the character the key types on a US layout, so the name
//! is the code and the two cannot drift apart.

/// What the names a control may be bound to are, for a refusal to tell.
pub const KEY_NAMES: &str = "a digit 0 to 9 or a capital letter A to Z";

/// The code of the key `name` names, `None` for a name that is no key's.
pub fn key_code(name: &str) -> Option<u32> {
    match name.as_bytes() {
        [byte @ (b'0'..=b'9' | b'A'..=b'Z')] => Some(u32::from(*byte)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The codes `sokol_app` and GLFW give these keys, by value.
    #[test]
    fn a_key_s_code_is_sokol_s() {
        assert_eq!(key_code("0"), Some(48));
        assert_eq!(key_code("9"), Some(57));
        assert_eq!(key_code("A"), Some(65));
        assert_eq!(key_code("Z"), Some(90));
        for name in ["", "a", "10", "F1", " ", "Ä"] {
            assert_eq!(key_code(name), None, "{name:?}");
        }
    }
}
