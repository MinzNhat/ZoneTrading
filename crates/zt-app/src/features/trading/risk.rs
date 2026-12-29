//! The risk disclosure an MT5 account shows before its first order, as MetaTrader's own
//! terminals do: the whole text, a switch that says it was read and understood, and only then
//! Accept. It is asked again for each MT5 account (server and login) and whenever its version
//! changes; closing, changing and cancelling orders never wait for it.
use crate::i18n::{Locale, Message};
use makepad_widgets::{modal::ModalWidgetExt, *};
use zt_ui::components::{
    ZtButtonWidgetExt, ZtDialogWidgetExt, ZtLabelWidgetExt, ZtSwitchWidgetExt,
};

/// Raised whenever the text changes in substance: every account is asked again.
pub const RISK_VERSION: &str = "2026-12-26";

#[rustfmt::skip]
mod dsl {
    use super::*;
    script_mod! {
        use mod.prelude.widgets_internal.*
        use mod.widgets.*

        mod.widgets.RiskDialogBase = #(RiskDialog::register_widget(vm))
        mod.widgets.RiskDialog = set_type_default() do mod.widgets.RiskDialogBase{
            width: Fit height: Fit
            modal := ZtModal{
                bg_view.draw_bg.color: #00000077
                content := ZtDialog{
                    wide: 480 tall: 600
                    flow: Overlay
                    View{
                        width: Fill height: Fill
                        flow: Down
                        View{
                            width: Fill height: 42
                            flow: Right
                            padding: Inset{left: 14 right: 8}
                            align: Align{x: 0.0 y: 0.5}
                            title := ZtLabel{ width: Fill size: 12 weight: Weight.Semibold }
                            close := ZtIconButton{ icon: IconName.Close radius: 5 tone: Tone.Muted }
                        }
                        View{
                            width: Fill height: Fill
                            flow: Down spacing: 10
                            padding: Inset{left: 14 right: 14 bottom: 12}
                            account := ZtLabel{ width: Fill size: 11 weight: Weight.Medium wrap: true }
                            ZtPanel{
                                width: Fill height: Fill
                                surface: Surface.Field
                                radius: 6
                                ScrollYView{
                                    width: Fill height: Fill
                                    flow: Down
                                    View{
                                        width: Fill height: Fit
                                        padding: Inset{left: 12 right: 12 top: 10 bottom: 10}
                                        body := ZtLabel{ width: Fill size: 11 wrap: true }
                                    }
                                }
                            }
                            View{
                                width: Fill height: Fit
                                flow: Right spacing: 10
                                align: Align{x: 0.0 y: 0.5}
                                agree := ZtSwitch{}
                                agree_text := ZtLabel{ width: Fill size: 11 wrap: true }
                            }
                        }
                        ZtPanel{
                            width: Fill height: 46
                            flow: Right spacing: 6
                            padding: Inset{left: 14 right: 14}
                            align: Align{x: 1.0 y: 0.5}
                            edges: Inset{top: 1}
                            decline := ZtButton{ height: 30 radius: 5 padding_x: 12 weight: Weight.Regular }
                            accept := ZtButton{ height: 30 radius: 5 padding_x: 14 variant: ButtonVariant.Primary enabled: false }
                        }
                    }
                }
            }
        }
    }
}
use dsl::script_mod as risk_script_mod;

pub fn script_mod(vm: &mut ScriptVm) {
    risk_script_mod(vm);
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum RiskAction {
    Accepted,
    Declined,
    #[default]
    None,
}

#[derive(Script, ScriptHook, Widget)]
pub struct RiskDialog {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    view: View,
    #[rust]
    agreed: bool,
}

impl Widget for RiskDialog {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        self.view.handle_event(cx, event, scope);
        let Event::Actions(actions) = event else {
            return;
        };
        if let Some(on) = self.view.zt_switch(cx, ids!(agree)).changed(actions) {
            self.agreed = on;
            self.view
                .zt_button(cx, ids!(accept))
                .update(cx, |one| one.enabled = on);
        }
        for id in [ids!(close), ids!(decline)] {
            if self.view.zt_button(cx, id).clicked(actions) {
                self.view.modal(cx, ids!(modal)).close(cx);
                cx.widget_action(self.widget_uid(), RiskAction::Declined);
            }
        }
        if self.agreed && self.view.zt_button(cx, ids!(accept)).clicked(actions) {
            self.view.modal(cx, ids!(modal)).close(cx);
            cx.widget_action(self.widget_uid(), RiskAction::Accepted);
        }
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        self.view.draw_walk(cx, scope, walk)
    }
}

impl RiskDialogRef {
    /// Shows the disclosure for `account` ("server · login", and whether it is real money).
    pub fn open(&self, cx: &mut Cx, account: &str, real: bool, locale: Locale) {
        let Some(mut dialog) = self.borrow_mut() else {
            return;
        };
        dialog.agreed = false;
        let text = |message| locale.text(message);
        let view = &dialog.view;
        view.zt_label(cx, ids!(title))
            .set_text(cx, text(Message::RiskTitle));
        let kind = text(if real {
            Message::RiskRealAccount
        } else {
            Message::RiskDemoAccount
        });
        view.zt_label(cx, ids!(account))
            .set_text(cx, &format!("{account} · {kind}"));
        view.zt_label(cx, ids!(body))
            .set_text(cx, text(Message::RiskBody));
        view.zt_switch(cx, ids!(agree)).show(cx, false, "");
        view.zt_label(cx, ids!(agree_text))
            .set_text(cx, text(Message::RiskAgree));
        view.zt_button(cx, ids!(decline))
            .set_text(cx, text(Message::RiskDecline));
        let accept = view.zt_button(cx, ids!(accept));
        accept.set_text(cx, text(Message::RiskAccept));
        accept.update(cx, |one| one.enabled = false);
        view.zt_dialog(cx, ids!(content)).reset();
        view.modal(cx, ids!(modal)).open(cx);
    }

    /// `Some(true)` once accepted, `Some(false)` once declined or closed.
    pub fn answered(&self, actions: &Actions) -> Option<bool> {
        actions
            .filter_widget_actions_cast::<RiskAction>(self.widget_uid())
            .find_map(|one| match one {
                RiskAction::Accepted => Some(true),
                RiskAction::Declined => Some(false),
                RiskAction::None => None,
            })
    }
}
