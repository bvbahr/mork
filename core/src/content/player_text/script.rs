//! Test the base script's vocabulary, not its syntax (luau-analyze checks that).

use std::collections::BTreeSet;

use super::validate_entry_key;
use Token::{Code, Literal};

#[derive(Clone, Copy, PartialEq)]
enum Token<'a> {
    Code(&'a str),
    Literal(&'a str),
}

/// Only the module path, join window id and key decoration are private to the script. The host
/// contract declares the rest as singleton strings (stages, tags, verbs, etc.) and field names.
fn controls() -> BTreeSet<&'static str> {
    let mut names = BTreeSet::from(["@mork/types", "join", "", "[", "] "]);
    let types = lex(include_str!("../../../../content/ui/types.luau")).expect("UI types");
    for (i, token) in types.iter().enumerate() {
        match *token {
            Literal(name) => {
                names.insert(name);
            }
            Code(field) if field.starts_with(is_name_start) && types.get(i + 1) == Some(&Code(":")) => {
                names.insert(field);
            }
            Code(_) => {}
        }
    }
    names
}

pub(super) fn check_script(script: &str, mut translated: impl FnMut(&str)) -> Result<(), &str> {
    let controls = controls();
    let tokens = lex(script)?;
    let mut rest = tokens.as_slice();
    loop {
        rest = match rest {
            [Code("words"), Code("("), Literal(id), Code(")"), tail @ ..] => {
                validate_entry_key("words", id).map_err(|_| *id)?;
                translated(id);
                tail
            }
            [Code("words"), ..] => return Err("expected words(<literal text id>)"),
            [Literal(value), ..] if !controls.contains(value) => return Err(value),
            // The helper declaration and the view model field tool.words are not lookups.
            [Code("function" | "."), Code("words"), tail @ ..] | [_, tail @ ..] => tail,
            [] => break,
        };
    }
    Ok(())
}

fn is_name_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_'
}

/// Keep the spelling of literals exact. Escapes and interpolation would need decoding before
/// comparison, so refuse them rather than let them introduce another spelling of a control.
fn lex(mut source: &str) -> Result<Vec<Token<'_>>, &str> {
    let mut tokens = Vec::new();
    loop {
        source = source.trim_ascii_start();
        let Some(first) = source.chars().next() else { return Ok(tokens) };
        if let Some(comment) = source.strip_prefix("--") {
            source = match long_string(comment)? {
                Some((_, rest)) => rest,
                None => comment.split_once('\n').map_or("", |(_, rest)| rest),
            };
        } else if let Some((literal, rest)) = long_string(source)? {
            tokens.push(Literal(literal));
            source = rest;
        } else if matches!(first, '\'' | '"') {
            let (literal, rest) = source[1..].split_once(first).ok_or(source)?;
            if literal.contains(['\\', '\n', '\r']) {
                return Err(literal);
            }
            tokens.push(Literal(literal));
            source = rest;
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
