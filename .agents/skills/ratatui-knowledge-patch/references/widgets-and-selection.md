# Widgets and selection

## Blocks, titles, and shadows

### Block title migration (batch 0.29-guide)

`widgets::block::Title` is deprecated. Pass a string or `Line` directly to `Block::title` and use `title_top` or `title_bottom` to set its placement.

```rust
let block = Block::bordered()
    .title_top("Status")
    .title_bottom(Line::from("Ready"));
```

### Block module removals (batch 0.30-guide)

The `widgets::block` module and its `Title` type are no longer public. Import `widgets::TitlePosition` for the former `block::Position` type and `widgets::BlockExt` for the extension trait.

### Block title clipping and precedence (batch 0.30.0)

A clipped left-aligned title keeps its left end, and centered titles now truncate around the center. Where titles overlap, right-aligned titles take precedence over centered titles, which take precedence over left-aligned titles.

### Block layout in small areas (batch 0.3.1)

A `Block` can now lay out its borders and titles in an empty or very small area. `Block::inner` also handles padding that exceeds the available space.

### Block shadows (batch 0.1.1)

Attach a `Shadow` to a `Block` and use a signed `Offset` to position it. Choose a preset such as `overlay`, `block`, or `dark_shade`, or supply a glyph with `Shadow::symbol` or an effect with `Shadow::custom`.

```rust
use ratatui::{layout::Offset, style::Stylize, widgets::{Block, Shadow}};

let popup = Block::bordered()
    .shadow(Shadow::dark_shade().black().offset(Offset::new(2, 1)));
```

### Thread-safe custom shadow effects (batch 0.7.2)

Custom `CellEffect` implementations must be `Send + Sync` so widgets containing a `Block` retain those traits. Use captured state that satisfies the same bounds in effects passed to `Shadow::custom`.

## Table construction and selection

### Table state and row highlight migration (batch 0.29.0)

Serialized `TableState` includes a `selected_column` field, so update consumers that parse that output manually. Use `Table::row_highlight_style` in place of the deprecated `Table::highlight_style`.

### Collecting table rows with fixed column widths

An iterator of `Row` values can collect directly into a `Table`. Use `.widths(...)` to specify the column widths after collecting, or after calling `Table::default().rows(...)`. A `u16` width is equivalent to `Constraint::Length`.

```rust
use ratatui::widgets::{Row, Table};

let table = [Row::new(["Name", "Status"])]
    .into_iter()
    .collect::<Table<'_>>()
    .widths([12u16, 8]);
```

### Distributing spare table width

The table leaves spare width unused once its column constraints are satisfied by default. To give the spare width to the last of three columns with a minimum width of 10 each, use `Table::new(rows, [Constraint::Min(10); 3]).flex(Flex::Legacy)`.

### Table defaults in 0.26

`Table::default()` in 0.26 leaves one cell between columns and defaults to `SegmentSize::None`. On that release, restore the previous defaults with `.column_spacing(0).segment_size(Default::default())`.

### Table column and cell selection (batch 0.29-guide)

Use `TableState::select_column` for a column or `select_cell` with a `(row, column)` pair. `scroll_left_by` and `scroll_right_by` move the column selection by a count. Set the column and cell highlights independently and render with the state.

```rust
let table = Table::new([Row::new(["A", "B"])], [Constraint::Length(5); 2])
    .column_highlight_style(Style::new().fg(Color::Blue))
    .cell_highlight_style(Style::new().fg(Color::Yellow));
let mut state = TableState::new();
state.select_cell(Some((0, 1)));
frame.render_stateful_widget(table, area, &mut state);
```

### Table highlight precedence

Table selection styles apply in row, column, then cell order. When they set the same style property, the later highlight wins. The row highlight also styles the selection symbol.

### Reserving space for the table selection symbol

Set `.highlight_spacing(HighlightSpacing::Always)` to keep the table columns stationary as selection changes. The default `HighlightSpacing::WhenSelected` reserves the symbol column only when a row is selected. `HighlightSpacing::Never` hides the symbol.

### Table cells spanning columns (batch 0.1.1)

A table cell's `column_span` defaults to one. Set it to two or more to draw the cell across that many consecutive columns, including the spaces between them.

## List selection and direction

### Styled list selection symbols (batch 0.30-guide)

`List::highlight_symbol` accepts `Into<Line>`, so a styled line such as `Line::from("» ").red()` can style the symbol independently. The setter is no longer callable in a const context. Pass the original string or an explicit `Line` if an existing conversion becomes ambiguous.

### Copyable list state (batch 0.30.0)

`ListState` implements `Copy`, so assigning it to another variable preserves the original state for subsequent renders.

### Out-of-range list selection

Since 0.27, a selected index past the end of a nonempty `List` selects its last item. This applies to both navigation and an index set directly through the list state.

### List direction after removing `Corner`

Replace `start_corner(Corner::BottomLeft)` with `.direction(ListDirection::BottomToTop)`. The other three old corner settings, including `BottomRight`, map to `ListDirection::TopToBottom`.

## Tab selection

### Tab deselection (batch 0.29-guide)

`Tabs::select` accepts `Into<Option<usize>>`, so `select(None)` clears the selection. If a call such as `select(index.into())` becomes ambiguous, convert to `usize` explicitly.

```rust
let tabs = Tabs::new(["A", "B"]).select(None);
let tabs = tabs.select(usize::from(1u8));
```

### Default selected tab style

Since 0.25, tabs highlight the selected label with `Style::new().reversed()` by default. Use `.highlight_style(Style::default())` to restore the previous default styling.

## Paragraph alignment and measurements

### Paragraph text alignment (batch 0.1.1)

`Paragraph::new(Text::from("Status").centered())` inherits the alignment of the supplied text, so a separate paragraph alignment call is unnecessary.

### Rendered paragraph measurements

Enable `unstable-rendered-line-info` to use the experimental `Paragraph::line_count` and `Paragraph::line_width` methods.

## Scrollbar state, symbols, and paired axes

### Scrollbar symbol imports

Import custom scrollbar symbol sets as `ratatui::symbols::scrollbar::Set` and the widget as `ratatui::widgets::Scrollbar`.

### Reading scrollbar position (batch 0.30.0)

Read the current index from `state.get_position()` after moving a `ScrollbarState`. `position(index)` remains the builder setter.

### Scrollbar content and viewport lengths

`Scrollbar` draws nothing when `ScrollbarState` has a content length of zero. Set `viewport_content_length` to the number of visible items when it differs from the track length, which is the fallback when the viewport length is zero.

```rust
use ratatui::widgets::{Scrollbar, ScrollbarState};

let mut state = ScrollbarState::new(100)
    .viewport_content_length(8)
    .position(12);
frame.render_stateful_widget(Scrollbar::default(), area, &mut state);
```

### Scrollbar thumb size (batch 0.3.1)

`Scrollbar` rounds the thumb length up to a whole cell and keeps it constant as the scroll position changes with the same content and viewport lengths.

### Scrollbar end symbol with a large thumb (batch 0.7.2)

A large thumb stays within the track at the final scroll position, so a configured end symbol remains visible even when the content is shorter than the viewport.

### Scrollbar symbol resets

`Scrollbar::orientation(...)` selects `DOUBLE_VERTICAL` or `DOUBLE_HORIZONTAL` for the new orientation, so apply custom glyphs after setting the orientation. `Scrollbar::symbols(set)` keeps the track and either endpoint hidden if their individual symbols were set to `None`.

```rust
use ratatui::widgets::{Scrollbar, ScrollbarOrientation};

let scrollbar = Scrollbar::default()
    .orientation(ScrollbarOrientation::HorizontalBottom)
    .thumb_symbol("━");
```

### Coordinating vertical and horizontal scrollbars

Use separate states for the two axes and pass their offsets to `Paragraph::scroll` as `(vertical_offset, horizontal_offset)`. Draw the bars after the paragraph, shortening the right track vertically and the bottom track horizontally so both leave the bottom-right cell free.

```rust
use ratatui::{
    layout::{Margin, Rect},
    widgets::{Scrollbar, ScrollbarOrientation, ScrollbarState},
    Frame,
};

fn render_scrollbars(
    frame: &mut Frame<'_>,
    area: Rect,
    vertical: &mut ScrollbarState,
    horizontal: &mut ScrollbarState,
) {
    frame.render_stateful_widget(
        Scrollbar::new(ScrollbarOrientation::VerticalRight),
        area.inner(Margin { vertical: 1, horizontal: 0 }),
        vertical,
    );
    frame.render_stateful_widget(
        Scrollbar::new(ScrollbarOrientation::HorizontalBottom),
        area.inner(Margin { vertical: 0, horizontal: 1 }),
        horizontal,
    );
}
```

## Optional, fill, clear, logo, and calendar widgets

### Optional widgets (batch 0.30.0)

`Option<W>` implements `Widget` when `W` does. Render the option directly, and `None` leaves the area untouched.

```rust
frame.render_widget(show_status.then_some("Ready"), area);
```

### Filling an area with a repeated glyph (batch 0.1.1)

`Fill` paints each cell in an area with a repeated symbol and style. Both the owned and borrowed widget can be rendered.

```rust
use ratatui::{style::Stylize, widgets::Fill};

frame.render_widget(Fill::new("·").blue(), area);
```

### Clearing a partially visible area (batch 0.1.1)

The `Clear` widget clears the intersection of its requested rectangle and the buffer, so it can clear a popup area that extends beyond the buffer.

### Ratatui logo widget (batch 0.29-guide)

`ratatui::widgets::RatatuiLogo::tiny()` needs 15 columns by 2 rows, and `RatatuiLogo::small()` needs 27 columns by 2 rows. Render either directly with `Frame::render_widget`.

### Ratatui mascot widget (batch 0.30.0)

Render the built-in mascot with `frame.render_widget(RatatuiMascot::default(), frame.area())`.

### Date-specific calendar styling

Pass a `DateStyler` such as `CalendarEventStore` to `Monthly::new` to highlight individual dates. The widget applies `default_style` first, then the `show_surrounding` style for visible adjacent-month dates, then the event style, so an event can override the surrounding-day color.

```rust
use ratatui::{
    style::{Color, Style},
    widgets::calendar::{CalendarEventStore, Monthly},
};
use time::{Date, Month};

let month = Date::from_calendar_date(2026, Month::December, 1).unwrap();
let mut events = CalendarEventStore::default();
events.add(month.previous_day().unwrap(), Style::new().fg(Color::Yellow));

let calendar = Monthly::new(month, events)
    .show_month_header(Style::new())
    .show_weekdays_header(Style::new())
    .show_surrounding(Style::new().fg(Color::DarkGray));
frame.render_widget(calendar, area);
```
