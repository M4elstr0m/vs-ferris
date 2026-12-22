//! Runs the same Rust natively and through wasm and C#, and requires identical results.

#[path = "guest/src/cases.rs"]
mod cases;

use std::fs;
use std::path::Path;
use std::process::Command;

use vsferris_translate::{Options, translate};

const SEEDS: &[i64] = &[
    0,
    1,
    -1,
    7,
    -250,
    123_456_789,
    -987_654_321_987,
    i32::MIN as i64,
    i32::MAX as i64,
    i64::MIN,
    i64::MAX,
    0x0123_4567_89AB_CDEF,
];

fn run(command: &mut Command) -> String {
    let output = command.output().expect("failed to start a process");
    assert!(
        output.status.success(),
        "{command:?} failed:\n{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("output is not UTF-8")
}

#[test]
fn translated_code_behaves_like_native_code() {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let work = tempfile::tempdir().expect("no temporary directory");
    let guest_target = work.path().join("guest");
    run(Command::new(env!("CARGO"))
        .args(["build", "--release", "--target", "wasm32-unknown-unknown"])
        .arg("--manifest-path")
        .arg(tests.join("guest/Cargo.toml"))
        .arg("--target-dir")
        .arg(&guest_target));
    let wasm =
        fs::read(guest_target.join("wasm32-unknown-unknown/release/translate_test_guest.wasm"))
            .expect("guest module missing");

    let source = translate(
        &wasm,
        &Options {
            namespace: "Harness",
            class: "Guest",
        },
    )
    .expect("translation failed");
    let project = work.path().join("harness");
    fs::create_dir(&project).expect("cannot create the harness");
    for file in ["Harness.csproj", "Program.cs"] {
        fs::copy(tests.join("harness").join(file), project.join(file)).expect("copy failed");
    }
    fs::write(project.join("Guest.g.cs"), source).expect("cannot write the C# source");

    let mut calls = Vec::new();
    let mut expected = Vec::new();
    for case in 0..cases::CASES.len() {
        for &seed in SEEDS {
            calls.push(format!("{case}:{seed}"));
            expected.push(cases::run(case as i32, seed).to_string());
        }
    }

    let output = run(Command::new("dotnet")
        .args(["run", "-c", "Release", "--project"])
        .arg(&project)
        .arg("--")
        .args(&calls)
        .env("DOTNET_NOLOGO", "1")
        .env("DOTNET_CLI_TELEMETRY_OPTOUT", "1"));
    let actual: Vec<&str> = output.lines().collect();

    for ((call, want), got) in calls.iter().zip(&expected).zip(&actual) {
        assert_eq!(got, want, "case:seed {call}");
    }
    assert_eq!(actual.len(), expected.len(), "{output}");
}
