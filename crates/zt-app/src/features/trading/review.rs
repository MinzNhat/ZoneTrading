//! The old terminal's order review: what is about to be sent, side and volume first, then the
//! account and the prices, before Confirm sends it. Grids show one line per level.
use crate::i18n::{Locale, Message};
use makepad_widgets::{modal::ModalWidgetExt, *};
use zt_ui::{
    components::{Icon, ZtButtonWidgetExt, ZtLabelWidgetExt, ZtLabelWidgetRefExt},
    tokens::Theme,
};

#[rustfmt::skip]
mod dsl {
    use super::*;
    script_mod! {
        use mod.prelude.widgets_internal.*
        use mod.widgets.*

        let Detail = View{
            visible: false
            width: Fill height: 22 flow: Right
            align: Align{x: 0.0 y: 0.5}
            name := ZtLabel{ width: Fill size: 11 tone: Tone.Muted }
            value := ZtLabel{ width: Fit size: 11 weight: Weight.Medium }
        }

        mod.widgets.ReviewDialogBase = #(ReviewDialog::register_widget(vm))
        mod.widgets.ReviewDialog = set_type_default() do mod.widgets.ReviewDialogBase{
            width: Fit height: Fit
            modal := ZtModal{
                bg_view.draw_bg.color: #00000066
                content := ZtPanel{
                    width: 340 height: Fit
                    flow: Down
                    surface: Surface.Card
                    edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                    radius: 10
                    View{
                        width: Fill height: 42
                        flow: Right
                        padding: Inset{left: 12 right: 8}
                        align: Align{x: 0.0 y: 0.5}
                        title := ZtLabel{ width: Fill size: 12 weight: Weight.Semibold }
                        close := ZtIconButton{ icon: IconName.Close radius: 5 tone: Tone.Muted }
                    }
                    View{
                        width: Fill height: Fit
                        flow: Down spacing: 10
                        padding: Inset{left: 12 right: 12 bottom: 12}
                        ZtPanel{
                            width: Fill height: Fit
                            flow: Right spacing: 10
                            padding: Inset{top: 10 bottom: 10 left: 10 right: 12}
                            align: Align{x: 0.0 y: 0.5}
                            surface: Surface.Field
                            radius: 6
                            mark := ZtButton{ width: 30 height: 30 radius: 15 icon_size: 16 icon_stroke: 1.8 }
                            View{
                                width: Fill height: Fit flow: Down spacing: 2
                                symbol := ZtLabel{ width: Fill size: 12 weight: Weight.Semibold }
                                what := ZtLabel{ width: Fill size: 10 tone: Tone.Muted }
                            }
                            lots := ZtLabel{ width: Fit size: 13 weight: Weight.Semibold }
                            unit := ZtLabel{ width: Fit size: 9 tone: Tone.Muted }
                        }
                        View{
                            width: Fill height: Fit flow: Down spacing: 3
                            account_caption := ZtLabel{ width: Fill size: 10 tone: Tone.Muted }
                            account := ZtButton{ height: 24 radius: 4 padding_x: 6 size: 11 icon: IconName.Server icon_size: 13 justify: 0.0 enabled: false }
                        }
                        View{
                            width: Fill height: Fit flow: Down
                            d0 := Detail{} d1 := Detail{} d2 := Detail{} d3 := Detail{}
                            d4 := Detail{} d5 := Detail{} d6 := Detail{} d7 := Detail{}
                            d8 := Detail{} d9 := Detail{} d10 := Detail{} d11 := Detail{}
                            d12 := Detail{} d13 := Detail{} d14 := Detail{} d15 := Detail{}
                            d16 := Detail{} d17 := Detail{} d18 := Detail{} d19 := Detail{}
                            d20 := Detail{} d21 := Detail{} d22 := Detail{} d23 := Detail{}
                        }
                        note := ZtLabel{ width: Fill wrap: true size: 10 tone: Tone.Muted }
                    }
                    ZtPanel{
                        width: Fill height: 43
                        flow: Right spacing: 6
                        padding: Inset{bottom: 0.4 left: 12 right: 12}
                        align: Align{x: 1.0 y: 0.5}
                        edges: Inset{top: 1}
                        cancel := ZtButton{ height: 28 radius: 5 padding_x: 12 weight: Weight.Regular }
                        confirm := ZtButton{ height: 28 radius: 5 padding_x: 12 variant: ButtonVariant.Primary }
                    }
                }
            }
        }
    }
}
use dsl::script_mod as review_script_mod;

pub fn script_mod(vm: &mut ScriptVm) {
    review_script_mod(vm);
}

const DETAILS: [&[LiveId]; 24] = [
    ids!(d0),
    ids!(d1),
    ids!(d2),
    ids!(d3),
    ids!(d4),
    ids!(d5),
    ids!(d6),
    ids!(d7),
    ids!(d8),
    ids!(d9),
    ids!(d10),
    ids!(d11),
    ids!(d12),
    ids!(d13),
    ids!(d14),
    ids!(d15),
    ids!(d16),
    ids!(d17),
    ids!(d18),
    ids!(d19),
    ids!(d20),
    ids!(d21),
    ids!(d22),
    ids!(d23),
];

#[derive(Clone, Debug, Default, PartialEq)]
pub enum ReviewAction {
    Confirm,
    #[default]
    None,
}

/// What the dialog shows.
pub struct Review {
    pub paper: bool,
    pub symbol: String,
    pub buy: bool,
    /// "Buy · Limit", or the grid's levels.
    pub what: String,
    pub lots: String,
    pub account: String,
    /// Caption and value, one line each.
    pub details: Vec<(String, String)>,
    pub note: String,
    /// Closing or cancelling instead of sending: its own title and button.
    pub ending: Option<(Message, Message)>,
}

#[derive(Script, ScriptHook, Widget)]
pub struct ReviewDialog {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    view: View,
}

impl Widget for ReviewDialog {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        self.view.handle_event(cx, event, scope);
        let Event::Actions(actions) = event else {
            return;
        };
        for id in [ids!(close), ids!(cancel)] {
            if self.view.zt_button(cx, id).clicked(actions) {
                self.view.modal(cx, ids!(modal)).close(cx);
            }
        }
        if self.view.zt_button(cx, ids!(confirm)).clicked(actions) {
            self.view.modal(cx, ids!(modal)).close(cx);
            cx.widget_action(self.widget_uid(), ReviewAction::Confirm);
        }
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        self.view.draw_walk(cx, scope, walk)
    }
}

impl ReviewDialogRef {
    pub fn open(&self, cx: &mut Cx, review: Review, locale: Locale) {
        let Some(dialog) = self.borrow() else {
            return;
        };
        let text = |message| locale.text(message);
        let view = &dialog.view;
        let title = match review.paper {
            true => Message::TradeReviewPaper,
            false => Message::TradeReviewLive,
        };
        let title = review.ending.map_or(title, |(title, _)| title);
        view.zt_label(cx, ids!(title)).set_text(cx, text(title));
        let look = Theme::current(cx).palette();
        let mark = view.zt_button(cx, ids!(mark));
        mark.update(cx, |one| {
            one.icon = if review.buy {
                Icon::ArrowUp
            } else {
                Icon::ArrowDown
            };
            one.tint = Some(if review.buy { look.up } else { look.down });
            one.enabled = true;
        });
        view.zt_label(cx, ids!(symbol)).set_text(cx, &review.symbol);
        view.zt_label(cx, ids!(what)).set_text(cx, &review.what);
        view.zt_label(cx, ids!(lots)).set_text(cx, &review.lots);
        view.zt_label(cx, ids!(unit))
            .set_text(cx, text(Message::TradeLots));
        view.zt_label(cx, ids!(account_caption))
            .set_text(cx, text(Message::TradeReviewTarget));
        view.zt_button(cx, ids!(account))
            .set_text(cx, &review.account);
        for (at, id) in DETAILS.into_iter().enumerate() {
            let row = view.widget(cx, id);
            let line = review.details.get(at);
            row.set_visible(cx, line.is_some());
            if let Some((name, value)) = line {
                row.zt_label(cx, ids!(name)).set_text(cx, name);
                row.zt_label(cx, ids!(value)).set_text(cx, value);
            }
        }
        view.zt_label(cx, ids!(note)).set_text(cx, &review.note);
        view.widget(cx, ids!(note))
            .set_visible(cx, !review.note.is_empty());
        view.zt_button(cx, ids!(cancel))
            .set_text(cx, text(Message::Cancel));
        let confirm = match review.paper {
            true => Message::TradeReviewPlacePaper,
            false => Message::TradeReviewSendLive,
        };
        let confirm = review.ending.map_or(confirm, |(_, button)| button);
        view.zt_button(cx, ids!(confirm))
            .set_text(cx, text(confirm));
        view.modal(cx, ids!(modal)).open(cx);
    }

    pub fn confirmed(&self, actions: &Actions) -> bool {
        actions
            .filter_widget_actions_cast::<ReviewAction>(self.widget_uid())
            .any(|one| one == ReviewAction::Confirm)
    }
}
