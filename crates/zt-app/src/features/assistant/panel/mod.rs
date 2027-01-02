//! Zoni AI's floating panel: dragged by its head anywhere over the app, shrunk to a pill that
//! keeps the chat, and never closed by a press elsewhere. A plan of changes waits in a card
//! with its own buttons; the settings page holds the provider, key and model.
use super::words::{text, tour_steps, Word};
use crate::i18n::{Locale, Message};
use makepad_widgets::{
    overlay_motion::OverlayMotion,
    text_input::TextInputAction,
    tip::{TipAction, TipPlace, TipRequest},
    *,
};
use zt_assistant::Provider;
use zt_ui::components::{
    ChatBubble, GuideAction, GuideStep, GuideWords, Icon, MenuEntry, MenuItem, Mood, Tone,
    Trailing, ZtButtonWidgetExt, ZtChatWidgetExt, ZtChoice, ZtGuideWidgetExt,
    ZtImageViewerWidgetExt, ZtInputWidgetRefExt, ZtLabelWidgetExt, ZtMenuWidgetExt, ZtPanel,
    ZtStripWidgetExt, ZtSwitchWidgetExt, ZtZoniWidgetExt,
};

mod show;

#[rustfmt::skip]
mod dsl {
    use super::*;
    script_mod! {
        use mod.prelude.widgets_internal.*
        use mod.widgets.*

        let Caption = ZtLabel{ width: Fill size: 11 tone: Tone.Muted }
        let Head = ZtIconButton{ width: 24 height: 24 radius: 5 tone: Tone.Muted icon_size: 13 }
        let Suggest = ZtButton{ width: Fill height: 30 radius: 8 padding_x: 10 size: 11 weight: Weight.Regular variant: ButtonVariant.Outline justify: 0.0 icon: IconName.Zap icon_size: 12 }

        mod.widgets.AssistantPanelBase = #(AssistantPanel::register_widget(vm))
        mod.widgets.AssistantPanel = set_type_default() do mod.widgets.AssistantPanelBase{
            visible: false
            width: Fit height: Fit
            flow: Right
            align: Align{y: 0.5}
            card := ZtPanel{
                width: 372 height: 540
                flow: Down
                surface: Surface.Card
                edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                radius: 8
                head := ZtPanel{
                    width: Fill height: 33
                    flow: Right spacing: 0
                    padding: Inset{left: 5 right: 5}
                    align: Align{x: 0.0 y: 0.5}
                    surface: Surface.Clear
                    back := Head{ visible: false icon: IconName.ChevronLeft margin: Inset{right: 4} }
                    grip := View{
                        width: Fill height: Fill
                        flow: Right spacing: 8
                        align: Align{x: 0.0 y: 0.5}
                        avatar := ZtZoni{ width: 20 height: 20 }
                        title := ZtLabel{ width: Fit size: 12 weight: Weight.Medium }
                        badge := ZtPanel{
                            width: Fit height: 17
                            padding: Inset{left: 6 right: 6}
                            align: Align{x: 0.5 y: 0.5}
                            surface: Surface.Field
                            edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                            radius: 4
                            flow: Right spacing: 4
                            badge_dot := ZtLabel{ visible: false width: Fit size: 7 tone: Tone.Muted text: "●" }
                            badge_text := ZtLabel{ width: Fit size: 9.5 tone: Tone.Muted }
                        }
                    }
                    new_chat := Head{ icon: IconName.RotateCcw }
                    guide := Head{ icon: IconName.Help }
                    settings := Head{ icon: IconName.Settings }
                    minimize := Head{ icon: IconName.Minus }
                    close := Head{ icon: IconName.Close }
                }
                chat_page := ZtPanel{
                    width: Fill height: Fill
                    flow: Down
                    edges: Inset{top: 1}
                    body := ZtPanel{
                        width: Fill height: 440
                        chat_scroll := ScrollYView{
                            width: Fill height: Fill
                            flow: Down
                            fitted := View{
                                width: Fill height: Fit
                                flow: Down spacing: 10
                                padding: Inset{top: 12 right: 10 bottom: 12 left: 10}
                                hello := ZtPanel{
                                    width: Fill height: Fit
                                    flow: Down spacing: 8
                                    padding: 10
                                    surface: Surface.Field
                                    edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                                    radius: 10
                                    hello_text := ZtLabel{ width: Fill wrap: true size: 11.5 }
                                    suggest_3 := Suggest{}
                                    suggest_4 := Suggest{ icon: IconName.Code }
                                }
                                chat := ZtChat{ flat: true }
                                thinking := View{
                                    visible: false
                                    width: Fill height: 22
                                    flow: Right spacing: 6
                                    align: Align{x: 0.0 y: 0.5}
                                    ZtIcon{ icon: IconName.Bolt width: 13 height: 13 tone: Tone.AccentText }
                                    thinking_text := ZtLabel{ width: Fill size: 11 tone: Tone.Muted }
                                }
                                plan := ZtPanel{
                                    visible: false
                                    width: Fill height: Fit
                                    flow: Down spacing: 8
                                    padding: 10

                                    surface: Surface.Chosen
                                    edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                                    radius: 10
                                    View{
                                        width: Fill height: Fit
                                        flow: Right spacing: 6
                                        align: Align{x: 0.0 y: 0.5}
                                        ZtIcon{ icon: IconName.Bolt width: 14 height: 14 tone: Tone.AccentText }
                                        plan_title := ZtLabel{ width: Fill size: 12 weight: Weight.Medium }
                                    }
                                    plan_steps := View{
                                        width: Fill height: Fit
                                        flow: Down spacing: 3
                                        steps_text := ZtLabel{ width: Fill wrap: true size: 11.5 }
                                    }
                                    View{
                                        width: Fill height: Fit
                                        flow: Right spacing: 8
                                        align: Align{x: 0.0 y: 0.5}
                                        allow := ZtSwitch{}
                                        allow_text := ZtLabel{ width: Fill wrap: true size: 11 tone: Tone.Muted }
                                    }
                                    View{
                                        width: Fill height: 30
                                        flow: Right spacing: 6
                                        align: Align{x: 1.0 y: 0.5}
                                        skip := ZtButton{ height: 28 radius: 6 padding_x: 12 weight: Weight.Regular variant: ButtonVariant.Ghost }
                                        run := ZtButton{ height: 28 radius: 6 padding_x: 14 variant: ButtonVariant.Primary icon: IconName.Check icon_size: 13 }
                                    }
                                }
                                failure := ZtLabel{ visible: false width: Fill wrap: true size: 11 tone: Tone.Error }
                            }
                        }
                    }
                    composer := View{
                        width: Fill height: Fit
                        flow: Down
                        padding: Inset{top: 2 right: 6 bottom: 6 left: 6}
                        box := ZtPanel{
                        width: Fill height: Fit
                        flow: Down spacing: 0
                        padding: Inset{top: 4 right: 5 bottom: 5 left: 5}
                        surface: Surface.Field
                        edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                        radius: 9
                        attachments := View{
                            visible: false
                            width: Fill height: 24
                            flow: Right spacing: 6
                            align: Align{x: 0.0 y: 0.5}
                            ZtIcon{ icon: IconName.Upload width: 13 height: 13 tone: Tone.AccentText }
                            attached_text := ZtLabel{ width: Fill size: 11 }
                            detach := ZtButton{ height: 22 radius: 4 padding_x: 6 size: 10.5 weight: Weight.Regular variant: ButtonVariant.Ghost icon: IconName.Close icon_size: 11 }
                        }
                        message_scroll := ScrollYView{
                            width: Fill height: 30
                            flow: Down
                            message := ZtField{ width: Fill height: Fit padding: Inset{left: 6 right: 6 top: 6 bottom: 6} surface: Surface.Clear edges: Inset{} spacing: 0 icon.visible: false input.is_multiline: true input.wrap_empty_text: true input.submit_on_enter: true input.keep_focus_on_submit: true input.contain_scroll: true }
                        }
                        View{
                            width: Fill height: 28
                            flow: Right spacing: 4
                            align: Align{x: 0.0 y: 0.5}
                            attach := ZtIconButton{ width: 28 height: 28 icon: IconName.Plus radius: 6 tone: Tone.Muted icon_size: 15 }
                            // On or off by a press; lit while the agent's changes skip the
                            // pointer. Only the person changes it.
                            skip_motion := ZtButton{ width: Fit height: 26 radius: 6 padding_x: 8 gap: 5 size: 10.5 variant: ButtonVariant.Ghost tone: Tone.Muted icon: IconName.Zap icon_size: 12 }
                            View{ width: Fill height: Fill }
                            quick_model := ZtSearchSelect{
                                trigger_button.width: Fit
                                trigger_button.height: 26
                                trigger_button.size: 10.5
                                trigger_button.variant: ButtonVariant.Ghost
                                content.width: 300
                            }
                            send := ZtButton{ width: 28 height: 28 padding_x: 0 radius: 14 justify: 0.5 variant: ButtonVariant.Primary icon: IconName.ArrowUp icon_size: 15 icon_stroke: 2.2 }
                        }
                        }
                    }
                }
                settings_page := ZtPanel{
                    visible: false
                    width: Fill height: Fill
                    flow: Down
                    edges: Inset{top: 1}
                    View{
                        width: Fill height: Fit
                        padding: Inset{top: 10 right: 12 bottom: 6 left: 12}
                        settings_tabs := ZtStrip{ height: 28 size: 11 }
                    }
                    ScrollYView{
                        width: Fill height: Fill
                        flow: Down
                        tab_api_key := View{
                            width: Fill height: Fit
                            flow: Down spacing: 12
                            padding: Inset{top: 6 right: 12 bottom: 12 left: 12}
                            View{
                                width: Fill height: Fit
                                flow: Down spacing: 6
                                provider_caption := Caption{}
                                providers := ZtStrip{ height: 28 size: 11 }
                            }
                            View{
                                width: Fill height: Fit
                                flow: Down spacing: 6
                                key_caption := Caption{}
                                View{
                                    width: Fill height: 30
                                    flow: Right spacing: 6
                                    key := ZtField{ width: Fill height: 30 radius: 6 surface: Surface.Field spacing: 0 icon.visible: false }
                                    get_key := ZtButton{ height: 30 radius: 6 padding_x: 10 size: 11 weight: Weight.Regular variant: ButtonVariant.Outline icon: IconName.PopOut icon_size: 12 }
                                    remove_key := ZtButton{ width: 30 height: 30 padding_x: 0 radius: 6 justify: 0.5 variant: ButtonVariant.Outline tone: Tone.Error icon: IconName.Trash icon_size: 13 }
                                }
                            }
                            View{
                                width: Fill height: Fit
                                flow: Down spacing: 6
                                model_caption := Caption{}
                                model := ZtSearchSelect{ width: Fill trigger_button.width: Fill trigger_button.height: 30 content.width: 320 }
                                model_note := ZtLabel{ visible: false width: Fill size: 10.5 tone: Tone.Muted }
                            }
                            View{
                                width: Fill height: Fit
                                flow: Right spacing: 10
                                align: Align{x: 0.0 y: 0.5}
                                remember := ZtSwitch{}
                                View{
                                    width: Fill height: Fit
                                    flow: Down spacing: 2
                                    remember_text := ZtLabel{ width: Fill wrap: true size: 11 }
                                    remember_sub := ZtLabel{ width: Fill wrap: true size: 10.5 tone: Tone.Muted }
                                }
                            }
                            warning_box := ZtPanel{
                                width: Fill height: Fit
                                padding: 8
                                surface: Surface.Field
                                edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                                radius: 6
                                warning_text := ZtLabel{ width: Fill wrap: true size: 10.5 tone: Tone.Muted }
                            }
                        }
                        tab_mcp := View{
                            visible: false
                            width: Fill height: Fit
                            flow: Down spacing: 12
                            padding: Inset{top: 6 right: 12 bottom: 12 left: 12}
                            mcp_note := ZtLabel{ width: Fill wrap: true size: 11 tone: Tone.Muted }
                            mcp_url := ZtPanel{
                                width: Fill height: Fit
                                padding: Inset{top: 6 right: 6 bottom: 6 left: 8}
                                flow: Right spacing: 6
                                align: Align{x: 0.0 y: 0.5}
                                surface: Surface.Field
                                edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                                radius: 6
                                mcp_url_text := ZtLabel{ width: Fill wrap: true size: 10.5 }
                                mcp_copy := ZtButton{ width: 26 height: 26 padding_x: 0 radius: 5 justify: 0.5 variant: ButtonVariant.Ghost icon: IconName.Copy icon_size: 13 }
                            }
                            mcp_status_row := View{
                                width: Fill height: Fit
                                flow: Right spacing: 6
                                align: Align{x: 0.0 y: 0.5}
                                mcp_status_dot := ZtLabel{ width: Fit size: 8 tone: Tone.Muted text: "●" }
                                mcp_status := ZtLabel{ width: Fill wrap: true size: 11 tone: Tone.Muted }
                            }
                            mcp_row := View{
                                width: Fill height: Fit
                                flow: Down spacing: 8
                                mcp_prompt := ZtButton{ width: Fill height: 30 radius: 6 padding_x: 12 justify: 0.5 size: 11 weight: Weight.Medium variant: ButtonVariant.Primary icon: IconName.Copy icon_size: 12 }
                                View{
                                    width: Fill height: 28
                                    flow: Right spacing: 8
                                    mcp_make := ZtButton{ width: Fill height: 28 radius: 6 padding_x: 10 justify: 0.5 size: 11 weight: Weight.Regular variant: ButtonVariant.Outline icon: IconName.Plus icon_size: 12 }
                                    mcp_off := ZtButton{ width: Fill height: 28 radius: 6 padding_x: 10 justify: 0.5 size: 11 weight: Weight.Regular variant: ButtonVariant.Outline tone: Tone.Error icon: IconName.Trash icon_size: 12 }
                                }
                            }
                            mcp_warning := ZtLabel{ width: Fill wrap: true size: 10.5 tone: Tone.Muted }
                        }
                    }
                }
            }
            // What Zoni is doing, said beside the round Zoni while the chat is folded.
            busy_card := ZtPanel{
                visible: false
                width: Fit height: Fit
                margin: Inset{right: 8}
                padding: Inset{top: 8 right: 12 bottom: 8 left: 12}
                flow: Right spacing: 8
                align: Align{y: 0.5}
                surface: Surface.Card
                edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                radius: 8
                busy_dot := ZtIcon{ icon: IconName.Bolt width: 12 height: 12 tone: Tone.AccentText }
                busy_text := ZtLabel{ width: Fit size: 11 }
            }
            pill := ZtPanel{
                visible: false
                width: 40 height: 40
                flow: Overlay
                align: Align{x: 0.5 y: 0.5}
                surface: Surface.Card
                edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                radius: 20
                pill_grip := View{
                    width: Fill height: Fill
                    align: Align{x: 0.5 y: 0.5}
                    pill_avatar := ZtZoni{ width: 24 height: 24 }
                }
                View{
                    width: Fill height: Fill
                    align: Align{x: 0.5 y: 0.5}
                    pill_stop := ZtButton{
                        visible: false
                        width: 26 height: 26
                        padding_x: 0
                        radius: 13
                        justify: 0.5
                        variant: ButtonVariant.Primary
                        icon: IconName.Square
                        icon_size: 10
                    }
                }
            }
            journal := ZtGuide{}
            lightbox := ZtImageViewer{}
        }
    }
}
use dsl::script_mod as panel_script_mod;

pub fn script_mod(vm: &mut ScriptVm) {
    panel_script_mod(vm);
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum AssistantAction {
    Send(String),
    Stop,
    Run,
    Skip,
    AllowSession(bool),
    Provider(Provider),
    Key(String),
    Remember(bool),
    RemoveKey,
    Model(String),
    NewChat,
    GetKey,
    Close,
    Attach,
    Detach,
    McpMake,
    McpCopy,
    McpPrompt,
    McpOff,
    /// The agent's changes happen at once, or with Zoni's pointer.
    McpQuick(bool),
    #[default]
    None,
}

/// Everything the panel shows.
pub struct PanelState<'a> {
    pub vietnamese: bool,
    pub bubbles: Vec<ChatBubble>,
    pub bubbles_len: usize,
    pub thinking: bool,
    pub running: bool,
    pub plan: Vec<String>,
    pub allow_session: bool,
    pub failure: Option<&'a str>,
    pub provider: Provider,
    pub has_key: bool,
    pub remember: bool,
    pub models: &'a [String],
    pub model: &'a str,
    pub listing: bool,
    /// Pictures waiting for the next question.
    pub attached: usize,
    pub signed_in: bool,
    /// The MCP link to paste, when on.
    pub mcp_url: Option<String>,
    pub mcp_live: bool,
    pub mcp_listening: bool,
    pub mcp_making: bool,
    pub mcp_failed: bool,
    pub mcp_copied: bool,
    pub mcp_prompt_copied: bool,
    /// The link's chat took a message and has not called back yet.
    pub mcp_working: bool,
    /// The link's chat is calling this window.
    pub mcp_on: bool,
    /// The person has an MCP link.
    pub mcp_link: bool,
    /// The agent's changes happen at once, without Zoni's pointer.
    pub mcp_quick: bool,
}

const CARD: DVec2 = DVec2 { x: 372.0, y: 540.0 };
/// The smallest the corner may make the panel.
const MOST_SMALL: DVec2 = DVec2 { x: 320.0, y: 400.0 };
/// How far in from the right and bottom edges a press resizes the card.
const GRAB: f64 = 7.0;
/// …and how far out beyond them.
const GRAB_OUT: f64 = 5.0;
const EDGE: f64 = 8.0;
/// How long it takes to come or go.
const MOTION_MS: f64 = 170.0;

/// Which way a point on a card's right or bottom edge, a little in or out, resizes it.
fn edge_of(card: Rect, point: DVec2) -> Option<DVec2> {
    let (right_x, bottom_y) = (card.pos.x + card.size.x, card.pos.y + card.size.y);
    let within_x = point.x >= card.pos.x && point.x <= right_x + GRAB_OUT;
    let within_y = point.y >= card.pos.y && point.y <= bottom_y + GRAB_OUT;
    let right = within_y && point.x >= right_x - GRAB && point.x <= right_x + GRAB_OUT;
    let bottom = within_x && point.y >= bottom_y - GRAB && point.y <= bottom_y + GRAB_OUT;
    match (right, bottom) {
        (true, true) => Some(dvec2(1.0, 1.0)),
        (true, false) => Some(dvec2(1.0, 0.0)),
        (false, true) => Some(dvec2(0.0, 1.0)),
        _ => None,
    }
}

impl ScriptHook for AssistantPanel {
    fn on_after_new(&mut self, vm: &mut ScriptVm) {
        self.layer = Some(DrawList2d::script_new(vm));
    }
}

#[derive(Script, Widget)]
pub struct AssistantPanel {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    view: View,
    /// Its own layer, so it can fade and grow as it opens, closes or folds.
    #[rust]
    layer: Option<DrawList2d>,
    #[rust]
    motion: OverlayMotion,
    /// Closed, still fading out.
    #[rust]
    leaving: bool,
    /// Folding to the round Zoni (or back) once the fade out ends.
    #[rust]
    folding: Option<bool>,
    /// Where it was last drawn, for the motion's middle.
    #[rust]
    drawn_at: Rect,
    /// The key warning, shown as the app's tooltip on the remember switch.
    #[rust]
    warning: String,
    /// Where the round Zoni sits when folded; at first the bottom right corner.
    #[rust]
    pill_at: Option<DVec2>,
    /// Where the round Zoni is (or would be), so folding shrinks toward it.
    #[rust]
    pill_spot: Rect,
    /// The card is opening out of the round Zoni.
    #[rust]
    from_pill: bool,
    /// The event this panel already handled before the rest of the window, under a dialog.
    #[rust]
    handled_first: Option<u64>,
    /// The card that holds the wheel while the pointer is over it: Makepad gives a scroll to
    /// every area under the pointer, so the chart below would scroll with the chat.
    #[rust]
    wheel_block: Option<Area>,
    #[rust]
    warning_shown: bool,
    /// What Zoni is doing while the panel is folded, said beside the round Zoni.
    #[rust]
    busy: Option<String>,
    /// Where and what the busy note last said; `None` while none is shown.
    #[rust]
    busy_shown: Option<String>,
    /// How wide the busy note was last drawn, so the round Zoni stays where it is.
    #[rust]
    busy_wide: f64,
    /// The top left corner, in window points; `None` until first placed.
    #[rust]
    at: Option<DVec2>,
    #[rust]
    small: bool,
    #[rust]
    on_settings: bool,
    /// Active tab inside settings: 0 = API key, 1 = MCP.
    #[rust]
    settings_tab: usize,
    /// The agent's changes skip Zoni's pointer, as the person chose.
    #[rust]
    mcp_quick: bool,
    #[rust]
    drag: Option<(DVec2, DVec2, bool)>,
    #[rust]
    models: Vec<String>,
    #[rust]
    vietnamese: bool,
    #[rust]
    size: DVec2,
    /// Lay the card out again on the next draw, at the same size.
    #[rust]
    relayout: bool,
    /// The person opened the folded chat while Zoni works (to watch or stop it): steps do
    /// not fold it again until they minimize it themselves or the run is over.
    #[rust]
    kept_open: bool,
    /// The size the person dragged the corner to.
    #[rust]
    chosen: Option<DVec2>,
    #[rust]
    resizing: Option<(DVec2, DVec2, DVec2)>,
    #[rust]
    attached: usize,
    #[rust]
    composer: f64,
    /// What the measured layout left over below the composer, given back to the chat.
    #[rust]
    slack: f64,
    /// What the chat showed last time, to follow new messages to the bottom.
    #[rust]
    seen: (usize, bool, bool, bool),
    /// Whether new chat messages should automatically scroll to the bottom.
    /// Pauses as soon as the user scrolls up manually; resumes at the bottom or on send.
    #[rust(true)]
    follow_bottom: bool,
    /// Remaining visible layout frames to pin `chat_scroll` to the bottom after new content.
    #[rust]
    to_bottom_frames: u8,
    #[rust]
    busy_now: bool,
    #[rust]
    pill_hovered: bool,
}

impl AssistantPanel {
    fn say(&self, word: Word) -> &'static str {
        text(word, self.vietnamese)
    }

    /// Current vertical scroll offset of the chat transcript (`chat_scroll`).
    fn chat_scroll_y(&self, cx: &Cx) -> f64 {
        self.view
            .view(cx, ids!(chat_scroll))
            .scroll_extent()
            .map_or(0.0, |ext| ext.pos.y)
    }

    /// Whether the chat transcript is currently scrolled to (or near) the bottom.
    fn chat_at_bottom(&self, cx: &Cx) -> bool {
        let Some(ext) = self.view.view(cx, ids!(chat_scroll)).scroll_extent() else {
            return true;
        };
        let max_y = ext.max().y;
        max_y <= 1.0 || ext.pos.y >= max_y - 16.0
    }

    fn report(&self, cx: &mut Cx, action: AssistantAction) {
        cx.widget_action(self.widget_uid(), action);
    }

    fn show_page(&mut self, cx: &mut Cx) {
        let (small, settings) = (self.small, self.on_settings);
        self.view.widget(cx, ids!(card)).set_visible(cx, !small);
        self.view.widget(cx, ids!(pill)).set_visible(cx, small);
        self.view
            .widget(cx, ids!(chat_page))
            .set_visible(cx, !settings);
        self.view
            .widget(cx, ids!(settings_page))
            .set_visible(cx, settings);
        self.view
            .widget(cx, ids!(tab_api_key))
            .set_visible(cx, self.settings_tab == 0);
        self.view
            .widget(cx, ids!(tab_mcp))
            .set_visible(cx, self.settings_tab == 1);
        // On the settings the way back stands in the head, before Zoni.
        self.view.widget(cx, ids!(back)).set_visible(cx, settings);
        self.view.redraw(cx);
    }

    fn open_tour(&mut self, cx: &mut Cx) {
        const MOODS: [Mood; 6] = [
            Mood::Wave,
            Mood::Point,
            Mood::Point,
            Mood::Point,
            Mood::Curious,
            Mood::Point,
        ];
        let steps = tour_steps(self.vietnamese)
            .into_iter()
            .zip(MOODS)
            .map(|((title, text), mood)| GuideStep {
                title: title.to_string(),
                text: text.to_string(),
                mood,
                action: false,
            })
            .collect();
        let locale = if self.vietnamese {
            Locale::Vi
        } else {
            Locale::En
        };
        let say = |message| locale.text(message).to_string();
        let words = GuideWords {
            count: say(Message::GuideCount),
            skip: say(Message::GuideSkip),
            back: say(Message::GuideBack),
            next: say(Message::GuideNext),
            done: say(Message::GuideDone),
            act: say(Message::GuideAct),
        };
        self.view.zt_guide(cx, ids!(journal)).open(cx, steps, words);
    }

    fn tour_place(&self, cx: &Cx, step: usize) -> Option<Rect> {
        let path: Option<&[LiveId]> = match step {
            1 | 2 => Some(ids!(settings)),
            3 => Some(ids!(attach)),
            4 => Some(ids!(send)),
            5 => Some(ids!(minimize)),
            _ => None,
        };
        let path = path?;
        let widget = self.view.widget(cx, path);
        if !widget.visible() {
            return None;
        }
        let area = widget.area();
        let rect = area.rect(cx);
        (area.is_valid(cx) && rect.size.x > 0.0 && rect.size.y > 0.0).then_some(rect)
    }

    fn input(&self, cx: &Cx, path: &[LiveId]) -> String {
        let input = self.view.widget(cx, path).zt_input(cx, ids!(input));
        input.text().trim().to_string()
    }

    fn send(&mut self, cx: &mut Cx) {
        let typed = self.input(cx, ids!(message));
        if typed.is_empty() && self.attached == 0 {
            return;
        }
        let input = self
            .view
            .widget(cx, ids!(message))
            .zt_input(cx, ids!(input));
        input.set_text(cx, "");
        self.sync_message_height(cx);
        self.follow_bottom = true;
        self.to_bottom_frames = 2;
        self.report(cx, AssistantAction::Send(typed));
    }

    /// Keeps the multiline composer between 1 and 3 lines tall; line 4+ scrolls inside
    /// `message_scroll` without growing taller or scrolling the chart underneath.
    fn sync_message_height(&mut self, cx: &mut Cx) {
        let text = self
            .view
            .widget(cx, ids!(message))
            .zt_input(cx, ids!(input))
            .text();
        let scroll = self.view.view(cx, ids!(message_scroll));
        let wide = scroll.area().rect(cx).size.x.max(180.0);
        let cols = ((wide - 14.0) / 6.6).floor().max(12.0) as usize;
        let mut lines: usize = 0;
        for part in text.split('\n') {
            let len = part.chars().count();
            lines += len.max(1).div_ceil(cols);
            if lines >= 3 {
                lines = 3;
                break;
            }
        }
        let lines = lines.clamp(1, 3);
        let h = 14.0 + lines as f64 * 16.0;
        if let Some(mut inner) = scroll.borrow_mut() {
            if inner.walk.height != Size::Fixed(h) {
                inner.walk.height = Size::Fixed(h);
                self.relayout = true;
            }
        };
    }

    fn drag_area(&self, cx: &Cx) -> Area {
        let path = if self.small {
            ids!(pill_grip)
        } else {
            ids!(grip)
        };
        self.view.widget(cx, path).area()
    }

    /// Which way a point on the card's right or bottom edge resizes it.
    fn edge_at(&self, cx: &Cx, point: DVec2) -> Option<DVec2> {
        let card = self.view.widget(cx, ids!(card)).area().rect(cx);
        edge_of(card, point)
    }

    fn edge_cursor(way: DVec2) -> MouseCursor {
        match (way.x > 0.0, way.y > 0.0) {
            (true, true) => MouseCursor::NwseResize,
            (true, false) => MouseCursor::EwResize,
            _ => MouseCursor::NsResize,
        }
    }

    /// While the pointer is over the open card, scrolls reach only the card.
    fn hold_wheel(&mut self, cx: &mut Cx, event: &Event) {
        let at = match event {
            Event::Scroll(e) => Some(e.abs),
            Event::MouseMove(e) => Some(e.abs),
            _ => None,
        };
        let Some(at) = at else {
            return;
        };
        let card = self.view.widget(cx, ids!(card)).area();
        let open = self.view.visible && !self.leaving && !self.small;
        let over = open && card.clipped_rect(cx).contains(at);
        match (over, self.wheel_block) {
            (true, None) => {
                cx.block_scrolling_except_within(card);
                self.wheel_block = Some(card);
            }
            (true, Some(held)) if held != card => {
                cx.unblock_scrolling_within_area(held);
                cx.block_scrolling_except_within(card);
                self.wheel_block = Some(card);
            }
            (false, Some(held)) => {
                cx.unblock_scrolling_within_area(held);
                self.wheel_block = None;
            }
            _ => {}
        }
    }

    /// The card's right and bottom edges resize it; the head moves it.
    fn handle_resize(&mut self, cx: &mut Cx, event: &Event) {
        if self.small {
            return;
        }
        let area = self.view.widget(cx, ids!(card)).area();
        // Only the edges are tested, and before the card's own content: the chat, the
        // composer (a text field of the page on the web) and the scroll bar sit on them.
        let hit = event.hits_with_test(cx, area, |point, rect, _| edge_of(*rect, point).is_some());
        match hit {
            Hit::FingerHoverOver(over) | Hit::FingerHoverIn(over) => {
                if let Some(way) = self.edge_at(cx, over.abs) {
                    cx.set_cursor(Self::edge_cursor(way));
                }
            }
            Hit::FingerDown(press) if press.is_primary_hit() => {
                if let Some(way) = self.edge_at(cx, press.abs) {
                    // From the card as it shows, whatever size it was last asked for.
                    let shown = self.view.widget(cx, ids!(card)).area().rect(cx).size;
                    self.resizing = Some((press.abs, shown, way));
                    cx.set_cursor(Self::edge_cursor(way));
                }
            }
            Hit::FingerMove(press) => {
                if let Some((from, size, way)) = self.resizing {
                    let grown = size + (press.abs - from) * way;
                    self.chosen = Some(dvec2(grown.x.max(MOST_SMALL.x), grown.y.max(MOST_SMALL.y)));
                    self.view.redraw(cx);
                }
            }
            Hit::FingerUp(_) => self.resizing = None,
            _ => {}
        }
    }

    fn handle_drag(&mut self, cx: &mut Cx, event: &Event) {
        let area = self.drag_area(cx);
        match event.hits(cx, area) {
            Hit::FingerDown(press) if press.is_primary_hit() => {
                if self.small && self.pill_hovered && self.busy_now {
                    let stop_rect = self.view.widget(cx, ids!(pill_stop)).area().rect(cx);
                    if stop_rect.contains(press.abs) {
                        return;
                    }
                }
                let at = if self.small { self.pill_at } else { self.at };
                self.drag = Some((press.abs, at.unwrap_or_default(), false));
                cx.set_cursor(MouseCursor::Grabbing);
            }
            Hit::FingerMove(press) => {
                if let Some((from, at, moved)) = self.drag.as_mut() {
                    let shift = press.abs - *from;
                    if shift.length() > 3.0 {
                        *moved = true;
                    }
                    if self.small {
                        self.pill_at = Some(*at + shift);
                    } else {
                        self.at = Some(*at + shift);
                    }
                    self.view.redraw(cx);
                }
            }
            Hit::FingerHoverIn(_) => cx.set_cursor(MouseCursor::Grab),
            Hit::FingerUp(_) => {
                let moved = self.drag.take().is_some_and(|one| one.2);
                if self.small && !moved {
                    // Reason (c): user clicked the folded orb to reopen the chat.
                    self.kept_open = true;
                    self.fold(cx, false);
                }
            }
            _ => {}
        }
    }
}

impl Widget for AssistantPanel {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        if self.handled_first.take() == Some(cx.event_id()) {
            return;
        }
        match self.motion.tick(cx, event, MOTION_MS) {
            Some(true) if self.leaving => {
                self.leaving = false;
                self.view.visible = false;
                self.view.redraw(cx);
            }
            Some(true) => {
                if let Some(small) = self.folding.take() {
                    self.small = small;
                    self.from_pill = !small;
                    self.show_page(cx);
                    self.motion.start(cx, true, MOTION_MS);
                } else {
                    self.from_pill = false;
                }
                self.apply_motion(cx);
            }
            Some(false) => self.apply_motion(cx),
            None => {}
        }
        self.tell_busy(cx);
        if !self.view.visible || self.leaving {
            return;
        }
        if self.view.zt_image_viewer(cx, ids!(lightbox)).is_open() {
            self.view
                .zt_image_viewer(cx, ids!(lightbox))
                .handle_event(cx, event, scope);
            return;
        }
        self.handle_resize(cx, event);
        let track_scroll = !self.small
            && !self.on_settings
            && matches!(
                event,
                Event::Scroll(_) | Event::MouseMove(_) | Event::MouseUp(_) | Event::TouchUpdate(_)
            );
        let before_scroll_y = if track_scroll {
            self.chat_scroll_y(cx)
        } else {
            0.0
        };
        self.view.handle_event(cx, event, scope);
        if track_scroll {
            let after_scroll_y = self.chat_scroll_y(cx);
            if after_scroll_y < before_scroll_y - 1.0 {
                // User scrolled upward: stop auto-scrolling immediately.
                self.follow_bottom = false;
                self.to_bottom_frames = 0;
            } else if after_scroll_y > before_scroll_y + 1.0 && self.chat_at_bottom(cx) {
                // User scrolled back down to the bottom: re-engage auto-scroll.
                self.follow_bottom = true;
            }
        }
        self.handle_drag(cx, event);
        if let Event::MouseMove(moved) = event {
            let switch = self.view.widget(cx, ids!(remember)).area().rect(cx);
            let over = switch.size.x > 1.0 && switch.contains(moved.abs);
            if over != self.warning_shown {
                self.tell_warning(cx, over);
            }
            let over_pill = self.small && self.busy_now && {
                let pill_rect = self.view.widget(cx, ids!(pill)).area().rect(cx);
                pill_rect.size.x > 1.0 && pill_rect.contains(moved.abs)
            };
            if over_pill != self.pill_hovered {
                self.pill_hovered = over_pill;
                self.sync_pill_stop(cx);
            }
        }
        let Event::Actions(actions) = event else {
            return;
        };
        let button =
            |cx: &mut Cx, view: &View, path: &[LiveId]| view.zt_button(cx, path).clicked(actions);
        if button(cx, &self.view, ids!(minimize)) {
            self.kept_open = false;
            self.fold(cx, true);
        }
        if button(cx, &self.view, ids!(close)) {
            self.report(cx, AssistantAction::Close);
        }
        if button(cx, &self.view, ids!(settings)) {
            self.on_settings = !self.on_settings;
            self.show_page(cx);
        }
        if button(cx, &self.view, ids!(guide)) {
            self.open_tour(cx);
        }
        for action in self.view.zt_guide(cx, ids!(journal)).actions(actions) {
            if let GuideAction::Look(step) = action {
                let place = self.tour_place(cx, step);
                self.view.zt_guide(cx, ids!(journal)).point(cx, place);
            }
        }
        if let Some(image) = self.view.zt_chat(cx, ids!(chat)).opened_image(actions) {
            self.view
                .zt_image_viewer(cx, ids!(lightbox))
                .open(cx, image);
        }
        if let Some(tab) = self.view.zt_strip(cx, ids!(settings_tabs)).picked(actions) {
            self.settings_tab = tab.min(1);
            self.show_page(cx);
        }
        if button(cx, &self.view, ids!(back)) {
            self.on_settings = false;
            self.show_page(cx);
        }
        if button(cx, &self.view, ids!(new_chat)) {
            self.report(cx, AssistantAction::NewChat);
        }
        if button(cx, &self.view, ids!(send)) {
            if self.busy_now {
                self.report(cx, AssistantAction::Stop);
            } else {
                self.send(cx);
            }
        }
        if button(cx, &self.view, ids!(pill_stop)) {
            self.pill_hovered = false;
            self.sync_pill_stop(cx);
            self.report(cx, AssistantAction::Stop);
        }
        if button(cx, &self.view, ids!(attach)) {
            self.report(cx, AssistantAction::Attach);
        }
        if button(cx, &self.view, ids!(detach)) {
            self.report(cx, AssistantAction::Detach);
        }
        let message = self
            .view
            .widget(cx, ids!(message))
            .zt_input(cx, ids!(input));
        let returned = actions
            .filter_widget_actions_cast::<TextInputAction>(message.widget_uid())
            .any(|action| matches!(action, TextInputAction::Returned(..)));
        let changed = actions
            .filter_widget_actions_cast::<TextInputAction>(message.widget_uid())
            .any(|action| matches!(action, TextInputAction::Changed(..)));
        if changed {
            self.sync_message_height(cx);
        }
        if returned && !self.busy_now {
            self.send(cx);
        }
        for (path, word) in [
            (ids!(suggest_3), Word::Suggest3),
            (ids!(suggest_4), Word::Suggest4),
        ] {
            if button(cx, &self.view, path) {
                let ask = self.say(word).to_string();
                self.follow_bottom = true;
                self.to_bottom_frames = 2;
                self.report(cx, AssistantAction::Send(ask));
            }
        }
        if button(cx, &self.view, ids!(run)) {
            self.report(cx, AssistantAction::Run);
        }
        if button(cx, &self.view, ids!(skip)) {
            self.report(cx, AssistantAction::Skip);
        }
        if let Some(on) = self.view.zt_switch(cx, ids!(allow)).changed(actions) {
            self.report(cx, AssistantAction::AllowSession(on));
        }
        if let Some(index) = self.view.zt_strip(cx, ids!(providers)).picked(actions) {
            if let Some(provider) = Provider::ALL.get(index) {
                self.report(cx, AssistantAction::Provider(*provider));
            }
        }
        let key = self.view.widget(cx, ids!(key)).zt_input(cx, ids!(input));
        for action in actions.filter_widget_actions_cast::<TextInputAction>(key.widget_uid()) {
            if let TextInputAction::Changed(typed) | TextInputAction::Returned(typed, ..) = action {
                self.report(cx, AssistantAction::Key(typed));
            }
        }
        if let Some(on) = self.view.zt_switch(cx, ids!(remember)).changed(actions) {
            self.report(cx, AssistantAction::Remember(on));
            self.tell_warning(cx, true);
        }
        if button(cx, &self.view, ids!(remove_key)) {
            key.set_text(cx, "");
            self.report(cx, AssistantAction::RemoveKey);
        }
        if button(cx, &self.view, ids!(get_key)) {
            self.report(cx, AssistantAction::GetKey);
        }
        if button(cx, &self.view, ids!(mcp_make)) {
            self.report(cx, AssistantAction::McpMake);
        }
        if button(cx, &self.view, ids!(mcp_copy)) {
            self.report(cx, AssistantAction::McpCopy);
        }
        if button(cx, &self.view, ids!(mcp_prompt)) {
            self.report(cx, AssistantAction::McpPrompt);
        }
        if button(cx, &self.view, ids!(mcp_off)) {
            self.report(cx, AssistantAction::McpOff);
        }
        if button(cx, &self.view, ids!(skip_motion)) {
            self.report(cx, AssistantAction::McpQuick(!self.mcp_quick));
        }
        let pickers: [(&[LiveId], &[LiveId]); 2] = [
            (ids!(model), ids!(model.menu)),
            (ids!(quick_model), ids!(quick_model.menu)),
        ];
        for (picker, menu) in pickers {
            let Some(id) = self.view.zt_menu(cx, menu).selected(actions) else {
                continue;
            };
            let index = id.0.saturating_sub(1) as usize;
            if let Some(model) = self.models.get(index).cloned() {
                self.view.popover(cx, picker).close(cx);
                self.report(cx, AssistantAction::Model(model));
            }
        }
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        // The lit tab and the page under it always agree, whatever reset either.
        let tab = self.settings_tab;
        self.view
            .zt_strip(cx, ids!(settings_tabs))
            .set_chosen(cx, tab);
        self.view
            .widget(cx, ids!(tab_api_key))
            .set_visible(cx, tab == 0);
        self.view
            .widget(cx, ids!(tab_mcp))
            .set_visible(cx, tab == 1);
        let room = cx.turtle().rect();
        let Some(mut layer) = self.layer.take() else {
            return self.draw_card(cx, scope, walk, room);
        };
        // With the popups, and drawn after them all: above the Pine editor and dialogs.
        layer.begin_popup_overlay(cx);
        let pass = cx.current_pass_size();
        cx.begin_root_turtle(pass, Layout::flow_down());
        let step = if super::veiled(cx) {
            DrawStep::done()
        } else {
            self.draw_card(cx, scope, walk, room)
        };
        cx.end_pass_sized_turtle();
        layer.end(cx);
        self.layer = Some(layer);
        self.apply_motion(cx);
        step
    }
}

impl AssistantPanel {
    /// Shows or hides the key warning in the app's tooltip, above the remember switch.
    fn tell_warning(&mut self, cx: &mut Cx, show: bool) {
        self.warning_shown = show;
        let action = if show && !self.warning.is_empty() {
            let rect = self.view.widget(cx, ids!(remember)).area().rect(cx);
            TipAction::HoverInWith(TipRequest {
                place: TipPlace::TopStart,
                wrap_width: 280.0,
                delay_secs: 0.0,
                ..TipRequest::plain(self.warning.clone(), rect)
            })
        } else {
            TipAction::HoverOut
        };
        cx.widget_action(self.widget_uid(), action);
    }

    /// The busy note beside the round Zoni, kept where the round Zoni is.
    fn tell_busy(&mut self, cx: &mut Cx) {
        let wanted = match &self.busy {
            Some(text) if self.small && self.folding.is_none() && self.view.visible => {
                Some(text.clone())
            }
            _ => None,
        };
        if wanted == self.busy_shown {
            return;
        }
        self.view
            .widget(cx, ids!(busy_card))
            .set_visible(cx, wanted.is_some());
        if let Some(text) = &wanted {
            let short: String = text.chars().take(70).collect();
            let short = if text.chars().count() > 70 {
                format!("{short}…")
            } else {
                short
            };
            self.view.widget(cx, ids!(busy_text)).set_text(cx, &short);
        }
        self.busy_shown = wanted;
        self.redraw(cx);
    }

    fn sync_pill_stop(&mut self, cx: &mut Cx) {
        let show = self.small && self.busy_now && self.pill_hovered && self.folding.is_none();
        self.view.widget(cx, ids!(pill_stop)).set_visible(cx, show);
        self.view
            .zt_button(cx, ids!(pill_stop))
            .set_tooltip(cx, self.say(Word::Stop));
        self.redraw(cx);
    }

    /// Folds to the round Zoni, or opens from it, through a short fade.
    fn fold(&mut self, cx: &mut Cx, small: bool) {
        if self.folding == Some(small) {
            return;
        }
        if self.small == small {
            if self.folding.is_some() {
                self.folding = None;
                self.motion.start(cx, true, MOTION_MS);
            }
            return;
        }
        self.folding = Some(small);
        self.motion.start(cx, false, MOTION_MS);
    }

    fn apply_motion(&self, cx: &mut Cx) {
        let Some(layer) = &self.layer else {
            return;
        };
        // Folding shrinks the card into the round Zoni and opening grows it out of it, so the
        // eye follows where the chat went.
        let to_pill = !self.small && (self.folding == Some(true) || self.from_pill);
        if to_pill && self.pill_spot.size.x > 0.0 {
            self.motion
                .apply(cx, layer, self.pill_spot.center(), 0.08, dvec2(0.0, 0.0));
        } else if self.small {
            let middle = self.drawn_at.center();
            self.motion.apply(cx, layer, middle, 0.4, dvec2(0.0, 0.0));
        } else {
            let middle = self.drawn_at.center();
            self.motion.apply(cx, layer, middle, 0.92, dvec2(0.0, 10.0));
        }
    }

    fn draw_card(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk, room: Rect) -> DrawStep {
        // A phone gets the panel as wide as it can, and never taller than its screen.
        let want = self.chosen.unwrap_or(CARD);
        let wide = want
            .x
            .min(room.size.x - EDGE * 2.0)
            .max(MOST_SMALL.x.min(room.size.x - EDGE * 2.0));
        let tall = want
            .y
            .min(room.size.y - 64.0)
            .max(MOST_SMALL.y.min(room.size.y - 64.0));
        // The composer as it last drew; before that, its usual height.
        let drawn = self.view.widget(cx, ids!(composer)).area().rect(cx).size.y;
        let composer = if drawn > 20.0 {
            drawn
        } else if self.attached > 0 {
            104.0
        } else {
            80.0
        };
        let relayout = std::mem::take(&mut self.relayout);
        if self.size != dvec2(wide, tall) {
            self.sync_message_height(cx);
        }
        if relayout || self.size != dvec2(wide, tall) || self.composer != composer {
            self.composer = composer;
            self.size = dvec2(wide, tall);
            if let Some(mut card) = self.view.widget(cx, ids!(card)).borrow_mut::<ZtPanel>() {
                card.set_width(wide);
                card.set_height(tall);
            }
            // The chat scrolls in what is left under the head and over the composer.
            if let Some(mut body) = self.view.widget(cx, ids!(body)).borrow_mut::<ZtPanel>() {
                body.set_height(tall - 36.0 - composer + self.slack);
            }
        }
        let box_size = if self.small {
            dvec2(40.0, 40.0)
        } else {
            self.size
        };
        let start = dvec2(
            room.pos.x + room.size.x - wide - EDGE - 4.0,
            room.pos.y + 56.0,
        );
        let most = room.pos + room.size - box_size - dvec2(EDGE, EDGE);
        let corner = most - dvec2(8.0, 8.0);
        let pill_most = room.pos + room.size - dvec2(40.0, 40.0) - dvec2(EDGE, EDGE);
        let pill = self.pill_at.unwrap_or(pill_most - dvec2(8.0, 8.0));
        self.pill_spot = Rect {
            pos: dvec2(
                pill.x.min(pill_most.x).max(room.pos.x + EDGE),
                pill.y.min(pill_most.y).max(room.pos.y + EDGE),
            ),
            size: dvec2(40.0, 40.0),
        };
        let at = if self.small {
            self.pill_at.unwrap_or(corner)
        } else {
            self.at.unwrap_or(start)
        };
        let at = dvec2(
            at.x.min(most.x).max(room.pos.x + EDGE),
            at.y.min(most.y).max(room.pos.y + EDGE),
        );
        if self.small {
            self.pill_at = Some(at);
        } else {
            self.at = Some(at);
        }
        self.drawn_at = Rect {
            pos: at,
            size: box_size,
        };
        // The note sits left of the round Zoni, which keeps its place.
        let beside = if self.small && self.busy_shown.is_some() {
            self.busy_wide
        } else {
            0.0
        };
        let walk = Walk {
            abs_pos: Some(at - dvec2(beside, 0.0)),
            ..walk
        };
        let step = self.view.draw_walk(cx, scope, walk);
        if self.small {
            let note = self.view.widget(cx, ids!(busy_card)).area().rect(cx);
            let wide = if self.busy_shown.is_some() && note.size.x > 1.0 {
                note.size.x + 8.0
            } else {
                0.0
            };
            if (wide - self.busy_wide).abs() > 0.5 {
                self.busy_wide = wide;
                self.redraw(cx);
            }
        }
        // Showing pictures or not changes the composer: the chat takes what it leaves.
        let drawn = self.view.widget(cx, ids!(composer)).area().rect(cx).size.y;
        let card = self.view.widget(cx, ids!(card)).area().rect(cx);
        let below = self.view.widget(cx, ids!(composer)).area().rect(cx);
        let left_over = card.pos.y + card.size.y - 1.0 - (below.pos.y + below.size.y);
        if !self.small && self.view.visible && below.size.y > 20.0 {
            let fix = left_over.abs() > 0.5 && self.slack.abs() < 40.0;
            if (drawn - self.composer).abs() > 0.5 || fix {
                if fix {
                    self.slack += left_over;
                }
                self.relayout = true;
                self.view.redraw(cx);
            }
        }
        if self.to_bottom_frames > 0 && !self.small && !self.on_settings && self.view.visible {
            // Keep pinning for two visible layout frames so new bubbles finish laying out
            // before Makepad clamps the scroll offset to the updated content height.
            self.to_bottom_frames -= 1;
            let chat = self.view.view(cx, ids!(chat_scroll));
            chat.set_scroll_pos(cx, dvec2(0.0, 1.0e6));
            chat.redraw(cx);
        }
        step
    }
}
