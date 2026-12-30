//! The workspace's Rust sources, read by the tests that hold a rule the compiler cannot: which files a
//! digest of source covers. Sources are read as Rust (syn), so a comment or a string is never taken
//! for code, and what the reading cannot see is refused rather than passed.

use std::path::{Path, PathBuf};

use proc_macro2::{TokenStream, TokenTree};
use syn::visit::Visit;

/// The folders a source walk never enters: build output, the repository's own records and other
/// checkouts nested in this one.
const NOT_SOURCES: [&str; 4] = ["target", ".git", ".claude", ".work"];

/// Every `.rs` file under `folder`, each with its path relative to `folder` and its text, in no order.
pub fn rust_files(folder: &Path) -> Vec<(PathBuf, String)> {
    let mut found = Vec::new();
    let mut open = vec![folder.to_path_buf()];
    while let Some(dir) = open.pop() {
        for entry in std::fs::read_dir(&dir).unwrap_or_else(|error| panic!("{}: {error}", dir.display())) {
            let path = entry.expect("an entry reads").path();
            if path.is_dir() {
                if !path.file_name().is_some_and(|name| NOT_SOURCES.iter().any(|skipped| name == *skipped)) {
                    open.push(path);
                }
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
                found.push((path.strip_prefix(folder).expect("under the folder").to_path_buf(), text));
            }
        }
    }
    found
}

/// The types `text` implements one of `traits` for, in code a build compiles: an item marked
/// `#[cfg(test)]` or `#[test]` is left out whole, wherever it is, and an `impl` is found in any
/// module or function. A trait is known by its path's last name, so a qualified path is seen.
/// Refused, as hiding an `impl` from the reading: a text that is not Rust, a `use` that renames one
/// of `traits`, a macro that names one, and an `impl` of one for a type that is not a path.
pub fn implementing(text: &str, traits: &[&str]) -> Result<Vec<String>, String> {
    let file = syn::parse_file(text).map_err(|error| format!("not Rust: {error}"))?;
    let mut reading = Reading { traits, types: Vec::new(), refused: Vec::new() };
    reading.visit_file(&file);
    if reading.refused.is_empty() { Ok(reading.types) } else { Err(reading.refused.join("; ")) }
}

/// Whether `listed`, the texts a digest covers, is exactly the files of `files` that `required` names
/// and those that implement one of `traits` (`implementing`), each once; `files` as `rust_files`
/// gives them. A file that names none of `traits` is not read as Rust.
pub fn agree(listed: &[&[u8]], files: &[(PathBuf, String)], required: &[&str], traits: &[&str]) -> Result<(), String> {
    let mut covered = Vec::new();
    for name in required {
        let file = files.iter().find(|(path, _)| path == Path::new(name)).ok_or(format!("{name} is no source"))?;
        covered.push(file);
    }
    // Only a text that names one of the traits can implement one, rename one or hand one to a macro, and reading a
    // text as Rust costs far more than looking for a name in it.
    for file in files.iter().filter(|file| traits.iter().any(|name| file.1.contains(name))) {
        let types = implementing(&file.1, traits).map_err(|why| format!("{}: {why}", file.0.display()))?;
        if !types.is_empty() && !covered.contains(&file) {
            covered.push(file);
        }
    }
    for (path, text) in &covered {
        if !listed.contains(&text.as_bytes()) {
            return Err(format!("{} is not listed", path.display()));
        }
    }
    for text in listed {
        if !covered.iter().any(|(_, covering)| covering.as_bytes() == *text) {
            return Err(format!("a listed text is none of {required:?} and implements none of {traits:?}"));
        }
    }
    if listed.len() == covered.len() { Ok(()) } else { Err("a text is listed twice".to_owned()) }
}

/// What `implementing` gathers as it reads a file.
struct Reading<'a> {
    traits: &'a [&'a str],
    types: Vec<String>,
    refused: Vec<String>,
}

impl Reading<'_> {
    fn names_a_trait(&self, ident: &syn::Ident) -> bool {
        self.traits.iter().any(|name| ident == name)
    }

    fn macro_names_a_trait(&self, tokens: TokenStream) -> bool {
        tokens.into_iter().any(|tree| match tree {
            TokenTree::Ident(ident) => self.names_a_trait(&ident),
            TokenTree::Group(group) => self.macro_names_a_trait(group.stream()),
            TokenTree::Punct(_) | TokenTree::Literal(_) => false,
        })
    }
}

impl<'ast> Visit<'ast> for Reading<'_> {
    fn visit_item(&mut self, item: &'ast syn::Item) {
        if !attributes(item).iter().any(is_for_tests) {
            syn::visit::visit_item(self, item);
        }
    }

    fn visit_item_impl(&mut self, item: &'ast syn::ItemImpl) {
        if let Some((_, path, _)) = &item.trait_
            && path.segments.last().is_some_and(|last| self.names_a_trait(&last.ident))
        {
            match &*item.self_ty {
                syn::Type::Path(of) => {
                    self.types.push(of.path.segments.last().expect("a path has a name").ident.to_string());
                }
                _ => self.refused.push("an impl for a type that is not a path".to_owned()),
            }
        }
        syn::visit::visit_item_impl(self, item);
    }

    fn visit_use_rename(&mut self, rename: &'ast syn::UseRename) {
        if self.names_a_trait(&rename.ident) {
            self.refused.push(format!("{} is renamed {}", rename.ident, rename.rename));
        }
    }

    fn visit_macro(&mut self, mac: &'ast syn::Macro) {
        if self.macro_names_a_trait(mac.tokens.clone()) {
            self.refused.push(format!("a macro names one of {:?}", self.traits));
        }
    }
}

/// Whether `attribute` is `#[test]` or `#[cfg(test)]`.
fn is_for_tests(attribute: &syn::Attribute) -> bool {
    let path = attribute.path();
    path.is_ident("test")
        || (path.is_ident("cfg") && attribute.parse_args::<syn::Ident>().is_ok_and(|flag| flag == "test"))
}

fn attributes(item: &syn::Item) -> &[syn::Attribute] {
    match item {
        syn::Item::Const(item) => &item.attrs,
        syn::Item::Enum(item) => &item.attrs,
        syn::Item::ExternCrate(item) => &item.attrs,
        syn::Item::Fn(item) => &item.attrs,
        syn::Item::ForeignMod(item) => &item.attrs,
        syn::Item::Impl(item) => &item.attrs,
        syn::Item::Macro(item) => &item.attrs,
        syn::Item::Mod(item) => &item.attrs,
        syn::Item::Static(item) => &item.attrs,
        syn::Item::Struct(item) => &item.attrs,
        syn::Item::Trait(item) => &item.attrs,
        syn::Item::TraitAlias(item) => &item.attrs,
        syn::Item::Type(item) => &item.attrs,
        syn::Item::Union(item) => &item.attrs,
        syn::Item::Use(item) => &item.attrs,
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TRAITS: [&str; 1] = ["Shared"];

    #[test]
    fn an_impl_is_found_in_code_and_not_in_comments_strings_or_tests() {
        let text = r#"
            // impl Shared for Commented {}
            const QUOTED: &str = "impl Shared for Quoted { {";
            impl Shared for Plain {}
            impl crate::content::Shared for Qualified {}
            impl Other for NotShared {}
            mod nested { fn inside() { impl super::Shared for InFunction {} } }
            #[cfg(not(test))]
            impl Shared for NotForTests {}
            #[cfg(test)]
            mod tests { impl Shared for InTests {} }
            #[test]
            fn a_test() { impl Shared for InATest {} assert!(QUOTED.contains("Shared")); }
        "#;
        assert_eq!(
            implementing(text, &TRAITS),
            Ok(["Plain", "Qualified", "InFunction", "NotForTests"].map(str::to_owned).to_vec())
        );
    }

    #[test]
    fn what_the_reading_cannot_see_is_refused() {
        let refused = |text: &str| implementing(text, &TRAITS).expect_err(text);
        assert!(refused("impl Shared for {").starts_with("not Rust"));
        assert_eq!(refused("use crate::Shared as Peer; impl Peer for X {}"), "Shared is renamed Peer");
        assert!(refused("make! { impl Shared for X {} }").starts_with("a macro names"));
        assert_eq!(refused("impl Shared for [u8] {}"), "an impl for a type that is not a path");
    }

    #[test]
    fn the_listed_texts_are_the_required_files_and_the_implementing_ones_exactly() {
        let file = |path: &str, text: &str| (PathBuf::from(path), text.to_owned());
        let files = [
            file("digest.rs", "fn digest() {}"),
            file("a.rs", "impl Shared for A {}"),
            file("b.rs", "struct B;"),
            file("tests.rs", "#[cfg(test)] mod tests { impl Shared for T {} }"),
        ];
        let text = |at: usize| files[at].1.as_bytes();
        let agree = |listed: &[&[u8]]| agree(listed, &files, &["digest.rs"], &TRAITS);
        assert_eq!(agree(&[text(0), text(1)]), Ok(()));
        assert_eq!(agree(&[text(1)]), Err("digest.rs is not listed".to_owned()));
        assert_eq!(agree(&[text(0)]), Err("a.rs is not listed".to_owned()));
        assert!(agree(&[text(0), text(1), text(2)]).expect_err("an extra text").starts_with("a listed text is none"));
        assert_eq!(agree(&[text(0), text(1), text(1)]), Err("a text is listed twice".to_owned()));
        let missing = super::agree(&[text(1)], &files, &["gone.rs"], &TRAITS);
        assert_eq!(missing, Err("gone.rs is no source".to_owned()));
    }

    /// A file that implements any one of the traits is covered: one feed moved out of the file that
    /// declares the type is still a source.
    #[test]
    fn a_file_that_implements_any_of_the_traits_is_covered() {
        let files = [
            (PathBuf::from("a.rs"), "impl Shared for A {}".to_owned()),
            (PathBuf::from("a_feed.rs"), "impl Feeds for A {}".to_owned()),
        ];
        let (a, feed) = (files[0].1.as_bytes(), files[1].1.as_bytes());
        let traits = ["Shared", "Feeds"];
        assert_eq!(agree(&[a, feed], &files, &[], &traits), Ok(()));
        assert_eq!(agree(&[a], &files, &[], &traits), Err("a_feed.rs is not listed".to_owned()));
    }
}
