// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! `vsferris api` and `vsferris guide`: the reference, searched from a terminal. A person gets a
//! viewer and colour; a pipe gets plain text.

use std::collections::HashSet;
use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail, ensure};
use ratatui::text::{Line, Span};

use crate::build;
use crate::markdown::{self, Language};
use crate::style::{self, Palette};
use crate::viewer::{self, Entry, Source};

// More results than anyone scrolls through; typing on narrows them.
const LISTED: usize = 200;

// A copy of `docs/guide.md`: a published crate holds nothing from outside its folder.
const GUIDE: &str = include_str!("../guide.md");

/// Something of the API that can be looked for.
#[derive(Default)]
struct Item {
    /// The type or module it belongs to.
    owner: String,
    name: String,
    module: String,
    /// A base class' method, as an override of it calls it.
    base: bool,
    /// Its type is one of the prelude's, which most mods are made of.
    common: bool,
    /// A type the prelude names, which is what the viewer opens with.
    starter: bool,
    signature: String,
    docs: Vec<String>,
    aliases: Vec<String>,
    keys: Keys,
}

/// What searching compares, made once: a viewer searches again at every key.
#[derive(Default)]
struct Keys {
    name: String,
    path: String,
    rest: String,
    aliases: Vec<String>,
    method: bool,
}

impl Item {
    fn index(&mut self) {
        let flat = |text: &str| text.to_lowercase().replace('_', "");
        self.keys = Keys {
            name: flat(&self.name),
            path: flat(&self.path()),
            rest: flat(&format!(
                "{} {} {}",
                self.signature,
                self.csharp().unwrap_or_default(),
                self.aliases.join(" ")
            )),
            aliases: self
                .aliases
                .iter()
                .map(|alias| alias.to_lowercase())
                .collect(),
            method: self.is_method(),
        };
    }

    fn path(&self) -> String {
        if self.owner.is_empty() {
            self.name.clone()
        } else {
            format!("{}::{}", self.owner, self.name)
        }
    }

    fn csharp(&self) -> Option<&str> {
        let at = self
            .docs
            .iter()
            .position(|line| line == "# C# equivalent")?;
        let mut block = self.docs[at..]
            .iter()
            .skip_while(|line| *line != "```csharp")
            .skip(1);
        let first = block.next()?;
        // A type says its namespace first.
        if first.starts_with("namespace ") {
            return block.find(|line| !line.is_empty()).map(String::as_str);
        }
        Some(first)
    }

    fn summary(&self) -> Option<&str> {
        self.docs.first().map(String::as_str)
    }

    fn is_type(&self) -> bool {
        ["pub struct ", "pub trait ", "pub enum "]
            .iter()
            .any(|kind| self.signature.starts_with(kind))
    }

    // A method does something; a property only holds it.
    fn is_method(&self) -> bool {
        self.csharp().is_some_and(|line| line.contains('('))
    }

    // Higher is better; `None` when a word is nowhere.
    fn score(&self, words: &[String]) -> Option<u32> {
        let mut score = 0;
        for word in words {
            let joined = word.replace('_', "");
            score += if self.keys.aliases.contains(&joined) {
                8
            } else if self.keys.path.contains(&joined) {
                5
            } else if self.keys.rest.contains(&joined) {
                1
            } else {
                return None;
            };
        }
        // The words spelling the name out is as good as it gets.
        if self.keys.name == words.concat().replace('_', "") {
            score += 20;
        }
        Some(score)
    }
}

/// Reads what a Rust source declares in public, with its documentation.
fn declarations(source: &str, items: &mut Vec<Item>) {
    // What each open top level brace belongs to: a module, a type's `impl` or a trait.
    let mut open: Vec<(bool, String)> = Vec::new();
    let mut docs: Vec<String> = Vec::new();
    let mut aliases: Vec<String> = Vec::new();
    for line in source.lines() {
        let top = !line.starts_with(' ');
        let text = line.trim_start();
        if let Some(doc) = text.strip_prefix("///") {
            docs.push(doc.strip_prefix(' ').unwrap_or(doc).to_string());
            continue;
        }
        if let Some(alias) = text.strip_prefix("#[doc(alias = \"") {
            aliases.extend(alias.split('"').next().map(String::from));
            continue;
        }
        if text.starts_with("#[") || text.starts_with("//") {
            continue;
        }
        let in_trait = matches!(open.last(), Some((false, owner)) if owner.starts_with("trait "));
        // What a module of the macros declares is not part of the API.
        let internal = open
            .iter()
            .any(|(module, name)| *module && name.starts_with("__"));
        if let Some(mut item) = declared(text, in_trait).filter(|_| !internal) {
            let owner = open.last().filter(|(module, _)| !module);
            let owner = owner.map(|(_, name)| name.trim_start_matches("trait "));
            item.base = owner.is_some_and(|name| name.starts_with("base "));
            item.owner = owner
                .map(|name| name.trim_start_matches("base ").to_string())
                .unwrap_or_default();
            item.module = open
                .iter()
                .filter(|(module, _)| *module)
                .map(|(_, name)| name.as_str())
                .collect::<Vec<_>>()
                .join("::");
            item.docs = std::mem::take(&mut docs);
            item.aliases = std::mem::take(&mut aliases);
            item.index();
            items.push(item);
        }
        docs.clear();
        aliases.clear();
        if top && line.ends_with('{') {
            open.push(block(line));
        } else if top && line.starts_with('}') {
            open.pop();
        }
    }
}

fn declared(line: &str, in_trait: bool) -> Option<Item> {
    let public = line.strip_prefix("pub ");
    let body = match public {
        Some(body) => body,
        None if in_trait => line,
        None => return None,
    };
    let body = body
        .trim_start_matches("async ")
        .trim_start_matches("unsafe ");
    let body = if body.starts_with("const fn ") {
        &body[6..]
    } else {
        body
    };
    let (kind, rest) = body.split_once(' ')?;
    if !["fn", "struct", "trait", "enum", "const"].contains(&kind)
        || (public.is_none() && kind != "fn")
    {
        return None;
    }
    let name: String = rest
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '#')
        .collect();
    (!name.is_empty() && !name.starts_with("__")).then(|| Item {
        name,
        signature: short(line.trim_end_matches([' ', '{', ';'])),
        ..Item::default()
    })
}

fn block(line: &str) -> (bool, String) {
    let line = line.trim_end_matches([' ', '{']);
    if let Some(module) = line.strip_prefix("pub mod ") {
        return (true, module.to_string());
    }
    if let Some(name) = line.strip_prefix("pub trait ") {
        let name = name.split([':', '<', ' ']).next().unwrap_or_default();
        return (false, format!("trait {name}"));
    }
    if line.starts_with("impl") {
        let target = line.rsplit_once(" for ").map_or_else(
            || line.rsplit(' ').next().unwrap_or_default(),
            |(_, target)| target,
        );
        let target = short(target);
        if let Some(of) = target.strip_prefix("Base<") {
            return (false, format!("base {}", of.trim_end_matches('>')));
        }
        return (
            false,
            target.split('<').next().unwrap_or_default().to_string(),
        );
    }
    (false, String::new())
}

// Full paths say nothing a reader of a search result needs.
fn short(text: &str) -> String {
    let mut out = text.to_string();
    while let Some(start) = out.find("crate::") {
        let tail = &out[start..];
        let length = tail
            .find(|c: char| !c.is_alphanumeric() && c != '_' && c != ':')
            .unwrap_or(tail.len());
        let path = tail[..length].to_string();
        let last = path.rsplit("::").next().unwrap_or_default().to_string();
        out.replace_range(start..start + length, &last);
    }
    out
}

/// Every declaration of the API the mod in `project` builds against.
fn load(project: &Path) -> Result<Vec<Item>> {
    ensure!(
        project.join("Cargo.toml").is_file(),
        "no mod here; run this in a mod's folder, or give --mod"
    );
    let mut command = Command::new("cargo");
    command
        .args(["metadata", "--format-version", "1"])
        .current_dir(project);
    if let Some(shared) = build::shared_target(project) {
        command.env("CARGO_TARGET_DIR", shared);
    }
    let output = command.output().context("cannot run cargo")?;
    ensure!(
        output.status.success(),
        "cargo cannot read this project:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let metadata: serde_json::Value = serde_json::from_slice(&output.stdout)?;
    let target = if project.join(build::LIBRARIES_FOLDER).is_dir() {
        project.join("target/bound")
    } else {
        PathBuf::from(
            metadata["target_directory"]
                .as_str()
                .context("no target folder")?,
        )
    };

    let mut items = Vec::new();
    let mut prelude = String::new();
    for package in metadata["packages"].as_array().context("no packages")? {
        let name = package["name"].as_str().unwrap_or_default();
        if name != "vsferris" && name != "vsferris-macros" {
            continue;
        }
        let manifest = package["manifest_path"].as_str().context("no manifest")?;
        let sources = Path::new(manifest).with_file_name("src");
        if name == "vsferris" {
            prelude = fs::read_to_string(sources.join("prelude.rs"))?;
        }
        for file in rust_files(&sources)? {
            declarations(&fs::read_to_string(file)?, &mut items);
        }
    }
    ensure!(
        !items.is_empty(),
        "this project does not depend on vsferris"
    );
    let generated = newest_bindings(&target)
        .context("the API has not been generated for this mod yet; run `vsferris check` first")?;
    declarations(&with_includes(&generated)?, &mut items);
    mark_common(&mut items, &prelude);
    Ok(items)
}

fn mark_common(items: &mut [Item], prelude: &str) {
    let names: HashSet<&str> = prelude
        .lines()
        .filter(|line| !line.starts_with("//"))
        .flat_map(|line| line.split(|c: char| !c.is_alphanumeric() && c != '_'))
        .filter(|word| word.starts_with(|c: char| c.is_uppercase()))
        .collect();
    for item in items {
        item.common = names.contains(item.owner.as_str());
        item.starter = item.is_type() && names.contains(item.name.as_str());
    }
}

fn rust_files(folder: &Path) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        if path.is_dir() {
            files.extend(rust_files(&path)?);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

// The generated code is in several files, included where they belong among the modules.
fn with_includes(file: &Path) -> Result<String> {
    let text =
        fs::read_to_string(file).with_context(|| format!("cannot read {}", file.display()))?;
    let mut whole = String::new();
    for line in text.lines() {
        match line
            .strip_prefix("include!(\"")
            .and_then(|rest| rest.strip_suffix("\");"))
        {
            Some(part) => whole.push_str(&with_includes(&file.with_file_name(part))?),
            None => {
                whole.push_str(line);
                whole.push('\n');
            }
        }
    }
    Ok(whole)
}

// Cargo keeps a build script's output a few folders down, under names that change.
fn newest_bindings(target: &Path) -> Option<PathBuf> {
    fn search(folder: &Path, depth: u32, found: &mut Vec<PathBuf>) {
        let Ok(entries) = fs::read_dir(folder) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if path.is_dir() {
                let skipped = [
                    "deps",
                    "incremental",
                    "examples",
                    ".fingerprint",
                    "generator",
                ];
                if depth > 0 && !skipped.contains(&name.as_ref()) {
                    search(&path, depth - 1, found);
                }
            } else if name == "bindings.rs" {
                found.push(path);
            }
        }
    }
    let mut found = Vec::new();
    search(target, 6, &mut found);
    found
        .into_iter()
        .max_by_key(|path| fs::metadata(path).and_then(|file| file.modified()).ok())
}

/// What matches `words`: in a viewer for a person, else printed.
pub fn api(project: &Path, words: &[String], limit: usize, print: bool) -> Result<()> {
    if style::interactive() && !print {
        eprintln!("Reading the API...");
        let mut source = Api {
            items: load(project)?,
            found: Vec::new(),
        };
        return show("api", &words.join(" "), &mut source);
    }
    ensure!(
        !words.is_empty(),
        "give the words to look for, such as `vsferris api set block`"
    );
    let items = load(project)?;
    print!("{}", search(&items, words, limit, style::colored())?);
    Ok(())
}

fn show(name: &str, query: &str, source: &mut dyn Source) -> Result<()> {
    if let Some(chosen) = viewer::browse(name, query, source)? {
        print!("{}", style::printed(&chosen, style::colored()));
    }
    Ok(())
}

fn lowered(words: &[String]) -> Vec<String> {
    let mut words: Vec<String> = words.iter().map(|word| word.to_lowercase()).collect();
    // Rust names have no `get`, and the letters turn up inside other words.
    if words.len() > 1 {
        words.retain(|word| word != "get");
    }
    words
}

fn named_type<'a>(items: &'a [Item], words: &[String]) -> Option<&'a Item> {
    let [word] = words else {
        return None;
    };
    items
        .iter()
        .find(|item| item.is_type() && item.name.to_lowercase() == *word)
}

// Among equals, what has fewer words in its name is more likely the plain form.
fn ranked(items: &[Item], words: &[String]) -> Vec<usize> {
    let mut found: Vec<(u32, usize)> = items
        .iter()
        .enumerate()
        .filter_map(|(at, item)| Some((item.score(words)?, at)))
        .collect();
    found.sort_by_cached_key(|(score, at)| {
        let item = &items[*at];
        (
            u32::MAX - score,
            item.base,
            !item.common,
            !item.keys.method,
            item.path().len(),
            item.path(),
        )
    });
    found.into_iter().map(|(_, at)| at).collect()
}

fn search(items: &[Item], words: &[String], limit: usize, color: bool) -> Result<String> {
    let words = lowered(words);
    if let Some(found) = named_type(items, &words) {
        if color {
            return Ok(style::printed(
                &detail(items, found, Palette::colored(), viewer::width()),
                true,
            ));
        }
        let mut out = String::new();
        describe(&mut out, items, found)?;
        return Ok(out);
    }
    let found = ranked(items, &words);
    if found.is_empty() {
        bail!("nothing matches; try fewer words, or the C# name");
    }
    let palette = Palette::colored();
    let mut lines = Vec::new();
    for at in found.iter().take(limit) {
        lines.extend(listing(&items[*at], palette));
    }
    if found.len() > limit {
        lines.push(Line::styled(
            format!(
                "{} more; add a word, or --limit {}",
                found.len() - limit,
                found.len()
            ),
            palette.quiet,
        ));
    }
    Ok(style::printed(&lines, color))
}

const BASE_CALL: &str = "called as this.base() in an override";

// One result of a printed list.
fn listing(item: &Item, palette: Palette) -> Vec<Line<'static>> {
    let place = if item.base {
        BASE_CALL
    } else {
        item.module.as_str()
    };
    let indented = |mut line: Line<'static>, lead: &'static str| {
        line.spans.insert(0, Span::styled(lead, palette.quiet));
        line
    };
    let mut lines = vec![
        Line::from(vec![
            Span::styled(item.path(), palette.strong),
            Span::styled(format!("  [{place}]"), palette.quiet),
        ]),
        indented(
            markdown::code(&item.signature, Language::Rust, palette),
            "  ",
        ),
    ];
    if let Some(csharp) = item.csharp() {
        lines.push(indented(
            markdown::code(csharp, Language::CSharp, palette),
            "  C#: ",
        ));
    }
    if let Some(summary) = item.summary() {
        lines.push(Line::from(format!("  {summary}")));
    }
    lines.push(Line::default());
    lines
}

fn members<'a>(items: &'a [Item], found: &Item) -> Vec<&'a str> {
    let mut members: Vec<&str> = items
        .iter()
        .filter(|item| item.owner == found.name && !item.is_type() && !item.base)
        .map(|item| item.name.as_str())
        .collect();
    members.sort_unstable();
    members.dedup();
    members
}

// An item in full, as the viewer shows it.
fn detail(items: &[Item], found: &Item, palette: Palette, width: usize) -> Vec<Line<'static>> {
    let place = if found.base {
        format!("{}, {BASE_CALL}", found.module)
    } else {
        found.module.clone()
    };
    let mut lines = vec![
        Line::styled(found.path(), palette.strong),
        Line::styled(place, palette.quiet),
        Line::default(),
        markdown::code(&found.signature, Language::Rust, palette),
        Line::default(),
    ];
    lines.extend(markdown::render(
        found.docs.iter().map(String::as_str),
        palette,
        width,
    ));
    if found.is_type() {
        let members = members(items, found);
        if !members.is_empty() {
            lines.push(Line::default());
            lines.push(Line::styled("Members of its own", palette.strong));
            lines.push(Line::from(members.join(", ")));
        }
    }
    lines
}

fn describe(out: &mut String, items: &[Item], found: &Item) -> Result<()> {
    writeln!(out, "{}  [{}]\n", found.signature, found.module)?;
    for line in &found.docs {
        writeln!(out, "{line}")?;
    }
    let members = members(items, found);
    if !members.is_empty() {
        writeln!(
            out,
            "\nMembers of its own (`vsferris api {} <name>` shows one): {}",
            found.name,
            members.join(", ")
        )?;
    }
    Ok(())
}

struct Api {
    items: Vec<Item>,
    found: Vec<usize>,
}

impl Source for Api {
    fn search(&mut self, query: &str) -> (Vec<Entry>, usize) {
        let words: Vec<String> = query.split_whitespace().map(String::from).collect();
        let words = lowered(&words);
        let mut found = if words.is_empty() {
            let mut starters: Vec<usize> = (0..self.items.len())
                .filter(|at| self.items[*at].starter)
                .collect();
            starters.sort_by_key(|at| self.items[*at].name.as_str());
            starters
        } else {
            ranked(&self.items, &words)
        };
        // A type asked for by name comes before the methods that share it.
        if let Some(named) = named_type(&self.items, &words) {
            found.sort_by_key(|at| !std::ptr::eq(&self.items[*at], named));
        }
        let total = found.len();
        found.truncate(LISTED);
        let entries = found
            .iter()
            .map(|at| &self.items[*at])
            .map(|item| Entry {
                title: item.path(),
                note: if item.base {
                    "base call".to_string()
                } else {
                    item.module.clone()
                },
            })
            .collect();
        self.found = found;
        (entries, total)
    }

    fn detail(&self, at: usize, palette: Palette, width: usize) -> Vec<Line<'static>> {
        detail(&self.items, &self.items[self.found[at]], palette, width)
    }
}

/// The sections of the guide, each with its heading.
fn parts(guide: &str) -> Vec<(&str, String)> {
    let mut parts: Vec<(&str, String)> = Vec::new();
    let mut fenced = false;
    for line in guide.lines() {
        fenced ^= line.starts_with("```");
        if !fenced && (line.starts_with("## ") || line.starts_with("### ")) {
            parts.push((line, String::new()));
        }
        if let Some((_, text)) = parts.last_mut() {
            text.push_str(line);
            text.push('\n');
        }
    }
    parts
}

fn has(text: &str, words: &[String]) -> bool {
    let text = text.to_lowercase();
    words.iter().all(|word| text.contains(word))
}

struct Guide {
    parts: Vec<(&'static str, String)>,
    found: Vec<usize>,
}

impl Source for Guide {
    // Headings that say the words come first, then texts that do.
    fn search(&mut self, query: &str) -> (Vec<Entry>, usize) {
        let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
        let (titled, others): (Vec<usize>, Vec<usize>) =
            (0..self.parts.len()).partition(|at| has(self.parts[*at].0, &words));
        self.found = titled;
        self.found.extend(
            others
                .into_iter()
                .filter(|at| has(&self.parts[*at].1, &words)),
        );
        let name = |heading: &str| heading.trim_start_matches('#').trim().replace('`', "");
        let entries = self
            .found
            .iter()
            .map(|at| {
                let heading = self.parts[*at].0;
                if !heading.starts_with("###") {
                    return Entry {
                        title: name(heading),
                        note: String::new(),
                    };
                }
                let above = self.parts[..*at]
                    .iter()
                    .rfind(|(heading, _)| !heading.starts_with("###"));
                Entry {
                    title: format!("  {}", name(heading)),
                    note: above.map_or_else(String::new, |(heading, _)| name(heading)),
                }
            })
            .collect();
        (entries, self.found.len())
    }

    fn detail(&self, at: usize, palette: Palette, width: usize) -> Vec<Line<'static>> {
        markdown::render(self.parts[self.found[at]].1.lines(), palette, width)
    }
}

/// The sections of the guide whose heading has all the words, or the list of headings.
pub fn guide(words: &[String], print: bool) -> Result<()> {
    if style::interactive() && !print {
        let mut source = Guide {
            parts: parts(GUIDE),
            found: Vec::new(),
        };
        return show("guide", &words.join(" "), &mut source);
    }
    let text = sections(GUIDE, words)?;
    if style::colored() {
        let lines = markdown::render(text.lines(), Palette::colored(), viewer::width());
        print!("{}", style::printed(&lines, true));
    } else {
        print!("{text}");
    }
    Ok(())
}

fn sections(guide: &str, words: &[String]) -> Result<String> {
    let mut parts = parts(guide);
    let words: Vec<String> = words.iter().map(|word| word.to_lowercase()).collect();
    let headings = |parts: &[(&str, String)]| -> String {
        parts
            .iter()
            .map(|(heading, _)| format!("{heading}\n"))
            .collect()
    };
    if words.is_empty() {
        return Ok(headings(&parts));
    }
    let titled: String = parts
        .iter()
        .filter(|(heading, _)| has(heading, &words))
        .map(|(_, text)| text.as_str())
        .collect();
    if !titled.is_empty() {
        return Ok(titled);
    }
    parts.retain(|(_, text)| has(text, &words));
    ensure!(!parts.is_empty(), "the guide says nothing about that");
    Ok(format!(
        "No section is called that. These mention it:\n{}",
        headings(&parts)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE: &str = r#"pub mod api {
pub mod common {
/// A block.
pub struct Block(pub(crate) crate::api::common::CollectibleObject);

impl Block {
    /// When a player right clicks the block.
    ///
    /// # C# equivalent
    ///
    /// ```csharp
    /// public virtual bool OnBlockInteractStart(IWorldAccessor world)
    /// ```
    #[inline]
    pub fn on_block_interact_start(&self, world: impl crate::rt::Arg<crate::api::common::World>) -> bool {
        false
    }
}
}
}
pub trait Screen: Sized {
    /// Opens it.
    fn open() {}
}
"#;

    fn items() -> Vec<Item> {
        let mut items = Vec::new();
        declarations(SOURCE, &mut items);
        items
    }

    fn words(text: &str) -> Vec<String> {
        text.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn the_game_name_finds_the_rust_one() {
        let found = search(&items(), &words("OnBlockInteractStart"), 5, false).unwrap();
        assert!(found.starts_with("Block::on_block_interact_start  [api::common]"));
        assert!(found.contains("world: impl Arg<World>) -> bool"));
        assert!(found.contains("C#: public virtual bool OnBlockInteractStart"));
        assert!(search(&items(), &words("block nonsense"), 5, false).is_err());
    }

    #[test]
    fn a_type_is_shown_whole() {
        let found = search(&items(), &words("block"), 5, false).unwrap();
        assert!(found.contains("A block."));
        assert!(found.contains("on_block_interact_start"));
    }

    #[test]
    fn trait_methods_belong_to_their_trait() {
        let found = search(&items(), &words("screen open"), 5, false).unwrap();
        assert!(found.starts_with("Screen::open"), "{found}");
    }

    #[test]
    fn the_name_spelled_out_comes_first() {
        let source = "impl BlockRef {\n    pub fn set(&self) {}\n}\nimpl BlockAccessor {\n    pub fn set_block(&self) {}\n}\nimpl crate::rt::Base<crate::api::Item> {\n    pub fn set_block(&self) {}\n}\n";
        let mut items = Vec::new();
        declarations(source, &mut items);
        let found = search(&items, &words("set block"), 5, false).unwrap();
        assert!(found.starts_with("BlockAccessor::set_block"), "{found}");
        assert!(
            found.contains("Item::set_block  [called as this.base() in an override]"),
            "{found}"
        );
    }

    #[test]
    fn colour_changes_no_words_of_a_list() {
        let plain = search(&items(), &words("block open"), 5, false);
        assert!(plain.is_err());
        let plain = search(&items(), &words("screen open"), 5, false).unwrap();
        let colored = search(&items(), &words("screen open"), 5, true).unwrap();
        let mut bare = String::new();
        let mut in_code = false;
        for character in colored.chars() {
            match character {
                '\x1b' => in_code = true,
                'm' if in_code => in_code = false,
                _ if !in_code => bare.push(character),
                _ => {}
            }
        }
        assert_eq!(bare, plain);
    }

    #[test]
    fn the_viewer_puts_a_named_type_first() {
        let mut api = Api {
            items: items(),
            found: Vec::new(),
        };
        let (entries, total) = api.search("block");
        assert_eq!(entries[0].title, "Block");
        assert_eq!(total, entries.len());
        let shown = style::printed(&api.detail(0, Palette::plain(), 80), false);
        assert!(shown.contains("A block.") && shown.contains("on_block_interact_start"));
        assert_eq!(api.search("nonsense").1, 0);
        let mut guide = Guide {
            parts: parts(GUIDE),
            found: Vec::new(),
        };
        assert_eq!(guide.search("events").0[0].title, "Events");
    }

    #[test]
    fn the_copy_of_the_guide_is_current() {
        let original = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/guide.md");
        assert_eq!(
            fs::read_to_string(original).unwrap(),
            GUIDE,
            "copy docs/guide.md to crates/vsferris-cli/guide.md"
        );
    }

    #[test]
    fn the_guide_is_read_by_section() {
        let guide =
            "# G\n\n## Events\n\ntext\n\n```rust\n## not a heading\n```\n\n## Screens\n\nkeys\n";
        assert_eq!(sections(guide, &[]).unwrap(), "## Events\n## Screens\n");
        assert!(
            sections(guide, &words("events"))
                .unwrap()
                .contains("not a heading")
        );
        assert!(
            sections(guide, &words("keys"))
                .unwrap()
                .contains("## Screens")
        );
        assert!(!sections(GUIDE, &words("events")).unwrap().is_empty());
    }
}
