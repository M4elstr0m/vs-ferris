//! Runs the smoke, pincer and tour mods on a real dedicated server. Needs the game, so it is ignored
//! by default; run it with `just smoke`.

mod common;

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

// The Rust library mod that `bridge` binds and `caller`, a C# mod, references.
fn build_the_library_and_its_callers(root: &Path, data: &Path) {
    let library = root.join("crates/vsferris-cli/tests/rockpool");
    let built = Command::new(env!("CARGO_BIN_EXE_vsferris"))
        .arg("build")
        .arg(&library)
        .status()
        .expect("cannot run vsferris");
    assert!(built.success(), "the library mod did not build");
    let zip = "rockpool_0.1.0.zip";
    std::fs::copy(
        library.join("dist").join(zip),
        root.join("crates/vsferris-cli/tests/bridge/libs").join(zip),
    )
    .expect("the library's zip");
    let dll = std::path::absolute(library.join("target/vsferris/rockpool/out/rockpool.dll"))
        .expect("a path");
    common::build_csharp(
        root,
        "Caller",
        "1.0.0",
        &[("Library", &dll.display().to_string())],
        &data.join("Mods"),
    );
}

#[test]
#[ignore = "needs a Vintage Story install"]
fn mods_work_on_a_real_server() {
    // Without the `..`, which the game refuses in the path of a mod's settings since 1.23.
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("the repository");
    let data = root.join("target/vsferris-smoke");
    if data.exists() {
        std::fs::remove_dir_all(&data).expect("cannot clear the old test world");
    }
    common::build_the_other_mod(
        &root,
        &root.join("crates/vsferris-cli/tests/bridge/libs"),
        "",
    );
    build_the_library_and_its_callers(&root, &data);
    let hello = scaffold_a_mod(&root);
    let mut server = Command::new(env!("CARGO_BIN_EXE_vsferris"))
        .current_dir(&root)
        .args([
            "serve",
            "--once",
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
    let called =
        log.iter().any(|line| line.contains("CALLER done")) || wait_for("CALLER done", &mut log);
    // Nothing has gone wrong on purpose yet, but for the panic `caller` asks for.
    let errors: Vec<String> = log
        .iter()
        .filter(|line| {
            line.contains("[Server Error]")
                && !line.contains("[rockpool] panicked")
                && !line.contains("[rockpool] pinch failed")
                && !line.contains("[rockpool] a subscriber of CrabAdded threw")
                && !line.contains("[bridge] RockpoolApi.Sink threw")
        })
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
        .filter(|line| {
            ["SMOKE FAIL", "BRIDGE FAIL", "CALLER FAIL"]
                .iter()
                .any(|failure| line.contains(failure))
        })
        .collect();
    assert!(failures.is_empty(), "{failures:#?}");
    assert!(called, "the C# caller never reported back");
    for expected in [
        "CALLER ok: a panic is an exception",
        "CALLER ok: an event carries objects",
        "BRIDGE ok: a rust mod calls what another exports",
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
    ] {
        assert!(
            log.iter().any(|line| line.contains(expected)),
            "missing: {expected}"
        );
    }
}
