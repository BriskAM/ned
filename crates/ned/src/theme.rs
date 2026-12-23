//! Colours in the manner of Zed's One Dark and One Light, written for ned.

use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::*;
use ned_core::Kind;
use std::sync::atomic::{AtomicU32, Ordering};

#[derive(Clone, Copy)]
pub struct Palette {
    pub editor: Hsla,
    pub panel: Hsla,
    pub bar: Hsla,
    pub border: Hsla,
    pub hover: Hsla,
    pub active: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub accent: Hsla,
    pub green: Hsla,
    pub red: Hsla,
    pub yellow: Hsla,
    pub dark: bool,
}

fn c(hex: u32) -> Hsla {
    rgb(hex).into()
}

impl Palette {
    pub fn get(dark: bool) -> Palette {
        if dark {
            Palette {
                editor: c(0x282c33),
                panel: c(0x2f343e),
                bar: c(0x3b414d),
                border: c(0x464b57),
                hover: c(0x363c46),
                active: c(0x454a56),
                text: c(0xdce0e5),
                muted: c(0x878a98),
                accent: c(0x74ade8),
                green: c(0xa1c181),
                red: c(0xd07277),
                yellow: c(0xdec184),
                dark,
            }
        } else {
            Palette {
                editor: c(0xfafafa),
                panel: c(0xebebec),
                bar: c(0xdcdcdd),
                border: c(0xc9c9ca),
                hover: c(0xdfdfe0),
                active: c(0xcacaca),
                text: c(0x242529),
                muted: c(0x6d6e75),
                accent: c(0x3b6fd4),
                green: c(0x4f7d32),
                red: c(0xc0393f),
                yellow: c(0x9a6b00),
                dark,
            }
        }
    }

    /// The colour of a tag, by its colour name.
    pub fn named(&self, name: &str) -> Hsla {
        let both = |dark, light| c(if self.dark { dark } else { light });
        match name {
            "red" => self.red,
            "orange" => both(0xd19a66, 0xad5f1d),
            "yellow" => self.yellow,
            "green" => self.green,
            "teal" => both(0x6eb4bf, 0x2a7d89),
            "blue" => self.accent,
            "purple" => both(0xb477cf, 0x8a46a8),
            "pink" => both(0xe08bb5, 0xb03a78),
            _ => self.muted,
        }
    }

    /// One colour for each kind, used by icons and graph dots.
    pub fn kind(&self, kind: Kind) -> Hsla {
        match kind {
            Kind::Person => self.accent,
            Kind::Place => self.green,
            Kind::Object => self.yellow,
            Kind::Lore => c(if self.dark { 0xb477cf } else { 0x8a46a8 }),
            Kind::Plan => c(if self.dark { 0xd19a66 } else { 0xad5f1d }),
            Kind::Event => self.red,
            Kind::Chapter => self.text,
            Kind::Map => c(if self.dark { 0x6eb4bf } else { 0x2a7d89 }),
            Kind::Reference | Kind::Note => self.muted,
        }
    }
}

static SCALE: AtomicU32 = AtomicU32::new(0x3f80_0000);

/// The UI zoom. 1 is the normal size.
pub fn scale() -> f32 {
    f32::from_bits(SCALE.load(Ordering::Relaxed))
}

pub fn set_scale(scale: f32) {
    SCALE.store(scale.to_bits(), Ordering::Relaxed);
}

/// Follows the system appearance, and matches the widgets to the palette.
pub fn apply(cx: &mut App) {
    let dark = match std::env::var("NED_THEME").as_deref() {
        Ok("light") => false,
        Ok("dark") => true,
        _ => matches!(cx.window_appearance(), WindowAppearance::Dark | WindowAppearance::VibrantDark),
    };
    Theme::change(if dark { ThemeMode::Dark } else { ThemeMode::Light }, None, cx);
    let p = Palette::get(dark);
    // `update` also rebuilds the text view styles that come from these colours.
    Theme::update(cx, |theme| {
        theme.font_size = px(14. * scale());
        theme.mono_font_size = px(13. * scale());
        theme.colors.background = p.editor;
        theme.colors.foreground = p.text;
        theme.colors.muted = p.panel;
        theme.colors.muted_foreground = p.muted;
        theme.colors.border = p.border;
        theme.colors.link = p.accent;
        theme.colors.link_hover = p.accent;
        theme.colors.link_active = p.accent;
        theme.colors.popover = p.panel;
        theme.colors.popover_foreground = p.text;
        theme.colors.title_bar = p.bar;
        theme.colors.title_bar_border = p.border;
        theme.colors.input = p.border;
        theme.colors.primary = p.accent;
        theme.colors.table = p.editor;
        theme.colors.table_even = p.editor;
        theme.colors.table_head = p.panel;
        theme.colors.table_head_foreground = p.muted;
        theme.colors.table_row_border = p.border;
        theme.colors.table_hover = p.hover;
        // The code view sits on the same ground as a note, gutter included.
        let mut code = (*theme.highlight_theme).clone();
        code.style.editor_background = Some(p.editor);
        code.style.editor_active_line = Some(p.hover.opacity(0.5));
        theme.highlight_theme = std::sync::Arc::new(code);
    });
}
