//! The size of the interface, which the user changes in Settings or with the
//! zoom keys.

use std::sync::atomic::{AtomicU32, Ordering};

use gpui::Pixels;

/// The smallest and largest scale a user can choose.
const LIMITS: (f32, f32) = (0.6, 1.6);

/// The scale, as the bits of an `f32`. Windows are resized when it changes.
static SCALE: AtomicU32 = AtomicU32::new(0x3F80_0000);

/// Sets the scale, where 1.0 is the default size.
pub fn set(scale: f32) {
    let scale = scale.clamp(LIMITS.0, LIMITS.1);
    SCALE.store(scale.to_bits(), Ordering::Relaxed);
}

pub fn get() -> f32 {
    f32::from_bits(SCALE.load(Ordering::Relaxed))
}

/// A length in points. The numbers in the code are the sizes at scale 1.0.
pub fn length(size: f32) -> f32 {
    size * get()
}

/// A length as pixels.
pub fn px(size: f32) -> Pixels {
    gpui::px(length(size))
}
