# Architecture, state, and testing

## Starter templates and component updates

### Official starter templates

Run `cargo-generate` against `ratatui/templates` and select **Hello World** for a project with a draw and event loop.

```sh
cargo install --locked cargo-generate
cargo generate ratatui/templates
```

### Component event dispatch

The guide’s application-defined `Component` uses `handle_events(&mut self, Option<Event>) -> Action` to delegate keys and mouse input to their own handlers, map quit, tick, and resize to actions, and return `Action::Noop` for absent or unhandled events. Use `init` for setup, `update(&mut self, Action) -> Action` for state changes and follow-up actions, and `render(&mut self, &mut Frame, Rect)` to draw into the component’s assigned area.

### Chained TEA updates

An `update(&mut Model, Message) -> Option<Message>` function can return a follow-up message, such as `Reset` after a counter crosses its limit. Apply each follow-up before the next draw so the frame reflects the completed transition.

```rust
let mut message = handle_event(&model)?;
while let Some(current) = message {
    message = update(&mut model, current);
}
```

## Component template events and lifecycle

### Component template tick and render events

The template’s `Tui` sends `Event::Init` when its event task starts, then delivers `Event::Tick` and `Event::Render` through `tui.next_event().await` independently of input. Set the rates with `.tick_rate(...)` and `.frame_rate(...)`, which default to four ticks and 60 render events per second.

### Component template input defaults

The event loop forwards only `KeyEventKind::Press` as `Event::Key`, so include `KeyEventKind::Repeat` in the filter if the app should respond to held keys when the terminal reports repeats separately. Mouse capture and bracketed paste are opt-in through `.mouse(true)` and `.paste(true)` before `enter()`.

### Component template event task lifecycle

Construct `Tui` inside a Tokio runtime because `Tui::new()` spawns a task. `enter()` starts the event loop and `exit()` stops it before restoring the terminal, so `suspend()` calls `exit()` before raising `SIGTSTP` on Unix and `resume()` calls `enter()` to start a fresh loop.

## Widget references, mutable rendering, and nested state

### Borrowed widget rendering (batch 0.30-guide)

Migrate an `impl WidgetRef for MyWidget` that relied on the old blanket implementation to `impl Widget for &MyWidget`, moving the drawing code into `render(self, area, buf)`. To retain `render_widget_ref` or `render_stateful_widget_ref` calls on a frame, enable `unstable-widget-ref` and import `ratatui::widgets::FrameExt`.

### Automatic reference traits for shared widgets

Ratatui supplies `WidgetRef` for `T` when `&T` implements `Widget`, and `StatefulWidgetRef` when `&T` implements `StatefulWidget`. With `unstable-widget-ref` enabled, use the blanket implementation to store different widget types as `Box<dyn WidgetRef>` and draw them through `render_ref`.

```rust
use ratatui::{
    buffer::Buffer,
    layout::Rect,
    widgets::{Paragraph, Widget, WidgetRef},
};

struct Status;

impl Widget for &Status {
    fn render(self, area: Rect, buf: &mut Buffer) {
        Paragraph::new("Ready").render(area, buf);
    }
}

fn render_widgets(buf: &mut Buffer, areas: [Rect; 2]) {
    let widgets: Vec<Box<dyn WidgetRef>> =
        vec![Box::new(Status), Box::new(Paragraph::new("Details"))];

    for (widget, area) in widgets.iter().zip(areas) {
        widget.render_ref(area, buf);
    }
}
```

### Unsized widget state (batch 0.30-guide)

`StatefulWidget::State` and `StatefulWidgetRef::State` are now `?Sized`, allowing state types such as `[Item]` or `dyn Any`.

### Widgets that mutate themselves during rendering

Implement `Widget` for `&mut MyWidget` and pass a mutable reference to `Frame::render_widget` to update the same widget instance on each draw.

```rust
use ratatui::{buffer::Buffer, layout::Rect, widgets::{Paragraph, Widget}, Frame};

#[derive(Default)]
struct DrawCount(usize);

impl Widget for &mut DrawCount {
    fn render(self, area: Rect, buf: &mut Buffer) {
        self.0 += 1;
        Paragraph::new(self.0.to_string()).render(area, buf);
    }
}

fn draw(frame: &mut Frame<'_>, count: &mut DrawCount) {
    frame.render_widget(count, frame.area());
}
```

### Nested stateful widgets

A parent `StatefulWidget` can hold each child’s state in its associated `State` and pass the relevant field and the same buffer to the child’s `render` method. Keep the parent state across draws so a child `List` can reuse its previously computed scroll offset.

```rust
// Inside the parent’s StatefulWidget::render implementation
StatefulWidget::render(self.list, list_area, buf, &mut state.list);
```

## Generic widget APIs

### Widget support for `AsRef` (batch 0.3.1)

Ratatui now provides `AsRef` implementations for built-in widgets, so generic APIs can accept these widget values through an `AsRef` bound.

### Widget type inference after upgrading

If an `AsRef`-bounded call becomes ambiguous in 0.30.1, give the widget an explicit type. Check downstream blanket implementations whose bounds now also match the built-in widgets.

## Direct buffer writes and cell diffs

### Bounding direct line writes in custom widgets

Intersect the widget's render area with `buf.area` before drawing directly into the buffer. Zip text lines with the clipped rectangle's rows and pass each row's width to `Buffer::set_line` to keep long lines inside the widget's columns.

```rust
use ratatui::{buffer::Buffer, layout::Rect, text::Line};

fn render_lines(area: Rect, buf: &mut Buffer, lines: &[Line<'_>]) {
    let area = area.intersection(buf.area);
    for (line, row) in lines.iter().zip(area.rows()) {
        buf.set_line(row.x, row.y, line, row.width);
    }
}
```

### Cell diff options (batch 0.1.1)

Use `CellDiffOption::ForcedWidth` with a `NonZeroU16` to specify the actual display width of a cell symbol containing terminal sequences, such as a hyperlink. `AlwaysUpdate` redraws an identical cell, and `Skip` suppresses its update. The deprecated `Cell::skip` still applies when the option is `None`.

### Iterating buffer diffs (batch 0.1.1)

Use `previous.diff_iter(&next)` to stream cell updates as `(x, y, &Cell)` tuples. For cells covered by a preceding wide glyph, a symbol change can produce an update while a style-only change is ignored.

### Redrawing cells uncovered by a wide glyph (batch 0.7.2)

When a narrower glyph replaces a wide one, the buffer diff redraws newly exposed trailing cells whose background color, underline color, or modifiers differ from the old wide glyph. This applies even when the trailing cells’ stored contents are unchanged.

## Rendered and debug snapshots

### Snapshotting rendered terminal rows

Draw the UI once at a fixed size with `TestBackend`, then pass `terminal.backend()` to `insta::assert_snapshot!`. The backend's display output contains rendered glyphs and spacing row by row, so a change limited to cell colors or modifiers leaves this snapshot unchanged.

```rust
use ratatui::{backend::TestBackend, Terminal};

#[test]
fn renders_status() {
    let mut terminal = Terminal::new(TestBackend::new(12, 2)).unwrap();
    terminal
        .draw(|frame| frame.render_widget("Ready", frame.area()))
        .unwrap();
    insta::assert_snapshot!(terminal.backend());
}
```

### Debug output for text and styles (batch 0.29-guide)

`Debug` output for `Text`, `Line`, `Span`, and `Style` now uses a compact format. Snapshots of `{:?}` output for these types may need updating.
