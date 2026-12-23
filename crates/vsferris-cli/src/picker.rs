// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! The choice of a template in a terminal: the list, and the code each one starts with.

use std::io;

use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, List, ListItem, ListState, Padding, Paragraph};
use ratatui::{Frame, TerminalOptions, Viewport};

const HEIGHT: u16 = 20;
// Narrower than this, the preview has no room to be read.
const WITH_PREVIEW: u16 = 84;

pub struct Choice {
    pub name: String,
    pub about: String,
    pub preview: String,
}

#[derive(Debug, PartialEq)]
enum Step {
    Stay,
    Take,
    Leave,
}

/// Asks which of `choices` the mod `id` starts with; `None` when the question is dismissed.
pub fn pick(id: &str, choices: &[Choice]) -> io::Result<Option<usize>> {
    let mut terminal = ratatui::try_init_with_options(TerminalOptions {
        viewport: Viewport::Inline(HEIGHT),
    })?;
    let palette = Palette::new();
    let mut list = ListState::default().with_selected(Some(0));
    let mut area = Rect::default();
    let answer = loop {
        let drawn = terminal.draw(|frame| {
            area = frame.area();
            draw(frame, id, choices, &mut list, palette);
        });
        if let Err(error) = drawn {
            break Err(error);
        }
        match event::read() {
            Ok(Event::Key(key)) if key.kind != KeyEventKind::Release => {
                match press(key, &mut list, choices.len()) {
                    Step::Stay => {}
                    Step::Take => break Ok(list.selected()),
                    Step::Leave => break Ok(None),
                }
            }
            Ok(_) => {}
            Err(error) => break Err(error),
        }
    };
    // Clearing leaves the cursor where the last frame did; what is said next starts where the
    // picker was.
    let cleared = terminal
        .clear()
        .and_then(|()| terminal.set_cursor_position(area.as_position()));
    ratatui::restore();
    cleared?;
    answer
}

fn press(key: KeyEvent, list: &mut ListState, count: usize) -> Step {
    let at = list.selected().unwrap_or(0);
    match key.code {
        KeyCode::Char('c' | 'd') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            return Step::Leave;
        }
        KeyCode::Esc | KeyCode::Char('q') => return Step::Leave,
        KeyCode::Enter => return Step::Take,
        KeyCode::Up | KeyCode::Char('k') => list.select(Some((at + count - 1) % count)),
        KeyCode::Down | KeyCode::Char('j') | KeyCode::Tab => list.select(Some((at + 1) % count)),
        KeyCode::Home => list.select(Some(0)),
        KeyCode::End => list.select(Some(count - 1)),
        KeyCode::Char(digit) => {
            let number = digit.to_digit(10).map(|number| number as usize);
            if let Some(number) = number.filter(|number| (1..=count).contains(number)) {
                list.select(Some(number - 1));
            }
        }
        _ => {}
    }
    Step::Stay
}

#[derive(Clone, Copy)]
struct Palette {
    accent: Style,
    quiet: Style,
    text: Style,
    string: Style,
    kind: Style,
}

impl Palette {
    fn new() -> Self {
        if std::env::var_os("NO_COLOR").is_some() {
            let plain = Style::new();
            return Palette {
                accent: plain.add_modifier(Modifier::BOLD),
                quiet: plain.add_modifier(Modifier::DIM),
                text: plain,
                string: plain,
                kind: plain,
            };
        }
        Palette {
            // The orange of the crab.
            accent: Style::new().fg(Color::Rgb(247, 116, 37)),
            quiet: Style::new().fg(Color::DarkGray),
            text: Style::new(),
            string: Style::new().fg(Color::Green),
            kind: Style::new().fg(Color::Cyan),
        }
    }
}

fn draw(frame: &mut Frame, id: &str, choices: &[Choice], list: &mut ListState, palette: Palette) {
    let [title, body, keys] = Layout::vertical([
        Constraint::Length(2),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .areas(frame.area());
    let bold = palette.accent.add_modifier(Modifier::BOLD);
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::raw("🦀 "),
            Span::styled("vsferris", bold),
            Span::raw("  what should "),
            Span::styled(id.to_string(), bold),
            Span::raw(" start with?"),
        ])),
        title,
    );

    let wide = body.width >= WITH_PREVIEW;
    let [left, right] = Layout::horizontal(if wide {
        [Constraint::Length(30), Constraint::Min(0)]
    } else {
        [Constraint::Min(0), Constraint::Length(0)]
    })
    .areas(body);

    let chosen = list.selected().unwrap_or(0);
    let items: Vec<ListItem> = choices
        .iter()
        .enumerate()
        .map(|(number, choice)| {
            let style = if number == chosen { bold } else { palette.text };
            ListItem::new(Line::from(vec![
                Span::styled(format!("{} ", number + 1), palette.quiet),
                Span::styled(choice.name.clone(), style),
            ]))
        })
        .collect();
    let about = choices.get(chosen).map_or("", |choice| &choice.about);
    let [names, description] =
        Layout::vertical([Constraint::Min(0), Constraint::Length(4)]).areas(left);
    let frame_of = || {
        Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(palette.quiet)
            .padding(Padding::horizontal(1))
    };
    frame.render_stateful_widget(
        List::new(items)
            .block(frame_of().title(" Templates "))
            .highlight_symbol(Span::styled("▌", palette.accent)),
        names,
        list,
    );
    frame.render_widget(
        Paragraph::new(about)
            .wrap(ratatui::widgets::Wrap { trim: true })
            .block(frame_of()),
        description,
    );

    if wide {
        let code: Vec<Line> = choices
            .get(chosen)
            .map_or("", |choice| &choice.preview)
            .lines()
            .map(|line| highlight(line, palette))
            .collect();
        frame.render_widget(
            Paragraph::new(code).block(frame_of().title(" src/lib.rs ")),
            right,
        );
    }

    frame.render_widget(
        Paragraph::new("↑ ↓ choose   enter create   esc cancel").style(palette.quiet),
        keys,
    );
}

// Enough of Rust to make a short preview easy on the eyes.
fn highlight(line: &str, palette: Palette) -> Line<'static> {
    let trimmed = line.trim_start();
    if trimmed.starts_with("//") {
        return Line::styled(line.to_string(), palette.quiet);
    }
    if trimmed.starts_with("#[") {
        return Line::styled(line.to_string(), palette.accent);
    }
    let mut spans = Vec::new();
    for (number, part) in line.split('"').enumerate() {
        if number % 2 == 1 {
            spans.push(Span::styled(format!("\"{part}\""), palette.string));
            continue;
        }
        for word in part.split_inclusive(|c: char| !c.is_alphanumeric() && c != '_') {
            let name = word.trim_end_matches(|c: char| !c.is_alphanumeric() && c != '_');
            let keyword = [
                "async", "await", "else", "fn", "for", "if", "impl", "let", "match", "mut", "pub",
                "return", "struct", "use",
            ]
            .contains(&name);
            let style = if keyword {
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
    Line::from(spans)
}

#[cfg(test)]
mod tests {
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    use super::*;

    fn choices() -> Vec<Choice> {
        ["hello", "item"]
            .map(|name| Choice {
                name: name.into(),
                about: format!("About {name}"),
                preview: format!("fn {name}() {{}}"),
            })
            .into()
    }

    fn screen(width: u16, selected: usize) -> String {
        let mut terminal = Terminal::new(TestBackend::new(width, HEIGHT)).unwrap();
        let mut list = ListState::default().with_selected(Some(selected));
        terminal
            .draw(|frame| draw(frame, "crabs", &choices(), &mut list, Palette::new()))
            .unwrap();
        terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|cell| cell.symbol())
            .collect()
    }

    #[test]
    fn the_chosen_template_is_previewed() {
        let shown = screen(100, 1);
        assert!(shown.contains("crabs"));
        assert!(shown.contains("About item"));
        assert!(shown.contains("fn item()"));
        assert!(!screen(60, 1).contains("fn item()"));
    }

    #[test]
    fn keys_move_around_the_list() {
        let mut list = ListState::default().with_selected(Some(0));
        let send = |code, list: &mut ListState| press(KeyEvent::from(code), list, 3);
        assert_eq!(send(KeyCode::Up, &mut list), Step::Stay);
        assert_eq!(list.selected(), Some(2));
        send(KeyCode::Down, &mut list);
        assert_eq!(list.selected(), Some(0));
        send(KeyCode::Char('2'), &mut list);
        send(KeyCode::Char('9'), &mut list);
        assert_eq!(list.selected(), Some(1));
        assert_eq!(send(KeyCode::Enter, &mut list), Step::Take);
        assert_eq!(send(KeyCode::Esc, &mut list), Step::Leave);
    }
}
