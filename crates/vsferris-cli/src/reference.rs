// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! `vsferris api` and `vsferris guide`: the reference, searched from a terminal.

use std::collections::HashSet;
use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail, ensure};

use crate::build;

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
    signature: String,
    docs: Vec<String>,
    aliases: Vec<String>,
}

impl Item {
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
        let name = self.name.to_lowercase();
        let path = self.path().to_lowercase().replace('_', "");
        let rest = format!(
            "{} {} {}",
            self.signature,
            self.csharp().unwrap_or_default(),
            self.aliases.join(" ")
        )
        .to_lowercase()
        .replace('_', "");
        let own = name.replace('_', "");
        let mut score = 0;
        for word in words {
            let joined = word.replace('_', "");
            score += if self
                .aliases
                .iter()
                .any(|alias| alias.to_lowercase() == joined)
            {
                8
            } else if path.contains(&joined) {
                5
            } else if rest.contains(&joined) {
                1
            } else {
                return None;
            };
        }
        // The words spelling the name out is as good as it gets.
        let spelled = words.concat().replace('_', "");
        if own == spelled {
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
        if let Some(mut item) = declared(text, in_trait) {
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

/// Prints what matches `words`: a type in full when one is named, else a list.
pub fn api(project: &Path, words: &[String], limit: usize) -> Result<()> {
    let items = load(project)?;
    print!("{}", search(&items, words, limit)?);
    Ok(())
}

fn search(items: &[Item], words: &[String], limit: usize) -> Result<String> {
    let mut words: Vec<String> = words.iter().map(|word| word.to_lowercase()).collect();
    // Rust names have no `get`, and the letters turn up inside other words.
    if words.len() > 1 {
        words.retain(|word| word != "get");
    }
    let mut out = String::new();
    if let [word] = words.as_slice()
        && let Some(found) = items
            .iter()
            .find(|item| item.is_type() && item.name.to_lowercase() == *word)
    {
        describe(&mut out, items, found)?;
        return Ok(out);
    }
    let mut found: Vec<(u32, &Item)> = items
        .iter()
        .filter_map(|item| Some((item.score(&words)?, item)))
        .collect();
    if found.is_empty() {
        bail!("nothing matches; try fewer words, or the C# name");
    }
    // Among equals, what has fewer words in its name is more likely the plain form.
    found.sort_by_key(|(score, item)| {
        (
            u32::MAX - score,
            item.base,
            !item.common,
            !item.is_method(),
            item.path().len(),
            item.path(),
        )
    });
    for (_, item) in found.iter().take(limit) {
        if item.base {
            writeln!(
                out,
                "{}  [called as this.base() in an override]",
                item.path()
            )?;
        } else {
            writeln!(out, "{}  [{}]", item.path(), item.module)?;
        }
        writeln!(out, "  {}", item.signature)?;
        if let Some(csharp) = item.csharp() {
            writeln!(out, "  C#: {csharp}")?;
        }
        if let Some(summary) = item.summary() {
            writeln!(out, "  {summary}")?;
        }
        out.push('\n');
    }
    if found.len() > limit {
        writeln!(
            out,
            "{} more; add a word, or --limit {}",
            found.len() - limit,
            found.len()
        )?;
    }
    Ok(out)
}

fn describe(out: &mut String, items: &[Item], found: &Item) -> Result<()> {
    writeln!(out, "{}  [{}]\n", found.signature, found.module)?;
    for line in &found.docs {
        writeln!(out, "{line}")?;
    }
    let mut members: Vec<&str> = items
        .iter()
        .filter(|item| item.owner == found.name && !item.is_type() && !item.base)
        .map(|item| item.name.as_str())
        .collect();
    members.sort_unstable();
    members.dedup();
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

/// Prints the sections of the guide whose heading has all the words, or lists the headings.
pub fn guide(words: &[String]) -> Result<()> {
    print!("{}", sections(GUIDE, words)?);
    Ok(())
}

fn sections(guide: &str, words: &[String]) -> Result<String> {
    let mut parts: Vec<(&str, String)> = Vec::new();
    let mut fenced = false;
    for line in guide.lines() {
        fenced ^= line.starts_with("```");
        if !fenced && (line.starts_with("## ") || line.starts_with("### ")) {
            parts.push((line, String::new()));
        }
        if let Some((_, text)) = parts.last_mut() {
            writeln!(text, "{line}")?;
        }
    }
    let words: Vec<String> = words.iter().map(|word| word.to_lowercase()).collect();
    let has = |text: &str| words.iter().all(|word| text.to_lowercase().contains(word));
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
        .filter(|(heading, _)| has(heading))
        .map(|(_, text)| text.as_str())
        .collect();
    if !titled.is_empty() {
        return Ok(titled);
    }
    parts.retain(|(_, text)| has(text));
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
        let found = search(&items(), &words("OnBlockInteractStart"), 5).unwrap();
        assert!(found.starts_with("Block::on_block_interact_start  [api::common]"));
        assert!(found.contains("world: impl Arg<World>) -> bool"));
        assert!(found.contains("C#: public virtual bool OnBlockInteractStart"));
        assert!(search(&items(), &words("block nonsense"), 5).is_err());
    }

    #[test]
    fn a_type_is_shown_whole() {
        let found = search(&items(), &words("block"), 5).unwrap();
        assert!(found.contains("A block."));
        assert!(found.contains("on_block_interact_start"));
    }

    #[test]
    fn trait_methods_belong_to_their_trait() {
        let found = search(&items(), &words("screen open"), 5).unwrap();
        assert!(found.starts_with("Screen::open"), "{found}");
    }

    #[test]
    fn the_name_spelled_out_comes_first() {
        let source = "impl BlockRef {\n    pub fn set(&self) {}\n}\nimpl BlockAccessor {\n    pub fn set_block(&self) {}\n}\nimpl crate::rt::Base<crate::api::Item> {\n    pub fn set_block(&self) {}\n}\n";
        let mut items = Vec::new();
        declarations(source, &mut items);
        let found = search(&items, &words("set block"), 5).unwrap();
        assert!(found.starts_with("BlockAccessor::set_block"), "{found}");
        assert!(
            found.contains("Item::set_block  [called as this.base() in an override]"),
            "{found}"
        );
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
