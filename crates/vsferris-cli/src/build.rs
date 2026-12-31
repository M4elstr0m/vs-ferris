// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! Turns a mod project into a zip: cargo to WebAssembly, the translator to C#, dotnet to a DLL.

use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{Context, Result, anyhow, bail, ensure};
use serde_json::Value;
use vsferris_translate::{Options, interface, translate};
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use crate::{assets, changes, game, glue, style, update};

/// Where a mod project keeps the DLLs or zips of other mods it wants bindings for.
pub const LIBRARIES_FOLDER: &str = "libs";

const NAMESPACE_PLACEHOLDER: &str = "VsFerrisMod";

const HOST_SOURCES: &[(&str, &str)] = &[
    ("Collections.cs", include_str!("../host/Collections.cs")),
    ("Imports.cs", include_str!("../host/Imports.cs")),
    ("Invoke.cs", include_str!("../host/Invoke.cs")),
    ("Jobs.cs", include_str!("../host/Jobs.cs")),
    ("Marshal.cs", include_str!("../host/Marshal.cs")),
    ("Microblock.cs", include_str!("../host/Microblock.cs")),
    ("Native.cs", include_str!("../host/Native.cs")),
    ("Patching.cs", include_str!("../host/Patching.cs")),
    ("Reflection.cs", include_str!("../host/Reflection.cs")),
    ("Runtime.cs", include_str!("../host/Runtime.cs")),
    ("Sequences.cs", include_str!("../host/Sequences.cs")),
    ("Services.cs", include_str!("../host/Services.cs")),
    ("Wasi.cs", include_str!("../host/Wasi.cs")),
];

// What only a build that runs tests has: the runner, and players speaking the game's protocol.
const TEST_SOURCES: &[(&str, &str)] = &[
    ("Players.cs", include_str!("../host/Players.cs")),
    ("Testing.cs", include_str!("../host/Testing.cs")),
];

struct ModInfo {
    id: String,
    version: String,
}

fn mod_info(project: &Path) -> Result<ModInfo> {
    let path = project.join("modinfo.json");
    let text = fs::read_to_string(&path).with_context(|| {
        format!(
            "{} is not a mod's folder, as it has no modinfo.json. Run this in one, name one, or \
             make one with `vsferris new <id>`",
            project.display()
        )
    })?;
    let json: Value = serde_json::from_str(&text).context("modinfo.json is not valid JSON")?;
    let field = |name: &str| {
        json.as_object()
            .and_then(|object| {
                object
                    .iter()
                    .find(|(key, _)| key.eq_ignore_ascii_case(name))
            })
            .and_then(|(_, value)| value.as_str())
            .map(str::to_owned)
    };
    let id = field("modid").context("modinfo.json needs a \"modid\"")?;
    ensure!(
        id.starts_with(|c: char| c.is_ascii_lowercase())
            && id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()),
        "the modid \"{id}\" must be lowercase letters and digits, starting with a letter"
    );
    let version = field("version").unwrap_or_else(|| "0.0.0".to_owned());
    Ok(ModInfo { id, version })
}

/// A mod that was built.
pub struct Built {
    pub zip: PathBuf,
    pub id: String,
    /// The names of its `#[vsferris::test]` functions; only a test build has any.
    pub tests: Vec<String>,
}

/// What a build is for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    /// The zip to ship, in `dist/`.
    Release,
    /// A zip that runs the mod's tests, kept out of `dist/`.
    Test,
}

/// Builds the project into `{modid}_{version}.zip`.
pub fn build(project: &Path, game: &Path, purpose: Purpose) -> Result<Built> {
    let project = std::path::absolute(project)?;
    let info = mod_info(&project)?;
    let references = assets::check(&project.join("assets"))?;
    let shared = shared_target(&project);
    let (wasm, target_dir, now) = compile_reporting(&project, shared.as_deref(), purpose)?;

    // The C# project is the mod's own even when the Rust build is shared.
    let own = shared.map_or(target_dir, |_| project.join("target"));
    let (folder, output) = match purpose {
        Purpose::Release => ("vsferris", project.join("dist")),
        Purpose::Test => ("vsferris-test-build", own.join("vsferris-test-build")),
    };
    let work = own.join(folder).join(&info.id);
    let wasm = fs::read(&wasm)?;
    let exports = interface(&wasm)?;
    assets::check_classes(
        &references,
        &glue::registered_names(&exports)?,
        &project,
        game,
    )?;
    let tests = exports
        .exports
        .iter()
        .filter_map(|name| glue::test_export(name).map(|(_, test)| test.to_owned()))
        .collect();
    write_sources(&work, &info.id, &wasm)?;
    let dll = compile_csharp(&work, &info.id, game)?;

    fs::create_dir_all(&output)?;
    let zip = output.join(format!("{}_{}.zip", info.id, info.version));
    package(&zip, &project, &dll, &info.id)?;
    // A test build also uses what only its tests reach, which the next release would drop.
    if let Some(now) = now.filter(|_| purpose == Purpose::Release) {
        changes::record(&project, &interface(&wasm)?, &now)?;
    }
    Ok(Built {
        zip,
        id: info.id,
        tests,
    })
}

/// Looks for everything a build would refuse, short of compiling the C#. Returns the mod id.
pub fn check(project: &Path) -> Result<String> {
    let project = std::path::absolute(project)?;
    let info = mod_info(&project)?;
    let references = assets::check(&project.join("assets"))?;
    let shared = shared_target(&project);
    // As a test build, so that the tests are checked too.
    let (wasm, _, _) = compile_reporting(&project, shared.as_deref(), Purpose::Test)?;
    let wasm = fs::read(&wasm)?;
    generate(&wasm, &info.id).with_context(|| format!("in {}", info.id))?;
    assets::check_classes(
        &references,
        &glue::registered_names(&interface(&wasm)?)?,
        &project,
        &crate::game::install_dir()?,
    )?;
    Ok(info.id)
}

/// The C# of a compiled mod: the translated module and the glue around it.
fn generate(wasm: &[u8], id: &str) -> Result<(String, String)> {
    let namespace = format!("VsFerris.{id}");
    let module = translate(
        wasm,
        &Options {
            namespace: &namespace,
            class: "GuestModule",
        },
    )?;
    let interface = interface(wasm)?;
    if !glue::has_runtime(&interface) {
        eprintln!(
            "{}",
            style::notice("nothing in this mod uses vsferris yet, so it does nothing in the game")
        );
    }
    let glue = glue::generate(&interface, &namespace)?;
    Ok((module, glue))
}

/// The mod zips a project keeps in its `libs` folder.
pub fn library_mods(project: &Path) -> Result<Vec<PathBuf>> {
    let folder = project.join(LIBRARIES_FOLDER);
    if !folder.is_dir() {
        return Ok(Vec::new());
    }
    let mut zips = Vec::new();
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        if path.extension().is_some_and(|extension| extension == "zip") {
            zips.push(path);
        }
    }
    Ok(zips)
}

/// Copies a built zip into a mods folder, replacing other versions of the same mod.
pub fn install(zip: &Path, mods: &Path) -> Result<PathBuf> {
    fs::create_dir_all(mods)?;
    let name = zip
        .file_name()
        .and_then(|name| name.to_str())
        .context("unexpected zip name")?;
    let (id, _) = name.split_once('_').context("unexpected zip name")?;
    for entry in fs::read_dir(mods)? {
        let entry = entry?;
        let existing = entry.file_name().to_string_lossy().into_owned();
        if existing.starts_with(&format!("{id}_")) && existing.ends_with(".zip") {
            fs::remove_file(entry.path())?;
        }
    }
    let target = mods.join(name);
    fs::copy(zip, &target)?;
    Ok(target)
}

// A mod that is its own workspace has no reason to compile the API for itself alone.
pub fn shared_target(project: &Path) -> Option<PathBuf> {
    let manifest = fs::read_to_string(project.join("Cargo.toml")).ok()?;
    let standalone = manifest.lines().any(|line| line.trim() == "[workspace]");
    let chosen = std::env::var_os("CARGO_TARGET_DIR").is_some();
    let bound = project.join(LIBRARIES_FOLDER).is_dir();
    (standalone && !chosen && !bound)
        .then(game::cache_dir)
        .flatten()
        .map(|cache| cache.join("target"))
}

// Compiles, then says what changed in the game since the last build: above all when the mod no
// longer compiles.
fn compile_reporting(
    project: &Path,
    shared: Option<&Path>,
    purpose: Purpose,
) -> Result<(PathBuf, PathBuf, Option<changes::Game>)> {
    let mut members = None;
    let compiled = compile_rust(project, shared, purpose, &mut members);
    let now = members.and_then(|path| changes::Game::read(&path).ok());
    if let Some(report) = now.as_ref().and_then(|now| changes::report(project, now)) {
        eprintln!("\n{report}");
    }
    let (wasm, target_dir) = compiled?;
    Ok((wasm, target_dir, now))
}

fn compile_rust(
    project: &Path,
    shared: Option<&Path>,
    purpose: Purpose,
    members: &mut Option<PathBuf>,
) -> Result<(PathBuf, PathBuf)> {
    let manifest = project.join("Cargo.toml").canonicalize()?;
    if let Some(warning) = update::pin_warning(&fs::read_to_string(&manifest)?) {
        eprintln!("{}", style::notice(&warning));
    }
    let mut command = Command::new("cargo");
    if let Some(shared) = shared {
        command.env("CARGO_TARGET_DIR", shared);
    }
    let libraries = project.join(LIBRARIES_FOLDER);
    if libraries.is_dir() {
        // Bindings of their own, so that other mods do not rebuild theirs in turn.
        command
            .env("VSFERRIS_BIND", &libraries)
            .env("CARGO_TARGET_DIR", project.join("target/bound"));
    }
    let verb = match purpose {
        Purpose::Release => "build",
        Purpose::Test => "rustc",
    };
    command
        .args([
            verb,
            "--release",
            "--target",
            "wasm32-wasip1",
            "--message-format=json-render-diagnostics",
        ])
        .arg("--manifest-path")
        .arg(&manifest);
    if purpose == Purpose::Test {
        command.args(["--lib", "--", "--cfg", "vsferris_test"]);
    }
    let mut child = command
        .current_dir(project)
        .env("CARGO_PROFILE_RELEASE_PANIC", "abort")
        // Every call into the game passes through small functions of the API, which only
        // optimisation across crates inlines. It costs no build time worth naming.
        .env("CARGO_PROFILE_RELEASE_LTO", "fat")
        .stdout(Stdio::piped())
        .spawn()
        .context("cannot run cargo")?;

    let mut wasm = None;
    let stdout = child.stdout.take().context("cargo gave no output")?;
    for line in BufReader::new(stdout).lines() {
        let message: Value = serde_json::from_str(&line?).unwrap_or_default();
        // The API's build script leaves the list of what this game offers.
        if message["reason"] == "build-script-executed"
            && let Some(listed) = message["out_dir"]
                .as_str()
                .map(|out| Path::new(out).join("members.txt"))
                .filter(|listed| listed.is_file())
        {
            *members = Some(listed);
        }
        let of_this_mod = message["reason"] == "compiler-artifact"
            && message["manifest_path"]
                .as_str()
                .and_then(|path| Path::new(path).canonicalize().ok())
                .is_some_and(|path| path == manifest);
        if of_this_mod {
            wasm = message["filenames"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .find(|name| name.ends_with(".wasm"))
                .map(PathBuf::from)
                .or(wasm);
        }
    }
    ensure!(
        child.wait()?.success(),
        "cargo build failed; if the errors are not in your code, run `vsferris doctor`"
    );
    let wasm = wasm.context("no .wasm produced; the mod needs crate-type = [\"cdylib\"]")?;
    // .../target/wasm32-wasip1/release/mod.wasm
    let target_dir = wasm
        .ancestors()
        .nth(3)
        .ok_or_else(|| anyhow!("unexpected artifact path {}", wasm.display()))?
        .to_owned();
    Ok((wasm, target_dir))
}

/// Writes only what changed, so that dotnet can skip work it already did.
fn write_if_changed(path: &Path, contents: &str) -> Result<()> {
    if fs::read_to_string(path).is_ok_and(|existing| existing == contents) {
        return Ok(());
    }
    fs::write(path, contents).with_context(|| format!("cannot write {}", path.display()))
}

fn write_sources(work: &Path, id: &str, wasm: &[u8]) -> Result<()> {
    let (module, glue) = generate(wasm, id)?;
    let interface = interface(wasm)?;
    write_project(
        work,
        id,
        vec![("GuestModule.g.cs", module), ("Glue.g.cs", glue)],
        &interface.libraries,
        interface
            .exports
            .iter()
            .any(|name| glue::test_export(name).is_some()),
        // C# mods that call this one see the doc comments of what it exports.
        !interface.api.is_empty(),
    )
}

/// Lays out the C# project of a mod: what was generated for it plus the host every mod shares.
pub(crate) fn write_project(
    work: &Path,
    id: &str,
    mut sources: Vec<(&'static str, String)>,
    libraries: &[String],
    tests: bool,
    documented: bool,
) -> Result<()> {
    fs::create_dir_all(work)?;
    let namespace = format!("VsFerris.{id}");
    let test_sources = if tests { TEST_SOURCES } else { &[] };
    for (name, source) in HOST_SOURCES.iter().chain(test_sources) {
        let source = source.replace(
            &format!("namespace {NAMESPACE_PLACEHOLDER};"),
            &format!("namespace {namespace};"),
        );
        sources.push((name, source));
    }
    // A file left over from another version of this tool would be compiled too.
    for entry in fs::read_dir(work)? {
        let path = entry?.path();
        let stale = path.extension().is_some_and(|e| e == "cs")
            && !sources.iter().any(|(name, _)| path.ends_with(name));
        if stale {
            fs::remove_file(path)?;
        }
    }
    for (name, source) in &sources {
        write_if_changed(&work.join(name), source)?;
    }
    write_if_changed(
        &work.join(format!("{id}.csproj")),
        &project_file(id, libraries, documented),
    )
}

// Bindings may name any type the game ships with, so every assembly is referenced.
fn project_file(id: &str, libraries: &[String], documented: bool) -> String {
    let documentation = if documented {
        "\n    <GenerateDocumentationFile>true</GenerateDocumentationFile>\n    <NoWarn>CS1591</NoWarn>"
    } else {
        ""
    };
    let others: String = libraries.iter().map(|path| reference(path)).collect();
    // A library of the game's that a mod also binds is referenced once, as the mod's.
    let bound: String = libraries
        .iter()
        .filter_map(|path| Path::new(path).file_name()?.to_str())
        .map(|file| format!(";$(VintageStory)/Lib/{}", xml(file)))
        .collect();
    format!(
        r#"<Project Sdk="Microsoft.NET.Sdk">
  <PropertyGroup>
    <TargetFramework>net10.0</TargetFramework>
    <AssemblyName>{id}</AssemblyName>
    <Deterministic>true</Deterministic>
    <CheckForOverflowUnderflow>false</CheckForOverflowUnderflow>
    <AppendTargetFrameworkToOutputPath>false</AppendTargetFrameworkToOutputPath>
    <DebugType>none</DebugType>
    <AllowUnsafeBlocks>true</AllowUnsafeBlocks>
    <DefineConstants>$(DefineConstants);$(VsfGame)</DefineConstants>
    <SatelliteResourceLanguages>en</SatelliteResourceLanguages>
    <MSBuildWarningsAsMessages>MSB3246;MSB3277;MSB3243</MSBuildWarningsAsMessages>{documentation}
  </PropertyGroup>
  <ItemGroup>
    <Reference Include="$(VintageStory)/*.dll;$(VintageStory)/Lib/*.dll" Exclude="$(VintageStory)/Lib/CairoSharp.dll;$(VintageStory)/VintagestoryAPI.dll;$(VintageStory)/VintagestoryLib.dll{bound}">
      <Private>false</Private>
    </Reference>
    <Reference Include="$(VintageStory)/VintagestoryAPI.dll;$(VintageStory)/VintagestoryLib.dll;$(VintageStory)/Mods/*.dll">
      <Private>false</Private>
      <!-- Some class names occur in two of these; the alias says which is meant. -->
      <Aliases>global,%(Filename)</Aliases>
    </Reference>
{others}  </ItemGroup>
</Project>
"#
    )
}

// Another mod's DLL: the game loads it with that mod, so it is not copied into this one.
fn reference(path: &str) -> String {
    format!(
        "    <Reference Include=\"{}\">\n      <Private>false</Private>\n      \
         <Aliases>global,{}</Aliases>\n    </Reference>\n",
        xml(path),
        alias(path)
    )
}

fn xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('"', "&quot;")
}

/// The C# name that tells a bound library's types apart, as the binding generator spells it.
pub fn alias(path: &str) -> String {
    let name: String = Path::new(path)
        .file_stem()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '_' })
        .collect();
    if name.starts_with(|c: char| c.is_ascii_digit()) {
        format!("_{name}")
    } else {
        name
    }
}

// What the hand-written host is compiled with where an older game spells something differently.
fn host_constant(game: &Path) -> Option<&'static str> {
    game::version(game)?
        .starts_with("1.22.")
        .then_some("VSF_BEFORE_1_23")
}

pub(crate) fn compile_csharp(work: &Path, id: &str, game: &Path) -> Result<PathBuf> {
    let output = Command::new("dotnet")
        .args([
            "build", "-c", "Release", "-o", "out", "--nologo", "-v", "quiet",
        ])
        .arg(format!("-p:VintageStory={}", game.display()))
        .args(host_constant(game).map(|name| format!("-p:VsfGame={name}")))
        .arg(format!("{id}.csproj"))
        .current_dir(work)
        .env("DOTNET_NOLOGO", "1")
        .env("DOTNET_CLI_TELEMETRY_OPTOUT", "1")
        .env("DOTNET_GENERATE_ASPNET_CERTIFICATE", "false")
        .output()
        .context("cannot run dotnet; install the .NET 10 SDK")?;
    if !output.status.success() {
        bail!(
            "dotnet build failed in {}:\n{}{}",
            work.display(),
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }
    Ok(work.join("out").join(format!("{id}.dll")))
}

const NOTICE: &str = concat!(
    "This mod was built with vs-ferris, Copyright (c) 2026 M4elstr0m.\n",
    "The vs-ferris runtime inside it is under the Mozilla Public License 2.0.\n",
    "Source: ",
    env!("CARGO_PKG_REPOSITORY"),
    "\n",
);

fn package(zip_path: &Path, project: &Path, dll: &Path, id: &str) -> Result<()> {
    let notice = dll.with_file_name("vsferris.txt");
    fs::write(&notice, NOTICE)?;
    let mut zip = ZipWriter::new(File::create(zip_path)?);
    let options = SimpleFileOptions::default();
    let mut add = |name: &str, source: &Path| -> Result<()> {
        zip.start_file(name, options)?;
        io::copy(&mut File::open(source)?, &mut zip)?;
        zip.flush()?;
        Ok(())
    };

    add("modinfo.json", &project.join("modinfo.json"))?;
    // The licence of the runtime inside the DLL asks that players can find its source.
    add("vsferris.txt", &notice)?;
    add(&format!("{id}.dll"), dll)?;
    let documentation = dll.with_extension("xml");
    if documentation.is_file() {
        add(&format!("{id}.xml"), &documentation)?;
    }
    let icon = project.join("modicon.png");
    if icon.is_file() {
        add("modicon.png", &icon)?;
    }
    let mut folders = vec![project.join("assets")];
    while let Some(folder) = folders.pop() {
        if !folder.is_dir() {
            continue;
        }
        let mut entries: Vec<_> = fs::read_dir(&folder)?.collect::<io::Result<_>>()?;
        entries.sort_by_key(std::fs::DirEntry::file_name);
        for entry in entries {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            let name: Vec<_> = path
                .strip_prefix(project)?
                .components()
                .map(|part| part.as_os_str().to_string_lossy())
                .collect();
            add(&name.join("/"), &path)?;
        }
    }
    zip.finish()?;
    Ok(())
}
