// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! A search box, a list of results and the chosen one in full: how `api` and `guide` are read in
//! a terminal.

use std::io;

use ratatui::Frame;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::{Constraint, Layout, Position, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, List, ListItem, ListState, Padding, Paragraph};

use crate::markdown::wrap;
use crate::style::Palette;

// Narrower than this, the list and the text take turns.
const SIDE_BY_SIDE: u16 = 90;

pub struct Entry {
    pub title: String,
    /// Said quietly after the title.
    pub note: String,
}

pub trait Source {
    /// What matches, best first, and how many there are in all.
    fn search(&mut self, query: &str) -> (Vec<Entry>, usize);
    /// The entry at `at` of the last search, in full, for a place `width` columns wide.
    fn detail(&self, at: usize, palette: Palette, width: usize) -> Vec<Line<'static>>;
}

#[derive(Debug, PartialEq)]
enum Step {
    Stay,
    /// The query changed.
    Search,
    Print,
    Leave,
}

struct State {
    query: String,
    entries: Vec<Entry>,
    total: usize,
    list: ListState,
    reading: bool,
    scroll: usize,
    // Known once something has been drawn.
    page: usize,
    length: usize,
}

impl State {
    fn new(query: &str, source: &mut dyn Source) -> Self {
        let mut state = State {
            query: query.to_string(),
            entries: Vec::new(),
            total: 0,
            list: ListState::default(),
            reading: false,
            scroll: 0,
            page: 10,
            length: 0,
        };
        state.search(source);
        state
    }

    fn search(&mut self, source: &mut dyn Source) {
        (self.entries, self.total) = source.search(&self.query);
        self.reading = false;
        self.scroll = 0;
        self.list = ListState::default().with_selected((!self.entries.is_empty()).then_some(0));
    }

    fn choose(&mut self, at: usize) {
        if let Some(last) = self.entries.len().checked_sub(1) {
            self.list.select(Some(at.min(last)));
            self.scroll = 0;
        }
    }

    fn scroll_to(&mut self, line: usize) {
        self.scroll = line.min(self.length.saturating_sub(self.page));
    }

    fn press(&mut self, key: KeyEvent) -> Step {
        let at = self.list.selected().unwrap_or(0);
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Char('c' | 'd') if control => return Step::Leave,
            KeyCode::Esc => return Step::Leave,
            KeyCode::Enter if !self.entries.is_empty() => return Step::Print,
            KeyCode::Char('u') if control => {
                self.query.clear();
                return Step::Search;
            }
            KeyCode::Char(typed) if !control => {
                self.query.push(typed);
                return Step::Search;
            }
            KeyCode::Backspace => {
                return match self.query.pop() {
                    Some(_) => Step::Search,
                    None => Step::Stay,
                };
            }
            KeyCode::Tab => self.reading = !self.reading,
            KeyCode::Right => self.reading = true,
            KeyCode::Left | KeyCode::BackTab => self.reading = false,
            KeyCode::Up if self.reading => self.scroll_to(self.scroll.saturating_sub(1)),
            KeyCode::Down if self.reading => self.scroll_to(self.scroll + 1),
            KeyCode::Up => self.choose(at.saturating_sub(1)),
            KeyCode::Down => self.choose(at + 1),
            KeyCode::PageUp => self.scroll_to(self.scroll.saturating_sub(self.page)),
            KeyCode::PageDown => self.scroll_to(self.scroll + self.page),
            KeyCode::Home if self.reading => self.scroll_to(0),
            KeyCode::End if self.reading => self.scroll_to(self.length),
            KeyCode::Home => self.choose(0),
            KeyCode::End => self.choose(usize::MAX),
            _ => {}
        }
        Step::Stay
    }
}

/// The terminal's width, for what is printed.
pub fn width() -> usize {
    ratatui::crossterm::terminal::size().map_or(100, |(columns, _)| usize::from(columns))
}

/// Runs until left. `Some` holds the entry asked to be printed.
pub fn browse(
    name: &str,
    query: &str,
    source: &mut dyn Source,
) -> io::Result<Option<Vec<Line<'static>>>> {
    let palette = Palette::for_screen();
    let mut state = State::new(query, source);
    let mut terminal = ratatui::try_init()?;
    let answer = loop {
        if let Err(error) = terminal.draw(|frame| draw(frame, name, &mut state, source, palette)) {
            break Err(error);
        }
        match event::read() {
            Ok(Event::Key(key)) if key.kind != KeyEventKind::Release => match state.press(key) {
                Step::Stay => {}
                Step::Search => state.search(source),
                Step::Print => {
                    let at = state.list.selected().unwrap_or(0);
                    break Ok(Some(source.detail(at, palette, width())));
                }
                Step::Leave => break Ok(None),
            },
            Ok(_) => {}
            Err(error) => break Err(error),
        }
    };
    ratatui::restore();
    answer
}

fn draw(frame: &mut Frame, name: &str, state: &mut State, source: &dyn Source, palette: Palette) {
    let [title, input, body, keys] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(3),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .areas(frame.area());
    let framed = |focused: bool| {
        Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(if focused {
                palette.accent
            } else {
                palette.quiet
            })
            .padding(Padding::horizontal(1))
    };

    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::raw("🦀 "),
            Span::styled("vsferris", palette.strong),
            Span::raw(format!(" {name}")),
        ])),
        title,
    );

    frame.render_widget(
        Paragraph::new(state.query.as_str()).block(framed(!state.reading).title(" Search ")),
        input,
    );
    if !state.reading {
        let typed = Line::from(state.query.as_str()).width() as u16;
        let column = (input.x + 2 + typed).min(input.right().saturating_sub(2));
        frame.set_cursor_position(Position::new(column, input.y + 1));
    }

    let (left, right) = if body.width >= SIDE_BY_SIDE {
        let list = (body.width * 2 / 5).min(58);
        let [left, right] =
            Layout::horizontal([Constraint::Length(list), Constraint::Min(0)]).areas(body);
        (left, right)
    } else if state.reading {
        (Rect::default(), body)
    } else {
        (body, Rect::default())
    };

    if !left.is_empty() {
        draw_list(frame, left, state, framed(!state.reading), palette);
    }
    if !right.is_empty() {
        let block = framed(state.reading);
        let inside = block.inner(right);
        let lines = match state.list.selected() {
            Some(at) => source.detail(at, palette, inside.width as usize),
            None => vec![Line::styled(
                "Nothing matches; try fewer words, or the C# name.",
                palette.quiet,
            )],
        };
        let lines = wrap(&lines, inside.width as usize);
        state.page = (inside.height as usize).max(1);
        state.length = lines.len();
        state.scroll_to(state.scroll);
        let more = state.length.saturating_sub(state.scroll + state.page);
        let block = if more > 0 {
            let lines = if more == 1 { "line" } else { "lines" };
            block.title_bottom(Line::styled(
                format!(" {more} more {lines} "),
                palette.quiet,
            ))
        } else {
            block
        };
        let shown: Vec<Line> = lines
            .into_iter()
            .skip(state.scroll)
            .take(state.page)
            .collect();
        frame.render_widget(Paragraph::new(shown).block(block), right);
    }

    let help = if state.reading {
        "↑↓ scroll   ←/tab back to the list   enter print and leave   esc leave"
    } else {
        "type to search   ↑↓ choose   →/tab read   pgup/pgdn scroll   enter print   esc leave"
    };
    frame.render_widget(Paragraph::new(help).style(palette.quiet), keys);
}

fn draw_list(frame: &mut Frame, area: Rect, state: &mut State, block: Block, palette: Palette) {
    let chosen = state.list.selected();
    // The borders, their padding and the marker of the chosen line.
    let width = area.width.saturating_sub(5) as usize;
    let items: Vec<ListItem> = state
        .entries
        .iter()
        .enumerate()
        .map(|(number, entry)| {
            let style = if chosen == Some(number) {
                palette.strong
            } else {
                palette.text
            };
            let title = cut(&entry.title, width);
            let room = width.saturating_sub(title.chars().count() + 2);
            let mut spans = vec![Span::styled(title, style)];
            if room > 3 && !entry.note.is_empty() {
                spans.push(Span::styled(
                    format!("  {}", cut(&entry.note, room)),
                    palette.quiet,
                ));
            }
            ListItem::new(Line::from(spans))
        })
        .collect();
    let count = if state.total > state.entries.len() {
        format!(" {} of {} ", state.entries.len(), state.total)
    } else {
        let results = if state.total == 1 {
            "result"
        } else {
            "results"
        };
        format!(" {} {results} ", state.total)
    };
    frame.render_stateful_widget(
        List::new(items)
            .block(block.title(count))
            .highlight_symbol(Span::styled("▌", palette.accent)),
        area,
        &mut state.list,
    );
}

fn cut(text: &str, width: usize) -> String {
    if text.chars().count() <= width {
        return text.to_string();
    }
    let kept: String = text.chars().take(width.saturating_sub(1)).collect();
    format!("{kept}…")
}

#[cfg(test)]
mod tests {
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    use super::*;

    struct Words {
        all: Vec<&'static str>,
        found: Vec<&'static str>,
    }

    impl Source for Words {
        fn search(&mut self, query: &str) -> (Vec<Entry>, usize) {
            self.found = self.all.clone();
            self.found.retain(|word| word.contains(query));
            let entries = self
                .found
                .iter()
                .map(|word| Entry {
                    title: (*word).to_string(),
                    note: String::new(),
                })
                .collect();
            (entries, self.found.len())
        }

        fn detail(&self, at: usize, _: Palette, _: usize) -> Vec<Line<'static>> {
            (0..40)
                .map(|line| Line::from(format!("{} line {line}", self.found[at])))
                .collect()
        }
    }

    fn words() -> Words {
        Words {
            all: vec!["crab", "claw", "shell"],
            found: Vec::new(),
        }
    }

    fn screen(width: u16, state: &mut State, source: &Words) -> String {
        let mut terminal = Terminal::new(TestBackend::new(width, 16)).unwrap();
        terminal
            .draw(|frame| draw(frame, "api", state, source, Palette::plain()))
            .unwrap();
        terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|cell| cell.symbol())
            .collect()
    }

    fn send(state: &mut State, source: &mut Words, code: KeyCode) -> Step {
        let step = state.press(KeyEvent::from(code));
        if step == Step::Search {
            state.search(source);
        }
        step
    }

    #[test]
    fn typing_searches_and_the_choice_is_shown() {
        let mut source = words();
        let mut state = State::new("", &mut source);
        send(&mut state, &mut source, KeyCode::Down);
        assert!(screen(100, &mut state, &source).contains("claw line 0"));
        for typed in "shel".chars() {
            send(&mut state, &mut source, KeyCode::Char(typed));
        }
        let shown = screen(100, &mut state, &source);
        assert!(shown.contains("shell line 0") && !shown.contains("crab"));
        send(&mut state, &mut source, KeyCode::Char('x'));
        assert!(screen(100, &mut state, &source).contains("Nothing matches"));
        assert_eq!(send(&mut state, &mut source, KeyCode::Enter), Step::Stay);
        send(&mut state, &mut source, KeyCode::Backspace);
        assert_eq!(send(&mut state, &mut source, KeyCode::Enter), Step::Print);
        assert_eq!(send(&mut state, &mut source, KeyCode::Esc), Step::Leave);
    }

    #[test]
    fn the_text_scrolls_to_its_end_and_no_further() {
        let mut source = words();
        let mut state = State::new("", &mut source);
        screen(100, &mut state, &source);
        send(&mut state, &mut source, KeyCode::Tab);
        send(&mut state, &mut source, KeyCode::End);
        let shown = screen(100, &mut state, &source);
        assert!(shown.contains("crab line 39"));
        assert!(!shown.contains("crab line 0 "));
        send(&mut state, &mut source, KeyCode::PageDown);
        assert_eq!(state.scroll, 40 - state.page);
        send(&mut state, &mut source, KeyCode::Home);
        assert_eq!(state.scroll, 0);
    }

    #[test]
    fn a_narrow_terminal_shows_one_pane_at_a_time() {
        let mut source = words();
        let mut state = State::new("", &mut source);
        assert!(!screen(60, &mut state, &source).contains("line 0"));
        send(&mut state, &mut source, KeyCode::Right);
        let shown = screen(60, &mut state, &source);
        assert!(shown.contains("crab line 0") && !shown.contains("claw"));
    }
}
