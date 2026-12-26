// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! Enough of Markdown, Rust and C# to make the reference easy to read in a terminal.

use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};

use crate::style::Palette;

const RUST: &[&str] = &[
    "as", "async", "await", "const", "else", "enum", "false", "fn", "for", "if", "impl", "in",
    "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return", "self", "static",
    "struct", "trait", "true", "type", "unsafe", "use", "where", "while",
];
const CSHARP: &[&str] = &[
    "abstract",
    "bool",
    "byte",
    "class",
    "const",
    "delegate",
    "double",
    "else",
    "enum",
    "event",
    "float",
    "for",
    "get",
    "if",
    "int",
    "interface",
    "internal",
    "long",
    "namespace",
    "new",
    "out",
    "override",
    "params",
    "private",
    "protected",
    "public",
    "readonly",
    "ref",
    "return",
    "sealed",
    "set",
    "static",
    "string",
    "struct",
    "this",
    "var",
    "virtual",
    "void",
];

#[derive(Clone, Copy, PartialEq)]
pub enum Language {
    Rust,
    CSharp,
    Other,
}

/// One line of code, highlighted.
pub fn code(line: &str, language: Language, palette: Palette) -> Line<'static> {
    let trimmed = line.trim_start();
    if language == Language::Other {
        return Line::styled(line.to_string(), palette.text);
    }
    if trimmed.starts_with("//") {
        return Line::styled(line.to_string(), palette.quiet);
    }
    if trimmed.starts_with("#[") {
        return Line::styled(line.to_string(), palette.accent);
    }
    let keywords = if language == Language::Rust {
        RUST
    } else {
        CSHARP
    };
    let mut spans = Vec::new();
    for (number, part) in line.split('"').enumerate() {
        if number % 2 == 1 {
            spans.push(Span::styled(format!("\"{part}\""), palette.string));
            continue;
        }
        for word in part.split_inclusive(|c: char| !c.is_alphanumeric() && c != '_') {
            let name = word.trim_end_matches(|c: char| !c.is_alphanumeric() && c != '_');
            let style = if keywords.contains(&name) {
                palette.accent
            } else if name.starts_with(|c: char| c.is_uppercase()) {
                palette.kind
            } else {
                palette.text
            };
            spans.push(Span::styled(name.to_string(), style));
            spans.push(Span::styled(word[name.len()..].to_string(), palette.text));
        }
    }
    spans.retain(|span| !span.content.is_empty());
    Line::from(spans)
}

/// A document: headings, tables, code blocks, `code`, **bold** and links. Tables are laid out
/// to `width`; everything else is left for [`wrap`].
pub fn render<'a>(
    text: impl IntoIterator<Item = &'a str>,
    palette: Palette,
    width: usize,
) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    let mut fence = None;
    let mut rows = Vec::new();
    for line in text {
        if fence.is_none() && line.starts_with('|') {
            rows.push(cells(line));
            continue;
        }
        lines.extend(table(&std::mem::take(&mut rows), palette, width));
        if let Some(rest) = line.trim_start().strip_prefix("```") {
            fence = match fence {
                Some(_) => None,
                None => Some(match rest.split(',').next().unwrap_or_default() {
                    // rustdoc reads a fence without a language as Rust.
                    "" | "rust" | "no_run" | "ignore" => Language::Rust,
                    "csharp" | "cs" => Language::CSharp,
                    _ => Language::Other,
                }),
            };
            continue;
        }
        match fence {
            // Lines that rustdoc hides.
            Some(Language::Rust) if line == "#" || line.starts_with("# ") => {}
            Some(language) => {
                let mut shown = code(line, language, palette);
                shown.spans.insert(0, Span::raw("  "));
                lines.push(shown);
            }
            None => lines.push(prose(line, palette)),
        }
    }
    lines.extend(table(&rows, palette, width));
    lines
}

// A `|` inside code, such as a closure's, parts no cells.
fn cells(row: &str) -> Vec<&str> {
    let mut cells = Vec::new();
    let (mut start, mut code) = (0, false);
    for (at, character) in row.char_indices() {
        match character {
            '`' => code = !code,
            '|' if !code => {
                cells.push(row[start..at].trim());
                start = at + 1;
            }
            _ => {}
        }
    }
    cells.push(row[start..].trim());
    // What is before the first bar and after the last.
    cells.retain({
        let (mut at, count) = (0, cells.len());
        move |cell| {
            at += 1;
            !cell.is_empty() || (at != 1 && at != count)
        }
    });
    cells
}

fn table(rows: &[Vec<&str>], palette: Palette, width: usize) -> Vec<Line<'static>> {
    const GAP: usize = 2;
    let rule = |cell: &&str| !cell.is_empty() && cell.chars().all(|c| c == '-' || c == ':');
    let rows: Vec<Vec<Line>> = rows
        .iter()
        .filter(|row| !row.iter().all(rule))
        .map(|row| row.iter().map(|cell| prose(cell, palette)).collect())
        .collect();
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    if columns == 0 {
        return Vec::new();
    }
    let mut widths: Vec<usize> = (0..columns)
        .map(|column| {
            let cells = rows.iter().filter_map(|row| row.get(column));
            cells.map(Line::width).max().unwrap_or(0).max(1)
        })
        .collect();
    // The widest column gives way until the table fits.
    while widths.iter().sum::<usize>() + GAP * (columns - 1) > width {
        let widest = widths.iter_mut().max_by_key(|width| **width);
        match widest.filter(|width| **width > 8) {
            Some(widest) => *widest -= 1,
            None => break,
        }
    }

    let mut lines = Vec::new();
    for (number, row) in rows.iter().enumerate() {
        let wrapped: Vec<Vec<Line>> = row
            .iter()
            .zip(&widths)
            .map(|(cell, width)| wrap(std::slice::from_ref(cell), *width))
            .collect();
        for at in 0..wrapped.iter().map(Vec::len).max().unwrap_or(0) {
            let mut spans = Vec::new();
            for (column, width) in widths.iter().enumerate() {
                let part = wrapped.get(column).and_then(|cell| cell.get(at));
                let used = part.map_or(0, Line::width);
                if let Some(part) = part {
                    spans.extend(part.spans.iter().cloned().map(|mut span| {
                        if number == 0 {
                            span.style = span.style.add_modifier(Modifier::BOLD);
                        }
                        span
                    }));
                }
                if column + 1 < columns {
                    spans.push(Span::raw(" ".repeat(width.saturating_sub(used) + GAP)));
                }
            }
            lines.push(Line::from(spans));
        }
        if number == 0 {
            let under: Vec<String> = widths.iter().map(|width| "─".repeat(*width)).collect();
            lines.push(Line::styled(under.join("  "), palette.quiet));
        }
    }
    lines
}

fn prose(line: &str, palette: Palette) -> Line<'static> {
    let heading = line.trim_start_matches('#');
    if heading.len() < line.len() && heading.starts_with(' ') {
        let text = heading.trim().replace('`', "");
        return Line::styled(text, palette.strong);
    }
    let line = without_links(line);
    let mut spans = Vec::new();
    for (number, part) in line.split('`').enumerate() {
        if number % 2 == 1 {
            spans.push(Span::styled(part.to_string(), palette.kind));
            continue;
        }
        for (bold, piece) in part.split("**").enumerate() {
            let style = if bold % 2 == 1 {
                Style::new().add_modifier(Modifier::BOLD)
            } else {
                palette.text
            };
            spans.push(Span::styled(piece.to_string(), style));
        }
    }
    spans.retain(|span| !span.content.is_empty());
    Line::from(spans)
}

// `[text](url)` and rustdoc's [`Name`] keep their words, and an address on the web stays.
fn without_links(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(open) = rest.find('[') {
        let Some(close) = rest[open..].find(']').map(|at| open + at) else {
            break;
        };
        let inside = &rest[open + 1..close];
        let after = &rest[close + 1..];
        let url = after
            .strip_prefix('(')
            .and_then(|url| url.find(')').map(|end| end + 2));
        let code = inside.len() > 1 && inside.starts_with('`') && inside.ends_with('`');
        if url.is_some() || code {
            out.push_str(&rest[..open]);
            out.push_str(inside);
            let address = url.map(|end| &after[1..end - 1]);
            if let Some(address) = address.filter(|address| address.starts_with("http")) {
                out.push_str(&format!(" ({address})"));
            }
            rest = &after[url.unwrap_or(0)..];
        } else {
            out.push_str(&rest[..=open]);
            rest = &rest[open + 1..];
        }
    }
    out.push_str(rest);
    out
}

/// Breaks lines at spaces to fit `width`, so that scrolling can count them.
pub fn wrap(lines: &[Line<'static>], width: usize) -> Vec<Line<'static>> {
    // Narrower than this, a column of a table says nothing.
    let width = width.max(8);
    let mut wrapped = Vec::new();
    for line in lines {
        let mut cells: Vec<(char, Style)> = line
            .spans
            .iter()
            .flat_map(|span| {
                span.content
                    .chars()
                    .map(|c| (c, line.style.patch(span.style)))
            })
            .collect();
        let indent = cells.iter().take_while(|(c, _)| *c == ' ').count();
        let indent = indent.min(width / 2);
        loop {
            if cells.len() <= width {
                wrapped.push(join(&cells));
                break;
            }
            let space = cells[..=width]
                .iter()
                .rposition(|(c, _)| *c == ' ')
                .filter(|at| *at > indent);
            let (cut, skip) = match space {
                Some(at) => (at, at + 1),
                None => (width, width),
            };
            wrapped.push(join(&cells[..cut]));
            let mut rest = vec![(' ', Style::new()); indent];
            rest.extend_from_slice(&cells[skip..]);
            cells = rest;
        }
    }
    wrapped
}

fn join(cells: &[(char, Style)]) -> Line<'static> {
    let mut spans: Vec<Span> = Vec::new();
    for (character, style) in cells {
        match spans.last_mut() {
            Some(last) if last.style == *style => last.content.to_mut().push(*character),
            _ => spans.push(Span::styled(character.to_string(), *style)),
        }
    }
    Line::from(spans)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(lines: &[Line]) -> Vec<String> {
        lines.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn a_document_reads_without_its_marks() {
        let source = "# C# equivalent\n\nSee [`Block`] and [the guide](https://x) for `items[0]`.\n\n```rust\n# fn hidden() {}\n#[on(x)]\nfn shown() {}\n```";
        let shown = text(&render(source.lines(), Palette::plain(), 80));
        assert_eq!(
            shown,
            [
                "C# equivalent",
                "",
                "See Block and the guide (https://x) for items[0].",
                "",
                "  #[on(x)]",
                "  fn shown() {}",
            ]
        );
    }

    #[test]
    fn a_table_fits_its_width() {
        let source =
            "| Rust | What it does |\n|---|---|\n| `on(|x| x)` | calls a closure when it happens |";
        assert_eq!(
            text(&render(source.lines(), Palette::plain(), 34)),
            [
                "Rust       What it does",
                "─────────  ───────────────────────",
                "on(|x| x)  calls a closure when it",
                "           happens",
            ]
        );
    }

    #[test]
    fn long_lines_break_between_words() {
        let lines = [Line::from("  alpha beta gamma delta")];
        assert_eq!(text(&wrap(&lines, 13)), ["  alpha beta", "  gamma delta"]);
        assert_eq!(
            text(&wrap(&[Line::from("abcdefghij")], 8)),
            ["abcdefgh", "ij"]
        );
    }
}
