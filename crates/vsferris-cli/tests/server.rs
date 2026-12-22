//! Runs the smoke, sting and tour mods on a real dedicated server. Needs the game, so it is ignored
//! by default; run it with `just smoke`.

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(300);

#[test]
#[ignore = "needs a Vintage Story install"]
fn mods_work_on_a_real_server() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let data = root.join("target/vsferris-smoke");
    if data.exists() {
        std::fs::remove_dir_all(&data).expect("cannot clear the old test world");
    }
    let mut server = Command::new(env!("CARGO_BIN_EXE_vsferris"))
        .current_dir(&root)
        .args([
            "server",
            "examples/smoke",
            "examples/sting",
            "examples/tour",
            "--port",
            "42499",
        ])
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
    if finished {
        writeln!(console, "/smokepanic").expect("console closed");
        finished = wait_for("deliberate panic", &mut log);
        writeln!(console, "/smokecheck one two").expect("console closed");
        finished &= wait_for("command after panic", &mut log);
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
    let failures: Vec<&String> = log
        .iter()
        .filter(|line| line.contains("SMOKE FAIL"))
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
    ] {
        assert!(
            log.iter().any(|line| line.contains(expected)),
            "missing: {expected}"
        );
    }
}
