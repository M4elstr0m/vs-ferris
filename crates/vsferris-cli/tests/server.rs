//! Runs the smoke, pincer and tour mods on a real dedicated server. Needs the game, so it is ignored
//! by default; run it with `just smoke`.

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(300);

// What `vsferris init` writes must build and run as it is.
fn scaffold_a_mod(root: &Path) -> std::path::PathBuf {
    let folder = root.join("target/scaffold/hellomod");
    for part in ["Cargo.toml", "modinfo.json", "src", "assets", "dist"] {
        let path = folder.join(part);
        let _ = std::fs::remove_dir_all(&path).or_else(|_| std::fs::remove_file(&path));
    }
    let made = Command::new(env!("CARGO_BIN_EXE_vsferris"))
        .arg("init")
        .arg(&folder)
        .status()
        .expect("cannot run vsferris");
    assert!(made.success(), "`vsferris init` failed");
    folder
}

// Compiles the C# mod that `tests/bridge` binds and leaves its zip in that project's `libs`.
fn build_the_other_mod(root: &Path) {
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
        .arg(source.join("Otherlib.csproj"))
        .status()
        .expect("cannot run dotnet");
    assert!(built.success(), "the other mod did not build");
    let libs = root.join("crates/vsferris-cli/tests/bridge/libs");
    std::fs::create_dir_all(&libs).expect("the libs folder");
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

#[test]
#[ignore = "needs a Vintage Story install"]
fn mods_work_on_a_real_server() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let data = root.join("target/vsferris-smoke");
    if data.exists() {
        std::fs::remove_dir_all(&data).expect("cannot clear the old test world");
    }
    build_the_other_mod(&root);
    let hello = scaffold_a_mod(&root);
    let mut server = Command::new(env!("CARGO_BIN_EXE_vsferris"))
        .current_dir(&root)
        .args([
            "server",
            "examples/smoke",
            "examples/pincer",
            "examples/tour",
            "crates/vsferris-cli/tests/bridge",
        ])
        .arg(&hello)
        .args(["--port", "42499"])
        .arg("--data-path")
        .arg(&data)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("cannot start vsferris");

    let mut console = server.stdin.take().expect("no stdin");
    let output = server.stdout.take().expect("no stdout");
    let (sender, lines) = mpsc::channel();
    thread::spawn(move || {
        for line in BufReader::new(output).lines().map_while(Result::ok) {
            println!("{line}");
            if sender.send(line).is_err() {
                break;
            }
        }
    });

    let deadline = Instant::now() + PATIENCE;
    let mut log = Vec::new();
    let wait_for = |needle: &str, log: &mut Vec<String>| {
        while let Ok(line) = lines.recv_timeout(deadline.saturating_duration_since(Instant::now()))
        {
            let found = line.contains(needle);
            log.push(line);
            if found {
                return true;
            }
        }
        false
    };

    let mut finished = wait_for("SMOKE done", &mut log);
    // Nothing has gone wrong on purpose yet.
    let errors: Vec<String> = log
        .iter()
        .filter(|line| line.contains("[Server Error]"))
        .cloned()
        .collect();
    let refused = finished && wait_for("a background job cannot use the game", &mut log);
    if finished {
        writeln!(console, "/smokepanic").expect("console closed");
        finished = wait_for("deliberate panic", &mut log);
        writeln!(console, "/smokecheck one two").expect("console closed");
        finished &= wait_for("command after panic", &mut log);
        writeln!(console, "/hello").expect("console closed");
        finished &= wait_for("Hello, world!", &mut log);
    }
    let _ = writeln!(console, "/stop");
    let stopped = (0..600).any(|_| {
        thread::sleep(Duration::from_millis(100));
        server.try_wait().is_ok_and(|status| status.is_some())
    });
    if !stopped {
        let _ = server.kill();
    }

    assert!(
        finished,
        "the server never reported back; see the output above"
    );
    assert!(errors.is_empty(), "{errors:#?}");
    assert!(refused, "a background job was not kept away from the game");
    let failures: Vec<&String> = log
        .iter()
        .filter(|line| line.contains("SMOKE FAIL") || line.contains("BRIDGE FAIL"))
        .collect();
    assert!(failures.is_empty(), "{failures:#?}");
    for expected in [
        "block behavior placed",
        "block behavior removed",
        "entity behavior spawn",
        "entity behavior tick",
        "entity behavior death",
        "AI task starts",
        "AI task keeps running",
        "args [\"one\", \"two\"]",
        "BRIDGE ok: members of a generic base class",
        "SMOKE ok: background jobs",
        "SMOKE ok: a panic is caught",
        "SMOKE ok: a C# failure is caught",
        "SMOKE ok: the rand crate works",
        "SMOKE ok: an item stack by code",
        "SMOKE ok: a block stack by code",
        "SMOKE ok: no stack of nothing",
        "SMOKE ok: a creature spawned by code",
        "SMOKE ok: settings with defaults",
        "[hellomod] Hello, world!",
    ] {
        assert!(
            log.iter().any(|line| line.contains(expected)),
            "missing: {expected}"
        );
    }
}
