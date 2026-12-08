use serde::Deserialize;

/// The room the client keeps for a text the player is shown, its NUL included: the words for a
/// declined join or for a start that failed.
pub const MORK_TEXT_BYTES: usize = 256;

/// A text the player is shown, as content gives it: the words for a declined join or for a start
/// that failed.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(transparent)]
pub struct PlayerText(String);

impl PlayerText {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Fails with what the text is not when the client cannot show it to the player: UTF-8, so
    /// that a translation is possible; bounded in bytes, as the client's field is; one paragraph.
    /// The caller names the text (`the text for … is {why}`).
    pub fn validate(&self) -> Result<(), String> {
        let text = self.as_str();
        if text.is_empty() || text.len() >= MORK_TEXT_BYTES || text.chars().any(char::is_control) {
            return Err(format!("not 1..{MORK_TEXT_BYTES} bytes of text without control characters"));
        }
        Ok(())
    }
}

impl From<&str> for PlayerText {
    fn from(text: &str) -> Self {
        Self(text.to_owned())
    }
}
