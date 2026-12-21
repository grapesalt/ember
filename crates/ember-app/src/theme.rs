//! The colours and fonts of the design, for light and dark.

use gpui::{Rgba, WindowAppearance, rgb};

/// Albert Sans, for everything the user types or acts on.
pub const SANS: &str = "Albert Sans";
/// Nanum Myeongjo, for what the app says: headings, big numbers, the timer.
pub const SERIF: &str = "NanumMyeongjo";

/// Adds the bundled fonts, which work offline and on every system.
pub fn load_fonts(cx: &gpui::App) {
    cx.text_system()
        .add_fonts(vec![
            include_bytes!("../assets/fonts/AlbertSans.ttf")
                .as_slice()
                .into(),
            include_bytes!("../assets/fonts/NanumMyeongjo-Bold.ttf")
                .as_slice()
                .into(),
        ])
        .expect("the bundled fonts are valid");
}

/// One set of colours. The names are the design's.
#[derive(Clone, Copy)]
pub struct Theme {
    /// Panel, launcher and the selected segment.
    pub bg: Rgba,
    /// Primary text.
    pub fg: Rgba,
    /// Secondary text, checkbox rings, a switch that is off.
    pub mute: Rgba,
    /// Dividers and borders.
    pub line: Rgba,
    /// Selected tab, secondary buttons, chips, a highlighted row.
    pub soft: Rgba,
    /// The one main action, or the thing that is "now".
    pub accent: Rgba,
    /// Text and icons on the accent.
    pub on_accent: Rgba,
    /// Deleting, and other things that cannot be undone.
    pub danger: Rgba,
    /// The bars of "When you work most" that are not the peak.
    pub bar_secondary: Rgba,
    /// The heatmap: no time, under 3h 30m, and 3h 30m or more.
    pub heat: [Rgba; 3],
}

impl Theme {
    /// The theme that matches the system's appearance.
    pub fn system(appearance: WindowAppearance) -> Self {
        match appearance {
            WindowAppearance::Dark | WindowAppearance::VibrantDark => {
                Self::dark()
            }
            _ => Self::light(),
        }
    }

    pub fn light() -> Self {
        Self {
            bg: rgb(0xFCF9F4),
            fg: rgb(0x17120F),
            mute: rgb(0x6D645D),
            line: rgb(0xEAE1D6),
            soft: rgb(0xF3ECE3),
            accent: rgb(0xF8732B),
            on_accent: rgb(0xFFFFFF),
            danger: rgb(0xD93B30),
            bar_secondary: rgb(0xFFB07A),
            heat: [rgb(0xEADFD2), rgb(0xFCCFAE), rgb(0xF8732B)],
        }
    }

    pub fn dark() -> Self {
        Self {
            bg: rgb(0x0D0A0A),
            fg: rgb(0xE9E0D4),
            mute: rgb(0x98908A),
            line: rgb(0x2A231F),
            soft: rgb(0x1A1513),
            accent: rgb(0xF8732B),
            on_accent: rgb(0xFFFFFF),
            danger: rgb(0xE5493D),
            bar_secondary: rgb(0xFFB07A),
            heat: [rgb(0x1F160F), rgb(0x492815), rgb(0xF8732B)],
        }
    }
}

/// Which theme the user chose.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    System,
    Light,
    Dark,
}

impl ThemeMode {
    pub const ALL: [Self; 3] = [Self::System, Self::Light, Self::Dark];

    pub fn name(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    pub fn from_name(name: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|mode| mode.name() == name)
            .unwrap_or(Self::System)
    }

    pub fn theme(self, appearance: WindowAppearance) -> Theme {
        match self {
            Self::System => Theme::system(appearance),
            Self::Light => Theme::light(),
            Self::Dark => Theme::dark(),
        }
    }
}
