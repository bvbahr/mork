//! Where a user's own files are, found by asking the system: one rule for every program of mork's,
//! stated here once (D-GFA2WEPZTFD5MWA7). The client asks for the player's folder through the C API
//! (`mork_core_player_folder`) and for its cache, where it keeps content (`mork_core_cache_folder`,
//! `content::cache`); the asset tool keeps its downloads in the same cache.

use std::ffi::OsString;
use std::path::PathBuf;

/// The folder mork keeps its files in, inside each of the user's.
const GAME_FOLDER: &str = "mork";

/// The player's folder: their key and the servers they trust (`net::trust`). `%APPDATA%\mork` on
/// Windows; `$XDG_DATA_HOME/mork`, else `$HOME/.local/share/mork`, elsewhere. `None` when the system
/// names no folder.
#[must_use]
pub fn player_folder() -> Option<PathBuf> {
    player_folder_in(&system)
}

/// The user's cache of mork's files: `%LOCALAPPDATA%\mork` on Windows; `$XDG_CACHE_HOME/mork`, else
/// `$HOME/.cache/mork`, elsewhere. `None` when the system names no folder.
#[must_use]
pub fn cache_folder() -> Option<PathBuf> {
    cache_folder_in(&system)
}

/// The process's environment value `name`, which std reads on Windows through the wide calls.
fn system(name: &str) -> Option<OsString> {
    std::env::var_os(name)
}

/// The folder an environment value names, when it names an absolute one. The XDG Base Directory
/// rule, that a relative path in a variable is to be ignored, as it would be read against whichever
/// folder a program was started in; it holds for every variable a folder is found by, so an empty
/// one is unset.
fn absolute(value: Option<OsString>) -> Option<PathBuf> {
    value.map(PathBuf::from).filter(|path| path.is_absolute())
}

fn player_folder_in(env: &impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let base = if cfg!(windows) {
        absolute(env("APPDATA"))
    } else {
        absolute(env("XDG_DATA_HOME")).or_else(|| absolute(env("HOME")).map(|home| home.join(".local").join("share")))
    };
    base.map(|base| base.join(GAME_FOLDER))
}

fn cache_folder_in(env: &impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let base = if cfg!(windows) {
        absolute(env("LOCALAPPDATA"))
    } else {
        absolute(env("XDG_CACHE_HOME")).or_else(|| absolute(env("HOME")).map(|home| home.join(".cache")))
    };
    base.map(|base| base.join(GAME_FOLDER))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An environment holding only `values`.
    fn environment(values: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> + use<> {
        let values: Vec<(String, OsString)> =
            values.iter().map(|(name, value)| ((*name).to_owned(), OsString::from(value))).collect();
        move |name| values.iter().find(|(held, _)| held == name).map(|(_, value)| value.clone())
    }

    #[cfg(not(windows))]
    #[test]
    fn the_player_folder_is_under_xdg_data_home_else_home() {
        let both = environment(&[("XDG_DATA_HOME", "/data"), ("HOME", "/home/player")]);
        assert_eq!(player_folder_in(&both), Some(PathBuf::from("/data/mork")));
        let home = environment(&[("HOME", "/home/player")]);
        assert_eq!(player_folder_in(&home), Some(PathBuf::from("/home/player/.local/share/mork")));
        assert_eq!(player_folder_in(&environment(&[])), None);
    }

    #[cfg(windows)]
    #[test]
    fn the_player_folder_is_under_appdata() {
        let appdata = environment(&[("APPDATA", r"C:\Users\player\AppData\Roaming"), ("HOME", r"C:\Users\player")]);
        assert_eq!(player_folder_in(&appdata), Some(PathBuf::from(r"C:\Users\player\AppData\Roaming\mork")));
        assert_eq!(player_folder_in(&environment(&[("HOME", r"C:\Users\player")])), None);
    }

    #[cfg(windows)]
    #[test]
    fn the_cache_folder_is_under_localappdata() {
        let local = environment(&[("LOCALAPPDATA", r"C:\Users\player\AppData\Local"), ("HOME", r"C:\Users\player")]);
        assert_eq!(cache_folder_in(&local), Some(PathBuf::from(r"C:\Users\player\AppData\Local\mork")));
        let xdg = environment(&[("XDG_CACHE_HOME", r"C:\cache"), ("HOME", r"C:\Users\player")]);
        assert_eq!(cache_folder_in(&xdg), None, "a Windows client asks the system's own folder");
    }

    #[cfg(not(windows))]
    #[test]
    fn the_cache_folder_is_under_xdg_cache_home_else_home() {
        let both = environment(&[("XDG_CACHE_HOME", "/cache"), ("HOME", "/home/player")]);
        assert_eq!(cache_folder_in(&both), Some(PathBuf::from("/cache/mork")));
        let home = environment(&[("HOME", "/home/player")]);
        assert_eq!(cache_folder_in(&home), Some(PathBuf::from("/home/player/.cache/mork")));
        assert_eq!(cache_folder_in(&environment(&[])), None);
    }

    /// The XDG rule, in both folders: a relative or empty value is passed over for the next.
    #[test]
    fn a_relative_or_empty_folder_is_ignored() {
        for unusable in ["relative/folder", ""] {
            let (player, cache) = if cfg!(windows) {
                (environment(&[("APPDATA", unusable)]), environment(&[("LOCALAPPDATA", unusable)]))
            } else {
                (
                    environment(&[("XDG_DATA_HOME", unusable), ("HOME", unusable)]),
                    environment(&[("XDG_CACHE_HOME", unusable), ("HOME", unusable)]),
                )
            };
            assert_eq!(player_folder_in(&player), None, "{unusable:?}");
            assert_eq!(cache_folder_in(&cache), None, "{unusable:?}");
        }
        #[cfg(not(windows))]
        {
            let data = environment(&[("XDG_DATA_HOME", "relative/folder"), ("HOME", "/home/player")]);
            assert_eq!(player_folder_in(&data), Some(PathBuf::from("/home/player/.local/share/mork")));
            let cache = environment(&[("XDG_CACHE_HOME", "relative/folder"), ("HOME", "/home/player")]);
            assert_eq!(cache_folder_in(&cache), Some(PathBuf::from("/home/player/.cache/mork")));
        }
    }
}
