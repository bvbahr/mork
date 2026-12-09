/// The room the client keeps for a text the player is shown, its NUL included: the words for a
/// declined join or for a start that failed.
pub const MORK_TEXT_BYTES: usize = 256;

/// Fails with the reason when `text`, the words in the field `field`, is not what the client can
/// show the player: UTF-8, so that a translation is possible; bounded in bytes, as the client's
/// field is; one paragraph.
pub(super) fn validate_player_text(field: &str, text: &str) -> Result<(), String> {
    if text.is_empty() || text.len() >= MORK_TEXT_BYTES || text.chars().any(char::is_control) {
        return Err(format!(
            "the text for {field} is not 1..{MORK_TEXT_BYTES} bytes of text without control characters"
        ));
    }
    Ok(())
}

/// A field of a table of player texts as its name and its words, `(field, words)`: the name is the
/// field's own, which is its key in the file, as the tables take no serde rename, so that an error
/// names what the author edits and no second list of names is kept beside the fields.
macro_rules! named_text {
    ($table:expr, $field:ident) => {
        (stringify!($field), $table.$field.as_str())
    };
}
pub(super) use named_text;
