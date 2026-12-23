//! Asset viewers: the grid in the bottom panel, the strip on a note, and one
//! file in a tab or popup.

use super::{chip, icon};
use crate::app::{Ned, Tab};
use crate::media::{quick_look, show_in_finder};
use crate::theme::Palette;
use gpui_kit::assets::IconName;
use gpui_kit::prelude::*;
use gpui_kit::*;
use ned_core::{Asset, Id, Media};
use std::path::{Path, PathBuf};

/// The most tiles drawn at once.
const MOST: usize = 120;

fn name(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

fn media_icon(media: Media) -> IconName {
    match media {
        Media::Image => IconName::Image,
        Media::Audio => IconName::AudioLines,
        Media::Video => IconName::Film,
    }
}

impl Ned {
    /// One square with a picture of the file. A click opens it in a popup.
    fn tile(&self, key: (&'static str, usize), asset: &Asset, side: f32, p: Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        let path = asset.path.clone();
        let playing = self.playing.as_ref().is_some_and(|x| x.path == path);
        let picture = match self.thumb(&asset.path, asset.media, cx) {
            Some(thumb) => img(thumb).size_full().object_fit(ObjectFit::Cover).rounded_sm().into_any_element(),
            None => icon(if playing { IconName::Pause } else { media_icon(asset.media) }, if playing { p.accent } else { p.muted }).into_any_element(),
        };
        let audio = asset.media == Media::Audio;
        div()
            .id(key)
            .flex()
            .flex_none()
            .flex_col()
            .gap_0p5()
            .w(rems(side / 14.))
            .cursor_pointer()
            .child(div().flex().items_center().justify_center().size(rems(side / 14.)).rounded_sm().bg(p.panel).border_1().border_color(if playing { p.accent } else { p.border }).overflow_hidden().child(picture))
            .child(div().w_full().overflow_hidden().whitespace_nowrap().text_ellipsis().text_size(rems(10./14.)).text_color(p.muted).child(name(&asset.path)))
            .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                // A sound plays where it is. ⌘ opens its page.
                if event.modifiers().platform {
                    this.open_tab(Tab::Asset(path.clone()), cx);
                } else if audio {
                    this.play(&path, cx);
                } else {
                    this.open_popup_tab(Tab::Asset(path.clone()), cx);
                }
            }))
    }

    /// The files of a note, as one row above its text.
    pub(super) fn asset_strip(&self, slot: usize, id: Id, p: Palette, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let own: Vec<Asset> = self.world.assets.iter().filter(|a| a.note == Some(id) && !a.path.extension().is_some_and(|e| e == "svg")).cloned().collect();
        if own.is_empty() {
            return None;
        }
        let mut row = div().id(("strip", slot)).flex().flex_none().gap_2().px_8().pt_3().overflow_x_scroll();
        for (i, asset) in own.iter().take(30).enumerate() {
            row = row.child(self.tile(("strip-tile", slot * 100_000 + i), asset, 72., p, cx));
        }
        Some(row)
    }

    pub(super) fn asset_panel(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let here = self.current().filter(|_| self.assets_here);
        let shown: Vec<Asset> = self
            .world
            .assets
            .iter()
            .filter(|a| self.media.is_none_or(|m| a.media == m) && here.is_none_or(|id| a.note == Some(id)))
            .take(MOST)
            .cloned()
            .collect();
        let mut bar = div().flex().flex_none().items_center().gap_0p5().px_2().py_1().text_sm();
        for (media, label) in [(None, "All"), (Some(Media::Image), "Images"), (Some(Media::Audio), "Audio"), (Some(Media::Video), "Video")] {
            bar = bar.child(chip(label, self.media == media, p).child(label).on_click(cx.listener(move |this, _, _, cx| {
                this.media = media;
                cx.notify();
            })));
        }
        bar = bar.child(div().w_4()).child(chip("assets-here", self.assets_here, p).child("This note only").on_click(cx.listener(|this, _, _, cx| {
            this.assets_here = !this.assets_here;
            cx.notify();
        })));
        if let Some(playing) = &self.playing {
            let path = playing.path.clone();
            bar = bar.child(div().flex_1()).child(
                chip("stop", true, p)
                    .child(icon(IconName::Pause, p.accent))
                    .child(format!("{}  {}:{:02}", name(&path), playing.since.elapsed().as_secs() / 60, playing.since.elapsed().as_secs() % 60))
                    .on_click(cx.listener(move |this, _, _, cx| this.play(&path, cx))),
            );
        }
        let mut grid = div().id("asset-grid").flex_1().min_h_0().flex().flex_wrap().content_start().gap_2().p_2().overflow_y_scroll();
        if shown.is_empty() {
            grid = grid.child(div().text_color(p.muted).child("No files here. Put them in assets/references/<note name>/."));
        }
        for (i, asset) in shown.iter().enumerate() {
            grid = grid.child(self.tile(("asset", i), asset, 96., p, cx));
        }
        div().size_full().flex().flex_col().child(bar).child(grid)
    }

    /// One file, as large as its box.
    pub(super) fn asset_view(&self, slot: usize, path: &PathBuf, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let Some(asset) = self.world.assets.iter().find(|a| a.path == *path) else {
            return div().p_8().text_color(p.muted).child("This file is gone.").into_any_element();
        };
        let mut bar = div().flex().flex_none().w_full().items_center().gap_2().h(rems(super::HEAD)).px_3().text_sm().child(icon(media_icon(asset.media), p.muted)).child(name(path));
        if let Some(note) = asset.note {
            bar = bar.child(chip(("owner", slot), false, p).child(self.world.note(note).title.clone()).on_click(cx.listener(move |this, _, _, cx| this.open_popup(note, cx))));
        }
        let finder = path.clone();
        bar = bar.child(div().flex_1()).child(chip(("finder", slot), false, p).child("Show in Finder").on_click(move |_, _, _| show_in_finder(&finder)));

        let body = match asset.media {
            Media::Image => {
                let ratio = self.ratio(path);
                let picture = div().children(self.drawable(path, cx).map(|file| img(file).size_full()));
                return div().size_full().flex().flex_col().child(self.zoom_bar(bar, path, slot, ratio, p, cx)).child(self.zoom_area(slot, path, ratio, picture, cx)).into_any_element();
            }
            Media::Audio => {
                let playing = self.playing.as_ref().filter(|x| x.path == *path);
                let label = playing.map_or("Play".to_string(), |x| format!("Stop  {}:{:02}", x.since.elapsed().as_secs() / 60, x.since.elapsed().as_secs() % 60));
                let file = path.clone();
                div().flex().flex_col().items_center().gap_3().child(icon(IconName::AudioLines, if playing.is_some() { p.accent } else { p.muted })).child(
                    chip(("play", slot), playing.is_some(), p).border_1().border_color(p.border).child(label).on_click(cx.listener(move |this, _, _, cx| this.play(&file, cx))),
                )
            }
            Media::Video => {
                let file = path.clone();
                let still = self.thumb(path, Media::Video, cx).map(|t| div().w_full().h(rems(270./14.)).child(img(t).size_full().object_fit(ObjectFit::Contain)));
                div().flex().flex_col().w_full().max_w(rems(480./14.)).px_4().items_center().gap_3().children(still).child(chip(("watch", slot), false, p).border_1().border_color(p.border).child("Play in Quick Look").on_click(move |_, _, _| quick_look(&file)))
            }
        };
        div().size_full().flex().flex_col().child(bar).child(div().flex_1().flex().items_center().justify_center().child(body)).into_any_element()
    }
}
