// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! `vsferris new` and `vsferris init`: a mod project holding a hello world.

use std::fs;
use std::io::{self, BufRead, IsTerminal, Write};
use std::path::Path;
use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail, ensure};
use clap::ValueEnum;

use crate::picker::{self, Choice};
use crate::{style, update};

/// What a project is made of; `$id` stands for the mod id.
const MANIFEST: &str = r#"[package]
name = "$id"
version = "0.1.0"
edition = "2024"

[lib]
crate-type = ["cdylib"]

[dependencies]
vsferris = $sdk

[profile.release]
panic = "abort"

# The API is large: without these the build folder is several times the size.
[profile.dev]
debug = false
incremental = false

[workspace]
"#;

const MODINFO: &str = r#"{
  "type": "code",
  "modid": "$id",
  "name": "$id",
  "version": "0.1.0",
  "authors": [],
  "description": "$about.",
  "dependencies": { "game": "1.22.0" }
}
"#;

macro_rules! template_files {
    ($template:literal, $($file:literal => $to:literal),+) => {
        &[$((
            $to,
            include_str!(concat!("../templates/", $template, "/", $file)),
        )),+]
    };
}

/// What a new project starts with.
#[derive(Clone, Copy, PartialEq, Eq, Debug, ValueEnum)]
pub enum Template {
    /// A greeting and a chat command
    Hello,
    /// An item written in Rust
    Item,
    /// A block that remembers what was done to it
    Block,
    /// A creature with a behavior of its own
    Creature,
    /// A screen with a button, and the server behind it
    Screen,
}

impl Template {
    fn name(self) -> String {
        format!("{self:?}").to_lowercase()
    }

    fn choice(self, id: &str) -> Choice {
        let code = self
            .files()
            .iter()
            .find(|(path, _)| *path == "src/lib.rs")
            .map_or("", |(_, contents)| contents);
        // The imports would take the room of what tells the templates apart.
        let preview: Vec<&str> = code
            .lines()
            .skip_while(|line| line.is_empty() || line.starts_with("use "))
            .collect();
        Choice {
            name: self.name(),
            about: self.about(),
            preview: preview.join("\n").replace("$id", id),
        }
    }

    fn about(self) -> String {
        self.to_possible_value()
            .and_then(|value| value.get_help().map(ToString::to_string))
            .unwrap_or_default()
    }

    /// Paths in the project, where `$id` stands for the mod id, and what goes there.
    fn files(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::Hello => template_files!(
                "hello",
                "src/lib.rs" => "src/lib.rs",
                "assets/lang/en.json" => "assets/$id/lang/en.json"
            ),
            Self::Item => template_files!(
                "item",
                "src/lib.rs" => "src/lib.rs",
                "assets/lang/en.json" => "assets/$id/lang/en.json",
                "assets/itemtypes/gadget.json" => "assets/$id/itemtypes/gadget.json"
            ),
            Self::Block => template_files!(
                "block",
                "src/lib.rs" => "src/lib.rs",
                "assets/lang/en.json" => "assets/$id/lang/en.json",
                "assets/blocktypes/counter.json" => "assets/$id/blocktypes/counter.json"
            ),
            Self::Creature => template_files!(
                "creature",
                "src/lib.rs" => "src/lib.rs",
                "assets/lang/en.json" => "assets/$id/lang/en.json",
                "assets/entities/critter.json" => "assets/$id/entities/critter.json"
            ),
            Self::Screen => template_files!(
                "screen",
                "src/lib.rs" => "src/lib.rs",
                "assets/lang/en.json" => "assets/$id/lang/en.json"
            ),
        }
    }
}

// The one asked for, or a question when someone is there to answer it.
fn choose(template: Option<Template>, id: &str) -> Result<Template> {
    if let Some(template) = template {
        return Ok(template);
    }
    let input = io::stdin();
    if !input.is_terminal() || !io::stdout().is_terminal() {
        return Ok(Template::Hello);
    }
    let templates = Template::value_variants();
    let choices: Vec<Choice> = templates.iter().map(|one| one.choice(id)).collect();
    match picker::pick(id, &choices) {
        Ok(Some(chosen)) => Ok(templates[chosen]),
        Ok(None) => bail!("cancelled; no project was written"),
        // A terminal that cannot be drawn on can still be asked.
        Err(_) => ask(&mut input.lock(), &mut io::stdout().lock()),
    }
}

fn ask(input: &mut impl BufRead, output: &mut impl Write) -> Result<Template> {
    let templates = Template::value_variants();
    writeln!(output, "What should the mod start with?")?;
    for (number, template) in templates.iter().enumerate() {
        let about = template.about();
        writeln!(output, "  {}) {:<9} {about}", number + 1, template.name())?;
    }
    loop {
        write!(output, "Choice [1]: ")?;
        output.flush()?;
        let mut line = String::new();
        if input.read_line(&mut line)? == 0 {
            return Ok(Template::Hello);
        }
        let answer = line.trim().to_lowercase();
        if answer.is_empty() {
            return Ok(Template::Hello);
        }
        let chosen = templates.iter().enumerate().find(|(number, template)| {
            answer == (number + 1).to_string() || answer == template.name()
        });
        if let Some((_, template)) = chosen {
            return Ok(*template);
        }
    }
}

/// `vsferris new`: a project in a folder that does not exist yet, named after its mod id.
pub fn new(path: &Path, template: Option<Template>) -> Result<()> {
    let id = folder_name(path)?;
    ensure_valid(&id)?;
    ensure!(!path.exists(), "{} already exists", path.display());
    write_project(path, &id, choose(template, &id)?)?;
    println!(
        "{} {}. Next: {}",
        style::paint(|palette| palette.strong, "Created"),
        path.display(),
        style::paint(
            |palette| palette.accent,
            &format!("cd {} && vsferris test", path.display())
        )
    );
    Ok(())
}

/// `vsferris init`: a project in a folder that may hold other files, none of which are replaced.
pub fn init(path: &Path, id: Option<&str>, template: Option<Template>) -> Result<()> {
    fs::create_dir_all(path)?;
    let folder = path
        .canonicalize()
        .with_context(|| format!("cannot open {}", path.display()))?;
    let id = match id {
        Some(id) => {
            ensure_valid(id)?;
            id.to_owned()
        }
        None => mod_id(&folder_name(&folder)?),
    };
    ensure!(
        !id.is_empty(),
        "no mod id can be made of the folder's name; give one with --id"
    );
    for file in ["Cargo.toml", "modinfo.json", "src/lib.rs"] {
        ensure!(
            !folder.join(file).exists(),
            "{} already exists",
            folder.join(file).display()
        );
    }
    write_project(&folder, &id, choose(template, &id)?)?;
    println!(
        "{} the mod \"{id}\". Next: {}",
        style::paint(|palette| palette.strong, "Created"),
        style::paint(|palette| palette.accent, "vsferris test")
    );
    Ok(())
}

fn folder_name(path: &Path) -> Result<String> {
    path.file_name()
        .and_then(|name| name.to_str())
        .map(str::to_owned)
        .context("give the folder a name")
}

fn ensure_valid(id: &str) -> Result<()> {
    let suggestion = mod_id(id);
    let advice = if suggestion.is_empty() {
        String::new()
    } else {
        format!("; try `{suggestion}`")
    };
    ensure!(
        !id.is_empty() && id == suggestion,
        "a mod id must be lowercase letters and digits, starting with a letter{advice}"
    );
    Ok(())
}

// "My-Mod 2" becomes "mymod2".
fn mod_id(name: &str) -> String {
    name.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .skip_while(char::is_ascii_digit)
        .collect()
}

fn write_project(folder: &Path, id: &str, template: Template) -> Result<()> {
    let sdk = sdk_dependency(update::RELEASED, Path::new(update::BUILT_FROM))?;
    let about = template.about();
    let fill = |text: &str| {
        text.replace("$id", id)
            .replace("$sdk", &sdk)
            .replace("$about", &about)
    };

    let common = [
        ("Cargo.toml", MANIFEST),
        ("modinfo.json", MODINFO),
        (".gitignore", "/target/\n/dist/\n"),
        // What an assistant needs to know to write mods with this API.
        ("CLAUDE.md", include_str!("../templates/CLAUDE.md")),
    ];
    for (file, contents) in common.iter().chain(template.files()) {
        let path = folder.join(fill(file));
        if path.exists() {
            continue;
        }
        fs::create_dir_all(path.parent().context("a file in a folder")?)?;
        fs::write(&path, fill(contents))
            .with_context(|| format!("cannot write {}", path.display()))?;
    }
    start_repository(folder);
    Ok(())
}

// As `cargo new` does, unless the folder is already in a repository. A machine without git is fine.
fn start_repository(folder: &Path) {
    let git = |arguments: &[&str]| {
        Command::new("git")
            .args(arguments)
            .current_dir(folder)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
    };
    if !git(&["rev-parse", "--is-inside-work-tree"]) {
        git(&["init"]);
    }
}

// How a new mod depends on the API follows from how this tool was installed.
fn sdk_dependency(released: Option<&str>, tool: &Path) -> Result<String> {
    let repository = env!("CARGO_PKG_REPOSITORY");
    if let Some(commit) = released {
        return Ok(format!("{{ git = \"{repository}\", rev = \"{commit}\" }}"));
    }
    let installed_from = tool.display().to_string().replace('\\', "/");
    if installed_from.contains("/registry/src/") {
        return Ok(format!("\"={}\"", env!("CARGO_PKG_VERSION")));
    }
    if installed_from.contains("/git/checkouts/") {
        // The API has to be the one this tool was built with, not whatever is newest.
        let pin = update::revision_of(&installed_from)
            .map_or_else(String::new, |commit| format!(", rev = \"{commit}\""));
        return Ok(format!("{{ git = \"{repository}\"{pin} }}"));
    }
    let checkout = tool
        .join("../vsferris")
        .canonicalize()
        .context("cannot find the vsferris crate next to the vsferris tool")?;
    let checkout = checkout.display().to_string().replace('\\', "/");
    Ok(format!("{{ path = \"{checkout}\" }}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mod_ids_come_from_folder_names() {
        assert_eq!(mod_id("My-Mod 2"), "mymod2");
        assert_eq!(mod_id("1crab"), "crab");
        assert_eq!(mod_id("---"), "");
    }

    #[test]
    fn mods_depend_on_the_api_the_way_the_tool_was_installed() {
        let registry = Path::new("/home/a/.cargo/registry/src/index/vsferris-cli-0.1.0");
        let version = env!("CARGO_PKG_VERSION");
        assert_eq!(
            sdk_dependency(None, registry).unwrap(),
            format!("\"={version}\"")
        );
        let git = Path::new("/home/a/.cargo/git/checkouts/vs-ferris/abc/crates/vsferris-cli");
        let pinned = sdk_dependency(None, git).unwrap();
        assert!(
            pinned.starts_with("{ git = ") && pinned.ends_with(", rev = \"abc\" }"),
            "{pinned}"
        );
        let checkout = sdk_dependency(None, Path::new(update::BUILT_FROM)).unwrap();
        assert!(checkout.starts_with("{ path = "));
        let released = sdk_dependency(Some("abc1234567"), Path::new("")).unwrap();
        assert!(released.ends_with(", rev = \"abc1234567\" }"), "{released}");
    }

    #[test]
    fn the_copy_of_the_game_locator_is_current() {
        let original = Path::new(update::BUILT_FROM).join("../vsferris/locate.rs");
        assert_eq!(
            fs::read_to_string(original).unwrap(),
            include_str!("locate.rs")
        );
    }

    #[test]
    fn a_template_is_asked_for_by_number_or_name() {
        let answered = |text: &str| ask(&mut text.as_bytes(), &mut Vec::new()).unwrap();
        assert_eq!(answered("\n"), Template::Hello);
        assert_eq!(answered("3\n"), Template::Block);
        assert_eq!(answered("nothing\ncreature\n"), Template::Creature);
        assert_eq!(answered(""), Template::Hello);
    }

    #[test]
    fn init_keeps_what_is_there() {
        let folder = std::env::temp_dir().join(format!("vsferris-init-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join(".gitignore"), "mine").unwrap();
        init(&folder, Some("ferris"), None).unwrap();
        assert_eq!(
            fs::read_to_string(folder.join(".gitignore")).unwrap(),
            "mine"
        );
        assert!(folder.join("assets/ferris/lang/en.json").is_file());
        assert!(folder.join(".git").is_dir());
        let notes = fs::read_to_string(folder.join("CLAUDE.md")).unwrap();
        assert!(notes.starts_with("# ferris\n") && !notes.contains("$id"));
        assert!(init(&folder, Some("ferris"), None).is_err());
        fs::remove_dir_all(&folder).unwrap();
    }
}
