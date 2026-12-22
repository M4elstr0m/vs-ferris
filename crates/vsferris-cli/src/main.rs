// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! `vsferris`: creates, builds, tests, installs and runs Vintage Story mods written in Rust.

mod build;
mod doctor;
mod game;
mod glue;
mod locate;
mod run;
mod scaffold;

use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, Subcommand};

use crate::build::Purpose;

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
    /// Check that this machine can build mods.
    Doctor,
    /// Build a mod into a zip ready for the game.
    Build {
        /// The mod project folder.
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    /// Run the mods' `#[vsferris::test]` functions on a throwaway headless server.
    Test {
        /// Mod project folders.
        #[arg(default_value = ".")]
        paths: Vec<PathBuf>,
        /// Show everything the server says.
        #[arg(long)]
        verbose: bool,
        /// Run only the tests whose name contains this.
        #[arg(long, short)]
        filter: Option<String>,
        /// Give each test a server and a world of its own, which is slower.
        #[arg(long)]
        isolated: bool,
        /// Generate an ordinary world instead of a flat one.
        #[arg(long)]
        standard_world: bool,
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
        /// Rebuild and restart the server when a file of a mod changes.
        #[arg(long)]
        watch: bool,
    },
    /// Build mods and start the game with them.
    Client {
        /// Mod project folders.
        #[arg(default_value = ".")]
        paths: Vec<PathBuf>,
        /// Open this world at once, creating it in creative mode if it does not exist.
        #[arg(long)]
        world: Option<String>,
        /// The game's data folder, if not the default one.
        #[arg(long)]
        data_path: Option<PathBuf>,
        /// Build, then print the command that would start the game.
        #[arg(long)]
        dry_run: bool,
    },
}

fn main() -> Result<()> {
    match Cli::parse().action {
        Action::New { path } => scaffold::new(&path),
        Action::Init { path, id } => scaffold::init(&path, id.as_deref()),
        Action::Doctor => doctor::doctor(),
        Action::Build { path } => {
            let built = build::build(&path, &game::install_dir()?, Purpose::Release)?;
            println!("Built {}", built.zip.display());
            Ok(())
        }
        Action::Test {
            paths,
            verbose,
            filter,
            isolated,
            standard_world,
        } => run::test(
            &paths,
            &run::TestOptions {
                verbose,
                filter,
                isolated,
                standard_world,
            },
        ),
        Action::Install { path, data_path } => {
            let built = build::build(&path, &game::install_dir()?, Purpose::Release)?;
            let mods = data_path.map_or_else(game::data_dir, Ok)?.join("Mods");
            let target = build::install(&built.zip, &mods)?;
            println!("Installed {}", target.display());
            Ok(())
        }
        Action::Server {
            paths,
            data_path,
            port,
            watch,
        } => run::serve(&paths, data_path, port, watch),
        Action::Client {
            paths,
            world,
            data_path,
            dry_run,
        } => run::client(&paths, data_path, world.as_deref(), dry_run),
    }
}
