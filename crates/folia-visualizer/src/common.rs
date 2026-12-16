// Shared layer hand-off used by styles that rasterize the picture underneath them for blur.

use iced::widget::canvas::Geometry;

/// The dedicated display composes lyric layers only, with no animated shared background to offer.
pub(crate) fn take_blur() -> Vec<Geometry> {
    Vec::new()
}
