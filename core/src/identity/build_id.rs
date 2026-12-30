/// The field the announcement carries the build id in: its text and at least one NUL, so that a
/// field is never text without an end. A stamp name is 10 characters of commit, a dash and 8 of the
/// tree when the files differ from it.
pub const MORK_BUILD_ID_BYTES: usize = 20;

/// Which build a program is: the stamp name of the checkout it was built from, NUL-padded, never
/// empty. Whether a peer's differs is told to the player and kept in diagnostics, never a reason to
/// decline: what a peer must share with this build is already identified and compared on its own
/// (protocol, worldgen, content), and declining on the commit would turn away every client after
/// each unrelated change.
///
/// The core is compiled from no build's name, so that a new commit leaves it as it is: a program
/// that ships reads `MORK_BUILD_ID`, which the build scripts export, in its own target
/// (`BuildId::stamped(option_env!("MORK_BUILD_ID"))`), as cargo tracks a variable for the target
/// that reads it alone, and hands it to the core where it announces or writes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BuildId([u8; MORK_BUILD_ID_BYTES]);

impl BuildId {
    /// What a build that nobody stamped is called: honest, and never mistaken for a commit. Plain
    /// cargo, clippy and test do not stamp: any edit would change the name and compile what reads
    /// it again.
    pub const UNSTAMPED: Self = Self(padded(b"dev"));

    /// The build of this stamp name; `UNSTAMPED` for none or an empty one.
    pub const fn stamped(name: Option<&str>) -> Self {
        match name {
            Some(name) if !name.is_empty() => Self(padded(name.as_bytes())),
            _ => Self::UNSTAMPED,
        }
    }

    /// The name in its NUL-padded field, as it crosses the wire.
    pub const fn field(self) -> [u8; MORK_BUILD_ID_BYTES] {
        self.0
    }

    /// The name as text, its padding left off, for whatever logs or writes it.
    pub fn text(&self) -> &str {
        let end = self.0.iter().position(|byte| *byte == 0).unwrap_or(self.0.len());
        std::str::from_utf8(&self.0[..end]).unwrap_or("unknown")
    }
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
    fn a_build_is_its_stamp_name_and_one_nobody_stamped_says_so() {
        let stamped = BuildId::stamped(Some("0123456789-abcdef01"));
        assert_eq!(stamped.text(), "0123456789-abcdef01");
        assert_eq!(stamped.field()[MORK_BUILD_ID_BYTES - 1], 0, "an id ends in a NUL");
        assert_eq!(BuildId::stamped(None).text(), "dev");
        assert_eq!(BuildId::stamped(Some("")), BuildId::UNSTAMPED);
    }
}
