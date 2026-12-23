//! Themes are JSON files in the format of gpui-component, which follows Zed:
//! `colors` for the app and `highlight` for code. Some are built in, and more
//! can be put in the themes folder in ned's settings.

use gpui_kit::component::highlighter::{HighlightTheme, HighlightThemeStyle};
use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::*;
use ned_core::Kind;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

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
    pub blue: Hsla,
    pub purple: Hsla,
    pub teal: Hsla,
    pub orange: Hsla,
    pub pink: Hsla,
    pub dark: bool,
}

impl Palette {
    /// The colour of a tag, by its colour name.
    pub fn named(&self, name: &str) -> Hsla {
        match name {
            "red" => self.red,
            "orange" => self.orange,
            "yellow" => self.yellow,
            "green" => self.green,
            "teal" => self.teal,
            "blue" => self.blue,
            "purple" => self.purple,
            "pink" => self.pink,
            _ => self.muted,
        }
    }

    /// One colour for each kind, used by icons and graph dots.
    pub fn kind(&self, kind: Kind) -> Hsla {
        match kind {
            Kind::Person => self.blue,
            Kind::Place => self.green,
            Kind::Object => self.yellow,
            Kind::Lore => self.purple,
            Kind::Plan => self.orange,
            Kind::Event => self.red,
            Kind::Chapter => self.text,
            Kind::Map => self.teal,
            Kind::Reference | Kind::Note => self.muted,
        }
    }
}

/// The choices that follow the system: a light theme and a dark one.
const FOLLOWING: [(&str, &str, &str); 2] = [("System (One)", "One Light", "One Dark"), ("System (macOS)", "macOS Classic Light", "macOS Classic Dark")];

const BUILT_IN: [&str; 3] = [include_str!("../themes/one.json"), include_str!("../themes/macos-classic.json"), include_str!("../themes/dracula.json")];

#[derive(Clone)]
struct Def {
    name: String,
    dark: bool,
    colors: serde_json::Value,
    highlight: serde_json::Value,
}

struct Themes {
    all: Vec<Def>,
    choice: String,
    palette: Palette,
}

impl Global for Themes {}

fn parse(text: &str, into: &mut Vec<Def>) {
    let Ok(set) = serde_json::from_str::<serde_json::Value>(text) else { return };
    for theme in set["themes"].as_array().into_iter().flatten() {
        let Some(name) = theme["name"].as_str() else { continue };
        let def = Def { name: name.to_string(), dark: theme["mode"].as_str() != Some("light"), colors: theme["colors"].clone(), highlight: theme["highlight"].clone() };
        // A file of yours replaces a built-in theme of the same name.
        match into.iter_mut().find(|d| d.name == def.name) {
            Some(old) => *old = def,
            None => into.push(def),
        }
    }
}

fn load() -> Vec<Def> {
    let mut all = Vec::new();
    BUILT_IN.iter().for_each(|text| parse(text, &mut all));
    let files = crate::settings::themes_folder().and_then(|f| std::fs::read_dir(f).ok());
    let mut files: Vec<_> = files.into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "json")).collect();
    files.sort();
    for file in files {
        if let Ok(text) = std::fs::read_to_string(file) {
            parse(&text, &mut all);
        }
    }
    all
}

/// The fonts that Zed uses, both under the Open Font License (see `fonts/`).
const FONTS: [&[u8]; 8] = [
    include_bytes!("../fonts/IBMPlexSans-Regular.ttf"),
    include_bytes!("../fonts/IBMPlexSans-Italic.ttf"),
    include_bytes!("../fonts/IBMPlexSans-SemiBold.ttf"),
    include_bytes!("../fonts/IBMPlexSans-SemiBoldItalic.ttf"),
    include_bytes!("../fonts/Lilex-Regular.ttf"),
    include_bytes!("../fonts/Lilex-Italic.ttf"),
    include_bytes!("../fonts/Lilex-Bold.ttf"),
    include_bytes!("../fonts/Lilex-BoldItalic.ttf"),
];

/// Reads the themes and the saved choice. Call once, before `apply`.
pub fn init(cx: &mut App) {
    let _ = cx.text_system().add_fonts(FONTS.iter().map(|&font| font.into()).collect());
    let all = load();
    let choice = std::env::var("NED_THEME").ok().or_else(crate::settings::theme).unwrap_or_else(|| FOLLOWING[0].0.to_string());
    let palette = palette_of(&all[0]);
    cx.set_global(Themes { all, choice, palette });
}

/// The names to choose from.
pub fn names(cx: &App) -> Vec<String> {
    FOLLOWING.iter().map(|f| f.0.to_string()).chain(cx.global::<Themes>().all.iter().map(|d| d.name.clone())).collect()
}

pub fn choice(cx: &App) -> String {
    cx.global::<Themes>().choice.clone()
}

/// Reads the theme files again, so a new one shows up without a restart.
pub fn reload(cx: &mut App) {
    cx.global_mut::<Themes>().all = load();
}

pub fn choose(name: &str, cx: &mut App) {
    cx.global_mut::<Themes>().choice = name.to_string();
    crate::settings::set_theme(name);
    apply(cx);
}

pub fn palette(cx: &App) -> Palette {
    cx.global::<Themes>().palette
}

fn colour(value: &serde_json::Value) -> Option<Hsla> {
    serde_json::from_value(value.clone()).ok()
}

fn palette_of(def: &Def) -> Palette {
    // The first key that the theme has wins.
    let pick = |keys: &[&str], or: u32| {
        keys.iter().find_map(|k| colour(if let Some(k) = k.strip_prefix('@') { &def.highlight[k] } else { &def.colors[*k] })).unwrap_or_else(|| rgb(or).into())
    };
    let dark = def.dark;
    let or = |d: u32, l: u32| if dark { d } else { l };
    let editor = pick(&["@editor.background", "background"], or(0x282c33, 0xfafafa));
    let text = pick(&["foreground"], or(0xdce0e5, 0x242529));
    let panel = pick(&["muted.background", "tab_bar.background", "secondary.background"], or(0x2f343e, 0xebebec));
    let accent = pick(&["primary.background", "ring", "base.blue"], or(0x74ade8, 0x3b6fd4));
    Palette {
        editor,
        panel,
        bar: pick(&["title_bar.background", "tab_bar.background"], or(0x3b414d, 0xdcdcdd)),
        border: pick(&["border"], or(0x464b57, 0xc9c9ca)),
        hover: pick(&["list.hover.background", "secondary.hover.background", "accent.background"], or(0x363c46, 0xdfdfe0)),
        active: pick(&["accent.background", "secondary.active.background"], or(0x454a56, 0xcacaca)),
        text,
        muted: pick(&["muted.foreground"], or(0x878a98, 0x6d6e75)),
        accent,
        green: pick(&["base.green"], or(0xa1c181, 0x4f7d32)),
        red: pick(&["base.red", "danger.background"], or(0xd07277, 0xc0393f)),
        yellow: pick(&["base.yellow"], or(0xdec184, 0x9a6b00)),
        blue: pick(&["base.blue", "primary.background"], or(0x74ade8, 0x3b6fd4)),
        purple: pick(&["base.magenta"], or(0xb477cf, 0x8a46a8)),
        teal: pick(&["base.cyan"], or(0x6eb4bf, 0x2a7d89)),
        orange: pick(&["base.orange"], or(0xd19a66, 0xad5f1d)),
        pink: pick(&["base.pink"], or(0xe08bb5, 0xb03a78)),
        dark,
    }
}

static BODY: AtomicU32 = AtomicU32::new(0x4160_0000);

/// The text size of prose, for measures that follow it.
pub fn body_size() -> f32 {
    f32::from_bits(BODY.load(Ordering::Relaxed))
}

pub fn set_body_size(size: f32) {
    BODY.store(size.to_bits(), Ordering::Relaxed);
}

static SCALE: AtomicU32 = AtomicU32::new(0x3f80_0000);

/// The UI zoom. 1 is the normal size.
pub fn scale() -> f32 {
    f32::from_bits(SCALE.load(Ordering::Relaxed))
}

pub fn set_scale(scale: f32) {
    SCALE.store(scale.to_bits(), Ordering::Relaxed);
}

/// The theme for the choice and the system appearance. `light` and `dark`
/// stand for the first following pair.
fn current(cx: &App) -> Def {
    let themes = cx.global::<Themes>();
    let system_dark = matches!(cx.window_appearance(), WindowAppearance::Dark | WindowAppearance::VibrantDark);
    let wanted = match themes.choice.as_str() {
        "light" => FOLLOWING[0].1,
        "dark" => FOLLOWING[0].2,
        name => FOLLOWING.iter().find(|f| f.0 == name).map_or(name, |f| if system_dark { f.2 } else { f.1 }),
    };
    let fallback = if system_dark { FOLLOWING[0].2 } else { FOLLOWING[0].1 };
    let find = |name: &str| themes.all.iter().find(|d| d.name == name);
    find(wanted).or_else(|| find(fallback)).unwrap_or(&themes.all[0]).clone()
}

/// Matches the widgets and the code colours to the chosen theme.
pub fn apply(cx: &mut App) {
    let def = current(cx);
    let dark = def.dark;
    let p = palette_of(&def);
    cx.global_mut::<Themes>().palette = p;
    let mode = if dark { ThemeMode::Dark } else { ThemeMode::Light };
    Theme::change(mode, None, cx);
    let mut code = (*if dark { HighlightTheme::default_dark() } else { HighlightTheme::default_light() }).clone();
    if let Ok(style) = serde_json::from_value::<HighlightThemeStyle>(def.highlight.clone()) {
        code.style = style;
    }
    // The code view sits on the same ground as a note, gutter included.
    code.style.editor_background = Some(p.editor);
    code.style.editor_gutter_background = Some(p.editor);
    code.style.editor_active_line = Some(p.hover.opacity(0.5));
    // `update` also rebuilds the text view styles that come from these colours.
    Theme::update(cx, |theme| {
        theme.font_family = "IBM Plex Sans".into();
        theme.mono_font_family = "Lilex".into();
        theme.font_size = px(13. * scale());
        theme.mono_font_size = px(13. * scale());
        theme.colors.background = p.editor;
        theme.colors.foreground = p.text;
        theme.colors.muted = p.panel;
        theme.colors.muted_foreground = p.muted;
        theme.colors.border = p.border;
        // A link is a softer shade of the text, and lights up under the pointer.
        theme.colors.link = p.text.blend(p.muted.opacity(0.6));
        theme.colors.link_hover = p.text.blend(gpui_kit::white().opacity(if theme.is_dark() { 0.8 } else { 0. }));
        theme.colors.link_active = theme.colors.link_hover;
        theme.colors.popover = p.panel;
        theme.colors.popover_foreground = p.text;
        theme.colors.title_bar = p.bar;
        theme.colors.title_bar_border = p.border;
        theme.colors.input = p.border;
        theme.colors.primary = p.accent;
        theme.colors.caret = p.text;
        theme.colors.selection = p.accent.opacity(0.3);
        theme.colors.table = p.editor;
        theme.colors.table_even = p.editor;
        theme.colors.table_head = p.panel;
        theme.colors.table_head_foreground = p.muted;
        theme.colors.table_row_border = p.border;
        theme.colors.table_hover = p.hover;
        theme.colors.switch = p.muted.opacity(0.4);
        theme.colors.switch_thumb = gpui_kit::white();
        theme.tokens.switch = theme.colors.switch.into();
        theme.tokens.switch_thumb = theme.colors.switch_thumb.into();
        theme.highlight_theme = Arc::new(code);
    });
}
