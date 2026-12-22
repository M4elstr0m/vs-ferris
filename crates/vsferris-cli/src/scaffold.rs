use std::fs;
use std::path::Path;

use anyhow::{Context, Result, ensure};

const SDK_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../vsferris");

pub fn create(path: &Path) -> Result<()> {
    let id = path
        .file_name()
        .and_then(|name| name.to_str())
        .context("give the folder a name")?;
    ensure!(
        id.starts_with(|c: char| c.is_ascii_lowercase())
            && id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()),
        "a mod id must be lowercase letters and digits, starting with a letter"
    );
    ensure!(!path.exists(), "{} already exists", path.display());

    let sdk = Path::new(SDK_PATH)
        .canonicalize()
        .context("cannot find the vsferris crate next to the vsferris tool")?;
    let sdk = sdk.display().to_string().replace('\\', "/");

    fs::create_dir_all(path.join("src"))?;
    fs::create_dir_all(path.join("assets").join(id))?;
    fs::write(
        path.join("Cargo.toml"),
        format!(
            r#"[package]
name = "{id}"
version = "0.1.0"
edition = "2024"

[lib]
crate-type = ["cdylib"]

[dependencies]
vsferris = {{ path = "{sdk}" }}

[profile.release]
panic = "abort"

[workspace]
"#
        ),
    )?;
    fs::write(
        path.join("modinfo.json"),
        format!(
            r#"{{
  "type": "code",
  "modid": "{id}",
  "name": "{id}",
  "version": "0.1.0",
  "authors": [],
  "description": "",
  "dependencies": {{ "game": "1.22.0" }}
}}
"#
        ),
    )?;
    fs::write(path.join(".gitignore"), "/target/\n/dist/\n")?;
    fs::create_dir_all(path.join(".cargo"))?;
    fs::write(path.join(".cargo/config.toml"), CARGO_CONFIG)?;
    fs::write(path.join("src/lib.rs"), STARTER)?;
    println!(
        "Created {}. Next: vsferris build {}",
        path.display(),
        path.display()
    );
    Ok(())
}

// `vsferris build` sets this itself; the file is for editors and `cargo clippy`.
const CARGO_CONFIG: &str = r#"[target.wasm32-unknown-unknown]
rustflags = ["--cfg", 'getrandom_backend="custom"']
"#;

const STARTER: &str = r#"use vsferris::prelude::*;

#[derive(Default)]
struct MyMod;

#[vsferris::class(ModSystem)]
impl MyMod {
    fn start_server_side(&self, api: ICoreServerAPI) {
        api.event().on_player_now_playing(on(Self::greet));
    }
}

impl MyMod {
    fn greet(&self, player: IServerPlayer) {
        player.send_message(
            GlobalConstants::general_chat_group(),
            &format!("Hello, {}!", player.player_name()),
            EnumChatType::Notification,
        );
    }
}
"#;
