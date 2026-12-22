// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! A plain panel of text and buttons, for screens that need nothing finer.

use crate::api::client::{
    CairoFont, ElementBounds, ElementStdBounds, EnumButtonStyle, EnumTextOrientation, GuiComposer,
    ICoreClientAPI,
};

const ROW: i32 = 30;
const GAP: i32 = 6;

enum Row {
    Text(String),
    Button(String, Box<dyn Fn()>),
}

/// Rows stacked in the game's usual dialog frame. Give the result to a dialog or HUD of yours:
///
/// ```ignore
/// let panel = Panel::new("mymod:quest")
///     .title("A task for you")
///     .text("Bring me five sticks.")
///     .button("Accept", || info!("accepted"))
///     .compose(&api);
/// if let Some(panel) = panel {
///     this.set_single_composer(&panel);
/// }
/// ```
pub struct Panel {
    key: String,
    title: Option<String>,
    rows: Vec<Row>,
    width: f64,
}

impl Panel {
    /// The key tells the game's composers apart: start it with your mod id.
    pub fn new(key: &str) -> Self {
        Self {
            key: key.to_owned(),
            title: None,
            rows: Vec::new(),
            width: 300.0,
        }
    }

    pub fn title(mut self, title: &str) -> Self {
        self.title = Some(title.to_owned());
        self
    }

    pub fn text(mut self, line: &str) -> Self {
        self.rows.push(Row::Text(line.to_owned()));
        self
    }

    pub fn button(mut self, label: &str, on_click: impl Fn() + 'static) -> Self {
        self.rows
            .push(Row::Button(label.to_owned(), Box::new(on_click)));
        self
    }

    /// How wide the rows are, in the game's interface units.
    pub fn width(mut self, width: f64) -> Self {
        self.width = width;
        self
    }

    /// Builds the panel; `None` if the game cannot lay out a dialog yet.
    pub fn compose(self, api: &ICoreClientAPI) -> Option<GuiComposer> {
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
            .create_compo(&self.key, &dialog)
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
                    EnumButtonStyle::Normal,
                    EnumTextOrientation::Center,
                ),
            };
        }
        Some(composer.compose())
    }
}
