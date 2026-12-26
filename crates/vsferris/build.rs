// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! Generates the bindings from the installed game, so they always match its version.

use std::env;
use std::path::PathBuf;
use std::process::Command;

mod locate;

fn main() {
    println!("cargo::rerun-if-env-changed=VINTAGE_STORY");
    println!("cargo::rerun-if-env-changed=VSFERRIS_BIND");
    if let Some(libraries) = env::var_os("VSFERRIS_BIND") {
        println!(
            "cargo::rerun-if-changed={}",
            PathBuf::from(libraries).display()
        );
    }
    println!("cargo::rerun-if-env-changed=VSFERRIS_NAMES");
    let names =
        env::var_os("VSFERRIS_NAMES").map_or_else(|| "bindgen/names.txt".into(), PathBuf::from);
    println!("cargo::rerun-if-changed={}", names.display());
    println!("cargo::rerun-if-changed=bindgen");
    println!("cargo::rerun-if-changed=locate.rs");
    println!("cargo::rerun-if-changed=src/prelude.rs");
    let game = match locate::install_dir() {
        Ok(game) => game,
        Err(message) => panic!("{message}"),
    };
    println!(
        "cargo::rerun-if-changed={}",
        game.join(locate::API_ASSEMBLY).display()
    );

    let out = PathBuf::from(env::var_os("OUT_DIR").expect("cargo sets OUT_DIR"));
    let generator = out.join("generator");
    dotnet(
        Command::new("dotnet")
            .args(["build", "bindgen/Bindgen.csproj", "-c", "Release"])
            .args(["--nologo", "-v", "quiet", "--disable-build-servers"])
            .arg("--artifacts-path")
            .arg(&generator),
    );
    dotnet(
        Command::new("dotnet")
            .arg(generator.join("bin/Bindgen/release/Bindgen.dll"))
            .arg(&game)
            .arg(&out)
            .arg("bindgen/examples")
            .arg(&names)
            .arg("src/prelude.rs"),
    );
}

fn dotnet(command: &mut Command) {
    // MSBuild reads environment variables as properties, and cargo's names collide.
    for name in ["TARGET", "PROFILE", "DEBUG", "OPT_LEVEL", "HOST"] {
        command.env_remove(name);
    }
    let output = command
        .env("DOTNET_NOLOGO", "1")
        .env("DOTNET_CLI_TELEMETRY_OPTOUT", "1")
        .env("DOTNET_GENERATE_ASPNET_CERTIFICATE", "false")
        .output()
        .unwrap_or_else(|error| panic!("cannot run dotnet ({error}); install the .NET 10 SDK"));
    assert!(
        output.status.success(),
        "generating bindings failed:\n{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}
