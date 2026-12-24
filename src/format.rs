//! Numbers as shown to the user, with a decimal comma.

use std::time::Duration;

/// A file size such as `1,4 MB`, with 1 KB being 1000 bytes.
pub(crate) fn size(bytes: u64) -> String {
    if bytes < 1000 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64 / 1000.0;
    let mut unit = "KB";
    for larger in ["MB", "GB"] {
        // From here on the value would be rounded up to 1000.
        if value < 999.5 {
            break;
        }
        value /= 1000.0;
        unit = larger;
    }
    if value < 9.95 {
        format!("{} {unit}", decimal(value))
    } else {
        format!("{value:.0} {unit}")
    }
}

/// A duration such as `02:25` or `1:02:25`.
pub(crate) fn clock(duration: Duration) -> String {
    let total = duration.as_secs();
    let (hours, minutes, seconds) = (total / 3600, total / 60 % 60, total % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes:02}:{seconds:02}")
    }
}

/// A speed such as `2,4×`.
pub(crate) fn speed(speed: f64) -> String {
    format!("{}×", decimal(speed))
}

/// The change from one size to another, such as `−64%` or `+13%`.
pub(crate) fn change(before: u64, after: u64) -> String {
    let percent = if before == 0 {
        0.0
    } else {
        ((after as f64 / before as f64 - 1.0) * 100.0).round()
    };
    let sign = if percent < 0.0 { '−' } else { '+' };
    format!("{sign}{:.0}%", percent.abs())
}

/// A frame rate, given in hundredths, such as `24 fps` or `29,97 fps`.
pub(crate) fn frame_rate(centi_fps: u32) -> String {
    let rate = format!("{}.{:02}", centi_fps / 100, centi_fps % 100);
    let rate = rate.trim_end_matches('0').trim_end_matches('.');
    format!("{} fps", rate.replace('.', ","))
}

fn decimal(value: f64) -> String {
    format!("{value:.1}").replace('.', ",")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_have_at_most_one_decimal() {
        let cases = [
            (0, "0 B"),
            (999, "999 B"),
            (1_000, "1,0 KB"),
            (340_000, "340 KB"),
            (999_700, "1,0 MB"),
            (1_440_000, "1,4 MB"),
            (9_960_000, "10 MB"),
            (85_000_000, "85 MB"),
            (1_200_000_000, "1,2 GB"),
            (5_000_000_000_000, "5000 GB"),
        ];
        for (bytes, expected) in cases {
            assert_eq!(size(bytes), expected);
        }
    }

    #[test]
    fn clock_shows_hours_only_when_needed() {
        assert_eq!(clock(Duration::from_secs(145)), "02:25");
        assert_eq!(clock(Duration::from_millis(59_900)), "00:59");
        assert_eq!(clock(Duration::from_secs(3_745)), "1:02:25");
    }

    #[test]
    fn speed_uses_a_decimal_comma() {
        assert_eq!(speed(2.4), "2,4×");
        assert_eq!(speed(20.0), "20,0×");
    }

    #[test]
    fn frame_rates_have_only_the_decimals_they_need() {
        assert_eq!(frame_rate(2400), "24 fps");
        assert_eq!(frame_rate(3000), "30 fps");
        assert_eq!(frame_rate(1250), "12,5 fps");
        assert_eq!(frame_rate(2997), "29,97 fps");
        assert_eq!(frame_rate(5), "0,05 fps");
    }

    #[test]
    fn change_always_has_a_sign() {
        assert_eq!(change(85, 31), "−64%");
        assert_eq!(change(100, 113), "+13%");
        assert_eq!(change(100, 100), "+0%");
        assert_eq!(change(0, 100), "+0%");
    }
}
