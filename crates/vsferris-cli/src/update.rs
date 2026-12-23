// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! Notices new releases of `vsferris` on GitHub, and installs them.

use std::fs;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};

use crate::game;

/// The hidden command that asks GitHub and writes down the answer.
pub const REFRESH: &str = "refresh-latest-release";

const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");
const CURRENT: &str = env!("CARGO_PKG_VERSION");
/// The commit a released program was built at, which `just release` records.
pub const RELEASED: Option<&str> = option_env!("VSFERRIS_RELEASE_COMMIT");
/// The folder this program was built from. A released program names none.
pub const BUILT_FROM: &str = match RELEASED {
    Some(_) => "",
    None => env!("CARGO_MANIFEST_DIR"),
};
const OPT_OUT: &str = "VSFERRIS_NO_UPDATE_CHECK";
const BETWEEN_CHECKS: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Debug, Default, PartialEq)]
struct Known {
    checked: u64,
    latest: Option<String>,
}

impl Known {
    fn parse(text: &str) -> Self {
        let mut lines = text.lines();
        Known {
            checked: lines.next().and_then(|line| line.parse().ok()).unwrap_or(0),
            latest: lines.next().filter(|tag| !tag.is_empty()).map(String::from),
        }
    }

    fn stale(&self, now: u64) -> bool {
        // A time in the future means the clock was changed.
        self.checked > now || now - self.checked >= BETWEEN_CHECKS.as_secs()
    }

    fn read(file: &Path) -> Self {
        fs::read_to_string(file).map_or_else(|_| Self::default(), |text| Self::parse(&text))
    }

    fn write(&self, file: &Path) -> Result<()> {
        fs::create_dir_all(file.parent().context("a file in a folder")?)?;
        let draft = file.with_extension(std::process::id().to_string());
        let latest = self.latest.as_deref().unwrap_or_default();
        fs::write(&draft, format!("{}\n{latest}\n", self.checked))?;
        fs::rename(&draft, file)?;
        Ok(())
    }
}

/// What to say about a newer release, from what is already known. Once a day this also starts
/// a process of its own to ask GitHub, so no command waits for the network.
pub fn notice() -> Option<String> {
    if std::env::var_os(OPT_OUT).is_some() || !std::io::stderr().is_terminal() {
        return None;
    }
    let file = known_file()?;
    let mut known = Known::read(&file);
    let now = now();
    if known.stale(now) {
        // Written first, so that a failure or a second command does not ask again today.
        known.checked = now;
        if known.write(&file).is_ok() {
            start_refresh();
        }
    }
    message(known.latest.as_deref()?, CURRENT)
}

fn message(latest: &str, current: &str) -> Option<String> {
    (version(latest)? > version(current)?).then(|| {
        format!(
            "vsferris {} is available (this is {current}). Run `vsferris upgrade`.",
            latest.trim_start_matches('v')
        )
    })
}

/// Asks GitHub now and remembers the answer.
pub fn refresh() -> Result<String> {
    let tag = latest_release()?;
    if let Some(file) = known_file() {
        Known {
            checked: now(),
            latest: Some(tag.clone()),
        }
        .write(&file)?;
    }
    Ok(tag)
}

pub fn upgrade() -> Result<()> {
    let tag = refresh()?;
    let latest = version(&tag).with_context(|| format!("the latest release is tagged `{tag}`"))?;
    if Some(latest) <= version(CURRENT) {
        println!("vsferris {CURRENT} is up to date (the latest release is {tag}).");
        return Ok(());
    }
    // Found before the program is renamed.
    let program = std::env::current_exe()?;
    let root = install_root(&program);
    if RELEASED.is_some() && root.is_none() {
        bail!(
            "cargo can only replace a program that is in a `bin` folder: move this one to \
             ~/.cargo/bin and run `vsferris upgrade` again, or download {tag} from \
             {REPOSITORY}/releases"
        );
    }
    if RELEASED.is_none() && !installed_by_cargo(BUILT_FROM) {
        bail!(
            "this vsferris was built from {BUILT_FROM}, so update that folder to {tag} and \
             run `cargo install --path` on it again"
        );
    }
    println!("Installing vsferris {tag} (this is {CURRENT})");
    let mut cargo = Command::new("cargo");
    cargo
        .args(["install", "vsferris-cli", "--locked", "--force"])
        .args(["--git", REPOSITORY, "--tag", &tag]);
    if let Some(root) = root {
        cargo.arg("--root").arg(root);
    }
    let replaced = set_aside()?;
    let installed = cargo.status().context("cannot run cargo");
    if !matches!(&installed, Ok(status) if status.success())
        && let Some((old, new)) = &replaced
    {
        fs::rename(old, new)?;
    }
    if !installed?.success() {
        bail!("cargo could not install {tag}");
    }
    println!(
        "Done. Your mods stay on the API they have; `vsferris check` in one says how to move it."
    );
    Ok(())
}

/// The commit a new mod is pinned to, when cargo installed this tool from git.
pub fn revision_of(built_from: &str) -> Option<&str> {
    // Cargo keeps a checkout under `git/checkouts/<repository>/<commit>/`.
    let (_, checkout) = built_from.split_once("/git/checkouts/")?;
    checkout.split('/').nth(1)
}

/// What to tell someone whose mod is pinned to another commit than this tool was built from.
pub fn pin_warning(manifest: &str) -> Option<String> {
    let built_from = BUILT_FROM.replace('\\', "/");
    other_pin(manifest, RELEASED.or_else(|| revision_of(&built_from))?)
}

fn other_pin(manifest: &str, ours: &str) -> Option<String> {
    let line = manifest.lines().find(|line| {
        line.split('=')
            .next()
            .is_some_and(|key| key.trim() == "vsferris")
    })?;
    let theirs = line.split_once("rev = \"")?.1.split('"').next()?;
    (!theirs.starts_with(ours) && !ours.starts_with(theirs)).then(|| {
        format!(
            "warning: this mod uses the API of vs-ferris {theirs}, and this vsferris was built \
             from {ours}; to move the mod, set `rev = \"{ours}\"` for vsferris in its Cargo.toml"
        )
    })
}

// The `--root` this program was installed with, or Cargo's own folder, so that an upgrade
// replaces it rather than installing a second one.
fn install_root(program: &Path) -> Option<&Path> {
    let folder = program.parent()?;
    (folder.file_name()? == "bin")
        .then(|| folder.parent())
        .flatten()
}

// Windows does not let a running program be overwritten, only renamed.
fn set_aside() -> Result<Option<(PathBuf, PathBuf)>> {
    if !cfg!(windows) {
        return Ok(None);
    }
    let program = std::env::current_exe()?;
    let old = program.with_extension("exe.old");
    let _ = fs::remove_file(&old);
    fs::rename(&program, &old)?;
    Ok(Some((old, program)))
}

fn installed_by_cargo(built_from: &str) -> bool {
    let built_from = built_from.replace('\\', "/");
    built_from.contains("/git/checkouts/") || built_from.contains("/registry/src/")
}

fn latest_release() -> Result<String> {
    let project = REPOSITORY
        .strip_prefix("https://github.com/")
        .context("the repository is not on GitHub")?;
    let path = format!("repos/{project}/releases/latest");
    // `gh` carries the user's login, for a fork that is private or a machine GitHub limits.
    let answer = output(Command::new("curl").args([
        "--fail",
        "--silent",
        "--location",
        "--max-time",
        "15",
        &format!("https://api.github.com/{path}"),
    ]))
    .or_else(|| output(Command::new("gh").args(["api", &path])))
    .context("GitHub has no release to show, or cannot be reached")?;
    tag_of(&answer).context("GitHub's answer names no release")
}

fn output(command: &mut Command) -> Option<String> {
    let output = command.stdin(Stdio::null()).output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

fn tag_of(answer: &str) -> Option<String> {
    let release: serde_json::Value = serde_json::from_str(answer).ok()?;
    let tag = release.get("tag_name")?.as_str()?;
    // The tag goes on a command line and into a file, so only a version will do.
    version(tag).map(|_| tag.to_string())
}

/// `v1.2.3` or `1.2.3`.
fn version(text: &str) -> Option<[u64; 3]> {
    let mut parts = text.strip_prefix('v').unwrap_or(text).split('.');
    let mut number = || parts.next()?.parse().ok();
    let version = [number()?, number()?, number()?];
    parts.next().is_none().then_some(version)
}

fn start_refresh() {
    let Ok(program) = std::env::current_exe() else {
        return;
    };
    let _ = Command::new(program)
        .arg(REFRESH)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

fn known_file() -> Option<PathBuf> {
    game::cache_dir().map(|cache| cache.join("latest-release"))
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn releases_are_compared_as_numbers() {
        assert!(message("v0.10.0", "0.9.0").is_some_and(|text| text.contains("0.10.0")));
        assert_eq!(message("v0.1.0", "0.1.0"), None);
        assert_eq!(message("v0.1.0", "0.2.0"), None);
        assert_eq!(message("nightly", "0.1.0"), None);
    }

    #[test]
    fn only_a_version_is_taken_for_a_tag() {
        assert_eq!(
            tag_of(r#"{"tag_name":"v1.2.3"}"#).as_deref(),
            Some("v1.2.3")
        );
        assert_eq!(tag_of(r#"{"tag_name":"v1.2"}"#), None);
        assert_eq!(tag_of(r#"{"tag_name":"--force"}"#), None);
        assert_eq!(tag_of(r#"{"message":"Not Found"}"#), None);
    }

    #[test]
    fn github_is_asked_once_a_day() {
        let known = Known::parse("1000\nv0.2.0\n");
        assert_eq!(known.latest.as_deref(), Some("v0.2.0"));
        assert!(!known.stale(1000 + BETWEEN_CHECKS.as_secs() - 1));
        assert!(known.stale(1000 + BETWEEN_CHECKS.as_secs()));
        assert!(known.stale(999));
        assert_eq!(Known::parse("garbage"), Known::default());
    }

    #[test]
    fn a_mod_pinned_elsewhere_is_told() {
        let manifest = "[dependencies]\nvsferris = { git = \"https://x\", rev = \"abc1234\" }\n";
        assert!(other_pin(manifest, "abc1234").is_none());
        assert!(
            other_pin(manifest, "def5678")
                .unwrap()
                .contains("rev = \"def5678\"")
        );
        assert!(other_pin("vsferris = { path = \"../vsferris\" }", "def5678").is_none());
    }

    #[test]
    fn an_upgrade_goes_where_the_tool_is() {
        assert_eq!(
            install_root(Path::new("/opt/tools/bin/vsferris")),
            Some(Path::new("/opt/tools"))
        );
        assert_eq!(install_root(Path::new("/opt/tools/vsferris")), None);
    }

    #[test]
    fn a_build_from_a_folder_is_not_replaced() {
        assert!(installed_by_cargo(
            "/home/a/.cargo/git/checkouts/vs-ferris/abc/crates/vsferris-cli"
        ));
        assert!(!installed_by_cargo(BUILT_FROM) || BUILT_FROM.contains(".cargo"));
    }
}
