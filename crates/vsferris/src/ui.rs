// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! A plain panel of text and buttons, for screens that need nothing finer. A
//! [`#[vsferris::screen]`](macro@crate::screen) shows one.
//!
//! # Examples
//!
//! ```rust,no_run
//! use vsferris::prelude::*;
//!
//! fn quest() -> Panel {
//!     Panel::new()
//!         .title("A task for you")
//!         .text("Bring me five sticks.")
//!         .button("Accept", || info!("accepted"))
//! }
//! ```

use crate::api::client::{
    ButtonStyle, CairoFont, ClientApi, ElementBounds, ElementStdBounds, GuiComposer,
    TextOrientation,
};

const ROW: i32 = 30;
const GAP: i32 = 6;

enum Row {
    Text(String),
    Button(String, Box<dyn Fn()>),
}

/// Rows stacked in the game's usual dialog frame: what the `view` of a
/// [`Screen`](crate::Screen) returns.
///
///
/// A HUD or a dialog of your own composes it itself:
/// `this.set_single_composer(&panel.compose(&api, "mymod:quest")?)`.
pub struct Panel {
    title: Option<String>,
    rows: Vec<Row>,
    width: f64,
}

impl Default for Panel {
    fn default() -> Self {
        Self::new()
    }
}

impl Panel {
    /// An empty panel.
    pub fn new() -> Self {
        Self {
            title: None,
            rows: Vec::new(),
            width: 300.0,
        }
    }

    /// The text in the title bar.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// A line of text below what is there.
    pub fn text(mut self, line: impl Into<String>) -> Self {
        self.rows.push(Row::Text(line.into()));
        self
    }

    /// A button below what is there.
    pub fn button(mut self, label: impl Into<String>, on_click: impl Fn() + 'static) -> Self {
        self.rows
            .push(Row::Button(label.into(), Box::new(on_click)));
        self
    }

    /// How wide the rows are, in the game's interface units.
    pub fn width(mut self, width: f64) -> Self {
        self.width = width;
        self
    }

    /// Builds the panel; `None` if the game cannot lay out a dialog yet. The key tells the game's
    /// composers apart: start it with your mod id.
    pub fn compose(self, api: &ClientApi, key: &str) -> Option<GuiComposer> {
        let dialog = ElementStdBounds::autosized_main_dialog()?;
        let background = ElementStdBounds::dialog_background()?;
        // The title bar covers the first row.
        let mut top = if self.title.is_some() { ROW } else { 0 };
        let bounds: Vec<ElementBounds> = self
            .rows
            .iter()
            .map(|_| {
                let row = ElementBounds::fixed(0, top);
                row.set_fixed_width(self.width);
                row.set_fixed_height(f64::from(ROW));
                background.with_child(&row);
                top += ROW + GAP;
                row
            })
            .collect();

        let mut composer = api
            .gui()
            .create_compo(key, &dialog)
            .add_shaded_dialog_bg(&background);
        if let Some(title) = &self.title {
            composer = composer.add_dialog_title_bar(title);
        }
        for (row, bounds) in self.rows.into_iter().zip(bounds) {
            composer = match row {
                Row::Text(line) => {
                    composer.add_static_text(&line, &CairoFont::white_small_text(), &bounds)
                }
                Row::Button(label, on_click) => composer.add_small_button(
                    &label,
                    move || {
                        on_click();
                        true
                    },
                    &bounds,
                    ButtonStyle::Normal,
                    TextOrientation::Center,
                ),
            };
        }
        Some(composer.compose())
    }
}
