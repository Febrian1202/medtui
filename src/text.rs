//! Makes text from the file system safe to draw and fit in a given width.
//!
//! Widths are terminal cells, measured the way Ratatui draws them.

use std::borrow::Cow;

use ratatui::{buffer::CellWidth, style::Style, text::Span};

/// The longest extension, without its dot, that a shortened name keeps.
const MAX_EXTENSION: usize = 5;

/// Replaces characters that would move the cursor, break the line, or reorder
/// the text around them.
pub(crate) fn sanitize(text: &str) -> Cow<'_, str> {
    if !text.chars().any(is_unsafe) {
        return Cow::Borrowed(text);
    }
    let safe = |character| {
        if is_unsafe(character) {
            char::REPLACEMENT_CHARACTER
        } else {
            character
        }
    };
    Cow::Owned(text.chars().map(safe).collect())
}

/// Control characters, line separators, and bidirectional controls.
fn is_unsafe(character: char) -> bool {
    character.is_control()
        || matches!(
            character,
            '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}'
        )
}

/// The number of cells `text` takes.
pub(crate) fn width(text: &str) -> usize {
    graphemes(&Span::raw(text)).map(|(_, cells)| cells).sum()
}

/// The characters Ratatui draws, each with the cells it takes.
fn graphemes<'a>(span: &'a Span<'_>) -> impl Iterator<Item = (&'a str, usize)> {
    span.styled_graphemes(Style::default())
        .map(|grapheme| (grapheme.symbol, usize::from(grapheme.symbol.cell_width())))
}

/// Shortens a file name to `width` cells, keeping a short extension.
pub(crate) fn truncate(name: &str, limit: usize) -> Cow<'_, str> {
    if width(name) <= limit {
        return Cow::Borrowed(name);
    }
    // One cell goes to the ellipsis.
    let Some(room) = limit.checked_sub(1) else {
        return Cow::Borrowed("");
    };
    // A leading dot marks a hidden file, not an extension.
    if let Some(dot) = name.rfind('.').filter(|&dot| dot > 0) {
        let (stem, extension) = name.split_at(dot);
        if (1..=MAX_EXTENSION).contains(&(extension.chars().count() - 1))
            && let Some(room) = room.checked_sub(width(extension))
        {
            return Cow::Owned(format!("{}…{extension}", prefix(stem, room)));
        }
    }
    Cow::Owned(format!("{}…", prefix(name, room)))
}

/// The start of `text` that fits in `limit` cells.
fn prefix(text: &str, limit: usize) -> String {
    let mut used = 0;
    graphemes(&Span::raw(text))
        .take_while(|&(_, cells)| {
            used += cells;
            used <= limit
        })
        .map(|(symbol, _)| symbol)
        .collect()
}

/// Shortens `text` to `width` cells by dropping its start.
pub(crate) fn truncate_start(text: &str, limit: usize) -> Cow<'_, str> {
    let mut rest = width(text);
    if rest <= limit {
        return Cow::Borrowed(text);
    }
    let Some(room) = limit.checked_sub(1) else {
        return Cow::Borrowed("");
    };
    let span = Span::raw(text);
    let tail: String = graphemes(&span)
        .skip_while(|&(_, cells)| {
            let is_too_wide = rest > room;
            if is_too_wide {
                rest -= cells;
            }
            is_too_wide
        })
        .map(|(symbol, _)| symbol)
        .collect();
    Cow::Owned(format!("…{tail}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_and_direction_characters_are_replaced() {
        for unsafe_character in [
            '\0', '\t', '\n', '\r', '\x1b', '\x7f', '\u{85}', '\u{9b}', '\u{2028}', '\u{2029}',
            '\u{200e}', '\u{200f}', '\u{202a}', '\u{202e}', '\u{2066}', '\u{2069}', '\u{61c}',
        ] {
            assert_eq!(sanitize(&format!("a{unsafe_character}b")), "a\u{fffd}b");
        }
    }

    #[test]
    fn ordinary_text_is_left_alone() {
        for text in ["", "liburan ñ 日本 100%.mp4", "👨‍👩‍👧.png", "e\u{301}.gif"] {
            assert!(matches!(sanitize(text), Cow::Borrowed(kept) if kept == text));
        }
    }

    #[test]
    fn width_counts_terminal_cells() {
        assert_eq!(width(""), 0);
        assert_eq!(width("abc"), 3);
        assert_eq!(width("日本"), 4);
        assert_eq!(width("e\u{301}"), 1);
    }

    #[test]
    fn short_names_are_not_shortened() {
        assert_eq!(truncate("a.mp4", 5), "a.mp4");
        assert_eq!(truncate("日本.png", 8), "日本.png");
        assert_eq!(truncate_start("~/Videos", 8), "~/Videos");
    }

    #[test]
    fn long_names_keep_a_short_extension() {
        assert_eq!(truncate("liburan_panjang.mp4", 12), "liburan….mp4");
        assert_eq!(truncate("liburan_panjang.mpeg4", 12), "libur….mpeg4");
        // Just enough room for the ellipsis and the extension.
        assert_eq!(truncate("liburan_panjang.mp4", 5), "….mp4");
    }

    #[test]
    fn long_names_without_a_usable_extension_lose_their_end() {
        assert_eq!(truncate("liburan_panjang", 8), "liburan…");
        assert_eq!(truncate("arsip.panjang_sekali", 8), "arsip.p…");
        assert_eq!(truncate(".liburan_panjang", 8), ".libura…");
        assert_eq!(truncate("liburan_panjang.mp4", 4), "lib…");
    }

    #[test]
    fn wide_characters_are_never_split() {
        assert_eq!(truncate("日本語の動画.mp4", 10), "日本….mp4");
        assert_eq!(truncate_start("日本語の動画", 6), "…動画");
    }

    #[test]
    fn labels_lose_their_start() {
        assert_eq!(truncate_start("~/Videos/liburan/raw", 8), "…ran/raw");
        assert_eq!(truncate_start("abc", 1), "…");
        assert_eq!(truncate_start("abc", 0), "");
    }

    #[test]
    fn results_never_exceed_the_width() {
        let texts = [
            "liburan_panjang.mp4",
            "日本語の動画.mp4",
            "👨‍👩‍👧👨‍👩‍👧👨‍👩‍👧.png",
            "e\u{301}e\u{301}e\u{301}.gif",
            "a.日本語の",
            "ｶﾞｶﾞｶﾞ.png",
            "",
        ];
        for text in texts {
            for limit in 0..=20 {
                for result in [truncate(text, limit), truncate_start(text, limit)] {
                    assert!(width(&result) <= limit, "{text} in {limit}: {result}");
                }
            }
        }
    }
}
