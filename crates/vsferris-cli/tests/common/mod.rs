// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

use std::io::Write;
use std::path::Path;
use std::process::Command;

/// Compiles the C# mod `name` of the tests, with the MSBuild `properties`, and leaves its zip in
/// `folder`.
pub fn build_csharp(
    root: &Path,
    name: &str,
    version: &str,
    properties: &[(&str, &str)],
    folder: &Path,
) {
    let id = name.to_lowercase();
    let source = root.join("crates/vsferris-cli/tests").join(&id);
    let out = root.join("target").join(&id);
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
        .args(
            properties
                .iter()
                .map(|(property, value)| format!("-p:{property}={value}")),
        )
        // What was built without them is not up to date with them.
        .arg("--no-incremental")
        .arg(source.join(format!("{name}.csproj")))
        .status()
        .expect("cannot run dotnet");
    assert!(built.success(), "{name} did not build");
    std::fs::create_dir_all(folder).expect("the mod's folder");
    let zip = std::fs::File::create(folder.join(format!("{id}_{version}.zip"))).expect("the zip");
    let mut zip = zip::ZipWriter::new(zip);
    for (entry, path) in [
        ("modinfo.json".to_owned(), source.join("modinfo.json")),
        (
            format!("{name}.dll"),
            out.join(format!("bin/{name}/release/{name}.dll")),
        ),
    ] {
        zip.start_file(entry, zip::write::SimpleFileOptions::default())
            .expect("an entry");
        zip.write_all(&std::fs::read(path).expect("a built file"))
            .expect("written");
    }
    zip.finish().expect("the zip is written");
}

// The C# mod that Rust mods bind, built with `defines` set.
pub fn build_the_other_mod(root: &Path, libs: &Path, defines: &str) {
    build_csharp(
        root,
        "Otherlib",
        "1.0.0",
        &[("DefineConstants", defines)],
        libs,
    );
}
