/// The room the client keeps for a text the player is shown, its NUL included: the words for a
/// declined join or for a start that failed.
pub const MORK_TEXT_BYTES: usize = 256;

/// Fails with the reason when `text` is not what the client can show the player: UTF-8, so that a
/// translation is possible; bounded in bytes, as the client's field is; one paragraph.
pub(super) fn validate_player_text(what: impl std::fmt::Debug, text: &str) -> Result<(), String> {
    if text.is_empty() || text.len() >= MORK_TEXT_BYTES || text.chars().any(char::is_control) {
        return Err(format!(
            "the text for {what:?} is not 1..{MORK_TEXT_BYTES} bytes of text without control characters"
        ));
    }
    Ok(())
}
