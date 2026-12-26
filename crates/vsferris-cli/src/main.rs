// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! `vsferris`: creates, builds, tests, installs and runs Vintage Story mods written in Rust.

mod assets;
mod build;
mod changes;
mod doctor;
mod game;
mod glue;
mod locate;
mod markdown;
mod picker;
mod reference;
mod relaxed;
mod run;
mod scaffold;
mod style;
mod update;
mod viewer;

use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, Subcommand};

use crate::build::Purpose;
use crate::scaffold::Template;

#[derive(Parser)]
#[command(name = "vsferris", version, about, styles = style::help())]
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
        /// What the project starts with; asked when left out in a terminal.
        #[arg(long, short)]
        template: Option<Template>,
    },
    /// Make the current folder, or another one, a mod project.
    Init {
        /// The folder, created if missing; other files in it are left alone.
        #[arg(default_value = ".")]
        path: PathBuf,
        /// The mod id, if the folder's name should not be it.
        #[arg(long)]
        id: Option<String>,
        /// What the project starts with; asked when left out in a terminal.
        #[arg(long, short)]
        template: Option<Template>,
    },
    /// Search the API by Rust or C# name; a type's name alone shows the type.
    ///
    /// In a terminal this opens a viewer that searches as you type. Piped, it prints.
    Api {
        /// Words that must all appear in a name or signature.
        words: Vec<String>,
        /// The mod project whose API is searched.
        #[arg(long = "mod", value_name = "FOLDER", default_value = ".")]
        project: PathBuf,
        /// The most results to print.
        #[arg(long, default_value_t = 15)]
        limit: usize,
        /// Print the results instead of opening the viewer.
        #[arg(long)]
        print: bool,
    },
    /// Read the guide: in a viewer in a terminal, else a section or the list of sections.
    Guide {
        /// Words of the section's heading.
        words: Vec<String>,
        /// Print the section instead of opening the viewer.
        #[arg(long)]
        print: bool,
    },
    /// Check that this machine can build mods.
    Doctor,
    /// Install the latest release of vsferris.
    Upgrade,
    #[command(name = update::REFRESH, hide = true)]
    RefreshLatestRelease,
    /// Build a mod into a zip ready for the game.
    Build {
        /// The mod project folder.
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    /// Look for errors without building the zip: the Rust, the overrides and the asset files.
    Check {
        /// Mod project folders.
        #[arg(default_value = ".")]
        paths: Vec<PathBuf>,
    },
    /// Run the mods' `#[vsferris::test]` functions on a throwaway headless server.
    Test {
        /// Run only the tests whose name contains this, or test the mod in this folder.
        name: Option<String>,
        /// Mod project folder; may be repeated.
        #[arg(long = "mod", value_name = "FOLDER", default_value = ".")]
        mods: Vec<PathBuf>,
        /// Show everything the server says.
        #[arg(long)]
        verbose: bool,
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
    /// Run mods on a dedicated server of their own, restarting it when their files change.
    Serve {
        /// Mod project folders.
        #[arg(default_value = ".")]
        paths: Vec<PathBuf>,
        /// Where the test server keeps its world and logs.
        #[arg(long, default_value = "target/vsferris-server")]
        data_path: PathBuf,
        /// Port for the test server.
        #[arg(long, default_value_t = 42421)]
        port: u16,
        /// Do not rebuild and restart when a file of a mod changes.
        #[arg(long)]
        once: bool,
    },
    /// Build mods and start the game with them.
    Play {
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
    let action = Cli::parse().action;
    let mut notice = match action {
        Action::Upgrade | Action::RefreshLatestRelease => None,
        _ => update::notice(),
    };
    // These run until they are stopped, so what they would say at the end is said first.
    if matches!(action, Action::Serve { .. } | Action::Play { .. })
        && let Some(notice) = notice.take()
    {
        eprintln!("{}", style::notice(&notice));
    }
    let result = run(action);
    if let Some(notice) = notice {
        eprintln!("\n{}", style::notice(&notice));
    }
    result
}

fn done(word: &str) -> String {
    style::paint(|palette| palette.strong, word)
}

fn run(action: Action) -> Result<()> {
    match action {
        Action::New { path, template } => scaffold::new(&path, template),
        Action::Init { path, id, template } => scaffold::init(&path, id.as_deref(), template),
        Action::Api {
            words,
            project,
            limit,
            print,
        } => reference::api(&project, &words, limit, print),
        Action::Guide { words, print } => reference::guide(&words, print),
        Action::Doctor => doctor::doctor(),
        Action::Upgrade => update::upgrade(),
        Action::RefreshLatestRelease => update::refresh().map(drop),
        Action::Build { path } => {
            let built = build::build(&path, &game::install_dir()?, Purpose::Release)?;
            println!("{} {}", done("Built"), built.zip.display());
            Ok(())
        }
        Action::Check { paths } => {
            for path in &paths {
                let name = build::check(path)?;
                println!("{name} {}", style::paint(|palette| palette.good, "is fine"));
            }
            Ok(())
        }
        Action::Test {
            name,
            mods,
            verbose,
            isolated,
            standard_world,
        } => {
            // `vsferris test mymod` means the folder, as it does for the other commands.
            let folder = name
                .as_deref()
                .map(PathBuf::from)
                .filter(|folder| folder.join("modinfo.json").is_file());
            let (mods, filter) = match folder {
                Some(folder) if mods == [PathBuf::from(".")] => (vec![folder], None),
                _ => (mods, name),
            };
            run::test(
                &mods,
                &run::TestOptions {
                    verbose,
                    filter,
                    isolated,
                    standard_world,
                },
            )
        }
        Action::Install { path, data_path } => {
            let built = build::build(&path, &game::install_dir()?, Purpose::Release)?;
            let mods = data_path.map_or_else(game::data_dir, Ok)?.join("Mods");
            let target = build::install(&built.zip, &mods)?;
            println!("{} {}", done("Installed"), target.display());
            Ok(())
        }
        Action::Serve {
            paths,
            data_path,
            port,
            once,
        } => run::serve(&paths, data_path, port, !once),
        Action::Play {
            paths,
            world,
            data_path,
            dry_run,
        } => run::play(&paths, data_path, world.as_deref(), dry_run),
    }
}
