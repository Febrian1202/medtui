# Layout, text, and style

## Constraints, alignment, and flex

### Alignment types (batch 0.30-guide)

Use `ratatui::layout::HorizontalAlignment` in place of `Alignment`. The layout module also provides `VerticalAlignment`.

### Layout defaults with excess space

Since 0.26, the default `Flex::Start` packs segments at the start, and `Min` constraints can grow to absorb spare space. Set `.flex(Flex::Legacy)` to retain the old behavior of stretching segments to fill the area.

### Flex spacing migration (batch 0.30-guide)

Switch previous `Flex::SpaceAround` layouts to `Flex::SpaceEvenly` to keep equal gaps between items and at the edges. `Flex::SpaceAround` now gives interior gaps twice the edge spacing.

### Constraint precedence

When constraints compete for space, Ratatui prioritizes `Min`, `Max`, `Length`, `Percentage`, `Ratio`, then `Fill`. An earlier segment requesting the full width still yields room to a later segment's minimum.

```rust
use ratatui::layout::{Constraint::{Min, Percentage}, Layout, Rect};

let [main, sidebar] = Rect::new(0, 0, 80, 1)
    .layout(&Layout::horizontal([Percentage(100), Min(20)]));
assert_eq!((main.width, sidebar.width), (60, 20));
```

### Ratio operand types

`Constraint::Ratio` takes a `u32` numerator and denominator. Convert dimensions from a `Rect` when using them to build a ratio.

```rust
use ratatui::layout::Constraint;

let columns_per_panel = 20u16;
let total_columns = 80u16;
let width = Constraint::Ratio(u32::from(columns_per_panel), u32::from(total_columns));
```

### Typed layout splitting (batch 0.30-guide)

With a two-constraint layout, `let [top, main] = area.layout(&layout);` infers the output array length. Use `area.try_layout(&layout)` or `layout.try_areas(area)` to handle a count mismatch, and `area.layout_vec(&layout)` when the count varies at runtime.

### Centering with constraints (batch 0.30-guide)

`area.centered(Constraint::Ratio(1, 2), Constraint::Length(3))` computes a centered rectangle using separate horizontal and vertical constraints. Use `centered_horizontally` or `centered_vertically` to constrain only one axis.

### Overlapping layouts (batch 0.29-guide)

`Layout::spacing(-1)` overlaps neighboring segments by one terminal cell. `Spacing::Overlap` and `Spacing::Space` express overlap and separation explicitly. When borders share a cell, the last border drawn overwrites it.

```rust
let segments = Layout::horizontal([Constraint::Length(10); 3])
    .spacing(-1)
    .split(area);
```

### Layout spacer rectangles

`Layout::split_with_spacers(area)` returns `(segments, spacers)`. Use the spacer rectangles to draw in the gaps, including the space that flex modes can place at either end.

```rust
use ratatui::layout::{Constraint::Length, Flex, Layout, Rect};

let area = Rect::new(0, 0, 80, 1);
let (_segments, spacers) = Layout::horizontal([Length(20); 2])
    .flex(Flex::Center)
    .split_with_spacers(area);
let gap_widths: Vec<_> = spacers.iter().filter(|gap| !gap.is_empty()).map(|gap| gap.width).collect();
assert_eq!(gap_widths, [20, 20]);
```

### Interactive constraint explorer

From a Ratatui checkout of the `latest` branch, run `cargo run -p constraint-explorer` to edit constraints and spacing and compare the resulting rectangles across flex modes.

## Rectangle geometry and iteration

### Larger rectangle areas (batch 0.29-guide)

`Rect::area()` returns `u32`. `Rect::new` clamps the dimensions independently, so areas can exceed `u16::MAX`.

```rust
assert_eq!(Rect::new(0, 0, 300, 300).area(), 90_000u32);
```

### Moving rectangles and positions (batch 0.30.0)

Apply a signed `Offset` to a `Position` or `Rect` with `+` or `-`. Rectangles also support `+=` and `-=`.

```rust
use ratatui::layout::{Offset, Position, Rect};

let delta = Offset::new(-1, 2);
let cursor = Position::new(4, 3) + delta;
let mut panel = Rect::new(4, 3, 10, 5);
panel += delta;
```

### Scalar padding and margins (batch 0.30.1)

`Padding` and `Margin` implement `From<u16>`, so one number sets all four padding edges or both margin axes.

```rust
use ratatui::{layout::Margin, widgets::Padding};

let padding = Padding::from(2u16);
let margin = Margin::from(2u16);
```

### Private rectangle iterator fields (batch 0.29.0)

`Positions` fields `rect` and `current_position` are private, and `Columns` and `Rows` also now have private fields. Use `rect.positions()` to iterate over cells and the public iterator constructors for rows and columns.

### Reverse rectangle iteration (batch 0.29-guide)

`Columns` and `Rows` implement `DoubleEndedIterator`, so you can use `.rev()` or pull rectangles from either end with `next()` and `next_back()`.

```rust
let mut columns = Columns::new(Rect::new(0, 0, 3, 2));
assert_eq!(columns.next_back(), Some(Rect::new(2, 0, 1, 2)));
```

## Cache capacity

### Layout cache capacity

Since 0.28, the cache initializer takes a nonzero capacity and returns `()`. For example, call `Layout::init_cache(core::num::NonZeroUsize::new(100).unwrap())`.

## Constructing and aligning text

### `Line` conversions from `Cow<str>` (batch 0.29-guide)

Pass a `Cow<str>` directly to `Line::from`. The added conversion can make previously inferred inputs ambiguous, so give the input a concrete type when needed, as in `Line::from(String::from("hello"))`.

### Building text from slices (batch 0.1.1)

Pass a slice of span inputs to `Line::from` or a slice of line inputs to `Text::from`.

```rust
use ratatui::text::{Line, Text};

let parts: &[&str] = &["left ", "right"];
let line = Line::from(parts);
let lines: &[Line<'_>] = &[line, Line::from("next")];
let text = Text::from(lines);
```

### Text concatenation (batch 0.30-guide)

`left += right` appends the lines of `right` to `left`. It preserves line and span styling and line alignment, while the result uses the left-hand `Text`'s top-level style and alignment.

### Truncation with inherited alignment (batch 0.29.0)

A long `Line` without its own alignment uses its parent `Text` alignment to decide what to clip. For example, right-aligned `Text` keeps the right end of an overlong line, and an explicit line alignment takes precedence.

### Control characters in spans (batch 0.30.0)

`Span` skips control characters during rendering. Use explicit `Line` values when constructing multiline text from spans.

### `ToText` trait bounds

Since 0.28, use the trait without a lifetime argument, as in `T: ToText` or `impl ToText for MyType`.

## Unicode display widths

### Unicode display width (batch 0.29-guide)

Ratatui pins `unicode-width` to `0.2.0`. Measure a joined emoji sequence such as `👩‍🔬` as a whole when aligning text, since measuring its component emoji separately can give a different width.

### Unicode width dependency range

Ratatui 0.30 accepts `unicode-width` 0.2.1, so projects upgrading from 0.29 can use that version in their own dependencies.

### CJK display width (batch 0.30-guide)

`Text`, `Line`, and `Span` implement `UnicodeWidthStr`. With the trait in scope, use `width_cjk()` when ambiguous-width characters should count as wide.

### Halfwidth Japanese marks (batch 0.1.1)

Ratatui counts halfwidth dakuten (`U+FF9E`) and handakuten (`U+FF9F`) as one terminal cell each, so measurements from `unicode-width` alone may differ.

## Style ownership and color conversion

### Const style shorthand (batch 0.30-guide)

`Style` exposes the shorthand methods directly, so `const ACTIVE: Style = Style::new().blue().on_black();` works. Review generic `Styled` bounds that previously accepted `Style` itself.

### Resetting a style (batch 0.30.0)

Replace `some_style.reset()` with the associated function `Style::reset()` when migrating method-style reset calls.

### Consuming text style methods

Since 0.26, `patch_style` and `reset_style` on `Text`, `Line`, and `Span` take ownership and return the updated value. Keep the result with a binding such as `let line = line.patch_style(style);`.

### Applying styles to owned strings

Styling an owned `String` with a shorthand such as `.red()` consumes the string and produces a `Span<'static>`. Use `value.as_str().red()` when the span can borrow an existing string.

### HSLuv colors (batch 0.29-guide)

With Ratatui's `palette` feature enabled, pass the re-exported `Hsluv` type to `Color::from_hsluv` to produce an RGB terminal color.

```rust
use ratatui::{palette::Hsluv, style::Color};

let black = Color::from_hsluv(Hsluv::new(0.0, 100.0, 0.0));
```

### HSL conversion inputs (batch 0.29.0)

Enable the `palette` feature and pass one `ratatui::palette::Hsl` value to `Color::from_hsl` in place of three scalar arguments. Saturation and lightness are clamped before RGB conversion to `0.0..=1.0` for HSL and `0.0..=100.0` for HSLuv.

```rust
use ratatui::{palette::Hsl, style::Color};

let green = Color::from_hsl(Hsl::new(120.0, 1.0, 0.5));
```

### Color conversions (batch 0.30-guide)

Enable the `anstyle` feature to use conversions such as `Color::from(anstyle::Ansi256Color(42))`. `Color::from` also accepts RGB and RGBA arrays and tuples, such as `Color::from([255, 0, 0, 255])`.
