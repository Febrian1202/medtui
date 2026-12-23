# Charts, canvas, and symbols

## Bar charts and sparklines

### Grouped bar charts (batch 0.30-guide)

`BarChart::grouped` takes groups whose labels and bars can be supplied together. `Bar::label` and `BarGroup::label` now accept `Into<Line>`, so pass strings directly if an existing `.into()` call becomes ambiguous.

```rust
use ratatui::widgets::{Bar, BarChart, BarGroup};

let chart = BarChart::grouped(vec![BarGroup::with_label(
    "Requests",
    [Bar::with_label("OK", 10), Bar::with_label("Error", 2)],
)]);
```

### Custom bar value text (batch 0.30.0)

`Bar::text_value` now accepts a convertible value. If `.text_value("n/a".into())` fails to infer a type, pass the string directly with `Bar::default().text_value("n/a")`.

### Empty bar chart groups (batch 0.3.1)

`BarChart::new`, `BarChart::horizontal`, and `BarChart::grouped` now discard empty groups, matching the `.data(...)` builder. An empty horizontal dataset is safe to render.

### Missing sparkline values (batch 0.29-guide)

Pass `Option<u64>` samples to `Sparkline::data` to distinguish gaps (`None`) from zeroes (`Some(0)`). Set a dedicated style and symbol for gaps.

```rust
let sparkline = Sparkline::default()
    .absent_value_style(Style::new().fg(Color::Red))
    .absent_value_symbol(ratatui::symbols::shade::FULL)
    .data([None, Some(0), Some(3)]);
```

### Sparkline bar inputs (batch 0.29.0)

Pass an iterable of `SparklineBar` values to `Sparkline::data` to control styling per bar. The method is no longer `const`, so configure the data at runtime.

### Large bar and sparkline values (batch 0.3.1)

`BarChart` and `Sparkline` now handle large `u64` values during scaling and cap their rendered extent at the drawable area.

## Area plots and axis labels

### Filled area plots (batch 0.1.1)

For `Chart`, choose `GraphType::Area` and set the baseline on the dataset with `fill_to_y`. In a `Canvas::paint` callback, draw a `canvas::FilledLine` with `FilledLine::new(x1, y1, x2, y2, baseline, color)`.

```rust
use ratatui::widgets::{Dataset, GraphType};

let points = [(0.0, 1.0), (1.0, 4.0)];
let dataset = Dataset::default()
    .data(&points)
    .graph_type(GraphType::Area)
    .fill_to_y(0.0);
```

### Minimum chart axis labels (batch 0.1.1)

`Chart` renders labels on an axis only when at least two labels are supplied. A single Y-axis label is now skipped.

## Canvas markers, layering, and clipping

### Canvas marker migration (batch 0.30.0)

Add a wildcard arm to matches on `ratatui::symbols::Marker`, which is now non-exhaustive. The marker update also removed unused constants from `ratatui::symbols::braille`.

### Canvas block and bar markers

Since 0.21, `Marker::Block` draws a full block (`█`). Use `.marker(Marker::Bar)` to retain the upper-half block glyph (`▀`) from earlier releases.

### Higher-resolution canvas markers (batch 0.30-guide)

`Canvas` can use `Marker::Quadrant`, `Marker::Sextant`, and `Marker::Octant` for 2×2, 2×3, and 2×4 block-based pixels per terminal cell, respectively.

### Custom plot markers (batch 0.1.1)

The chart and canvas marker type `ratatui::symbols::Marker` now supports custom glyphs.

### Layering charts and canvas text (batch 0.30.0)

Braille marks can draw over block glyphs in a chart or canvas. This lets you stack charts or draw text over block marks while keeping the underlying blocks visible.

### Canvas clipping and grid coordinates (batch 0.30.0)

`Canvas` rounds coordinates to the nearest grid point and draws the visible part of a line even when an endpoint lies outside the bounds. Custom shapes can query the limits with `Painter::bounds()`, and canvas grids can now exceed `u16::MAX` cells in total.

## Line gauge migration and labels

### Line gauge symbol migration (batch 0.30-guide)

`LineGauge::line_set` is deprecated. Set each portion directly, for example with `LineGauge::default().filled_symbol("█").unfilled_symbol("░")`.

### Line gauge styles

Replace the deprecated `LineGauge::gauge_style` with separate styles for the filled and unfilled portions, for example `.filled_style(Style::new().green()).unfilled_style(Style::new().white())`.

### Default line gauge label width (batch 0.30.0)

The default `LineGauge` label pads the percentage to three digit positions so it stays put as the value changes. Supply a custom `.label(...)` for unpadded text.

## Border sets and symbol merging

### Border symbol sets

Use `BorderType::Plain.border_symbols()` in place of the old `line_symbols()` call. It returns a `ratatui::symbols::border::Set` for use with `Block::border_set`.

### Borrowed symbol sets (batch 0.30.0)

Symbol sets can borrow strings with non-`'static` lifetimes, so they can be built from glyphs loaded at runtime.

### Dashed borders (batch 0.30.0)

`ratatui::symbols::border` provides light and heavy double-, triple-, and quadruple-dashed sets. For example, use `Block::bordered().border_set(ratatui::symbols::border::LIGHT_DOUBLE_DASHED)`.

### Empty border flags (batch 0.30.0)

`Borders::NONE` is still available in Rust as a constant. For name-based flag parsing, use an empty flag string in place of `"NONE"`.

### Quadrant borders on filled blocks

Use `symbols::border::QUADRANT_OUTSIDE` with a reversed border style to draw a subcell edge around a filled block. Start the border style with `Style::reset()` to clear the inherited background before reversal.

```rust
use ratatui::{style::{Color, Style}, symbols::border, widgets::Block};

let fill = Color::Blue;
let block = Block::bordered()
    .border_set(border::QUADRANT_OUTSIDE)
    .border_style(Style::reset().fg(fill).reversed())
    .style(Style::new().bg(fill));
```

### Joining border symbols (batch 0.30-guide)

Use `Cell::merge_symbol` with `MergeStrategy::Exact` to combine overlapping box-drawing glyphs. For example, `Cell::new("┘").merge_symbol("┏", MergeStrategy::Exact).symbol()` yields `"╆"`.

### Empty cells when merging symbols (batch 0.30.0)

On an untouched cell, `Cell::merge_symbol` sets the incoming glyph directly. A previously written symbol, including a space, goes through the merge strategy.
