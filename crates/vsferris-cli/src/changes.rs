// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! What a game update broke: what a mod used of the game when it was last built, compared with
//! what the installed game offers.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use vsferris_translate::{DESCRIBED_MODULE, Interface, RUNTIME_MODULE};

use crate::glue::{spec, types};

const LOCK_FILE: &str = "vsferris.lock";

const LOCK_HEADER: &str = "\
# What this mod used of the game when it was last built, so that `vsferris check` can say what
# an update broke. Written by `vsferris build`; commit it.
";

// How many replacements are offered for one member.
const SUGGESTIONS: usize = 3;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Member {
    rust: String,
    /// The message of `[Obsolete]`, empty for a member without it.
    obsolete: String,
}

/// What the installed game offers, as the binding generator listed it.
#[derive(Default)]
pub struct Game {
    version: String,
    members: BTreeMap<String, Member>,
    obsolete: HashMap<(String, String), String>,
}

impl Game {
    pub fn read(path: &Path) -> Result<Self> {
        let text =
            fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))?;
        Ok(Self::parse(&text))
    }

    fn member(&self, identity: &str) -> Option<&Member> {
        self.members.get(identity).or_else(|| {
            let wanted = by_position(identity)?;
            self.members
                .iter()
                .find(|(listed, _)| by_position(listed).as_ref() == Some(&wanted))
                .map(|(_, member)| member)
        })
    }

    fn parse(text: &str) -> Self {
        let mut game = Self::default();
        for line in text.lines() {
            let mut columns = line.split('\t');
            let mut next = || columns.next().unwrap_or_default();
            match next() {
                "@" => next().clone_into(&mut game.version),
                "!" => {
                    let key = (unqualified(next()), next().to_owned());
                    game.obsolete.insert(key, next().to_owned());
                }
                listed => {
                    if let Some(identity) = identity(listed) {
                        let member = Member {
                            rust: next().to_owned(),
                            obsolete: next().to_owned(),
                        };
                        game.members.insert(identity, member);
                    }
                }
            }
        }
        game
    }
}

/// What a mod's last build used.
#[derive(Default, PartialEq, Eq)]
struct Lock {
    game: String,
    uses: BTreeMap<String, Member>,
}

impl Lock {
    // Only what the game lists is kept, so that nothing is ever reported gone that never was there.
    fn of(interface: &Interface, game: &Game) -> Self {
        let imports = interface.imports.iter().filter_map(|(module, name)| {
            let late_bound = module == RUNTIME_MODULE && name.starts_with("invoke|");
            (module == DESCRIBED_MODULE || late_bound).then_some(name)
        });
        let exports = interface
            .exports
            .iter()
            .filter(|name| ["o|", "n|", "i|"].iter().any(|tag| name.starts_with(tag)));
        Self {
            game: game.version.clone(),
            uses: imports
                .chain(exports)
                .filter_map(|name| {
                    let identity = identity(name)?;
                    let member = game.members.get(&identity)?.clone();
                    Some((identity, member))
                })
                .collect(),
        }
    }

    fn parse(text: &str) -> Self {
        let mut lock = Self::default();
        for line in text.lines().filter(|line| !line.starts_with('#')) {
            if let Some(version) = line.strip_prefix("game ") {
                version.clone_into(&mut lock.game);
                continue;
            }
            let mut columns = line.split('\t');
            let (Some(rust), Some(identity)) = (columns.next(), columns.next()) else {
                continue;
            };
            let member = Member {
                rust: rust.to_owned(),
                obsolete: columns.next().unwrap_or_default().to_owned(),
            };
            lock.uses.insert(identity.to_owned(), member);
        }
        lock
    }

    fn text(&self) -> String {
        let mut text = format!("{LOCK_HEADER}game {}\n", self.game);
        for (identity, member) in &self.uses {
            let _ = writeln!(text, "{}\t{identity}\t{}", member.rust, member.obsolete);
        }
        text
    }
}

fn read_lock(project: &Path) -> Option<Lock> {
    fs::read_to_string(project.join(LOCK_FILE))
        .ok()
        .map(|text| Lock::parse(&text))
}

/// Keeps the list of what this build used in the project.
pub fn record(project: &Path, interface: &Interface, game: &Game) -> Result<()> {
    let lock = Lock::of(interface, game);
    if read_lock(project).is_some_and(|existing| existing == lock) {
        return Ok(());
    }
    let path = project.join(LOCK_FILE);
    fs::write(&path, lock.text()).with_context(|| format!("cannot write {}", path.display()))
}

/// What the last build used that is gone or newly deprecated, if anything.
pub fn report(project: &Path, game: &Game) -> Option<String> {
    compare(&read_lock(project)?, game)
}

fn compare(lock: &Lock, game: &Game) -> Option<String> {
    let mut gone = BTreeMap::new();
    let mut deprecated = BTreeMap::new();
    for (identity, used) in &lock.uses {
        let Some(member) = Use::of(identity) else {
            continue;
        };
        let title = format!("{}  (C# {})", used.rust, member.signature());
        match game.member(identity) {
            None => {
                gone.insert(title, advice(game, &member, used));
            }
            Some(now) if !now.obsolete.is_empty() && used.obsolete.is_empty() => {
                deprecated.insert(title, vec![format!("the game says: {}", now.obsolete)]);
            }
            Some(_) => {}
        }
    }
    if gone.is_empty() && deprecated.is_empty() {
        return None;
    }

    let mut report = if lock.game == game.version {
        "The API changed since this mod was last built.\n".to_owned()
    } else {
        format!(
            "Vintage Story changed since this mod was last built: {} then, {} now.\n",
            lock.game, game.version
        )
    };
    for (heading, members) in [("Gone or changed", gone), ("Deprecated now", deprecated)] {
        if members.is_empty() {
            continue;
        }
        let _ = writeln!(report, "\n{heading} ({}):", members.len());
        for (title, lines) in members {
            let _ = writeln!(report, "  {title}");
            for line in lines {
                let _ = writeln!(report, "      {line}");
            }
        }
    }
    Some(report)
}

fn advice(game: &Game, gone: &Use, used: &Member) -> Vec<String> {
    let mut lines = Vec::new();
    let member = if gone.member == "new" && gone.kind == "C" {
        ".ctor"
    } else {
        gone.member.as_str()
    };
    let now = [member, ""].iter().find_map(|name| {
        game.obsolete
            .get(&(gone.type_name.clone(), (*name).to_owned()))
    });
    if let Some(message) = now {
        lines.push(format!("the game says: {message}"));
    } else if !used.obsolete.is_empty() {
        lines.push(format!("it was deprecated: {}", used.obsolete));
    }

    // An override is replaced by an override, a call by a call.
    let members: Vec<(Use, &Member)> = game
        .members
        .iter()
        .filter_map(|(identity, member)| Some((Use::of(identity)?, member)))
        .filter(|(member, _)| member.sort() == gone.sort())
        .collect();
    let offer = |lines: &mut Vec<String>, found: Vec<&(Use, &Member)>| {
        let mut offered = Vec::new();
        for (member, listed) in found {
            let line = format!("now: {}  (C# {})", listed.rust, member.signature());
            if offered.len() < SUGGESTIONS && !offered.contains(&line) {
                offered.push(line);
            }
        }
        lines.append(&mut offered);
    };

    let of_type: Vec<_> = members
        .iter()
        .filter(|(member, _)| member.type_name == gone.type_name)
        .collect();
    let mut same: Vec<_> = of_type
        .iter()
        .copied()
        .filter(|(member, _)| member.member == gone.member)
        .collect();
    same.sort_by_key(|(member, _)| member.kind != gone.kind);
    if !same.is_empty() {
        offer(&mut lines, same);
    } else if of_type.is_empty()
        && !game
            .members
            .keys()
            .filter_map(|identity| Use::of(identity))
            .any(|m| m.type_name == gone.type_name)
    {
        lines.push(format!("the type {} is gone", short(&gone.type_name)));
        let name = short(&gone.type_name);
        let moved: Vec<_> = members
            .iter()
            .filter(|(member, _)| short(&member.type_name) == name && member.member == gone.member)
            .collect();
        offer(&mut lines, moved);
    } else {
        let mut close: Vec<_> = of_type
            .iter()
            .filter_map(|found| Some((closeness(&gone.member, &found.0.member)?, *found)))
            .collect();
        close.sort_by_key(|(distance, _)| *distance);
        offer(
            &mut lines,
            close.into_iter().map(|(_, found)| found).collect(),
        );
    }
    lines
}

// How far apart two member names are, if they are close enough to be worth naming.
fn closeness(gone: &str, found: &str) -> Option<usize> {
    let (gone, found) = (gone.to_lowercase(), found.to_lowercase());
    let distance = edit_distance(&gone, &found);
    let contained =
        gone.len() > 3 && found.len() > 3 && (gone.contains(&found) || found.contains(&gone));
    (contained || distance <= (gone.len() / 3).max(2)).then_some(distance)
}

fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let above = row[j + 1];
            row[j + 1] = (diagonal + usize::from(x != *y))
                .min(above + 1)
                .min(row[j] + 1);
            diagonal = above;
        }
    }
    row[b.len()]
}

// Type names without the assembly or `global` alias, which an unrelated new type can change.
fn unqualified(text: &str) -> String {
    let mut parts = text.split("::").peekable();
    let mut unqualified = String::with_capacity(text.len());
    while let Some(part) = parts.next() {
        if parts.peek().is_some() {
            unqualified.push_str(part.trim_end_matches(|c: char| c.is_alphanumeric() || c == '_'));
        } else {
            unqualified.push_str(part);
        }
    }
    unqualified
}

// What makes two names the same use: not the number a list gives a class, nor binding flags.
fn identity(name: &str) -> Option<String> {
    let text = unqualified(name);
    let fields: Vec<&str> = text.split('|').collect();
    let kept = match fields.as_slice() {
        ["o", _, kind, declaring, member, parameters, result, ..] => {
            vec!["o", kind, declaring, member, parameters, result]
        }
        ["n", _, base, constructor, ..] => vec!["n", base, constructor],
        ["i", _, interface, ..] => vec!["i", interface],
        ["invoke", ..] => fields.clone(),
        [
            kind,
            type_name,
            member,
            parameters,
            result,
            _flags,
            rest @ ..,
        ] => {
            let mut kept = vec![*kind, *type_name, *member, *parameters, *result];
            kept.extend_from_slice(rest);
            kept
        }
        _ => return None,
    };
    Some(kept.join("|"))
}

// A generic member with its type parameters numbered: a game update may rename them, which
// changes nothing for a mod.
fn by_position(identity: &str) -> Option<String> {
    let mut fields: Vec<String> = identity.split('|').map(str::to_owned).collect();
    if !matches!(fields.first()?.as_str(), "X" | "x" | "S") {
        return None;
    }
    let names: Vec<String> = fields
        .get(5)
        .filter(|names| !names.is_empty())?
        .split(';')
        .map(str::to_owned)
        .collect();
    for (position, name) in names.iter().enumerate() {
        let (written, placed) = (format!("g{{{name}}}"), format!("g{{{position}}}"));
        fields[3] = fields[3].replace(&written, &placed);
        fields[4] = fields[4].replace(&written, &placed);
        if let Some(types) = fields.get_mut(6) {
            let numbered: Vec<String> = types
                .split(',')
                .map(|type_name| {
                    if type_name == name {
                        position.to_string()
                    } else {
                        type_name.to_owned()
                    }
                })
                .collect();
            *types = numbered.join(",");
        }
    }
    fields.remove(5);
    Some(fields.join("|"))
}

/// One identity taken apart.
struct Use {
    kind: String,
    type_name: String,
    member: String,
    parameters: String,
}

impl Use {
    fn of(identity: &str) -> Option<Self> {
        let fields: Vec<&str> = identity.split('|').collect();
        let (kind, type_name, member, parameters) = match fields.as_slice() {
            ["o", kind, declaring, member, parameters, ..] => {
                let kind = if matches!(*kind, "g" | "s") {
                    format!("o{kind}")
                } else {
                    "o".to_owned()
                };
                (kind, *declaring, *member, readable(parameters))
            }
            ["n", base, constructor] => ("n".to_owned(), *base, "new", readable(constructor)),
            ["i", interface] => ("i".to_owned(), *interface, "", String::new()),
            ["invoke", type_name, member, signature, operation] => {
                // Calls and constructors take arguments; events and fields are just named.
                let kind = if matches!(*operation, "0" | "4") {
                    "M"
                } else {
                    "G"
                };
                (
                    kind.to_owned(),
                    *type_name,
                    *member,
                    short(signature).replace(',', ", "),
                )
            }
            [kind, type_name, member, parameters, ..] => (
                (*kind).to_owned(),
                *type_name,
                *member,
                readable(parameters),
            ),
            _ => return None,
        };
        Some(Self {
            kind,
            type_name: type_name.to_owned(),
            member: member.to_owned(),
            parameters,
        })
    }

    // Whether it is something a class overrides, a call to what it overrode, or neither.
    fn sort(&self) -> u8 {
        match self.kind.as_str() {
            "o" | "og" | "os" => 0,
            kind if kind.starts_with('B') => 1,
            _ => 2,
        }
    }

    fn signature(&self) -> String {
        let Self {
            kind,
            member,
            parameters,
            ..
        } = self;
        let of = short(&self.type_name);
        match kind.as_str() {
            "C" => format!("new {of}({parameters})"),
            "G" | "g" | "BG" => format!("{of}.{member}"),
            "P" | "p" | "BS" => format!("{of}.{member} = .."),
            "I" | "BXG" => format!("{of}[{parameters}]"),
            "J" | "BXS" => format!("{of}[{parameters}] = .."),
            "A" | "a" => format!("{of}.{member} += .."),
            "D" => format!("delegate {of}"),
            "o" => format!("override {of}.{member}({parameters})"),
            "og" | "os" => format!("override {of}.{member}"),
            "n" => format!("class : {of}({parameters})"),
            "i" => format!("interface {of}"),
            _ => format!("{of}.{member}({parameters})"),
        }
    }
}

// `Vintagestory.API.Common.Block` reads as `Block`.
fn short(text: &str) -> String {
    let mut short = String::new();
    let mut name = String::new();
    for c in text.chars().chain(['\0']) {
        if c.is_alphanumeric() || matches!(c, '_' | '.' | '+' | '`') {
            name.push(c);
        } else {
            short.push_str(name.rsplit('.').next().unwrap_or_default());
            name.clear();
            if c != '\0' {
                short.push(c);
            }
        }
    }
    short
}

// The parameters of a type code list, as C# writes them.
fn readable(codes: &str) -> String {
    let Ok(parameters) = spec::parameters(codes) else {
        return codes.to_owned();
    };
    let names: Vec<String> = parameters
        .iter()
        .map(|parameter| {
            let modifier = match parameter.passing {
                spec::Passing::Value => "",
                spec::Passing::Ref => "ref ",
                spec::Passing::Out => "out ",
                spec::Passing::In => "in ",
            };
            format!("{modifier}{}", short(&types::name(&parameter.code)))
        })
        .collect();
    names.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    const BEFORE: &str = "\
@\t1.0
M|global::Game.Races|Shout|$|$|\tRaces::shout\t
M|global::Game.Races|Negate|i|i|\tRaces::negate\t
M|global::Game.Races|Refuse||v|\tRaces::refuse\t
S|global::Game.Old|Count||i|\tOld::count\t
M|global::Game.Races|Sum|ai|i|\tRaces::sum\t
o|C4|m|global::Game.Races|Describe||$|public|with_this\tRaces::describe\t
o|C4|m|global::Game.Races|OnPick|i|v|public|with_this\tRaces::on_pick\t
invoke|global::Game.Box`1|Value||2\tBox::value\t
";

    const AFTER: &str = "\
@\t1.1
M|global::Game.Races|Shout|$|$|!\tRaces::shout\t
M|global::Game.Races|Negate|l|l|\tRaces::negate\t
M|global::Game.Races|Deny||v|\tRaces::deny\t
B|global::Game.Races|Describe|z|$|public\tRaces::base().describe\t
o|C7|m|global::Game.Races|Describe|z|$|public|with_this\tRaces::describe\t
M|global::Game.Races|Sum|ai|i|\tRaces::sum\tUse Total
o|C7|m|global::Game.Races|OnPick|i|v|public|with_this\tRaces::on_pick\t
!\tglobal::Game.Races\tRefuse\tUse Deny instead
";

    fn lock() -> Lock {
        let game = Game::parse(BEFORE);
        Lock {
            game: game.version.clone(),
            uses: game.members.clone(),
        }
    }

    #[test]
    fn nothing_changed_is_no_report() {
        assert_eq!(compare(&lock(), &Game::parse(BEFORE)), None);
    }

    #[test]
    fn says_what_is_gone_changed_and_deprecated() {
        let report = compare(&lock(), &Game::parse(AFTER)).unwrap();
        for expected in [
            "1.0 then, 1.1 now",
            "Gone or changed (5):",
            "now: Races::describe  (C# override Races.Describe(bool))",
            "Races::negate  (C# Races.Negate(int))",
            "now: Races::negate  (C# Races.Negate(long))",
            "the game says: Use Deny instead",
            "the type Old is gone",
            "Box::value  (C# Box`1.Value)",
            "Deprecated now (1):",
            "the game says: Use Total",
        ] {
            assert!(report.contains(expected), "no `{expected}` in\n{report}");
        }
        // A changed override is not answered with the call to the base class.
        assert!(!report.contains("base()"), "{report}");
        // Flags and class numbers are not part of what was used.
        assert!(
            !report.contains("shout") && !report.contains("on_pick"),
            "{report}"
        );
    }

    #[test]
    fn a_renamed_type_parameter_is_not_a_change() {
        let generic = |name: &str| {
            Game::parse(&format!(
                "X|global::Game.Races|Choose|i,g{{{name}}}|g{{{name}}}||{name}|Int32,{name}\tRaces::choose\t\n"
            ))
        };
        let lock = Lock {
            game: String::new(),
            uses: generic("T").members,
        };
        assert_eq!(compare(&lock, &generic("TRace")), None);
    }

    #[test]
    fn the_lock_is_read_back_as_written() {
        let lock = lock();
        assert!(Lock::parse(&lock.text()) == lock);
    }

    #[test]
    fn qualifiers_are_not_part_of_a_name() {
        assert_eq!(
            unqualified("o{global::A.B},o{VSEssentials::C.D}"),
            "o{A.B},o{C.D}"
        );
    }
}
