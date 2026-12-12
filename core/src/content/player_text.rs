use std::collections::BTreeMap;

use serde::Deserialize;

use super::{Content, LocalFile, validate_entry_key, within};

/// The room the client keeps for a text the player is shown, its NUL included.
pub const MORK_TEXT_BYTES: usize = 256;

/// Room in the client's settings for one language: NUL-terminated id and words for each entry.
pub const MORK_TRANSLATION_BYTES: usize = 16 * 1024;

/// `text.json`: the player's language and the words installed for each language. Never shared,
/// even when a server's content names a text the player has not installed.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextContent {
    language: String,
    languages: BTreeMap<String, BTreeMap<String, String>>,
}

impl TextContent {
    pub fn selected(&self) -> &BTreeMap<String, String> {
        &self.languages[&self.language]
    }

    /// A missing translation shows its id, so the player can report exactly what is missing.
    pub fn resolve<'a>(&'a self, id: &'a str) -> &'a str {
        self.selected().get(id).map_or(id, String::as_str)
    }
}

impl Content for TextContent {
    const FILE: &'static str = "text.json";
    type Kind = LocalFile;

    fn validate(&self) -> Result<(), String> {
        if !self.languages.contains_key(&self.language) {
            return Err(format!("language {:?} has no text table", self.language));
        }
        for (language, table) in &self.languages {
            validate_player_text("language", language)?;
            let bytes: usize = table.iter().map(|(id, words)| id.len() + words.len() + 2).sum();
            // One last NUL marks the end, even when the last text fills its room.
            within(&format!("languages.{language} bytes"), bytes, MORK_TRANSLATION_BYTES - 1)?;
            for (id, words) in table {
                validate_entry_key(&format!("languages.{language}"), id)?;
                validate_player_text(&format!("{language}.{id}"), words)?;
            }
        }
        Ok(())
    }
}

/// Fails with the reason when `text`, the words in the field `field`, is not what the client can
/// show the player: UTF-8, so that a translation is possible; bounded in bytes, as the client's
/// field is; one paragraph.
fn validate_player_text(field: &str, text: &str) -> Result<(), String> {
    if text.is_empty() || text.len() >= MORK_TEXT_BYTES || text.chars().any(char::is_control) {
        return Err(format!(
            "the text for {field} is not 1..{MORK_TEXT_BYTES} bytes of text without control characters"
        ));
    }
    Ok(())
}

/// A field of a table of text ids as its name and its id, `(field, id)`: the name is the
/// field's own, which is its key in the file, as the tables take no serde rename, so that an error
/// names what the author edits and no second list of names is kept beside the fields.
macro_rules! named_text {
    ($table:expr, $field:ident) => {
        (stringify!($field), $table.$field.as_str())
    };
}
pub(super) use named_text;

#[cfg(test)]
mod tests {
    use super::super::tests_support::base;
    use super::super::{ClientLocal, ClientUi, Local, StartFailure};
    use super::*;
    use crate::protocol::Decline;

    #[test]
    fn a_translation_is_one_paragraph_bounded_in_bytes_and_a_missing_one_shows_its_id() {
        let table = |words: &str| {
            let json = serde_json::json!({"language": "de", "languages": {
                "de": {"test:x": words}, "en": {"test:x": "English", "test:y": "Other"}
            }});
            TextContent::parse(&json.to_string())
        };
        let words = "Der Server ist älter: 古い";
        let text = table(words).expect("UTF-8 text");
        assert_eq!(text.resolve("test:x"), words);
        assert_eq!(text.resolve("test:y"), "test:y");
        assert!(table(&"ä".repeat(127)).is_ok());
        assert!(table(&"ä".repeat(128)).is_err());
        assert!(table("").is_err());
        assert!(table("two\nlines").is_err());
        assert!(TextContent::parse(r#"{"language":"de","languages":{"en":{"test:x":"X"}}}"#).is_err());
    }

    #[test]
    fn the_language_must_fit_the_settings_including_its_final_nul() {
        // Each pair fills 256 bytes with its two NULs. Shorten the last by one to fit.
        let mut table = BTreeMap::new();
        for i in 0..MORK_TRANSLATION_BYTES / MORK_TEXT_BYTES {
            let id = format!("test:{i}");
            table.insert(id.clone(), "x".repeat(MORK_TEXT_BYTES - id.len() - 2));
        }
        let parse = |table: &BTreeMap<String, String>| {
            let json = serde_json::json!({"language": "en", "languages": {"en": table}});
            TextContent::parse(&json.to_string())
        };
        assert!(parse(&table).is_err());
        table.values_mut().next_back().expect("a last text").pop();
        assert!(parse(&table).is_ok());
    }

    #[test]
    fn every_player_text_in_base_is_an_id_in_the_base_language() {
        let local = ClientLocal::load(&base()).expect("base settings");
        assert_eq!(local.text.language, "en");
        let translated = |id: &str| assert!(local.text.selected().contains_key(id), "missing text: {id:?}");
        for decline in Decline::all() {
            translated(local.declines.text_id(decline));
        }
        for failure in StartFailure::all() {
            translated(local.start_failures.text_id(failure));
        }
        for tool in &local.client.devtools.tools {
            translated(&tool.words);
        }

        // The base script uses simple double-quoted literals. Account for each, even on a screen
        // no test visits: only the host vocabulary, control ids and punctuation bypass words().
        let ui = ClientUi::load(&base()).expect("base UI");
        check_script(std::str::from_utf8(&ui.script).expect("Luau source"), translated).expect("base UI text");
    }

    #[test]
    fn inline_words_cannot_hide_behind_a_variable() {
        let script = r#"local title_id = "Joining a server"
local TITLE = words(title_id)"#;
        assert!(check_script(script, |_| {}).is_err());
        for line in script.lines() {
            assert!(check_script(line, |_| {}).is_err(), "{line}");
        }
    }

    fn check_script(script: &str, translated: impl Fn(&str)) -> Result<(), &str> {
        let mut next_is_field = false;
        for line in script.lines() {
            if line.trim_start().starts_with("--") {
                continue;
            }
            assert!(!line.contains(['\'', '`', '\\']) && !line.contains("[[") && !line.contains("[="), "{line}");
            // Count calls independently of literals: a variable or a split call has none to check.
            // tool.words is a field, not a reference to the lookup function.
            if line.trim() == "local function words(id: string): string" {
                continue;
            }
            let references = line
                .split('"')
                .step_by(2)
                .flat_map(|code| code.split(|c: char| !c.is_ascii_alphanumeric() && !matches!(c, '_' | '.')))
                .filter(|token| *token == "words")
                .count();
            let mut lookups = 0;
            let mut rest = line;
            while let Some((before, quoted)) = rest.split_once('"') {
                let (literal, after) = quoted.split_once('"').expect("simple string literal");
                if before.ends_with("words(") || literal.contains(':') {
                    if !before.ends_with("words(") || !after.starts_with(')') {
                        return Err(line);
                    }
                    lookups += 1;
                    translated(literal);
                } else if !matches!(literal, "" | "[" | "] " | "@mork/types") {
                    let field = before
                        .rsplit_once(['{', ','])
                        .map(|(_, name)| name)
                        .or_else(|| (next_is_field && rest == line).then_some(before));
                    let field = matches!(field.map(str::trim), Some("tag =" | "id =" | "verb ="));
                    if !field && !["button(", "vm.stage == ", "["].iter().any(|prefix| before.ends_with(prefix)) {
                        return Err(line);
                    }
                }
                rest = after;
            }
            next_is_field = line.trim_end().ends_with(['{', ',']);
            if references != lookups {
                return Err(line);
            }
        }
        Ok(())
    }
}
