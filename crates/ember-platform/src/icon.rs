//! The pictures shown in the tray.

use resvg::{tiny_skia, usvg};

/// Ember's mark
const MARK: &str = include_str!("../assets/ember-mark.svg");
/// The orange dot, as an SVG.
const DOT: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 2 2"><circle cx="1" cy="1" r="1" fill="#F26B1D"/></svg>"##;

/// How many pixels across the mark's box and the dot are, leaving a margin.
const MARK_EXTENT: f32 = 52.;
const DOT_EXTENT: f32 = 37.;

/// A picture for the tray: Ember's mark, or the orange dot that shows a task
/// is being tracked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Icon {
    /// The pixels, in red, green, blue, alpha order, row by row. There are
    /// [`Icon::SIZE`] of them along each side.
    pub(crate) rgba: Vec<u8>,
    /// Whether the system should draw this in its own menu bar colour, using
    /// only the transparency of the picture.
    pub(crate) template: bool,
}

impl Icon {
    /// Pixels along each side of every icon. The menu bar shows it at about 22
    /// points, so this is sharp on a Retina display too.
    pub(crate) const SIZE: u32 = 64;

    /// Ember's mark, shown while nothing is being tracked.
    ///
    /// It is a template icon, so macOS draws it in the colour of its own menu
    /// bar icons, white on a dark menu bar and black on a light one.
    pub fn app() -> Self {
        Self::draw(MARK, MARK_EXTENT, true)
    }

    /// The orange dot, shown while a task is being tracked. It keeps its
    /// colour.
    pub fn recording() -> Self {
        Self::draw(DOT, DOT_EXTENT, false)
    }

    /// Draws the SVG `extent` pixels across, in the middle of the picture.
    fn draw(svg: &str, extent: f32, template: bool) -> Self {
        let tree = usvg::Tree::from_str(
            svg,
            &usvg::Options::default(),
            &usvg::Resolvers::default(),
        )
        .expect("the SVGs in this crate are valid");
        let scale = extent / tree.size().width();
        let offset = (Self::SIZE as f32 - extent) / 2.;
        let mut pixmap =
            tiny_skia::Pixmap::new(Self::SIZE, Self::SIZE).unwrap();
        resvg::render(
            &tree,
            tiny_skia::Transform::from_scale(scale, scale)
                .post_translate(offset, offset),
            &mut pixmap.as_mut(),
        );
        let rgba = pixmap
            .pixels()
            .iter()
            .flat_map(|pixel| {
                let c = pixel.demultiply();
                [c.red(), c.green(), c.blue(), c.alpha()]
            })
            .collect();
        Self { rgba, template }
    }
}
