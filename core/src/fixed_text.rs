//! Text of a fixed capacity, held where its owner lies and written without the heap.

use std::fmt;

/// At most `N` bytes of text. What does not fit is cut at a character, and nothing is taken after a cut,
/// so that the text is always the start of what was written to it.
pub struct FixedText<const N: usize> {
    bytes: [u8; N],
    len: usize,
    cut: bool,
}

impl<const N: usize> FixedText<N> {
    #[must_use]
    pub const fn new() -> Self {
        Self { bytes: [0; N], len: 0, cut: false }
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.bytes[..self.len]).expect("only whole characters are written")
    }

    /// Whether something written did not fit.
    #[must_use]
    pub fn is_cut(&self) -> bool {
        self.cut
    }
}

impl<const N: usize> Default for FixedText<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> fmt::Write for FixedText<N> {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        if self.cut {
            return Ok(());
        }
        let kept = text.floor_char_boundary(N - self.len);
        self.bytes[self.len..self.len + kept].copy_from_slice(&text.as_bytes()[..kept]);
        self.len += kept;
        self.cut = kept < text.len();
        Ok(())
    }
}

impl<const N: usize> fmt::Debug for FixedText<N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_str(), f)
    }
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use super::*;

    #[test]
    fn what_does_not_fit_is_cut_at_a_character_and_ends_the_text() {
        let mut text = FixedText::<6>::new();
        write!(text, "abcd").expect("written");
        assert_eq!((text.as_str(), text.is_cut()), ("abcd", false));
        write!(text, "é€").expect("written");
        assert_eq!((text.as_str(), text.is_cut()), ("abcdé", true));
        write!(text, "f").expect("written");
        assert_eq!(text.as_str(), "abcdé");
    }
}
