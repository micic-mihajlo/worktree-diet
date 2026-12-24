//! Colours, type and the few shapes every view shares.

use rune::{Color, Cursor, El, Family, LineCap, Shape, TextStyle, canvas, el, text};

use crate::meter::Layer;
use crate::report::State;

/// One accent for "safe to reclaim" and the action that does it; amber asks for a look; grey steps back.
#[derive(Clone, Copy)]
pub struct Theme {
    pub dark: bool,
    pub ink: Color,
    pub muted: Color,
    pub soft: Color,
    pub line: Color,
    pub line_strong: Color,
    pub surface: Color,
    pub panel: Color,
    pub hover: Color,
    pub selected: Color,
    pub field: Color,
    pub accent: Color,
    pub accent_strong: Color,
    pub accent_soft: Color,
    pub amber: Color,
    pub amber_ink: Color,
    pub amber_soft: Color,
    pub grey: Color,
    pub green: Color,
    pub green_soft: Color,
    pub red: Color,
    pub red_soft: Color,
    pub freed: Color,
    pub track: Color,
    pub scrim: Color,
}

impl Theme {
    pub fn new(dark: bool, high_contrast: bool) -> Self {
        let rgb = Color::srgb;
        let mut theme = if dark {
            Self {
                dark,
                ink: rgb(0xeceef1),
                muted: rgb(0x9ba1a9),
                soft: rgb(0x6c727a),
                line: rgb(0x24272c),
                line_strong: rgb(0x2f3339),
                surface: rgb(0x131417),
                panel: rgb(0x181a1d),
                hover: rgb(0x1c1e22),
                selected: rgb(0x1a2440),
                field: rgb(0x1f2125),
                accent: rgb(0x4d8dff),
                accent_strong: rgb(0x3b7cf0),
                accent_soft: rgb(0x1b2a4a),
                amber: rgb(0xd98a1c),
                amber_ink: rgb(0xf0b05a),
                amber_soft: Color::srgba(0x3326_1499),
                grey: rgb(0x4a4f57),
                green: rgb(0x5fbf6e),
                green_soft: rgb(0x183020),
                red: rgb(0xff7a72),
                red_soft: rgb(0x3a1f20),
                freed: rgb(0x3fb950),
                track: rgb(0x202328),
                scrim: Color::srgba(0x0000_00a6),
            }
        } else {
            Self {
                dark,
                ink: rgb(0x111316),
                muted: rgb(0x62676f),
                soft: rgb(0x9a9fa6),
                line: rgb(0xebecee),
                line_strong: rgb(0xdcdee2),
                surface: rgb(0xffffff),
                panel: rgb(0xf8f8f9),
                hover: rgb(0xf5f6f7),
                selected: rgb(0xeef3fe),
                field: rgb(0xf1f2f4),
                accent: rgb(0x2563eb),
                accent_strong: rgb(0x1d4fc4),
                accent_soft: rgb(0xe8effd),
                amber: rgb(0xe08a0b),
                amber_ink: rgb(0x95570a),
                amber_soft: rgb(0xfcf1df),
                grey: rgb(0xc3c7cd),
                green: rgb(0x2f8a3e),
                green_soft: rgb(0xe5f4e7),
                red: rgb(0xc43030),
                red_soft: rgb(0xfdeceb),
                freed: rgb(0x34a853),
                track: rgb(0xeceef1),
                scrim: Color::srgba(0x0b0d_1066),
            }
        };
        if high_contrast {
            theme.line = theme.ink;
            theme.line_strong = theme.ink;
            theme.muted = theme.ink;
            theme.soft = theme.ink;
        }
        theme
    }

    pub fn state(self, state: State) -> Color {
        match state {
            State::LikelyInactive => self.accent,
            State::Review => self.amber,
            State::Recent => self.grey,
        }
    }

    pub fn layer(self, layer: Option<Layer>) -> Color {
        match layer {
            None => self.track,
            Some(Layer::In(state)) => self.state(state),
            Some(Layer::Freed) => self.freed,
        }
    }
}

const TABULAR: &str = "'tnum' 1";

pub fn sans(size: f32, weight: f32) -> TextStyle {
    TextStyle::new(size, weight).lh((size * 1.45).round()).features(TABULAR)
}

pub fn mono(size: f32) -> TextStyle {
    TextStyle::new(size, 400.0).lh((size * 1.45).round()).mono()
}

/// Pixel type is for numbers and the wordmark only; Geist Sans carries everything you read.
pub fn pixel(size: f32) -> TextStyle {
    TextStyle::new(size, 400.0).lh(size).family(Family::Named("Geist Pixel"))
}

/// A line of text that shortens rather than overflowing.
pub fn line(content: impl Into<String>, style: TextStyle, color: Color) -> El {
    text(content.into()).font(style).color(color).truncate()
}

/// Text that wraps.
pub fn prose(content: impl Into<String>, style: TextStyle, color: Color) -> El {
    text(content.into()).font(style).color(color).w_full().wrap_anywhere()
}

pub fn dot(color: Color) -> El {
    el().size(8.0, 8.0).radius(2.0).fill(color)
}

pub fn button(key: &str, name: impl Into<String>) -> El {
    el().key(key).role("button").label(name).focusable(true).cursor(Cursor::Pointer).center()
}

/// A line icon drawn from SVG paths on a 20-unit grid.
pub fn icon(paths: &str, size: f32, color: Color) -> El {
    let shape = Shape::new().view_box(20.0, 20.0).stroke_svg(paths, 1.6, LineCap::Round, color);
    canvas(shape).size(size, size).a11y_hidden()
}

pub mod paths {
    pub const FOLDER: &str = "M3 5.5h5l1.5 2H17v8H3z";
    pub const RESCAN: &str = "M15.6 6.2A7 7 0 1 0 17 12 M15.8 2.8v4h-4";
    pub const SEARCH: &str = "M14 8.5a5.5 5.5 0 1 1 -11 0a5.5 5.5 0 1 1 11 0 M13 13l4 4";
    pub const DOWN: &str = "M10 4.5v11 M5.5 11l4.5 4.5l4.5 -4.5";
    pub const UP: &str = "M10 15.5v-11 M5.5 9l4.5 -4.5l4.5 4.5";
    pub const TRASH: &str = "M4 6h12M8 6V4.5h4V6M5.5 6l.8 10h7.4l.8-10M8.5 9v4.5M11.5 9v4.5";
}
