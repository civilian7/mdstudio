// lumiStudio fork addition: mouse-wheel lines per notch.
//
// GPUI turns one wheel notch into `ScrollDelta::Lines(1.0)`; the OS "lines per
// notch" setting is not applied. Apps set a multiplier here and scrollers that
// use it (editor, grid) scale line-based wheel deltas. Touchpad (pixel) deltas
// are left alone.

use std::sync::atomic::{AtomicU32, Ordering};

use gpui::{Pixels, Point, ScrollDelta};

static LINES_BITS: AtomicU32 = AtomicU32::new(1.0_f32.to_bits());

/// Lines scrolled per wheel notch (default 1).
pub fn wheel_lines() -> f32 {
    f32::from_bits(LINES_BITS.load(Ordering::Relaxed))
}

/// Set lines per wheel notch (clamped to 1..=30).
pub fn set_wheel_lines(lines: f32) {
    let v = if lines.is_finite() { lines.clamp(1.0, 30.0) } else { 1.0 };
    LINES_BITS.store(v.to_bits(), Ordering::Relaxed);
}

/// Pixel delta of a wheel event; line-based deltas are multiplied by [`wheel_lines`].
pub fn scaled_pixel_delta(delta: &ScrollDelta, line_height: Pixels) -> Point<Pixels> {
    match delta {
        ScrollDelta::Lines(l) => {
            let k = wheel_lines();
            gpui::point(line_height * (l.x * k), line_height * (l.y * k))
        }
        other => other.pixel_delta(line_height),
    }
}
