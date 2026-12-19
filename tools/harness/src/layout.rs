//! Resolved checkout and bundle paths handed in by `env.sh`'s `harness`, plus the wine runner
//! and log-exclusion suffixes held to `env.sh`, `deploy.sh` and `trial.sh` by `tests/checkout.rs`.
//! Kept free of `crate::` types so `tests/checkout.rs` can load this module directly.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Environment variables passed to wine: `WINEDEBUG=-all` silences Debian's wine32 hint and wine's
/// own diagnostics (L-FKDX656PBBRZCNXK); `MORK_PLAIN_UDP=1` works around wine's UDP socket options
/// (L-2XJVQS2LZWAM7ALV).
pub const WINE_ENV: &[(&str, &str)] = &[("WINEDEBUG", "-all"), ("MORK_PLAIN_UDP", "1")];

/// The wine executable name, matching `scripts/env.sh`'s `wine_runner`.
pub const WINE_PROGRAM: &str = "wine";

/// Folder suffix for temporary server data excluded from `deploy.sh` and `trial.sh` fetches.
pub const DATA_SUFFIX: &str = "-data";

/// Folder suffix for player key directories excluded from `deploy.sh` and `trial.sh` fetches.
pub const PLAYER_SUFFIX: &str = "-player";

/// The file in the assets folder that says `mise run assets` unpacked it. The harness may not depend on
/// core, so core's own test holds this spelling to its `STAMP_FILE`.
pub const UNPACKED_STAMP: &str = ".unpacked";

/// A build variant of the client and server binaries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Variant {
    Linux,
    Asan,
    Windows,
}

impl Variant {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "linux" => Some(Self::Linux),
            "asan" => Some(Self::Asan),
            "windows" => Some(Self::Windows),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Linux => "linux",
            Self::Asan => "asan",
            Self::Windows => "windows",
        }
    }
}

/// The folders `env.sh`'s `harness` resolves once and passes to the harness process.
#[derive(Clone, Debug)]
pub struct Layout {
    pub out: PathBuf,
    pub cargo: PathBuf,
    pub run_dir: PathBuf,
    /// The measured view whose content tree the run reads (`MORK_MEASURED_VIEW`, env.sh's `content_root`);
    /// none for the shipped tree.
    pub measured_view: Option<String>,
}

fn require_env(name: &str) -> Result<PathBuf, String> {
    std::env::var_os(name)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| format!("harness: {name} is not set (call through env.sh's harness)"))
}

impl Layout {
    pub fn from_env() -> Result<Self, String> {
        let _root = require_env("MORK_ROOT")?;
        Ok(Self {
            out: require_env("MORK_OUT")?,
            cargo: require_env("CARGO_TARGET_DIR")?,
            run_dir: require_env("MORK_RUN_DIR")?,
            measured_view: std::env::var("MORK_MEASURED_VIEW").ok().filter(|view| !view.is_empty()),
        })
    }

    pub fn variant_dir(&self, variant: Variant) -> PathBuf {
        self.out.join(variant.as_str())
    }

    pub fn client_binary(&self, variant: Variant) -> PathBuf {
        match variant {
            Variant::Windows => self.variant_dir(variant).join("client.exe"),
            Variant::Linux | Variant::Asan => self.variant_dir(variant).join("client"),
        }
    }

    pub fn other_digest_client_binary(&self, variant: Variant) -> PathBuf {
        match variant {
            Variant::Windows => self.variant_dir(variant).join("client-other-digest.exe"),
            Variant::Linux | Variant::Asan => self.variant_dir(variant).join("client-other-digest"),
        }
    }

    pub fn window_client_binary(&self) -> PathBuf {
        self.variant_dir(Variant::Linux).join("client-window")
    }

    pub fn window_close_binary(&self) -> PathBuf {
        self.variant_dir(Variant::Linux).join("window-close")
    }

    pub fn assets_dir(&self) -> PathBuf {
        self.out.join("assets")
    }

    /// Whether `mise run assets` has unpacked the assets folder.
    pub fn assets_unpacked(&self) -> bool {
        self.assets_dir().join(UNPACKED_STAMP).is_file()
    }

    /// Strips a trailing `.log` suffix from `log` so sibling folders and helper logs share its stem.
    pub fn log_stem(log: &Path) -> PathBuf {
        log.to_str().and_then(|s| s.strip_suffix(".log")).map_or_else(|| log.to_owned(), PathBuf::from)
    }

    /// Player key folder beside `log` (`${log%.log}-player`).
    pub fn player_folder(log: &Path) -> PathBuf {
        PathBuf::from(format!("{}{PLAYER_SUFFIX}", Self::log_stem(log).display()))
    }

    pub fn server_binary(&self, variant: Variant) -> PathBuf {
        match variant {
            Variant::Windows => self.cargo.join("x86_64-pc-windows-gnu/release/mork-server.exe"),
            Variant::Linux | Variant::Asan => self.cargo.join("release/mork-server"),
        }
    }

    pub fn client_identity(&self, variant: Variant) -> PathBuf {
        self.variant_dir(variant).join("identity")
    }

    pub fn server_identity(&self, variant: Variant) -> PathBuf {
        self.server_binary(variant).parent().expect("server binary has a parent directory").join("identity")
    }

    pub fn content_root(&self) -> PathBuf {
        match &self.measured_view {
            Some(view) => self.out.join(format!("content-{view}")),
            None => self.out.join("content"),
        }
    }

    pub fn content_dir(&self, set: &str) -> Result<PathBuf, String> {
        let dir = self.content_root().join(set);
        if dir.is_dir() {
            Ok(dir)
        } else {
            Err(format!("no content set {set} in {}: content.sh compiles it", self.content_root().display()))
        }
    }

    /// Starts a command for `binary` under `variant` (directly on Linux/ASan, via wine on Windows).
    pub fn command(variant: Variant, binary: &Path) -> Command {
        match variant {
            Variant::Windows => {
                let mut command = wine_command();
                command.arg(binary);
                command
            }
            Variant::Linux | Variant::Asan => Command::new(binary),
        }
    }
}

/// A `Command` configured to invoke wine with `WINE_ENV`.
pub fn wine_command() -> Command {
    let mut command = Command::new(WINE_PROGRAM);
    command.envs(WINE_ENV.iter().copied());
    command
}

/// The shell command-line form of the wine runner, held equal to `scripts/env.sh`'s `wine_runner`
/// by `tests/checkout.rs`.
#[allow(dead_code)] // Called from tests/checkout.rs, which loads layout.rs directly.
pub fn wine_runner_line() -> String {
    let mut parts = vec!["env".to_owned()];
    for (key, value) in WINE_ENV {
        parts.push(format!("{key}={value}"));
    }
    parts.push(WINE_PROGRAM.to_owned());
    parts.join(" ")
}

/// Converts a host path to its Windows form under wine (`wine winepath -w`).
pub fn wine_path(path: &Path) -> Result<String, String> {
    let output = wine_command()
        .args(["winepath", "-w"])
        .arg(path)
        .output()
        .map_err(|error| format!("winepath failed to start for {}: {error}", path.display()))?;
    if !output.status.success() {
        return Err(format!(
            "winepath -w {} failed ({}): {}",
            path.display(),
            output.status,
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim_end_matches(['\r', '\n']).to_owned())
}
