//! Keep the shipped script inside the Luau display types and collect even unvisited lookups.
//! This catches mistakes in base content; it is not a policy for player-installed scripts.

use super::validate_entry_key;
use Token::{Code, Literal};

#[derive(Clone, Copy, PartialEq)]
enum Token<'a> {
    Code(&'a str),
    Literal(&'a str),
}

pub(super) fn check_script(script: &str, mut translated: impl FnMut(&str)) -> Result<(), &str> {
    // Check the whole conversion boundary, not just its casts: inserting prose before an
    // existing assertion would otherwise give it the same brand as translated words.
    let helpers = lex("local translations: types.Translations, patterns: types.Patterns = ...
         local function words(id: string): Text
             return translations[id] or (id :: unknown) :: Text
         end
         local function fill(pattern: Text, value: Text | number, other: (Text | number)?): Text
             local parts = patterns[pattern]
             if not parts or #parts ~= (if other then 3 else 2) then return pattern end
             local line = parts[1] .. ((value :: unknown) :: string | number) .. parts[2]
             if other then line ..= ((other :: unknown) :: string | number) .. parts[3] end
             return (line :: unknown) :: Text
         end")?;
    let export = lex("local script: types.Script = {ui = ui} return script")?;
    let tokens = lex(script)?;
    let mut rest = tokens.strip_suffix(export.as_slice()).ok_or("expected typed script export")?;
    loop {
        if let Some(tail) = rest.strip_prefix(helpers.as_slice()) {
            rest = tail;
            continue;
        }
        rest = match rest {
            [Code("words"), Code("("), Literal(id), Code(")"), tail @ ..] => {
                validate_entry_key("words", id).map_err(|_| *id)?;
                translated(id);
                tail
            }
            [Code("words"), ..] => return Err("expected words(<literal text id>)"),
            [Code("translations" | "patterns" | "..."), ..] => return Err("use words and fill for UI text"),
            [Code("any"), ..] => return Err("any disables display type checking"),
            [Code(":"), Code(":"), ..] => return Err("only words and fill may assert types"),
            [Code(".."), ..] => return Err("use a translated template and fill"),
            // The view model field tool.words is not a lookup.
            [Code("."), Code("words"), tail @ ..] | [_, tail @ ..] => tail,
            [] => break,
        };
    }
    Ok(())
}

fn is_name_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_'
}

/// Keep literal ids exact. Interpolation could itself contain a lookup, so reject it rather
/// than silently skip code while searching for the closing delimiter.
fn lex(mut source: &str) -> Result<Vec<Token<'_>>, &str> {
    let mut tokens = Vec::new();
    loop {
        source = source.trim_ascii_start();
        let Some(first) = source.chars().next() else { return Ok(tokens) };
        if let Some(comment) = source.strip_prefix("--") {
            if let Some(mode) = comment.strip_prefix('!')
                && matches!(mode.split_ascii_whitespace().next(), Some("nocheck" | "nonstrict"))
            {
                return Err("base UI requires strict type checking");
            }
            source = match long_string(comment)? {
                Some((_, rest)) => rest,
                None => comment.split_once('\n').map_or("", |(_, rest)| rest),
            };
        } else if let Some((literal, rest)) = long_string(source)? {
            tokens.push(Literal(literal));
            source = rest;
        } else if matches!(first, '\'' | '"') {
            // Skip escaped delimiters. An escape in an id fails the key grammar as written.
            let mut chars = source[1..].char_indices();
            let end = loop {
                let (i, ch) = chars.next().ok_or(source)?;
                if ch == first {
                    break i + 1;
                }
                if ch == '\\' {
                    chars.next().ok_or(source)?;
                }
            };
            tokens.push(Literal(&source[1..end]));
            source = &source[end + 1..];
        } else if first == '`' {
            return Err("interpolated strings are not UI text ids");
        } else {
            let width = if is_name_start(first) {
                source.find(|c: char| !is_name_start(c) && !c.is_ascii_digit()).unwrap_or(source.len())
            } else if source.starts_with("...") {
                3
            } else if source.starts_with("..") {
                2
            } else {
                first.len_utf8()
            };
            let (code, rest) = source.split_at(width);
            tokens.push(Code(code));
            source = rest;
        }
    }
}

/// A long comment and a long literal use the same matching [=*[ ... ]=*] delimiters.
fn long_string(source: &str) -> Result<Option<(&str, &str)>, &str> {
    let Some(after) = source.strip_prefix('[') else { return Ok(None) };
    let bracket = after.trim_start_matches('=');
    let Some(body) = bracket.strip_prefix('[') else { return Ok(None) };
    let equals = &after[..after.len() - bracket.len()];
    body.split_once(&format!("]{equals}]")).map(Some).ok_or(source)
}
