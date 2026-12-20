//! Where KiCad keeps its user configuration, and whether the libraries of a
//! running Flatpak KiCad are still there.
//!
//! # Configuration directory
//!
//! KiCad resolves its settings directory as
//! `<base>/<settings version>`, where `<base>` is `$KICAD_CONFIG_HOME` when
//! set and otherwise the platform's user configuration directory plus `kicad`.
//! On Linux that directory honours `$XDG_CONFIG_HOME` and falls back to
//! `~/.config`. KiCad's Flatpak sets `XDG_CONFIG_HOME` to
//! `~/.var/app/org.kicad.KiCad/config` inside its sandbox, so the global
//! `sym-lib-table`, `fp-lib-table` and `kicad_common.json` of a Flatpak KiCad
//! live under `~/.var/app/org.kicad.KiCad/config/kicad/<version>/`.
//!
//! A KopperDigger started outside that sandbox (by an MCP client, say) does
//! not see that `XDG_CONFIG_HOME`, so on Linux the Flatpak location is also
//! probed when no variable names a base. The version is chosen per base: a
//! stale `~/.config/kicad/9.0` never hides a `10.0` in the Flatpak location.
//!
//! Windows and macOS keep their fixed bases (`%APPDATA%\kicad`,
//! `~/Library/Preferences/kicad`).
//!
//! # Stale Flatpak libraries
//!
//! A Flatpak update replaces `org.kicad.KiCad.Library.*` on disk while a
//! running KiCad keeps the old, now deleted, deployment mounted under
//! `/app/extensions/…`. The library directories then hold dangling symlinks and
//! every stock library reads as missing, although only restarting KiCad helps.
//! [`check_library_mounts`] and [`dangling_symlink`] detect that state so
//! callers can say so instead of suggesting to register a library.

use serde::Serialize;
use serde_json::{json, Value};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// KiCad settings versions this server understands, newest first.
///
/// A fixed list rather than a directory scan: a nightly writes `10.99`, which
/// must not shadow the stable `10.0` the user actually runs.
pub const SUPPORTED_SETTINGS_VERSIONS: [&str; 3] = ["10.0", "9.0", "8.0"];

/// Flatpak application id of KiCad.
pub const FLATPAK_APP_ID: &str = "org.kicad.KiCad";

/// One configuration base that was considered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ConfigBaseCandidate {
    /// Why this base was considered: `KICAD_CONFIG_HOME`, `XDG_CONFIG_HOME`,
    /// `flatpak`, `home` (`~/.config/kicad`), `appdata` or `macos_preferences`.
    pub source: &'static str,
    pub base: PathBuf,
    /// Supported settings versions present below `base`, newest first.
    pub versions: Vec<String>,
}

/// The resolved KiCad configuration directory and the evidence for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct KicadConfigResolution {
    /// `<base>/<version>` — where the global lib-tables live.
    pub dir: PathBuf,
    pub base: PathBuf,
    pub source: &'static str,
    pub version: String,
    /// Whether `dir` exists. `false` means no settings directory was found and
    /// `dir` is where KiCad would create one.
    pub exists: bool,
    /// Settings version of the KiCad that launched this process, inferred
    /// from the `KICAD<major>_*_DIR` variables KiCad exports to plugins.
    pub running_version_hint: Option<String>,
    /// Every base considered, in priority order.
    pub candidates: Vec<ConfigBaseCandidate>,
}

impl KicadConfigResolution {
    pub fn global_sym_lib_table(&self) -> PathBuf {
        self.dir.join("sym-lib-table")
    }

    pub fn global_fp_lib_table(&self) -> PathBuf {
        self.dir.join("fp-lib-table")
    }

    /// The `kicad_config` block of `get_installation_info`.
    pub fn to_json(&self) -> Value {
        let sym = self.global_sym_lib_table();
        let fp = self.global_fp_lib_table();
        json!({
            "dir": self.dir.display().to_string(),
            "exists": self.exists,
            "source": self.source,
            "version": self.version,
            "running_version_hint": self.running_version_hint,
            "global_sym_lib_table": {
                "path": sym.display().to_string(),
                "exists": sym.is_file(),
            },
            "global_fp_lib_table": {
                "path": fp.display().to_string(),
                "exists": fp.is_file(),
            },
            "search_policy": SEARCH_POLICY,
            "candidates": self.candidates.iter().map(|c| json!({
                "source": c.source,
                "base": c.base.display().to_string(),
                "versions": c.versions,
            })).collect::<Vec<_>>(),
        })
    }
}

/// Human-readable search order, reported with the resolution.
pub const SEARCH_POLICY: &str = "Linux: $KICAD_CONFIG_HOME, else $XDG_CONFIG_HOME/kicad, \
     else the newer of ~/.var/app/org.kicad.KiCad/config/kicad (Flatpak) and ~/.config/kicad \
     (Flatpak on a tie). Windows: %APPDATA%\\kicad. macOS: ~/Library/Preferences/kicad. \
     Below the base, the settings version of the running KiCad if present, else the newest \
     of 10.0, 9.0, 8.0.";

/// Resolve from the process environment.
pub fn resolve() -> KicadConfigResolution {
    resolve_with(|name| std::env::var_os(name))
}

/// Resolve with an explicit environment, so the order can be tested without
/// touching process-wide variables.
pub fn resolve_with(var: impl Fn(&str) -> Option<OsString>) -> KicadConfigResolution {
    let non_empty = |name: &str| var(name).filter(|v| !v.is_empty());

    #[cfg(target_os = "windows")]
    let (candidates, exclusive, hint) = {
        let base = PathBuf::from(non_empty("APPDATA").unwrap_or_default()).join("kicad");
        (vec![candidate("appdata", base)], true, None)
    };

    #[cfg(target_os = "macos")]
    let (candidates, exclusive, hint) = {
        let base = PathBuf::from(non_empty("HOME").unwrap_or_default())
            .join("Library")
            .join("Preferences")
            .join("kicad");
        (vec![candidate("macos_preferences", base)], true, None)
    };

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let (candidates, exclusive, hint) = {
        let hint = running_version_hint(&var);
        let home = PathBuf::from(non_empty("HOME").unwrap_or_default());
        if let Some(dir) = non_empty("KICAD_CONFIG_HOME") {
            (
                vec![candidate("KICAD_CONFIG_HOME", PathBuf::from(dir))],
                true,
                hint,
            )
        } else if let Some(xdg) = non_empty("XDG_CONFIG_HOME") {
            (
                vec![candidate(
                    "XDG_CONFIG_HOME",
                    PathBuf::from(xdg).join("kicad"),
                )],
                true,
                hint,
            )
        } else {
            let flatpak = home
                .join(".var")
                .join("app")
                .join(FLATPAK_APP_ID)
                .join("config")
                .join("kicad");
            let mut list = Vec::new();
            if flatpak.is_dir() {
                list.push(candidate("flatpak", flatpak));
            }
            list.push(candidate("home", home.join(".config").join("kicad")));
            (list, false, hint)
        }
    };

    choose(candidates, exclusive, hint)
}

fn candidate(source: &'static str, base: PathBuf) -> ConfigBaseCandidate {
    let versions = SUPPORTED_SETTINGS_VERSIONS
        .iter()
        .filter(|v| base.join(v).is_dir())
        .map(|v| v.to_string())
        .collect();
    ConfigBaseCandidate {
        source,
        base,
        versions,
    }
}

/// Pick a base and version.
///
/// `exclusive` means the first candidate was named by a variable and is used
/// even when it holds no settings yet — KiCad would not look elsewhere either.
/// Otherwise the running KiCad's version wins where present, then the newest
/// version across all candidates, earlier candidates winning ties.
fn choose(
    candidates: Vec<ConfigBaseCandidate>,
    exclusive: bool,
    hint: Option<String>,
) -> KicadConfigResolution {
    let rank = |v: &str| {
        SUPPORTED_SETTINGS_VERSIONS
            .iter()
            .position(|s| *s == v)
            .unwrap_or(usize::MAX)
    };
    let pool = if exclusive {
        &candidates[..1]
    } else {
        &candidates[..]
    };

    let by_hint = hint.as_deref().and_then(|h| {
        pool.iter()
            .find(|c| c.versions.iter().any(|v| v == h))
            .map(|c| (c, h.to_string()))
    });
    let by_newest = || {
        pool.iter()
            .filter_map(|c| c.versions.first().map(|v| (c, v.clone())))
            .min_by_key(|(_, v)| rank(v))
    };
    let (chosen, version, exists) = match by_hint.or_else(by_newest) {
        Some((c, v)) => (c, v, true),
        None => {
            // Nothing exists yet: the base KiCad itself would use, i.e. the
            // first one (for the implicit Linux case that is ~/.config/kicad
            // unless a Flatpak config base already exists).
            let c = &pool[0];
            let v = hint
                .clone()
                .unwrap_or_else(|| SUPPORTED_SETTINGS_VERSIONS[0].to_string());
            (c, v, false)
        }
    };

    KicadConfigResolution {
        dir: chosen.base.join(&version),
        base: chosen.base.clone(),
        source: chosen.source,
        version,
        exists,
        running_version_hint: hint,
        candidates: candidates.clone(),
    }
}

/// The settings version of the KiCad that started this process, if it
/// exported its `KICAD<major>_*_DIR` variables (KiCad does so for plugins).
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn running_version_hint(var: &impl Fn(&str) -> Option<OsString>) -> Option<String> {
    SUPPORTED_SETTINGS_VERSIONS.iter().find_map(|version| {
        let major = version.split('.').next()?;
        ["SYMBOL_DIR", "FOOTPRINT_DIR", "3DMODEL_DIR", "TEMPLATE_DIR"]
            .iter()
            .any(|suffix| {
                var(&format!("KICAD{major}_{suffix}")).is_some_and(|value| !value.is_empty())
            })
            .then(|| version.to_string())
    })
}

// ─── Stale Flatpak library mounts ────────────────────────────────────────────

/// One line of `/proc/self/mountinfo`, reduced to what the check needs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MountEntry {
    /// Path inside the mounted filesystem (field 4).
    pub root: String,
    /// Where it is mounted in this process's namespace (field 5).
    pub mount_point: String,
}

impl MountEntry {
    /// A mount under `/app/extensions/` whose source was deleted on the host:
    /// Flatpak moves a replaced deployment to `.removed/`, and the kernel marks
    /// a deleted mount root with `//deleted`.
    pub fn is_stale_library_mount(&self) -> bool {
        self.mount_point.starts_with("/app/extensions/")
            && (self.root.contains("/.removed/")
                || self.root.ends_with("//deleted")
                || self.root.ends_with(" (deleted)"))
    }
}

/// Parse `/proc/<pid>/mountinfo`. Malformed lines are skipped.
pub fn parse_mountinfo(text: &str) -> Vec<MountEntry> {
    text.lines()
        .filter_map(|line| {
            let mut fields = line.split(' ');
            let root = fields.nth(3)?;
            let mount_point = fields.next()?;
            Some(MountEntry {
                root: unescape_mountinfo(root),
                mount_point: unescape_mountinfo(mount_point),
            })
        })
        .collect()
}

/// The kernel writes space, tab, newline and backslash as `\ooo` octal.
fn unescape_mountinfo(field: &str) -> String {
    let bytes = field.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 4 <= bytes.len() {
            let digits = &bytes[i + 1..i + 4];
            if digits.iter().all(|b| (b'0'..=b'7').contains(b)) {
                let value = digits
                    .iter()
                    .fold(0u32, |acc, b| acc * 8 + u32::from(b - b'0'));
                if let Ok(value) = u8::try_from(value) {
                    out.push(value);
                    i += 4;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Result of checking the library mounts of this process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LibraryMountCheck {
    /// Not inside KiCad's Flatpak sandbox (or not Linux): nothing to check.
    NotApplicable { reason: String },
    /// The check should run but its evidence could not be read. This is not
    /// "no stale mounts".
    Unavailable { reason: String },
    /// `/proc/self/mountinfo` was read.
    Checked {
        /// Mounts under `/app/extensions/`.
        library_mounts: Vec<MountEntry>,
        /// The subset whose source was deleted by an update.
        stale: Vec<MountEntry>,
    },
}

impl LibraryMountCheck {
    pub fn stale_mounts(&self) -> &[MountEntry] {
        match self {
            Self::Checked { stale, .. } => stale,
            _ => &[],
        }
    }

    pub fn is_stale(&self) -> bool {
        !self.stale_mounts().is_empty()
    }

    /// The `library_mounts` block of `get_installation_info`.
    pub fn to_json(&self) -> Value {
        match self {
            Self::NotApplicable { reason } => json!({
                "status": "not_applicable",
                "reason": reason,
                "stale": false,
            }),
            Self::Unavailable { reason } => json!({
                "status": "unavailable",
                "reason": reason,
                "stale": null,
            }),
            Self::Checked {
                library_mounts,
                stale,
            } => json!({
                "status": "checked",
                "source": "/proc/self/mountinfo",
                "stale": !stale.is_empty(),
                "mounts": library_mounts.iter().map(|m| json!({
                    "mount_point": m.mount_point,
                    "root": m.root,
                    "stale": m.is_stale_library_mount(),
                })).collect::<Vec<_>>(),
            }),
        }
    }
}

/// Check this process's `/app/extensions/…` mounts for deleted sources.
pub fn check_library_mounts() -> LibraryMountCheck {
    if !cfg!(target_os = "linux") {
        return LibraryMountCheck::NotApplicable {
            reason: "Flatpak library mounts exist only on Linux".to_string(),
        };
    }
    match std::fs::read_to_string("/proc/self/mountinfo") {
        Ok(text) => check_mountinfo(&text, Path::new("/.flatpak-info").exists()),
        Err(error) => {
            if Path::new("/.flatpak-info").exists() {
                LibraryMountCheck::Unavailable {
                    reason: format!("cannot read /proc/self/mountinfo: {error}"),
                }
            } else {
                LibraryMountCheck::NotApplicable {
                    reason: "not running inside a Flatpak sandbox".to_string(),
                }
            }
        }
    }
}

/// [`check_library_mounts`] for a given mountinfo text.
pub fn check_mountinfo(text: &str, in_flatpak_sandbox: bool) -> LibraryMountCheck {
    let library_mounts: Vec<MountEntry> = parse_mountinfo(text)
        .into_iter()
        .filter(|m| m.mount_point.starts_with("/app/extensions/"))
        .collect();
    if library_mounts.is_empty() && !in_flatpak_sandbox {
        return LibraryMountCheck::NotApplicable {
            reason: "not running inside a Flatpak sandbox".to_string(),
        };
    }
    let stale = library_mounts
        .iter()
        .filter(|m| m.is_stale_library_mount())
        .cloned()
        .collect();
    LibraryMountCheck::Checked {
        library_mounts,
        stale,
    }
}

/// The first of `path` and its ancestors that is a symlink whose target does
/// not exist.
pub fn dangling_symlink(path: &Path) -> Option<PathBuf> {
    path.ancestors()
        .filter(|p| !p.as_os_str().is_empty())
        .find(|p| {
            std::fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink()) && !p.exists()
        })
        .map(Path::to_path_buf)
}

/// Evidence that a library is missing because a running Flatpak KiCad lost
/// its libraries to an update, rather than because it was never registered.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StaleLibraryEvidence {
    pub dangling_paths: Vec<PathBuf>,
    pub stale_mounts: Vec<MountEntry>,
}

/// Extensions a library of `kind` can have below a library directory.
fn library_extensions(kind: &str) -> &'static [&'static str] {
    match kind {
        "symbols" => &["kicad_sym", "kicad_symdir"],
        "footprints" => &["pretty"],
        _ => &[],
    }
}

/// Collect [`StaleLibraryEvidence`] for library `nickname` of `kind`
/// (`symbols` or `footprints`).
///
/// `candidates` are the paths the caller already tried (table entries,
/// install directories). The raw `KICAD<major>_*_DIR` values are probed as
/// well, since a directory that is itself a dangling symlink never makes it
/// into the install-directory list.
pub fn stale_library_evidence(
    nickname: &str,
    kind: &str,
    candidates: &[PathBuf],
) -> Option<StaleLibraryEvidence> {
    stale_library_evidence_with(nickname, kind, candidates, &check_library_mounts())
}

pub fn stale_library_evidence_with(
    nickname: &str,
    kind: &str,
    candidates: &[PathBuf],
    mounts: &LibraryMountCheck,
) -> Option<StaleLibraryEvidence> {
    let suffix = match kind {
        "symbols" => Some("SYMBOL_DIR"),
        "footprints" => Some("FOOTPRINT_DIR"),
        _ => None,
    };
    let mut probe: Vec<PathBuf> = candidates.to_vec();
    if let Some(suffix) = suffix {
        for version in SUPPORTED_SETTINGS_VERSIONS {
            let major = version.split('.').next().unwrap_or_default();
            if let Some(dir) = std::env::var_os(format!("KICAD{major}_{suffix}")) {
                let dir = PathBuf::from(dir);
                for ext in library_extensions(kind) {
                    probe.push(dir.join(format!("{nickname}.{ext}")));
                }
                probe.push(dir);
            }
        }
    }

    let mut dangling: Vec<PathBuf> = Vec::new();
    for path in &probe {
        if let Some(link) = dangling_symlink(path) {
            if !dangling.contains(&link) {
                dangling.push(link);
            }
        }
    }
    let stale_mounts = mounts.stale_mounts().to_vec();
    if dangling.is_empty() && stale_mounts.is_empty() {
        return None;
    }
    Some(StaleLibraryEvidence {
        dangling_paths: dangling,
        stale_mounts,
    })
}

/// The headline of a `stale_kicad_libraries` error.
pub const STALE_LIBRARIES_MESSAGE: &str = "The libraries of the running KiCad were removed by \
     a Flatpak update. Quit KiCad completely and start it again.";

impl StaleLibraryEvidence {
    /// The structured error for library `library`, naming the global table
    /// that was read.
    pub fn into_tool_result(
        self,
        library: &str,
        table: &Path,
    ) -> crate::mcp::protocol::CallToolResult {
        let message = self.message(library, table);
        crate::mcp::protocol::CallToolResult::error_kind(
            crate::mcp::error::ToolErrorKind::StaleKicadLibraries {
                library: library.to_string(),
                dangling_paths: self
                    .dangling_paths
                    .iter()
                    .map(|p| p.display().to_string())
                    .collect(),
                stale_mounts: self
                    .stale_mounts
                    .iter()
                    .map(|m| m.mount_point.clone())
                    .collect(),
                table: table.display().to_string(),
            },
            message,
        )
    }

    /// Plain-text form, for callers that report a message only.
    pub fn message(&self, library: &str, table: &Path) -> String {
        let mut msg = format!("{STALE_LIBRARIES_MESSAGE} Library '{library}' is not readable");
        if !self.dangling_paths.is_empty() {
            msg.push_str(&format!(
                ": dangling symlink {}",
                self.dangling_paths
                    .iter()
                    .map(|p| p.display().to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        if !self.stale_mounts.is_empty() {
            msg.push_str(&format!(
                "; deleted Flatpak mounts: {}",
                self.stale_mounts
                    .iter()
                    .map(|m| format!("{} (from {})", m.mount_point, m.root))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        msg.push_str(&format!(
            ". Global table read: {}. Registering the library again does not help; \
             if the dangling path is one of your own libraries, fix its target instead.",
            table.display()
        ));
        msg
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn env(pairs: &[(&str, &Path)]) -> impl Fn(&str) -> Option<OsString> {
        let map: HashMap<String, OsString> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.as_os_str().to_owned()))
            .collect();
        move |name| map.get(name).cloned()
    }

    fn mkdir(path: &Path) {
        std::fs::create_dir_all(path).unwrap();
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    mod linux {
        use super::*;

        #[test]
        fn only_home_config_9_is_used() {
            let home = tempfile::tempdir().unwrap();
            mkdir(&home.path().join(".config/kicad/9.0"));
            let r = resolve_with(env(&[("HOME", home.path())]));
            assert_eq!(r.dir, home.path().join(".config/kicad/9.0"));
            assert_eq!(r.source, "home");
            assert!(r.exists);
        }

        #[test]
        fn flatpak_10_is_not_hidden_by_an_old_home_9() {
            let home = tempfile::tempdir().unwrap();
            mkdir(&home.path().join(".config/kicad/9.0"));
            let flatpak = home.path().join(".var/app/org.kicad.KiCad/config/kicad");
            mkdir(&flatpak.join("10.0"));
            let r = resolve_with(env(&[("HOME", home.path())]));
            assert_eq!(r.dir, flatpak.join("10.0"));
            assert_eq!(r.source, "flatpak");
            assert_eq!(r.candidates.len(), 2);
        }

        #[test]
        fn a_newer_home_config_beats_an_older_flatpak_config() {
            let home = tempfile::tempdir().unwrap();
            mkdir(&home.path().join(".config/kicad/10.0"));
            mkdir(
                &home
                    .path()
                    .join(".var/app/org.kicad.KiCad/config/kicad/9.0"),
            );
            let r = resolve_with(env(&[("HOME", home.path())]));
            assert_eq!(r.dir, home.path().join(".config/kicad/10.0"));
            assert_eq!(r.source, "home");
        }

        #[test]
        fn xdg_config_home_wins_and_is_not_abandoned_for_an_older_version_elsewhere() {
            let home = tempfile::tempdir().unwrap();
            let xdg = tempfile::tempdir().unwrap();
            mkdir(&home.path().join(".config/kicad/9.0"));
            mkdir(&xdg.path().join("kicad/10.0"));
            let r = resolve_with(env(&[
                ("HOME", home.path()),
                ("XDG_CONFIG_HOME", xdg.path()),
            ]));
            assert_eq!(r.dir, xdg.path().join("kicad/10.0"));
            assert_eq!(r.source, "XDG_CONFIG_HOME");

            // An empty XDG base stays the answer: KiCad would create its
            // settings there, not read ~/.config.
            let empty = tempfile::tempdir().unwrap();
            let r = resolve_with(env(&[
                ("HOME", home.path()),
                ("XDG_CONFIG_HOME", empty.path()),
            ]));
            assert_eq!(r.dir, empty.path().join("kicad/10.0"));
            assert!(!r.exists);
        }

        #[test]
        fn empty_xdg_config_home_counts_as_unset() {
            let home = tempfile::tempdir().unwrap();
            mkdir(&home.path().join(".config/kicad/9.0"));
            let r = resolve_with(env(&[
                ("HOME", home.path()),
                ("XDG_CONFIG_HOME", Path::new("")),
            ]));
            assert_eq!(r.dir, home.path().join(".config/kicad/9.0"));
        }

        #[test]
        fn kicad_config_home_overrides_xdg() {
            let home = tempfile::tempdir().unwrap();
            let xdg = tempfile::tempdir().unwrap();
            let custom = tempfile::tempdir().unwrap();
            mkdir(&xdg.path().join("kicad/10.0"));
            mkdir(&custom.path().join("9.0"));
            let r = resolve_with(env(&[
                ("HOME", home.path()),
                ("XDG_CONFIG_HOME", xdg.path()),
                ("KICAD_CONFIG_HOME", custom.path()),
            ]));
            assert_eq!(r.dir, custom.path().join("9.0"));
            assert_eq!(r.source, "KICAD_CONFIG_HOME");
        }

        #[test]
        fn the_running_kicad_version_is_preferred_within_a_base() {
            let xdg = tempfile::tempdir().unwrap();
            mkdir(&xdg.path().join("kicad/10.0"));
            mkdir(&xdg.path().join("kicad/9.0"));
            let r = resolve_with(env(&[
                ("XDG_CONFIG_HOME", xdg.path()),
                ("KICAD9_SYMBOL_DIR", Path::new("/usr/share/kicad/symbols")),
            ]));
            assert_eq!(r.dir, xdg.path().join("kicad/9.0"));
            assert_eq!(r.running_version_hint.as_deref(), Some("9.0"));
        }

        #[test]
        fn nothing_present_defaults_to_home_config_10() {
            let home = tempfile::tempdir().unwrap();
            let r = resolve_with(env(&[("HOME", home.path())]));
            assert_eq!(r.dir, home.path().join(".config/kicad/10.0"));
            assert!(!r.exists);
        }
    }

    const NORMAL: &str = "\
24 1 0:22 / / rw,relatime - overlay overlay rw
1123 1100 8:2 /var/lib/flatpak/runtime/org.kicad.KiCad.Library.Symbols/x86_64/stable/129cbdeb/files /app/extensions/Library/Symbols ro,nosuid,nodev,relatime master:1 - ext4 /dev/sda2 rw
1124 1100 8:2 /home/u/My\\040Libs /home/u/My\\040Libs rw,relatime - ext4 /dev/sda2 rw
";
    const REMOVED: &str = "\
1123 1100 8:2 /var/lib/flatpak/.removed/org.kicad.KiCad.Library.Symbols-129cbdeb/files//deleted /app/extensions/Library/Symbols ro,nosuid,nodev,relatime master:1 - ext4 /dev/sda2 rw
1125 1100 8:2 /var/lib/flatpak/runtime/org.kicad.KiCad.Library.Footprints/x86_64/stable/aa/files /app/extensions/Library/Footprints ro,relatime - ext4 /dev/sda2 rw
";
    const DELETED_ONLY: &str = "\
1126 1100 8:2 /var/lib/flatpak/runtime/org.kicad.KiCad.Library.Templates/x86_64/stable/bb/files//deleted /app/extensions/Library/Templates ro,relatime - ext4 /dev/sda2 rw
";

    #[test]
    fn mountinfo_parses_fields_and_octal_escapes() {
        let entries = parse_mountinfo(NORMAL);
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[1].mount_point, "/app/extensions/Library/Symbols");
        assert_eq!(entries[2].mount_point, "/home/u/My Libs");
        assert!(parse_mountinfo("garbage\n").is_empty());
    }

    #[test]
    fn a_normal_flatpak_mount_table_is_not_stale() {
        let check = check_mountinfo(NORMAL, true);
        assert!(!check.is_stale(), "{check:?}");
        assert_eq!(check.to_json()["status"], "checked");
        assert_eq!(check.to_json()["mounts"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn a_removed_deployment_is_stale() {
        let check = check_mountinfo(REMOVED, true);
        assert_eq!(check.stale_mounts().len(), 1);
        assert_eq!(
            check.stale_mounts()[0].mount_point,
            "/app/extensions/Library/Symbols"
        );
        assert_eq!(check.to_json()["stale"], true);
    }

    #[test]
    fn a_deleted_mount_root_is_stale() {
        let check = check_mountinfo(DELETED_ONLY, true);
        assert_eq!(check.stale_mounts().len(), 1);
    }

    #[test]
    fn outside_a_sandbox_the_check_does_not_apply() {
        let check = check_mountinfo("24 1 0:22 / / rw - overlay overlay rw\n", false);
        assert!(matches!(check, LibraryMountCheck::NotApplicable { .. }));
        assert!(!check.is_stale());
        assert_eq!(check.to_json()["stale"], false);
    }

    #[test]
    fn an_unavailable_check_is_not_reported_as_healthy() {
        let check = LibraryMountCheck::Unavailable { reason: "x".into() };
        assert_eq!(check.to_json()["status"], "unavailable");
        assert!(check.to_json()["stale"].is_null());
    }

    #[cfg(unix)]
    #[test]
    fn a_dangling_symlink_is_found_on_the_path_or_an_ancestor() {
        let tmp = tempfile::tempdir().unwrap();
        let link = tmp.path().join("Device.kicad_sym");
        std::os::unix::fs::symlink(tmp.path().join("gone/Device.kicad_sym"), &link).unwrap();
        assert_eq!(dangling_symlink(&link), Some(link.clone()));

        let dir_link = tmp.path().join("symbols");
        std::os::unix::fs::symlink(tmp.path().join("gone"), &dir_link).unwrap();
        assert_eq!(
            dangling_symlink(&dir_link.join("Device.kicad_sym")),
            Some(dir_link)
        );

        let real = tmp.path().join("real.kicad_sym");
        std::fs::write(&real, "").unwrap();
        assert_eq!(dangling_symlink(&real), None);
        assert_eq!(dangling_symlink(&tmp.path().join("missing")), None);
    }
}
