// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

use std::io::Write;
use std::path::Path;
use std::process::Command;

// Compiles the C# mod that Rust mods bind, with `defines` set, and leaves its zip in `libs`.
pub fn build_the_other_mod(root: &Path, libs: &Path, defines: &str) {
    let source = root.join("crates/vsferris-cli/tests/otherlib");
    let out = root.join("target/otherlib");
    let game = std::env::var_os("VINTAGE_STORY").map_or_else(
        || {
            std::env::home_dir()
                .expect("a home folder")
                .join("Games/VintageStory/installed")
        },
        std::path::PathBuf::from,
    );
    let built = Command::new("dotnet")
        .args([
            "build",
            "-c",
            "Release",
            "--nologo",
            "-v",
            "quiet",
            "--artifacts-path",
        ])
        .arg(&out)
        .arg(format!("-p:VintageStory={}", game.display()))
        .arg(format!("-p:DefineConstants={defines}"))
        // What was built without them is not up to date with them.
        .arg("--no-incremental")
        .arg(source.join("Otherlib.csproj"))
        .status()
        .expect("cannot run dotnet");
    assert!(built.success(), "the other mod did not build");
    std::fs::create_dir_all(libs).expect("the libs folder");
    let zip = std::fs::File::create(libs.join("otherlib_1.0.0.zip")).expect("the zip");
    let mut zip = zip::ZipWriter::new(zip);
    for (name, path) in [
        ("modinfo.json", source.join("modinfo.json")),
        (
            "Otherlib.dll",
            out.join("bin/Otherlib/release/Otherlib.dll"),
        ),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .expect("an entry");
        zip.write_all(&std::fs::read(path).expect("a built file"))
            .expect("written");
    }
    zip.finish().expect("the zip is written");
}
