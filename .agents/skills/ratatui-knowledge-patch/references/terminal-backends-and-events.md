# Terminal, backends, and events

## Setup, execution, and restoration

### Managed terminal execution (batch 0.30-guide)

Pass an application function or closure to `ratatui::run`. It initializes the default terminal, passes the callback a `&mut DefaultTerminal`, restores the terminal when the callback completes, and returns the callback's result.

### Default terminal and panic cleanup

`ratatui::init()` returns `DefaultTerminal`, an alias for `Terminal<CrosstermBackend<Stdout>>`, and installs a panic hook that restores the terminal. For explicit cleanup on return, `ratatui::restore()` returns `()` and reports restoration errors to stderr.

### Fallible terminal setup and restoration

With the `crossterm` feature, use `ratatui::try_init` or `try_init_with_options` to propagate setup errors and `try_restore` to handle restoration errors. Save the drawing result before restoring so a draw error still reaches cleanup.

```rust
fn main() -> std::io::Result<()> {
    let mut terminal = ratatui::try_init()?;
    let drawn = terminal.draw(|frame| frame.render_widget("Ready", frame.area()));
    let restored = ratatui::try_restore();
    drawn.map(|_| ()).and(restored)
}
```

### Cursor restoration diagnostics

When building with default features disabled, enable `std` explicitly to keep the stderr diagnostic if `show_cursor()` fails while dropping a `Terminal`.

## Backend selection and conversions

### Backend-matched imports

Import backend APIs through `ratatui::crossterm`, `ratatui::termion`, or `ratatui::termwiz` with the corresponding feature enabled. For example, `use ratatui::crossterm::event;` uses the Crossterm version selected by Ratatui.

### Crossterm version selection (batch 0.30-guide)

Use the Cargo features `crossterm_0_28` or `crossterm_0_29` to select the backend's Crossterm version. The latest is used by default and takes precedence when both version features are enabled.

### Termina backend (batch 0.7.2)

Enable the `termina` Cargo feature to use the `ratatui-termina` backend through `ratatui::backend` or the prelude.

```toml
[dependencies]
ratatui = { version = "0.30.2", default-features = false, features = ["termina"] }
```

### Backend conversion traits (batch 0.30-guide)

Import `ratatui::backend::crossterm::{FromCrossterm, IntoCrossterm}` to convert a Crossterm color with `Color::from_crossterm(color)` and convert it back with `color.into_crossterm()`. Termion and Termwiz have their own `FromTermion` and `IntoTermion` or `FromTermwiz` and `IntoTermwiz` traits.

### Converting Ratatui styles to Crossterm (batch 0.30.1)

`Style` implements `IntoCrossterm`, so you can reuse a Ratatui style as a Crossterm `ContentStyle` when writing directly to the terminal.

```rust
use ratatui::{backend::crossterm::IntoCrossterm, style::Style};

let styled = Style::new().bold().into_crossterm().apply("Ready");
```

## Custom backend contracts and terminal attributes

### Custom backend errors and clearing (batch 0.30-guide)

A custom `Backend` must define `type Error` and implement `clear_region`. Generic code that forwards terminal errors can return `Result<(), B::Error>` for `B: Backend`. `TestBackend::Error` is `core::convert::Infallible`.

### Backend size and cursor coordinates

Since 0.28, `Backend::size` returns a `Size`. Custom backends implement `get_cursor_position` and `set_cursor_position` using `Position`. Existing callers can migrate from the deprecated tuple-based cursor methods.

### Scroll regions in custom backends (batch 0.29.0)

With `scrolling-regions` enabled, custom `Backend` implementations need `scroll_region_up` and `scroll_region_down`. Each operation should restore the terminal's default scrolling region after scrolling.

### Backend writer access (batch 0.29.0)

Enable the `unstable-backend-writer` Cargo feature to access the underlying writer of a supported backend.

```toml
[dependencies]
ratatui = { version = "0.29", features = ["unstable-backend-writer"] }
```

### Hidden text in Crossterm (batch 0.1.1)

Crossterm now emits the conceal attribute for Ratatui's `Modifier::HIDDEN`, so the style hides text on terminals that support concealment.

### Underline color support

With `underline-color` enabled, Crossterm and Termwiz can set the underline color. The feature is enabled by default, and Windows 7 lacks underline-color support.

## Drawing and presenting buffers

### Fallible draw callbacks

`Terminal::try_draw` accepts a render callback returning `Result<(), E>`, where `E` converts into the backend's error type. A callback error returns before the new frame is presented, after any required autoresize.

```rust
use std::io;

terminal.try_draw(|frame| -> io::Result<()> {
    let count = "42".parse::<u32>().map_err(io::Error::other)?;
    frame.render_widget(count.to_string(), frame.area());
    Ok(())
})?;
```

### Presenting a buffer with ratatui-core 0.1.0

After rendering into the current buffer, call `Terminal::flush()` to submit the cell diff to the backend, then `swap_buffers()` to clear and activate the next drawing buffer. Flush the backend to send its pending output.

```rust
use ratatui::backend::Backend;

terminal.flush()?;
terminal.swap_buffers();
terminal.backend_mut().flush()?;
```

### Presenting a manually rendered buffer (batch 0.1.1)

Use `Terminal::apply_buffer()` to apply and flush writes to the current buffer when rendering outside a `Terminal::draw` callback.

```rust
use ratatui::widgets::Widget;

terminal.autoresize()?;
let area = terminal.get_frame().area();
"Ready".render(area, terminal.current_buffer_mut());
terminal.apply_buffer()?;
```

## Viewport resizing and insertion

### Explicit fixed viewport resizing (batch 0.29.0)

Call `terminal.resize(new_area)?` with the desired `Rect` to update a terminal using `Viewport::Fixed`. The resize call now applies the supplied rectangle to fixed viewports.

### Clearing during resize (batch 0.29.0)

When a terminal resize clears the viewport, it now uses the updated viewport rectangle, so the clear covers the newly sized area.

### Inline viewport resize (batch 0.1.1)

When a terminal narrows, `autoresize()` clears the visible screen and moves the inline viewport to the top to avoid reflow artifacts. Scrollback is retained.

### Cursor queries during resize (batch 0.1.1)

`Terminal::resize()` no longer queries the cursor position while clearing. This avoids a cursor position report competing with input reads on stdin.

### Inserting lines above an inline viewport

`Terminal::insert_before(height, draw_fn)` gives the callback a writable buffer with the requested number of rows. In an inline viewport, new lines push the viewport toward the bottom, then scroll content above it into scrollback. If the viewport fills the screen, all inserted lines go to scrollback. The call has an effect only with `Viewport::Inline`.

```rust
use ratatui::widgets::{Paragraph, Widget};

terminal.insert_before(1, |buffer| {
    Paragraph::new("Build complete").render(buffer.area, buffer);
})?;
```

### Inline viewport insertion (batch 0.29-guide)

Enable `scrolling-regions` to let `Terminal::insert_before` use terminal scrolling regions and avoid flicker when inserting lines above an inline viewport.

```toml
[dependencies]
ratatui = { version = "0.29", features = ["scrolling-regions"] }
```

## Asynchronous input

### Crossterm's async input stream

Enable Crossterm's `event-stream` Cargo feature on the same Crossterm version selected by Ratatui to use `ratatui::crossterm::event::EventStream`. Create the stream once with `EventStream::new()` and await `StreamExt::next()` in the input loop. The example returns `None` on cancellation or stream closure and propagates I/O errors.

```rust
use futures::StreamExt;
use ratatui::crossterm::event::{Event, EventStream};
use tokio_util::sync::CancellationToken;

async fn next_input(
    input: &mut EventStream,
    cancel: &CancellationToken,
) -> std::io::Result<Option<Event>> {
    tokio::select! {
        _ = cancel.cancelled() => Ok(None),
        event = input.next() => event.transpose(),
    }
}
```
