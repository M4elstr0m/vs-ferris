//! What a game update does to a mod, with `otherlib` standing for the game: the names stay, and
//! `vsferris check` says what is gone. Needs the game, so it is ignored by default; run it with
//! `just smoke`.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn vsferris(action: &str, project: &Path, names: Option<&Path>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_vsferris"));
    command.arg(action).arg(project);
    if let Some(names) = names {
        command.env("VSFERRIS_NAMES", names);
    }
    command.output().expect("cannot run vsferris")
}

// A mod of its own under `target`, which its build may write in.
fn the_mod(root: &Path) -> PathBuf {
    let project = root.join("target/update/mod");
    fs::create_dir_all(project.join("src")).expect("the project folder");
    let api = root.join("crates/vsferris").display().to_string();
    let manifest = format!(
        "[package]\nname = \"updated\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n\
         [lib]\ncrate-type = [\"cdylib\"]\n\n\
         [dependencies]\nvsferris = {{ path = '{api}' }}\n\n\
         [profile.release]\npanic = \"abort\"\n\n[workspace]\n"
    );
    let modinfo =
        r#"{ "type": "code", "modid": "updated", "name": "updated", "version": "0.1.0" }"#;
    for (name, text) in [
        ("Cargo.toml", manifest.as_str()),
        ("modinfo.json", modinfo),
        ("src/lib.rs", include_str!("update/lib.rs")),
    ] {
        fs::write(project.join(name), text).expect("a project file");
    }
    let _ = fs::remove_file(project.join("vsferris.lock"));
    project
}

// The names file the last bindings of the project were written with.
fn last_names(project: &Path) -> PathBuf {
    let builds = project.join("target/bound/wasm32-wasip1/release/build");
    let mut pending = vec![builds];
    let mut found = Vec::new();
    while let Some(folder) = pending.pop() {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else if path.ends_with("out/names.txt") {
                let written = entry.metadata().and_then(|data| data.modified());
                found.push((written.expect("a time"), path));
            }
        }
    }
    found.into_iter().max().expect("bindings were generated").1
}

#[test]
#[ignore = "needs a Vintage Story install"]
fn a_game_update_keeps_names_and_is_reported() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("the workspace");
    let project = the_mod(&root);
    let libs = project.join("libs");

    common::build_the_other_mod(&root, &libs, "");
    let built = vsferris("build", &project, None);
    assert!(
        built.status.success(),
        "the mod did not build:\n{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let lock = fs::read_to_string(project.join("vsferris.lock")).expect("the build keeps a list");
    for used in ["Races::shout\t", "Races::refuse\t", "Race::describe\t"] {
        assert!(lock.contains(used), "no `{used}` in\n{lock}");
    }
    // What `just names` would have committed.
    let names = root.join("target/update/names.txt");
    fs::copy(last_names(&project), &names).expect("the names are copied");

    common::build_the_other_mod(&root, &libs, "UPDATED");
    let checked = vsferris("check", &project, Some(&names));
    let output = String::from_utf8_lossy(&checked.stderr);
    assert!(
        !checked.status.success(),
        "the mod still compiles:\n{output}"
    );
    for expected in [
        "Races::negate  (C# Races.Negate(int[]))",
        "now: Races::negate  (C# Races.Negate(long[]))",
        "Races::refuse  (C# Races.Refuse())",
        "the game says: use Deny instead",
        "Race::describe  (C# override Race.Describe())",
        "(C# override Race.Describe(bool))",
        "Deprecated now (1):",
        "the game says: use DescribeEach instead",
    ] {
        assert!(output.contains(expected), "no `{expected}` in\n{output}");
    }
    assert!(!output.contains("Races::shout"), "a name moved:\n{output}");

    let after = fs::read_to_string(last_names(&project)).expect("the new names");
    let kept = after
        .lines()
        .any(|line| line == "shout Shout(System.String)");
    let added = after
        .lines()
        .any(|line| line.ends_with(" Shout()") && !line.starts_with("shout "));
    assert!(kept && added, "the new overload took the plain name");
}
