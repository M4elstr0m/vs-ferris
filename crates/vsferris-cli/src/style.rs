// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! Colour, for what a person reads in a terminal: the orange of the crab.

use std::fmt::Write;
use std::io::{self, IsTerminal};

use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};

const ORANGE: (u8, u8, u8) = (247, 116, 37);

#[derive(Clone, Copy)]
pub struct Palette {
    pub accent: Style,
    pub strong: Style,
    pub quiet: Style,
    pub text: Style,
    pub string: Style,
    pub kind: Style,
    pub good: Style,
    pub bad: Style,
}

impl Palette {
    pub fn colored() -> Self {
        let fg = |color| Style::new().fg(color);
        let accent = fg(Color::Rgb(ORANGE.0, ORANGE.1, ORANGE.2));
        Palette {
            accent,
            strong: accent.add_modifier(Modifier::BOLD),
            quiet: fg(Color::DarkGray),
            text: Style::new(),
            string: fg(Color::Green),
            kind: fg(Color::Cyan),
            good: fg(Color::Green),
            bad: fg(Color::Red),
        }
    }

    pub fn plain() -> Self {
        let plain = Style::new();
        Palette {
            accent: plain.add_modifier(Modifier::BOLD),
            strong: plain.add_modifier(Modifier::BOLD),
            quiet: plain.add_modifier(Modifier::DIM),
            text: plain,
            string: plain,
            kind: plain,
            good: plain,
            bad: plain,
        }
    }

    /// The palette of a viewer, which respects `NO_COLOR`.
    pub fn for_screen() -> Self {
        if refused() {
            Palette::plain()
        } else {
            Palette::colored()
        }
    }
}

fn refused() -> bool {
    std::env::var_os("NO_COLOR").is_some_and(|value| !value.is_empty())
}

fn capable(terminal: bool) -> bool {
    terminal && std::env::var_os("TERM").is_none_or(|term| term != "dumb")
}

/// Whether a person is at the terminal. Scripts, pipes and agents get plain text and no viewer.
pub fn interactive() -> bool {
    capable(io::stdin().is_terminal()) && capable(io::stdout().is_terminal())
}

fn wanted(terminal: bool) -> bool {
    // Old Windows consoles have to be told to read colour codes.
    #[cfg(windows)]
    if !ratatui::crossterm::ansi_support::supports_ansi() {
        return false;
    }
    capable(terminal) && !refused()
}

pub fn colored() -> bool {
    wanted(io::stdout().is_terminal())
}

/// A message about the tool itself, for standard error.
pub fn notice(text: &str) -> String {
    if wanted(io::stderr().is_terminal()) {
        ansi(&Span::styled(text, Palette::colored().accent))
    } else {
        text.to_string()
    }
}

/// `text` in the style `pick` takes from the palette, when standard output shows colour.
pub fn paint(pick: fn(&Palette) -> Style, text: &str) -> String {
    if colored() {
        ansi(&Span::styled(text, pick(&Palette::colored())))
    } else {
        text.to_string()
    }
}

/// A span as the codes a terminal reads.
pub fn ansi(span: &Span) -> String {
    let mut codes = Vec::new();
    for (modifier, code) in [
        (Modifier::BOLD, "1"),
        (Modifier::DIM, "2"),
        (Modifier::UNDERLINED, "4"),
    ] {
        if span.style.add_modifier.contains(modifier) {
            codes.push(code.to_string());
        }
    }
    match span.style.fg {
        Some(Color::Rgb(r, g, b)) => codes.push(format!("38;2;{r};{g};{b}")),
        Some(Color::Red) => codes.push("31".into()),
        Some(Color::Green) => codes.push("32".into()),
        Some(Color::Cyan) => codes.push("36".into()),
        Some(Color::DarkGray) => codes.push("90".into()),
        _ => {}
    }
    if codes.is_empty() || span.content.is_empty() {
        return span.content.to_string();
    }
    format!("\x1b[{}m{}\x1b[0m", codes.join(";"), span.content)
}

/// Lines as text for standard output, with colour or without.
pub fn printed(lines: &[Line], color: bool) -> String {
    let mut out = String::new();
    for line in lines {
        for span in &line.spans {
            if color {
                out.push_str(&ansi(span));
            } else {
                out.push_str(&span.content);
            }
        }
        let _ = writeln!(out);
    }
    out
}

/// The colours of `--help`; clap leaves them out by itself where they do not belong.
pub fn help() -> clap::builder::Styles {
    use clap::builder::styling::{RgbColor, Style as Help, Styles};
    let accent = Help::new().fg_color(Some(RgbColor(ORANGE.0, ORANGE.1, ORANGE.2).into()));
    Styles::styled()
        .header(accent.bold())
        .usage(accent.bold())
        .literal(accent)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colour_is_added_only_when_asked() {
        let line = Line::from(vec![
            Span::styled("ok", Palette::colored().good),
            Span::raw(" then"),
        ]);
        assert_eq!(printed(std::slice::from_ref(&line), false), "ok then\n");
        assert_eq!(printed(&[line], true), "\x1b[32mok\x1b[0m then\n");
    }
}
