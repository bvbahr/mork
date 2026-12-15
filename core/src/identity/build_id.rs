/// The field the announcement carries the build id in: its text and at least one NUL, so that a
/// field is never text without an end. A stamp name is 10 characters of commit, a dash and 8 of the
/// tree when the files differ from it.
pub const MORK_BUILD_ID_BYTES: usize = 20;

/// The stamp name of the checkout this core was built from, NUL-padded (`build.rs`). Whether a peer's differs is told
/// to the player and kept in diagnostics, never a reason to decline: what a peer must share with
/// this build is already identified and compared on its own (protocol, worldgen, content), and
/// declining on the commit would turn away every client after each unrelated change.
pub const BUILD_ID: [u8; MORK_BUILD_ID_BYTES] = padded(env!("MORK_BUILD_ID").as_bytes());

/// The build's stamp name as text, its padding left off: the one place the id leaves its field, for
/// whatever logs or writes it.
pub fn build_id_text() -> &'static str {
    let end = BUILD_ID.iter().position(|byte| *byte == 0).unwrap_or(BUILD_ID.len());
    std::str::from_utf8(&BUILD_ID[..end]).unwrap_or("unknown")
}

const fn padded(text: &[u8]) -> [u8; MORK_BUILD_ID_BYTES] {
    assert!(text.len() < MORK_BUILD_ID_BYTES, "the build id outgrew its field");
    let mut id = [0; MORK_BUILD_ID_BYTES];
    let mut at = 0;
    while at < text.len() {
        id[at] = text[at];
        at += 1;
    }
    id
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_build_id_is_a_stamp_name_or_says_it_is_unstamped() {
        let end = BUILD_ID.iter().position(|byte| *byte == 0).expect("an id ends in a NUL");
        let text = std::str::from_utf8(&BUILD_ID[..end]).expect("the id is text");
        assert!(text == "dev" || text.bytes().all(|byte| byte.is_ascii_hexdigit() || byte == b'-'), "{text}");
        assert_ne!(text, "");
    }
}
