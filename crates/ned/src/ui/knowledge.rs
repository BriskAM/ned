//! The bottom tab for who knows what, and for claims and lies.

use super::{chip, icon};
use crate::app::{Ned, ViewMenu};
use crate::theme::Palette;
use gpui_kit::assets::IconName;
use gpui_kit::prelude::*;
use gpui_kit::*;
use ned_core::knowledge::{self, Truth};
use ned_core::{Id, Kind};

impl Ned {
    /// The chapter that the knowledge tab reads up to. `None` is all.
    fn known_chapter(&self) -> Option<Id> {
        self.known_upto.as_ref().and_then(|title| self.world.find(title))
    }

    pub(super) fn knowledge_panel(&self, p: Palette, cx: &mut Context<Self>) -> Div {
        let upto = self.known_chapter();
        let label = self.known_upto.clone().unwrap_or_else(|| "All chapters".into());
        let here = self.current().filter(|&id| self.known_here && self.world.note(id).kind == Kind::Person);
        let mut head = div().flex().flex_none().items_center().gap_0p5().px_2().py_1().text_sm();
        for (claims, name) in [(false, "Who knows"), (true, "Claims and lies")] {
            head = head.child(chip(name, self.claims == claims, p).child(name).on_click(cx.listener(move |this, _, _, cx| {
                this.claims = claims;
                cx.notify();
            })));
        }
        let head = head
            .child(div().w_4())
            .child(chip("known-upto", false, p).text_color(p.text).child(icon(IconName::BookOpen, p.muted)).child(format!("Up to: {label}")).child(icon(IconName::ChevronDown, p.muted)).on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()).on_click(cx.listener(|this, _, window, cx| this.pick(ViewMenu::Known, window, cx))))
            .child(chip("known-here", self.known_here, p).child("Open person only").on_click(cx.listener(|this, _, _, cx| {
                this.known_here = !this.known_here;
                cx.notify();
            })));

        let mut list = div().id("knowledge").flex_1().min_h_0().flex().flex_col().overflow_y_scroll().pb_2();
        let empty = |text: &'static str| div().px_3().py_2().text_color(p.muted).child(text);
        let line = |id: (&'static str, usize)| div().id(id).flex().flex_none().items_start().gap_3().px_3().py_1().cursor_pointer().hover(move |s| s.bg(p.hover));
        if self.claims {
            let claims: Vec<_> = knowledge::claims(&self.world)
                .into_iter()
                .filter(|c| knowledge::known_by(&self.world, c.chapter, upto))
                .filter(|c| here.is_none_or(|id| c.said.contains(&id) || c.believed.contains(&id)))
                .collect();
            if claims.is_empty() {
                list = list.child(empty("No claims. Add a table with the columns Claim, Truth, Said by, Believed by."));
            }
            let names = |ids: &[Id]| ids.iter().map(|&id| self.world.note(id).title.clone()).collect::<Vec<_>>().join(", ");
            let cell = |width: f32, text: String| div().flex_none().w(rems(width / 14.)).child(text);
            if !claims.is_empty() {
                list = list.child(div().flex().flex_none().gap_3().px_3().py_1().text_sm().text_color(p.muted).border_b_1().border_color(p.border).child(div().flex_1().child("Claim")).child(cell(60., "Truth".into())).child(cell(170., "Said by".into())).child(cell(210., "Believed by".into())));
            }
            for (i, claim) in claims.into_iter().enumerate() {
                let (word, colour) = match claim.truth {
                    Truth::True => ("True", p.green),
                    Truth::False => ("False", p.red),
                    Truth::Open => ("Open", p.yellow),
                };
                let from = claim.from;
                list = list.child(
                    line(("claim", i))
                        .child(div().flex_1().min_w_0().child(claim.text.clone()))
                        .child(cell(60., word.into()).text_color(colour))
                        .child(cell(170., names(&claim.said)))
                        // Someone who believes a lie is the thing to watch.
                        .child(cell(210., names(&claim.believed)).when(claim.truth == Truth::False, |d| d.text_color(p.red)))
                        .on_click(cx.listener(move |this, _, _, cx| this.open(from, cx))),
                );
            }
        } else {
            let facts: Vec<_> = knowledge::facts(&self.world).into_iter().filter(|f| knowledge::known_by(&self.world, f.chapter, upto) && here.is_none_or(|id| f.who == id)).collect();
            if facts.is_empty() {
                list = list.child(empty("Nothing yet. Add a ## Knows list to a character, or a table with the columns Chapter, Who, Knows."));
            }
            let mut person = None;
            for (i, fact) in facts.iter().enumerate() {
                let who = fact.who;
                if person != Some(who) {
                    person = Some(who);
                    let count = facts.iter().filter(|f| f.who == who).count();
                    list = list.child(
                        line(("knower", i))
                            .items_center()
                            .gap_1p5()
                            .pt_2()
                            .child(self.note_icon(who, p.muted, p))
                            .child(div().font_weight(FontWeight::SEMIBOLD).child(self.world.note(who).title.clone()))
                            .child(div().text_sm().text_color(p.muted).child(count.to_string()))
                            .on_click(cx.listener(move |this, _, _, cx| this.open(who, cx))),
                    );
                }
                // What is learned in the chosen chapter stands out.
                let new = upto.is_some() && fact.chapter == upto;
                let when = fact.chapter.map_or_else(|| "From the start".into(), |c| self.world.note(c).title.clone());
                let chapter = fact.chapter;
                list = list.child(
                    line(("fact", i))
                        .pl_8()
                        .child(div().flex_1().min_w_0().child(fact.text.clone()).when(!fact.how.is_empty(), |d| d.child(div().text_sm().text_color(p.muted).child(fact.how.clone()))))
                        .child(div().flex_none().w(rems(200. / 14.)).text_sm().text_color(if new { p.yellow } else { p.muted }).child(when))
                        .on_click(cx.listener(move |this, _, _, cx| this.open(chapter.unwrap_or(who), cx))),
                );
            }
        }
        div().size_full().flex().flex_col().child(head).child(list)
    }
}
