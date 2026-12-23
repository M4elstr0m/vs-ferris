// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

use std::fmt::Write;
use std::fs;
use std::path::Path;

use vsferris_translate::{DESCRIBED_MODULE, Interface, export_member};

use crate::{build, game};

/// The module's side of the host, with nothing behind it.
fn stand_in(exports: &[String], namespace: &str) -> String {
    let mut source = format!(
        "using System;\nnamespace {namespace};\n\n\
         internal sealed partial class GuestModule\n{{\n    \
         private byte[] memory = new byte[1];\n    \
         internal byte[] Memory => memory;\n    \
         internal struct Checkpoint {{ }}\n    \
         internal Checkpoint Save() => default;\n    \
         internal void Restore(Checkpoint checkpoint) {{ }}\n    \
         private void Initialize() {{ }}\n    \
         internal void export_vsf_init() {{ }}\n    \
         internal int export_vsf_slots() => 0;\n    \
         internal int export_vsf_current() => 0;\n    \
         internal void export_vsf_release_closure(int id) {{ }}\n    \
         internal void export_vsf_release_instance(int id) {{ }}\n    \
         internal void export_vsf_closure(int id, int slots) {{ }}\n    \
         internal int export_vsf_alloc(int size, int align) => 0;\n    \
         internal void export_vsf_free(int pointer, int size, int align) {{ }}\n    \
         internal void export_vsf_run(int run) {{ }}\n    \
         internal long export_vsf_job(int trampoline, int work, int pointer, int length) => 0;\n"
    );
    for (index, name) in exports.iter().enumerate() {
        let member = export_member(index, name);
        if name.starts_with("n|") {
            let _ = writeln!(source, "    internal int {member}(int slots) => 0;");
        } else if name.starts_with("o|") {
            let _ = writeln!(
                source,
                "    internal void {member}(int instance, int slots) {{ }}"
            );
        }
    }
    source.push_str("}\n");
    source
}

#[test]
#[ignore = "needs a Vintage Story install and several minutes"]
fn every_binding_compiles() {
    let generated = Path::new(vsferris::GENERATED_DIR);
    let read = |file: &str| -> Vec<String> {
        fs::read_to_string(generated.join(file))
            .expect("the generator writes this file")
            .split('\n')
            .filter(|line| !line.is_empty())
            .map(str::to_owned)
            .collect()
    };
    let interface = Interface {
        imports: read("imports.txt")
            .into_iter()
            .map(|spec| (DESCRIBED_MODULE.to_owned(), spec))
            .collect(),
        signatures: Vec::new(),
        exports: read("exports.txt"),
        libraries: Vec::new(),
        api: String::new(),
    };
    let namespace = "VsFerris.everything";
    let glue = super::generate(&interface, namespace).expect("glue for every binding");

    let work = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/every-binding");
    build::write_project(
        &work,
        "everything",
        vec![
            ("GuestModule.g.cs", stand_in(&interface.exports, namespace)),
            ("Glue.g.cs", glue),
        ],
        &[],
        false,
        false,
    )
    .expect("the sources are written");
    build::compile_csharp(&work, "everything", &game::install_dir().expect("the game"))
        .expect("every binding compiles");
}

#[test]
#[ignore = "needs a Vintage Story install and several minutes"]
fn every_override_builds() {
    let sdk = Path::new(env!("CARGO_MANIFEST_DIR")).join("../vsferris");
    let sdk = sdk.display().to_string().replace('\\', "/");
    let work = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/every-override");
    fs::create_dir_all(work.join("src")).expect("the folder is made");
    fs::write(
        work.join("Cargo.toml"),
        format!(
            "[package]\nname = \"everyoverride\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n\
             [lib]\ncrate-type = [\"cdylib\"]\n\n\
             [dependencies]\nvsferris = {{ path = \"{sdk}\", features = [\"engine\"] }}\n\n\
             # The checks are behind the same features as the types they override.\n\
             [features]\ndefault = [\"essentials\", \"survival\", \"creative\", \"engine\"]\n\
             essentials = []\nsurvival = []\ncreative = []\nengine = []\n\n\
             [profile.release]\npanic = \"abort\"\nopt-level = 1\n\n[workspace]\n"
        ),
    )
    .expect("the manifest is written");
    fs::write(
        work.join("modinfo.json"),
        r#"{ "type": "code", "modid": "everyoverride", "name": "everyoverride", "version": "0.1.0" }"#,
    )
    .expect("the mod info is written");
    let checks = fs::read_to_string(Path::new(vsferris::GENERATED_DIR).join("check.rs"))
        .expect("the generator writes check.rs");
    // Stubs that use none of their arguments: thousands of warnings would bury real errors.
    fs::write(
        work.join("src/lib.rs"),
        format!("#![allow(warnings)]\n{checks}"),
    )
    .expect("the checks are written");
    let game = game::install_dir().expect("the game");
    build::build(&work, &game, build::Purpose::Release).expect("every override builds into a mod");
}

// `cargo test` does not run the examples of the generated documentation.
#[test]
#[ignore = "needs a Vintage Story install and several minutes"]
fn every_example_compiles() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let sdk = root.join("crates/vsferris").display().to_string();
    let work = root.join("target/every-example");
    fs::create_dir_all(work.join("src")).expect("the folder is made");
    fs::write(
        work.join("Cargo.toml"),
        format!(
            "[package]\nname = \"everyexample\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n\
             [dependencies]\nvsferris = {{ path = \"{}\" }}\n\n[workspace]\n",
            sdk.replace('\\', "/")
        ),
    )
    .expect("the manifest is written");

    let mut source = String::from("#![allow(dead_code, unused)]\n");
    let examples = fs::read_dir(root.join("crates/vsferris/bindgen/examples"))
        .expect("the examples are there");
    for (number, example) in examples.enumerate() {
        let path = example.expect("an example").path();
        let _ = writeln!(source, "\n// {}\nmod example{number} {{", path.display());
        for line in fs::read_to_string(&path).expect("readable").lines() {
            // rustdoc hides these lines but compiles them.
            let shown = line.strip_prefix("# ").unwrap_or(line);
            let _ = writeln!(source, "{}", if shown == "#" { "" } else { shown });
        }
        source.push_str("}\n");
    }
    fs::write(work.join("src/lib.rs"), source).expect("the examples are written");

    let status = std::process::Command::new("cargo")
        .args(["check", "--target", "wasm32-wasip1"])
        .current_dir(&work)
        .env("CARGO_TARGET_DIR", work.join("target"))
        .status()
        .expect("cargo runs");
    assert!(
        status.success(),
        "an example of the documentation does not compile"
    );
}
