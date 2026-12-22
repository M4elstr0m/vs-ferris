// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! `vsferris new` and `vsferris init`: a mod project holding a hello world.

use std::fs;
use std::path::Path;

use anyhow::{Context, Result, ensure};

const TOOL_DIR: &str = env!("CARGO_MANIFEST_DIR");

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
  "description": "Says hello.",
  "dependencies": { "game": "1.22.0" }
}
"#;

const LANG: &str = r#"{
  "greeting": "Hello, {0}!",
  "hello-world": "Hello, world!",
  "command-hello": "Says hello"
}
"#;

const SOURCE: &str = r#"use vsferris::api::config::Lang;
use vsferris::prelude::*;

#[derive(Default)]
struct MyMod;

#[vsferris::class(ModSystem)]
impl MyMod {
    fn start_server_side(&self, api: ICoreServerAPI) {
        info!("{}", Lang::get("$id:hello-world", &[]));
        api.event().on_player_now_playing(on(Self::greet));
        api.chat_commands()
            .create_with_name("hello")
            .with_description(&Lang::get("$id:command-hello", &[]))
            .requires_privilege("chat")
            .handle_with(on(Self::hello));
    }
}

impl MyMod {
    fn greet(&self, player: IServerPlayer) {
        let greeting = Lang::get("$id:greeting", &[player.player_name().into()]);
        player.send_message(
            GlobalConstants::general_chat_group(),
            &greeting,
            EnumChatType::Notification,
        );
    }

    fn hello(&self, _: TextCommandCallingArgs) -> TextCommandResult {
        TextCommandResult::success_with(&Lang::get("$id:hello-world", &[]), null)
    }
}

// `vsferris test` runs this inside the game.
#[vsferris::test]
async fn a_player_is_greeted_and_says_hello(test: Test) {
    let ferris = test.join("Ferris").await;
    ferris.hears("Hello, Ferris!").await;
    ferris.say("/hello").await;
    ferris.hears("Hello, world!").await;
}
"#;

/// `vsferris new`: a project in a folder that does not exist yet, named after its mod id.
pub fn new(path: &Path) -> Result<()> {
    let id = folder_name(path)?;
    ensure!(
        id == mod_id(&id),
        "a mod id must be lowercase letters and digits, starting with a letter"
    );
    ensure!(!path.exists(), "{} already exists", path.display());
    write_project(path, &id)?;
    println!(
        "Created {}. Next: vsferris server {}",
        path.display(),
        path.display()
    );
    Ok(())
}

/// `vsferris init`: a project in a folder that may hold other files, none of which are replaced.
pub fn init(path: &Path, id: Option<&str>) -> Result<()> {
    fs::create_dir_all(path)?;
    let folder = path
        .canonicalize()
        .with_context(|| format!("cannot open {}", path.display()))?;
    let id = match id {
        Some(id) => {
            ensure!(
                !id.is_empty() && id == mod_id(id),
                "a mod id must be lowercase letters and digits, starting with a letter"
            );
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
    write_project(&folder, &id)?;
    println!("Created the mod \"{id}\". Next: vsferris server");
    Ok(())
}

fn folder_name(path: &Path) -> Result<String> {
    path.file_name()
        .and_then(|name| name.to_str())
        .map(str::to_owned)
        .context("give the folder a name")
}

// "My-Mod 2" becomes "mymod2".
fn mod_id(name: &str) -> String {
    name.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .skip_while(char::is_ascii_digit)
        .collect()
}

fn write_project(folder: &Path, id: &str) -> Result<()> {
    let sdk = sdk_dependency(Path::new(TOOL_DIR))?;
    let lang = format!("assets/{id}/lang/en.json");

    for (file, template) in [
        ("Cargo.toml", MANIFEST),
        ("modinfo.json", MODINFO),
        (lang.as_str(), LANG),
        ("src/lib.rs", SOURCE),
        (".gitignore", "/target/\n/dist/\n"),
    ] {
        let path = folder.join(file);
        if path.exists() {
            continue;
        }
        fs::create_dir_all(path.parent().context("a file in a folder")?)?;
        fs::write(&path, template.replace("$id", id).replace("$sdk", &sdk))
            .with_context(|| format!("cannot write {}", path.display()))?;
    }
    Ok(())
}

// How a new mod depends on the API follows from how this tool was installed.
fn sdk_dependency(tool: &Path) -> Result<String> {
    let installed_from = tool.display().to_string().replace('\\', "/");
    if installed_from.contains("/registry/src/") {
        return Ok(format!("\"{}\"", env!("CARGO_PKG_VERSION")));
    }
    if installed_from.contains("/git/checkouts/") {
        return Ok(format!("{{ git = \"{}\" }}", env!("CARGO_PKG_REPOSITORY")));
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
        assert_eq!(mod_id("1ring"), "ring");
        assert_eq!(mod_id("---"), "");
    }

    #[test]
    fn mods_depend_on_the_api_the_way_the_tool_was_installed() {
        let registry = Path::new("/home/a/.cargo/registry/src/index/vsferris-cli-0.1.0");
        assert_eq!(sdk_dependency(registry).unwrap(), "\"0.1.0\"");
        let git = Path::new("/home/a/.cargo/git/checkouts/vs-ferris/abc/crates/vsferris-cli");
        assert!(sdk_dependency(git).unwrap().starts_with("{ git = "));
        let checkout = sdk_dependency(Path::new(TOOL_DIR)).unwrap();
        assert!(checkout.starts_with("{ path = "));
    }

    #[test]
    fn the_copy_of_the_game_locator_is_current() {
        let original = Path::new(TOOL_DIR).join("../vsferris/locate.rs");
        assert_eq!(
            fs::read_to_string(original).unwrap(),
            include_str!("locate.rs")
        );
    }

    #[test]
    fn init_keeps_what_is_there() {
        let folder = std::env::temp_dir().join(format!("vsferris-init-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join(".gitignore"), "mine").unwrap();
        init(&folder, Some("ferris")).unwrap();
        assert_eq!(
            fs::read_to_string(folder.join(".gitignore")).unwrap(),
            "mine"
        );
        assert!(folder.join("assets/ferris/lang/en.json").is_file());
        assert!(init(&folder, Some("ferris")).is_err());
        fs::remove_dir_all(&folder).unwrap();
    }
}
