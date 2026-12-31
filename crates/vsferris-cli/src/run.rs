// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! `vsferris serve`, `test` and `play`: building mods and running them.

use std::collections::BTreeSet;
use std::fs;
use std::io::{self, BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Component, Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use anyhow::{Context, Result, bail, ensure};

use crate::build::{self, Purpose};
use crate::{game, style};

const POLL: Duration = Duration::from_millis(500);
const STOP_PATIENCE: Duration = Duration::from_secs(30);
const START_PATIENCE: Duration = Duration::from_secs(300);
// What a test may take beyond its own limit before the server counts as stuck.
const STUCK_PATIENCE: Duration = Duration::from_secs(60);
const SERVER_READY: &str = "Dedicated Server now running";

/// Builds the mods, and those they build on, into a fresh folder the game can load them from.
fn prepare(
    paths: &[PathBuf],
    game: &Path,
    mods: &Path,
    purpose: Purpose,
) -> Result<Vec<build::Built>> {
    if mods.exists() {
        fs::remove_dir_all(mods)?;
    }
    let mut all = Vec::new();
    for path in paths {
        let built = build::build(path, game, purpose)?;
        build::install(&built.zip, mods)?;
        for library in build::library_mods(path)? {
            build::install(&library, mods)?;
        }
        all.push(built);
    }
    Ok(all)
}

fn server_command(game: &Path, data_path: &Path, mods: &Path, port: u16) -> Command {
    let mut server = Command::new("dotnet");
    server
        .arg(game.join("VintagestoryServer.dll"))
        .arg("--dataPath")
        .arg(data_path)
        .arg("--addModPath")
        .arg(mods)
        .arg("--port")
        .arg(port.to_string())
        .args(["--ip", "127.0.0.1"])
        .current_dir(game);
    server
}

// Since 1.23 the game refuses to touch a mod's settings under a path with `..` in it.
fn data_folder(path: impl AsRef<Path>) -> Result<PathBuf> {
    let path = std::path::absolute(path)?;
    if !path.components().any(|part| part == Component::ParentDir) {
        return Ok(path);
    }
    fs::create_dir_all(&path)?;
    Ok(path.canonicalize()?)
}

/// Runs a server on the mods, and with `watch` restarts it whenever their files change.
pub fn serve(paths: &[PathBuf], data_path: PathBuf, port: u16, watch: bool) -> Result<()> {
    let game = game::install_dir()?;
    let data_path = data_folder(data_path)?;
    let mods = data_path.join("vsferris-mods");
    prepare(paths, &game, &mods, Purpose::Release)?;
    if !watch {
        return run_in_place(server_command(&game, &data_path, &mods, port))
            .context("cannot start the server");
    }

    // What is typed here goes to whichever server is running.
    let console: Arc<Mutex<Option<ChildStdin>>> = Arc::default();
    let typed = Arc::clone(&console);
    thread::spawn(move || {
        for line in io::stdin().lock().lines().map_while(Result::ok) {
            if let Some(server) = typed.lock().expect("the console").as_mut() {
                let _ = writeln!(server, "{line}");
            }
        }
    });

    let mut seen = fingerprint(paths);
    let mut server = start(&game, &data_path, &mods, port, &console)?;
    println!("Watching for changes. Ctrl+C ends both the watch and the server.");
    loop {
        thread::sleep(POLL);
        if let Some(status) = server.try_wait()? {
            ensure!(status.success(), "the server exited with {status}");
            return Ok(());
        }
        let now = fingerprint(paths);
        if now == seen {
            continue;
        }
        // Editors write in several steps: wait until the files settle.
        thread::sleep(POLL);
        seen = fingerprint(paths);
        println!("Change seen, rebuilding...");
        // The running server holds the old zips, so build aside and swap once it has stopped.
        let next = data_path.join("vsferris-mods-next");
        match prepare(paths, &game, &next, Purpose::Release) {
            Ok(_) => {
                stop(&mut server, &console)?;
                fs::remove_dir_all(&mods)?;
                fs::rename(&next, &mods)?;
                server = start(&game, &data_path, &mods, port, &console)?;
            }
            Err(error) => eprintln!("{error:#}\nThe server keeps running the last good build."),
        }
    }
}

fn start(
    game: &Path,
    data_path: &Path,
    mods: &Path,
    port: u16,
    console: &Mutex<Option<ChildStdin>>,
) -> Result<Child> {
    let mut server = server_command(game, data_path, mods, port)
        .stdin(Stdio::piped())
        .spawn()
        .context("cannot start the server")?;
    *console.lock().expect("the console") = server.stdin.take();
    Ok(server)
}

// Asks the server to stop, which saves the world, and insists if it does not.
fn stop(server: &mut Child, console: &Mutex<Option<ChildStdin>>) -> Result<()> {
    if let Some(input) = console.lock().expect("the console").as_mut() {
        let _ = writeln!(input, "/stop");
    }
    let deadline = Instant::now() + STOP_PATIENCE;
    while server.try_wait()?.is_none() {
        if Instant::now() > deadline {
            server.kill()?;
            server.wait()?;
            break;
        }
        thread::sleep(POLL);
    }
    Ok(())
}

/// The newest change and the number of files among what goes into a mod.
fn fingerprint(projects: &[PathBuf]) -> (Option<SystemTime>, usize) {
    let mut newest = None;
    let mut files = 0;
    let mut pending: Vec<PathBuf> = projects
        .iter()
        .flat_map(|project| {
            [
                "src",
                "assets",
                "libs",
                "Cargo.toml",
                "modinfo.json",
                "modicon.png",
            ]
            .map(|part| project.join(part))
        })
        .collect();
    while let Some(path) = pending.pop() {
        let Ok(metadata) = fs::metadata(&path) else {
            continue;
        };
        if metadata.is_dir() {
            if let Ok(entries) = fs::read_dir(&path) {
                pending.extend(entries.filter_map(Result::ok).map(|entry| entry.path()));
            }
            continue;
        }
        files += 1;
        newest = newest.max(metadata.modified().ok());
    }
    (newest, files)
}

// Becoming the server means that stopping `vsferris` stops it too.
#[cfg(unix)]
fn run_in_place(mut command: Command) -> Result<()> {
    Err(std::os::unix::process::CommandExt::exec(&mut command).into())
}

#[cfg(not(unix))]
fn run_in_place(mut command: Command) -> Result<()> {
    let status = command.status()?;
    ensure!(status.success(), "the server exited with {status}");
    Ok(())
}

/// How `vsferris test` runs.
#[derive(Default)]
pub struct TestOptions {
    /// Show everything the server says.
    pub verbose: bool,
    /// Run only the tests whose name contains this.
    pub filter: Option<String>,
    /// Give each test a server and a world of its own.
    pub isolated: bool,
    /// Generate an ordinary world instead of a flat one.
    pub standard_world: bool,
}

/// Loads the mods on a throwaway server, runs their tests there and reports.
pub fn test(paths: &[PathBuf], options: &TestOptions) -> Result<()> {
    let game = game::install_dir()?;
    let first = paths.first().context("name a mod to test")?;
    // Only ever a folder of ours: it is emptied before each run.
    let folder = data_folder(first)?.join("target/vsferris-test");
    let mods = folder.join("mods");
    let built = prepare(paths, &game, &mods, Purpose::Test)?;
    let filter = options.filter.as_deref().unwrap_or_default();
    let selected: Vec<&str> = built
        .iter()
        .flat_map(|built| &built.tests)
        .map(String::as_str)
        .filter(|name| name.contains(filter))
        .collect();
    ensure!(
        options.filter.is_none() || !selected.is_empty(),
        "no test has `{filter}` in its name"
    );

    let runs: Vec<Option<&str>> = if options.isolated {
        selected.iter().copied().map(Some).collect()
    } else {
        vec![None]
    };
    let running = format!("Running {} test(s)...", selected.len());
    println!("{}", style::paint(|palette| palette.quiet, &running));
    let mut report = Report::default();
    for only in runs {
        let data_path = folder.join("data");
        if data_path.exists() {
            fs::remove_dir_all(&data_path)?;
        }
        run_tests(&game, &data_path, &mods, &built, only, options, &mut report)?;
    }
    let bad_if = |count: usize, text: String| {
        if count == 0 {
            text
        } else {
            style::paint(|palette| palette.bad, &text)
        }
    };
    println!(
        "{}, {}, {}",
        style::paint(|palette| palette.good, &format!("{} passed", report.passed)),
        bad_if(report.failed, format!("{} failed", report.failed)),
        bad_if(
            report.errors,
            format!("{} error(s) outside the tests", report.errors)
        )
    );
    ensure!(
        report.failed == 0 && report.passed == selected.len(),
        "the tests failed"
    );
    ensure!(
        report.errors == 0,
        "the mod logged errors while loading or running"
    );
    Ok(())
}

// The server the tests run on takes anyone who says who they are, so it only listens here.
fn test_config(standard_world: bool) -> String {
    let world = if standard_world {
        ""
    } else {
        r#","WorldConfig":{"PlayStyle":"creativebuilding","WorldType":"superflat","Seed":"vsferris"}"#
    };
    format!(r#"{{"VerifyPlayerAuth":false,"AdvertiseServer":false,"Upnp":false{world}}}"#)
}

fn run_tests(
    game: &Path,
    data_path: &Path,
    mods: &Path,
    built: &[build::Built],
    only: Option<&str>,
    options: &TestOptions,
    report: &mut Report,
) -> Result<()> {
    let mut waiting: BTreeSet<String> = built
        .iter()
        .filter(|built| !built.tests.is_empty())
        .map(|built| format!("vsferris tests of {} done", built.id))
        .collect();

    // Whatever port is free, so that a server already running is not in the way.
    let port = TcpListener::bind("127.0.0.1:0")?.local_addr()?.port();
    let mut command = server_command(game, data_path, mods, port);
    command
        .arg("--withconfig")
        .arg(test_config(options.standard_world))
        .env("VSFERRIS_TEST_PORT", port.to_string())
        .env_remove("VSFERRIS_TEST_ONLY")
        .env(
            "VSFERRIS_TEST_FILTER",
            options.filter.as_deref().unwrap_or_default(),
        );
    if let Some(only) = only {
        command.env("VSFERRIS_TEST_ONLY", only);
    }
    let mut server = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .context("cannot start the server")?;
    let console = Mutex::new(server.stdin.take());
    let output = server.stdout.take().context("the server gave no output")?;
    let (sender, lines) = mpsc::channel();
    thread::spawn(move || {
        for line in BufReader::new(output).lines().map_while(Result::ok) {
            if sender.send(line).is_err() {
                break;
            }
        }
    });

    let mut deadline = Instant::now() + START_PATIENCE;
    let mut ready = false;
    let mut running = None;
    while !(ready && waiting.is_empty()) {
        let Ok(line) = lines.recv_timeout(deadline.saturating_duration_since(Instant::now()))
        else {
            break;
        };
        // The frames of translated code name nothing a mod author wrote.
        if (report.read(&line) && !line.contains(".GuestModule")) || options.verbose {
            println!("{}", highlighted(&line));
        }
        if let Some((name, limit)) = beginning(&line) {
            running = Some(name.to_owned());
            deadline = Instant::now() + limit + STUCK_PATIENCE;
        } else if line.ends_with("... ok") || line.ends_with("... FAILED") {
            running = None;
            deadline = Instant::now() + STUCK_PATIENCE;
        }
        ready |= line.contains(SERVER_READY);
        waiting.retain(|done| !line.contains(done.as_str()));
    }
    let finished = ready && waiting.is_empty();
    stop(&mut server, &console)?;

    if finished {
        return Ok(());
    }
    let log = data_path.join("Logs/server-main.log");
    if let Some(name) = running {
        bail!(
            "{name} never gave the server back, as an endless loop does; see {}",
            log.display()
        );
    }
    bail!("the server did not get to the end; see {}", log.display());
}

// The name and time limit in the line that announces a test.
fn beginning(line: &str) -> Option<(&str, Duration)> {
    let (_, rest) = line.split_once("vsferris test ")?;
    let (name, limit) = rest.split_once(" begins, limit ")?;
    let seconds = limit.strip_suffix(" s")?.parse().ok()?;
    Some((name, Duration::from_secs(seconds)))
}

// A line of the server's output, with what it says about a test in colour.
fn highlighted(line: &str) -> String {
    if let Some(start) = line
        .strip_suffix("ok")
        .filter(|start| start.ends_with("... "))
    {
        return format!("{start}{}", style::paint(|palette| palette.good, "ok"));
    }
    if let Some(start) = line.strip_suffix("FAILED") {
        return format!("{start}{}", style::paint(|palette| palette.bad, "FAILED"));
    }
    if line.contains("[Server Error]") || line.contains("[Server Fatal]") {
        return style::paint(|palette| palette.bad, line);
    }
    line.to_string()
}

#[derive(Default)]
struct Report {
    passed: usize,
    failed: usize,
    errors: usize,
    inside_error: bool,
    testing: bool,
}

impl Report {
    /// Counts what a line of the server's output says, and tells whether to show it.
    fn read(&mut self, line: &str) -> bool {
        // A log line starts with its date; an exception's further lines do not.
        let dated = line.starts_with(|c: char| c.is_ascii_digit());
        // The game only notes that it cannot find a class an asset asks for.
        let missing = line.contains("but no such") && line.contains("registered");
        let error = missing || line.contains("[Server Error]") || line.contains("[Server Fatal]");
        if dated {
            self.inside_error = error;
        }
        // What goes wrong while tests run is for the tests to judge.
        if line.contains("vsferris tests of ") {
            self.testing = line.ends_with(" start");
        }
        if error && !self.testing {
            self.errors += 1;
        }
        let result = line.contains("vsferris test ");
        let passed = result && line.ends_with("... ok");
        let failed = result && line.ends_with("... FAILED");
        self.passed += usize::from(passed);
        self.failed += usize::from(failed);
        passed || failed || self.inside_error
    }
}

/// The command that starts the game itself on the mods.
fn client_command(
    game: &Path,
    mods: &Path,
    data_path: Option<&Path>,
    world: Option<&str>,
) -> Command {
    let native = game.join(if cfg!(windows) {
        "Vintagestory.exe"
    } else {
        "Vintagestory"
    });
    let mut client = if native.is_file() {
        Command::new(native)
    } else {
        let mut client = Command::new("dotnet");
        client.arg(game.join("Vintagestory.dll"));
        client
    };
    client.arg("--addModPath").arg(mods).current_dir(game);
    if let Some(data_path) = data_path {
        client.arg("--dataPath").arg(data_path);
    }
    if let Some(world) = world {
        client
            .args(["--openWorld", world])
            .args(["--playStyle", "creativebuilding"]);
    }
    client
}

/// Builds the mods and starts the game with them, in your own data folder and account.
pub fn play(
    paths: &[PathBuf],
    data_path: Option<PathBuf>,
    world: Option<&str>,
    dry_run: bool,
) -> Result<()> {
    let game = game::install_dir()?;
    let first = paths.first().context("name a mod to run")?;
    let mods = std::path::absolute(first)?.join("target/vsferris-client");
    let built = prepare(paths, &game, &mods, Purpose::Release)?;
    let data_path = data_path.map(data_folder).transpose()?;

    // The game refuses two copies of a mod, so an installed one gets in the way.
    let installed = data_path.clone().or_else(|| game::data_dir().ok());
    if let Some(entries) = installed.and_then(|data| fs::read_dir(data.join("Mods")).ok()) {
        for entry in entries.filter_map(Result::ok) {
            let name = entry.file_name().to_string_lossy().into_owned();
            if built
                .iter()
                .any(|mod_| name.starts_with(&format!("{}_", mod_.id)))
            {
                eprintln!(
                    "warning: {} is also installed; remove it from the game's Mods folder",
                    name
                );
            }
        }
    }

    let mut command = client_command(&game, &mods, data_path.as_deref(), world);
    if dry_run {
        println!("{command:?}");
        return Ok(());
    }
    command.status().context("cannot start the game")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_report_counts_results_and_errors() {
        let mut report = Report::default();
        assert!(!report.read("1.1.2026 10:00:00 [Server Notification] Loading"));
        assert!(report.read("1.1.2026 10:00:00 [Server Error] [ferris] boom"));
        assert!(report.read("   at Somewhere()"));
        assert!(report.read("1.1.2026 10:00:00 [Server Notification] vsferris test a::b ... ok"));
        assert!(
            report.read("1.1.2026 10:00:00 [Server Notification] vsferris test a::c ... FAILED")
        );
        assert!(!report.read("1.1.2026 10:00:00 [Server Notification] fine"));
        report.read("1.1.2026 10:00:00 [Server Notification] vsferris tests of a start");
        report.read("1.1.2026 10:00:00 [Server Error] [a] a failure a test caused on purpose");
        report.read("1.1.2026 10:00:00 [Server Notification] vsferris tests of a done: 1 passed");
        assert_eq!((report.passed, report.failed, report.errors), (1, 1, 1));
    }

    #[test]
    fn a_beginning_test_says_how_long_it_may_take() {
        let line = "1.1.2026 10:00:00 [Server Notification] vsferris test a::b begins, limit 30 s";
        assert_eq!(beginning(line), Some(("a::b", Duration::from_secs(30))));
        assert!(beginning("vsferris test a::b ... ok").is_none());
    }

    #[test]
    fn the_client_is_started_on_the_mods() {
        let command = client_command(Path::new("game"), Path::new("mods"), None, Some("trial"));
        let arguments: Vec<_> = command.get_args().collect();
        assert!(arguments.contains(&"--addModPath".as_ref()));
        assert!(arguments.contains(&"trial".as_ref()));
        assert!(!arguments.contains(&"--dataPath".as_ref()));
    }
}
