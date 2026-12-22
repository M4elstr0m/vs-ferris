// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! `vsferris`: creates, builds, installs and runs Vintage Story mods written in Rust.

mod build;
mod game;
mod glue;
mod locate;
mod scaffold;

use std::path::PathBuf;
use std::process::Command;

#[cfg(not(unix))]
use anyhow::ensure;
use anyhow::{Context, Result};
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(version, about)]
struct Cli {
    #[command(subcommand)]
    action: Action,
}

#[derive(Subcommand)]
enum Action {
    /// Create a new mod project.
    New {
        /// Folder to create; its name becomes the mod id.
        path: PathBuf,
    },
    /// Make the current folder, or another one, a mod project with a hello world.
    Init {
        /// The folder; other files in it are left alone.
        #[arg(default_value = ".")]
        path: PathBuf,
        /// The mod id, if the folder's name should not be it.
        #[arg(long)]
        id: Option<String>,
    },
    /// Build a mod into a zip ready for the game.
    Build {
        /// The mod project folder.
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    /// Build a mod and copy it into the game's Mods folder.
    Install {
        /// The mod project folder.
        #[arg(default_value = ".")]
        path: PathBuf,
        /// The game's data folder, if not the default one.
        #[arg(long)]
        data_path: Option<PathBuf>,
    },
    /// Build mods and run them on a dedicated server with its own throwaway data folder.
    Server {
        /// Mod project folders.
        #[arg(default_value = ".")]
        paths: Vec<PathBuf>,
        /// Where the test server keeps its world and logs.
        #[arg(long, default_value = "target/vsferris-server")]
        data_path: PathBuf,
        /// Port for the test server.
        #[arg(long, default_value_t = 42421)]
        port: u16,
    },
}

fn main() -> Result<()> {
    match Cli::parse().action {
        Action::New { path } => scaffold::new(&path),
        Action::Init { path, id } => scaffold::init(&path, id.as_deref()),
        Action::Build { path } => {
            let zip = build::build(&path, &game::install_dir()?)?;
            println!("Built {}", zip.display());
            Ok(())
        }
        Action::Install { path, data_path } => {
            let zip = build::build(&path, &game::install_dir()?)?;
            let mods = data_path.map_or_else(game::data_dir, Ok)?.join("Mods");
            let target = build::install(&zip, &mods)?;
            println!("Installed {}", target.display());
            Ok(())
        }
        Action::Server {
            paths,
            data_path,
            port,
        } => serve(&paths, data_path, port),
    }
}

fn serve(paths: &[PathBuf], data_path: PathBuf, port: u16) -> Result<()> {
    let game = game::install_dir()?;
    let data_path = std::path::absolute(data_path)?;
    let mods = data_path.join("vsferris-mods");
    if mods.exists() {
        std::fs::remove_dir_all(&mods)?;
    }
    for path in paths {
        build::install(&build::build(path, &game)?, &mods)?;
        // The mods it builds on have to run beside it.
        for library in build::library_mods(path)? {
            build::install(&library, &mods)?;
        }
    }
    let mut server = Command::new("dotnet");
    server
        .arg(game.join("VintagestoryServer.dll"))
        .arg("--dataPath")
        .arg(&data_path)
        .arg("--addModPath")
        .arg(&mods)
        .arg("--port")
        .arg(port.to_string())
        .arg("--ip")
        .arg("127.0.0.1")
        .current_dir(&game);
    run_in_place(server).context("cannot start the server")
}

// Becoming the server means that stopping `vsferris` stops it too.
#[cfg(unix)]
fn run_in_place(mut command: Command) -> Result<()> {
    Err(std::os::unix::process::CommandExt::exec(&mut command).into())
}

#[cfg(not(unix))]
fn run_in_place(mut command: Command) -> Result<()> {
    let status = command.status()?;
    ensure!(status.success(), "the server exited with {status}");
    Ok(())
}
