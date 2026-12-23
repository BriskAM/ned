//! Your own icons and colours for notes and files, and the panel that sets them.

use super::{button, chip, icon, kind_icon, popover};
use crate::app::{Ned, ViewMenu};
use crate::theme::Palette;
use gpui_kit::assets::IconName;
use gpui_kit::component::input::Input;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::*;
use ned_core::{Id, looks::Look};
use std::path::{Path, PathBuf};

/// The symbols to choose from, each with words that find it.
pub const ICONS: &[(&str, &str)] = &[
    ("user", "person"), ("user-round", "person face"), ("crown", "king queen ruler royal"), ("sword", "fight blade soldier"),
    ("swords", "battle war rival"), ("shield", "guard protect knight"), ("skull", "death dead villain"), ("ghost", "spirit haunt"),
    ("venetian-mask", "disguise secret thief"), ("drama", "actor theatre liar"), ("glasses", "scholar clerk"), ("graduation-cap", "student school teacher"),
    ("briefcase", "work lawyer office"), ("stethoscope", "doctor medic healer"), ("pill", "medicine drug"), ("syringe", "medicine needle"),
    ("gavel", "judge law court"), ("scale", "justice law balance"), ("hammer", "smith build maker"), ("wrench", "engineer repair"),
    ("brush", "painter art"), ("pen", "writer author"), ("music", "song sound musician"), ("mic", "singer radio voice"),
    ("camera", "photo record witness"), ("palette", "artist colour"), ("eye", "watch witness see"), ("search", "detective look"),
    ("key", "secret lock open"), ("lock", "closed secret"), ("heart", "love romance"), ("star", "important favourite"),
    ("flame", "fire"), ("snowflake", "snow cold winter ice"), ("droplet", "water blood"), ("leaf", "plant nature"),
    ("flower-2", "bloom garden"), ("moon", "night sky"), ("sun", "day light"), ("cloud", "weather sky"),
    ("wind", "weather air"), ("zap", "power lightning"), ("sparkles", "magic power"), ("wand-sparkles", "magic spell"),
    ("bird", "animal fly"), ("cat", "animal pet"), ("dog", "animal pet"), ("fish", "animal sea"),
    ("bug", "insect"), ("paw-print", "animal beast track"), ("bone", "remains"), ("footprints", "track walk trace"),
    ("hand", "touch stop"), ("house", "home family"), ("castle", "fort keep palace"), ("church", "temple abbey faith"),
    ("tent", "camp travel"), ("factory", "mill works industry"), ("warehouse", "store depot"), ("store", "shop market"),
    ("school", "college university class"), ("library", "books archive"), ("landmark", "bank court hall institution"), ("bed-double", "inn sleep lodging room"),
    ("door-open", "entrance gate"), ("utensils", "food eat tavern"), ("wine", "drink bar"), ("coffee", "cafe drink"),
    ("mountain", "hill peak"), ("trees", "forest wood"), ("tree-pine", "forest winter"), ("anchor", "harbour port sea dock"),
    ("ship", "boat sea"), ("train-front", "rail station"), ("car", "road drive"), ("bike", "cycle"),
    ("plane", "air flight"), ("compass", "direction explore"), ("map", "region area"), ("map-pin", "place spot"),
    ("flag", "nation claim mark"), ("target", "goal aim"), ("crosshair", "hunt kill"), ("bell", "ring alarm"),
    ("book", "read diary"), ("feather", "write light"), ("scroll", "record law old"), ("flask-conical", "science alchemy potion"),
    ("gem", "jewel treasure"), ("coins", "money trade debt"), ("trophy", "win sport"), ("medal", "honour rank"),
    ("badge", "police rank"), ("gift", "present"), ("puzzle", "clue mystery"), ("dice-5", "luck game chance"),
    ("lamp", "light lantern"), ("clock", "time"), ("hourglass", "time wait deadline"), ("umbrella", "rain cover"),
    ("spade", "card suit dig"), ("club", "card suit society"), ("diamond", "card suit"), ("circle", "shape dot"),
    ("square", "shape block"), ("triangle", "shape warning"), ("hexagon", "shape"), ("asterisk", "note mark"),
];

/// The side of one icon in the panel, in rems, and how many are in a row.
const CELL: f32 = 32. / 14.;
const COLUMNS: f32 = 12.;

/// Whether a word of a search fits the look: the icon, what it means or the colour.
pub fn look_matches(look: Option<&Look>, word: &str) -> bool {
    let Some(look) = look else { return false };
    let icon = look.icon.as_deref();
    let words = icon.and_then(|i| ICONS.iter().find(|c| c.0 == i)).map(|c| c.1);
    icon.is_some_and(|i| i.starts_with(word)) || words.is_some_and(|w| w.split(' ').any(|w| w.starts_with(word))) || look.colour.as_deref().is_some_and(|c| c.starts_with(word))
}

/// An icon by its file name, small like every other one.
fn named(name: &str, colour: Hsla) -> Icon {
    Icon::default().path(format!("icons/{name}.svg")).xsmall().text_color(colour)
}

impl Ned {
    fn styled(&self, path: &Path, fallback: IconName, colour: Hsla, p: Palette) -> Icon {
        let look = self.world.looks.get(&self.world.item(path));
        let colour = look.and_then(|l| l.colour.as_deref()).map_or(colour, |c| p.named(c));
        match look.and_then(|l| l.icon.as_deref()) {
            Some(name) => named(name, colour),
            None => Icon::new(fallback).xsmall().text_color(colour),
        }
    }

    /// The icon of a note: your own, or else that of its kind.
    pub fn note_icon(&self, id: Id, colour: Hsla, p: Palette) -> Icon {
        let note = self.world.note(id);
        self.styled(&note.path, kind_icon(note.kind), colour, p)
    }

    /// The icon of any file: your own, or else the one given.
    pub fn path_icon(&self, path: &Path, fallback: IconName, colour: Hsla, p: Palette) -> Icon {
        self.styled(path, fallback, colour, p)
    }

    /// Opens the icon panel for a file.
    pub fn pick_look(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.target = Some(path);
        self.view_menu = None;
        self.pick(ViewMenu::Look, window, cx);
    }

    /// Saves one change to the look of the file that the panel is for.
    fn set_look(&mut self, change: impl FnOnce(&mut Look), cx: &mut Context<Self>) {
        let Some(path) = self.target.clone() else { return };
        let item = self.world.item(&path);
        let mut look = self.world.looks.get(&item).cloned().unwrap_or_default();
        change(&mut look);
        if let Err(error) = ned_core::looks::set(&self.world.root, &item, look.clone()) {
            return self.say(format!("Cannot save the look: {error}"), cx);
        }
        // Shown at once. The watcher reads the file again.
        if look == Look::default() {
            self.world.looks.remove(&item);
        } else {
            self.world.looks.insert(item, look);
        }
        cx.notify();
    }

    pub(super) fn look_matches_typed(&self, cx: &App) -> Vec<&'static str> {
        let typed = self.picker.read(cx).value().trim().to_lowercase();
        ICONS.iter().filter(|(name, words)| typed.split_whitespace().all(|w| name.contains(w) || words.contains(w))).map(|c| c.0).collect()
    }

    /// Takes the first icon that fits, on Enter.
    pub fn accept_look(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.picker.read(cx).value().trim().to_lowercase();
        // A colour name colours. Other words find an icon.
        if ned_core::COLOURS.contains(&typed.as_str()) {
            self.set_look(|l| l.colour = Some(typed.clone()), cx);
        } else if let Some(&first) = self.look_matches_typed(cx).first() {
            self.set_look(|l| l.icon = Some(first.into()), cx);
        }
        self.view_menu = None;
        self.focus.focus(window, cx);
        cx.notify();
    }

    pub(super) fn look_panel(&self, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let Some(path) = self.target.clone() else { return div().into_any_element() };
        let look = self.world.looks.get(&self.world.item(&path)).cloned().unwrap_or_default();
        let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let colour = look.colour.as_deref().map_or(p.text, |c| p.named(c));
        let swatches = ned_core::COLOURS.iter().enumerate().map(|(i, &c)| {
            let on = look.colour.as_deref() == Some(c);
            // In a cell as wide as an icon's, so that the two line up.
            super::hint(div().id(("colour", i)).flex().items_center().justify_center().size(rems(CELL)).cursor_pointer(), c)
                .child(div().size(rems(20. / 14.)).rounded_full().border_2().border_color(if on { p.text } else { p.panel }).child(div().size_full().rounded_full().bg(p.named(c))))
                .on_click(cx.listener(move |this, _, _, cx| this.set_look(|l| l.colour = (!on).then(|| c.into()), cx)))
        });
        // Enter takes the first one that fits.
        let typed = !self.picker.read(cx).value().trim().is_empty();
        let symbols = self.look_matches_typed(cx).into_iter().enumerate().map(|(i, symbol)| {
            let on = look.icon.as_deref() == Some(symbol);
            super::hint(
                div()
                    .id(("symbol", i))
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(rems(CELL))
                    .rounded_md()
                    .cursor_pointer()
                    .when(on || (typed && i == 0), |d| d.bg(p.active))
                    .hover(move |s| s.bg(p.hover))
                    .child(named(symbol, if on { colour } else { p.text }).small()),
                symbol.replace('-', " "),
            )
            .on_click(cx.listener(move |this, _, _, cx| this.set_look(|l| l.icon = Some(symbol.into()), cx)))
        });
        let card = popover(p)
            .id("looks")
            .w(rems(COLUMNS * CELL + (COLUMNS - 1.) * 0.125 + 1.2))
            .overflow_hidden()
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(div().px_3().pt_2().pb_1().flex().items_center().gap_2().child(self.path_icon(&path, IconName::File, p.muted, p)).child(div().flex_1().min_w_0().truncate().child(name)).child(
                button("look-reset", p).child("Default").on_click(cx.listener(|this, _, _, cx| {
                    this.set_look(
                        |l| {
                            l.icon = None;
                            l.colour = None;
                        },
                        cx,
                    )
                })),
            ))
            .child(div().px_1().py_1().border_y_1().border_color(p.border).child(Input::new(&self.picker).appearance(false)))
            .child(div().px_2().py_1().flex().gap_0p5().children(swatches))
            .child(div().id("symbols").px_2().pb_2().flex().flex_wrap().gap_0p5().max_h(rems(280. / 14.)).overflow_y_scroll().children(symbols))
            .child(div().flex().px_2().py_1().border_t_1().border_color(p.border).child(chip("look-tags", false, p).child(icon(IconName::Tag, p.muted)).child("Tags…").on_click(cx.listener(|this, _, window, cx| {
                if let Some(path) = this.target.clone() {
                    this.pick_tags(path, window, cx);
                }
            }))));
        div()
            .id("looks-shade")
            .absolute()
            .inset_0()
            .flex()
            .justify_center()
            .items_start()
            .pt(rems(72. / 14.))
            .occlude()
            .on_click(cx.listener(|this, _, window, cx| {
                this.view_menu = None;
                this.focus.focus(window, cx);
                cx.notify();
            }))
            .child(card)
            .into_any_element()
    }
}
