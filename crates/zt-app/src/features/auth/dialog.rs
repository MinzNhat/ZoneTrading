//! The sign-in dialog, which also creates accounts where Core allows it.
use crate::i18n::{Locale, Message};
use makepad_widgets::{modal::ModalWidgetExt, text_input::TextInputAction, *};
use zt_application::auth::{Entry, Policy};
use zt_ui::components::{Icon, ZtButtonWidgetExt, ZtInputWidgetExt, ZtPanel, ZtSwitchWidgetExt};

const WIDTH: f64 = 340.0;
/// Room left free beside the dialog on a narrow screen.
const MARGIN: f64 = 16.0;

#[rustfmt::skip]
mod dsl {
    use super::*;
    script_mod! {
        use mod.prelude.widgets_internal.*
        use mod.widgets.*

        let Entry = ZtField{
            height: 34
            radius: 5
            surface: Surface.Field
        }
        let Label = ZtLabel{ margin: Inset{top: 12 bottom: 5} }

        mod.widgets.LoginDialogBase = #(LoginDialog::register_widget(vm))
        mod.widgets.LoginDialog = set_type_default() do mod.widgets.LoginDialogBase{
            width: Fit height: Fit
            // Not BlurModal: it leaves white specks where thin chart lines are behind it.
            modal := ZtModal{
                bg_view.draw_bg.color: #000000a6
                content := ZtPanel{
                    width: 340
                    flow: Overlay
                    surface: Surface.Card
                    edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                    radius: 12
                    View{
                        width: Fill height: Fit
                        flow: Down
                        padding: Inset{top: 22 right: 18 bottom: 14 left: 18}
                        View{
                            width: Fill height: Fit
                            flow: Down spacing: 12
                            margin: Inset{bottom: 8}
                            align: Align{x: 0.5 y: 0.0}
                            ZtPanel{
                                width: 48 height: 48
                                align: Align{x: 0.5 y: 0.5}
                                surface: Surface.Field
                                edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                                radius: 12
                                logo_dark := Image{ width: 34 height: 34 fit: ImageFit.Stretch src: crate_resource("self:resources/logo-dark.png") }
                                logo_light := Image{ visible: false width: 34 height: 34 fit: ImageFit.Stretch src: crate_resource("self:resources/logo-light.png") }
                            }
                            title := ZtLabel{ width: Fill size: 19 weight: Weight.Semibold justify: 0.5 }
                        }
                        email_label := Label{}
                        email := Entry{ icon.icon: IconName.Mail }
                        password_label := Label{}
                        password := Entry{
                            padding: Inset{left: 10 right: 4}
                            icon.icon: IconName.Lock
                            input.is_password: true
                            reveal := ZtIconButton{
                                width: 26 height: 26
                                icon: IconName.Eye
                                icon_stroke: 1.7
                                tone: Tone.Muted
                                radius: 5
                            }
                        }
                        hint := ZtLabel{ visible: false width: Fill margin: Inset{top: 5} size: 10 tone: Tone.Muted }
                        login_fields_slot := HostLoginFieldsSlot {}
                        terms_row := View{
                            visible: false
                            width: Fill height: Fit
                            margin: Inset{top: 12}
                            flow: Right spacing: 10
                            align: Align{x: 0.0 y: 0.5}
                            terms := ZtSwitch{}
                            View{
                                width: Fill height: Fit
                                flow: Right{wrap: true}
                                align: Align{x: 0.0 y: 0.5}
                                terms_text := ZtLabel{ height: 20 size: 11 tone: Tone.Muted }
                                terms_link := ZtButton{ height: 20 padding_x: 3 size: 11 tone: Tone.AccentText touch_margin: Inset{top: 6 bottom: 6 left: 2 right: 2} }
                            }
                        }
                        error_box := ZtPanel{
                            visible: false
                            width: Fill height: Fit
                            margin: Inset{top: 12}
                            padding: Inset{top: 7 right: 9 bottom: 7 left: 9}
                            surface: Surface.Error
                            edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                            radius: 5
                            error := ZtLabel{ width: Fill tone: Tone.Error wrap: true }
                        }
                        submit := ZtButton{
                            width: Fill height: 36
                            margin: Inset{top: 16}
                            variant: ButtonVariant.Primary
                            size: 12
                            gap: 7
                            icon_end: IconName.ArrowRight
                            icon_end_size: 14
                            icon_stroke: 1.7
                            spread: false
                        }
                        login_extra_slot := HostLoginExtraSlot {}
                        footer := View{
                            visible: false
                            width: Fill height: Fit
                            flow: Down
                            ZtPanel{ width: Fill height: 1 margin: Inset{top: 16 bottom: 8} edges: Inset{top: 1} }
                            View{
                                width: Fill height: 26
                                flow: Right spacing: 2
                                align: Align{x: 0.5 y: 0.5}
                                footer_text := ZtLabel{ height: 22 size: 11 tone: Tone.Muted }
                                mode := ZtButton{ height: 22 padding_x: 5 size: 11 tone: Tone.AccentText touch_margin: Inset{top: 8 bottom: 8 left: 4 right: 4} }
                            }
                        }
                    }
                    View{
                        width: Fill height: Fit
                        padding: 8
                        align: Align{x: 1.0 y: 0.0}
                        close := ZtIconButton{ width: 26 height: 26 icon: IconName.Close radius: 5 tone: Tone.Muted touch_margin: Inset{top: 8 bottom: 8 left: 8 right: 8} }
                    }
                }
            }
        }
    }
}
use dsl::script_mod as dialog_script_mod;

pub fn script_mod(vm: &mut ScriptVm) {
    dialog_script_mod(vm);
}

#[derive(Clone, Default, PartialEq)]
pub enum LoginAction {
    Submit {
        entry: Entry,
        email: String,
        password: String,
        /// The host's terms are accepted (needed for a new account).
        terms: bool,
    },
    /// The dialog's mode, email, or terms switch changed (for plugin login slots).
    StateChanged(crate::plugin::LoginSlotState),
    /// Open the host's terms of use.
    Terms,
    /// The dialog was closed, also while it was waiting for an answer.
    Closed,
    #[default]
    None,
}

/// Never shows what was typed.
impl std::fmt::Debug for LoginAction {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(match self {
            Self::Submit { .. } => "Submit",
            Self::StateChanged(_) => "StateChanged",
            Self::Terms => "Terms",
            Self::Closed => "Closed",
            Self::None => "None",
        })
    }
}

#[derive(Script, ScriptHook, Widget)]
pub struct LoginDialog {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    view: View,
    #[rust]
    entry: Entry,
    #[rust]
    locale: Locale,
    #[rust]
    policy: Policy,
    #[rust]
    error: Option<Message>,
    #[rust]
    server: String,
    #[rust]
    busy: bool,
    #[rust]
    revealed: bool,
    /// The terms switch of a new account.
    #[rust]
    terms: bool,
    /// Opened and not drawn yet: the modal takes the keyboard in its first draw, so the email
    /// field can only take it afterwards.
    #[rust]
    opening: bool,
    #[rust]
    focus_next: NextFrame,
}

impl LoginDialog {
    fn slot_state(&self, cx: &Cx) -> crate::plugin::LoginSlotState {
        crate::plugin::LoginSlotState {
            register: self.entry == Entry::Register,
            email: self.typed(cx).0.trim().to_string(),
            terms_accepted: self.terms,
            locale: self.locale,
        }
    }

    fn emit_state(&self, cx: &mut Cx) {
        cx.widget_action(
            self.widget_uid(),
            LoginAction::StateChanged(self.slot_state(cx)),
        );
    }

    fn refresh(&mut self, cx: &mut Cx) {
        let text = |message| self.locale.text(message);
        let register = self.entry == Entry::Register;
        let passwords = self.policy.password_sign_in;
        let (title, question, other) = if register {
            (
                Message::CreateAccount,
                Message::HaveAccount,
                Message::SignIn,
            )
        } else {
            (
                Message::SignIn,
                Message::NeedAccount,
                Message::CreateAccount,
            )
        };
        let hint =
            text(Message::PasswordHint).replace("{}", &self.policy.password_min_length.to_string());
        let error = self
            .error
            .map(|message| self.locale.connection_problem(message, &self.server))
            .unwrap_or_default();
        for (id, value) in [
            (ids!(title), text(title)),
            (ids!(email_label), text(Message::Email)),
            (ids!(password_label), text(Message::Password)),
            (ids!(hint), hint.as_str()),
            (ids!(error), error.as_str()),
            (ids!(footer_text), text(question)),
            (ids!(terms_text), text(Message::AcceptTerms)),
            (ids!(terms_link), text(Message::TermsOfUse)),
        ] {
            self.view.widget(cx, id).set_text(cx, value);
        }
        for (id, visible) in [
            (ids!(email_label), passwords),
            (ids!(email), passwords),
            (ids!(password_label), passwords),
            (ids!(password), passwords),
            (ids!(hint), register && passwords),
            (ids!(terms_row), register && passwords),
            (ids!(error_box), self.error.is_some()),
            (ids!(submit), passwords),
            (ids!(footer), self.policy.registration_enabled && passwords),
        ] {
            self.view.widget(cx, id).set_visible(cx, visible);
        }
        self.view
            .zt_switch(cx, ids!(terms))
            .show(cx, self.terms, text(Message::TermsOfUse));
        self.view
            .zt_input(cx, ids!(email.input))
            .set_placeholder(cx, "you@example.com");
        self.view
            .zt_input(cx, ids!(password.input))
            .set_secret(cx, !self.revealed);
        let reveal = self.view.zt_button(cx, ids!(reveal));
        let (icon, tooltip) = if self.revealed {
            (Icon::EyeOff, Message::HidePassword)
        } else {
            (Icon::Eye, Message::ShowPassword)
        };
        reveal.update(cx, |button| button.icon = icon);
        reveal.set_tooltip(cx, text(tooltip));
        let close = self.view.zt_button(cx, ids!(close));
        close.set_tooltip(cx, text(Message::CloseDialog));

        let submit = self.view.zt_button(cx, ids!(submit));
        submit.set_text(cx, text(if self.busy { Message::SigningIn } else { title }));
        let ready = !self.busy && self.complete(cx);
        let arrow = if self.busy {
            Icon::None
        } else {
            Icon::ArrowRight
        };
        submit.update(cx, |button| {
            button.enabled = ready;
            button.icon_end = arrow;
        });
        let busy = self.busy;
        let mode = self.view.zt_button(cx, ids!(mode));
        mode.set_text(cx, text(other));
        mode.update(cx, |button| button.enabled = !busy);
        self.view.redraw(cx);
    }

    fn typed(&self, cx: &Cx) -> (String, String) {
        let email = self.view.widget(cx, ids!(email.input)).text();
        let password = self.view.widget(cx, ids!(password.input)).text();
        (email, password)
    }

    fn complete(&self, cx: &Cx) -> bool {
        let (email, password) = self.typed(cx);
        let entry = self.entry;
        entry
            .body(&email, &password, self.terms, &self.policy)
            .is_some()
    }

    fn submit(&mut self, cx: &mut Cx) {
        if self.busy || !self.complete(cx) {
            return;
        }
        self.busy = true;
        self.error = None;
        let (email, password) = self.typed(cx);
        let entry = self.entry;
        let action = LoginAction::Submit {
            entry,
            email,
            password,
            terms: self.terms,
        };
        cx.widget_action(self.widget_uid(), action);
        self.refresh(cx);
    }

    /// A password never stays in a closed dialog.
    fn forget(&mut self, cx: &mut Cx) {
        self.view
            .zt_input(cx, ids!(password.input))
            .clear_secret(cx);
        self.busy = false;
        self.error = None;
        self.revealed = false;
        self.terms = false;
        self.entry = Entry::SignIn;
        self.refresh(cx);
    }

    fn close(&mut self, cx: &mut Cx) {
        self.view.modal(cx, ids!(modal)).close(cx);
        self.forget(cx);
        cx.widget_action(self.widget_uid(), LoginAction::Closed);
    }

    fn handle_inputs(&mut self, cx: &mut Cx, actions: &Actions) {
        let email = self.view.zt_input(cx, ids!(email.input));
        let password = self.view.zt_input(cx, ids!(password.input));
        for (input, next) in [(&email, Some(&password)), (&password, None)] {
            for action in actions.filter_widget_actions_cast::<TextInputAction>(input.widget_uid())
            {
                match action {
                    TextInputAction::Changed(_) => {
                        self.error = None;
                        self.refresh(cx);
                        self.emit_state(cx);
                    }
                    TextInputAction::Returned(..) if self.complete(cx) => self.submit(cx),
                    TextInputAction::Returned(..) => {
                        if let Some(next) = next {
                            next.focus(cx);
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}

impl Widget for LoginDialog {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        self.view.handle_event(cx, event, scope);
        if self.focus_next.is_event(event).is_some() {
            self.view.zt_input(cx, ids!(email.input)).edit(cx);
        }
        let Event::Actions(actions) = event else {
            return;
        };
        if self.view.modal(cx, ids!(modal)).dismissed(actions) {
            self.forget(cx);
            cx.widget_action(self.widget_uid(), LoginAction::Closed);
            return;
        }
        self.handle_inputs(cx, actions);
        if self.view.zt_button(cx, ids!(close)).clicked(actions) {
            self.close(cx);
        }
        if self.view.zt_button(cx, ids!(submit)).clicked(actions) {
            self.submit(cx);
        }
        if let Some(on) = self.view.zt_switch(cx, ids!(terms)).changed(actions) {
            self.terms = on;
            self.error = None;
            self.refresh(cx);
            self.emit_state(cx);
        }
        if self.view.zt_button(cx, ids!(terms_link)).clicked(actions) {
            cx.widget_action(self.widget_uid(), LoginAction::Terms);
        }
        if self.view.zt_button(cx, ids!(reveal)).clicked(actions) {
            self.revealed = !self.revealed;
            self.refresh(cx);
        }
        if self.view.zt_button(cx, ids!(mode)).clicked(actions) {
            self.entry = match self.entry {
                Entry::SignIn => Entry::Register,
                Entry::Register => Entry::SignIn,
            };
            self.revealed = false;
            self.error = None;
            self.refresh(cx);
            self.emit_state(cx);
        }
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        let width = (cx.current_pass_size().x - MARGIN).min(WIDTH);
        let panel = self.view.widget(cx, ids!(content));
        if let Some(mut panel) = panel.borrow_mut::<ZtPanel>() {
            panel.set_width(width);
        }
        self.view.draw_walk_all(cx, scope, walk);
        if std::mem::take(&mut self.opening) {
            self.focus_next = cx.new_next_frame();
        }
        DrawStep::done()
    }
}

impl LoginDialogRef {
    /// Current state of the dialog's mode, email, terms switch, and locale for plugin slots.
    pub fn slot_state(&self, cx: &Cx) -> crate::plugin::LoginSlotState {
        self.borrow()
            .map(|dialog| dialog.slot_state(cx))
            .unwrap_or(crate::plugin::LoginSlotState {
                register: false,
                email: String::new(),
                terms_accepted: false,
                locale: Locale::Vi,
            })
    }

    pub fn open(&self, cx: &mut Cx) {
        if let Some(mut dialog) = self.borrow_mut() {
            dialog.forget(cx);
            dialog.view.modal(cx, ids!(modal)).open(cx);
            // A phone would cover the dialog with its keyboard before it was read.
            if !cfg!(target_os = "android") && dialog.policy.password_sign_in {
                dialog.opening = true;
            }
            dialog.emit_state(cx);
        }
    }

    /// Closes after a successful sign-in.
    pub fn finish(&self, cx: &mut Cx) {
        if let Some(mut dialog) = self.borrow_mut() {
            dialog.view.modal(cx, ids!(modal)).close(cx);
            dialog.forget(cx);
        }
    }

    pub fn is_open(&self, cx: &mut Cx) -> bool {
        self.borrow_mut()
            .is_some_and(|dialog| dialog.view.modal(cx, ids!(modal)).is_open())
    }

    /// Opens the dialog unless it already is.
    pub fn ensure_open(&self, cx: &mut Cx) {
        if !self.is_open(cx) {
            self.open(cx);
        }
    }

    pub fn show_raw_error(&self, cx: &mut Cx, text: &str) {
        if let Some(mut dialog) = self.borrow_mut() {
            dialog.busy = false;
            dialog.error = None;
            dialog
                .view
                .widget(cx, ids!(error_box))
                .set_visible(cx, !text.is_empty());
            dialog.view.widget(cx, ids!(error)).set_text(cx, text);
            dialog.redraw(cx);
        }
    }

    pub fn show_error(&self, cx: &mut Cx, error: Message, server: String) {
        if let Some(mut dialog) = self.borrow_mut() {
            dialog.busy = false;
            dialog.error = Some(error);
            dialog.server = server;
            dialog.refresh(cx);
            // Most often it is the password that has to be typed again.
            let password = dialog.view.zt_input(cx, ids!(password.input));
            password.edit(cx);
        }
    }

    pub fn show(&self, cx: &mut Cx, locale: Locale, dark: bool, policy: &Policy) {
        if let Some(mut dialog) = self.borrow_mut() {
            dialog.locale = locale;
            dialog.policy = policy.clone();
            if !policy.registration_enabled {
                dialog.entry = Entry::SignIn;
            }
            dialog.view.image(cx, ids!(logo_dark)).set_visible(cx, dark);
            dialog
                .view
                .image(cx, ids!(logo_light))
                .set_visible(cx, !dark);
            dialog.refresh(cx);
        }
    }

    pub fn actions(&self, actions: &Actions) -> Vec<LoginAction> {
        actions
            .filter_widget_actions_cast::<LoginAction>(self.widget_uid())
            .filter(|action| *action != LoginAction::None)
            .collect()
    }
}
