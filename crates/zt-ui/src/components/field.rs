//! Text field in theme colours, plus the popover and select built from the other controls.
use super::ZtPanel;
use crate::tokens::{vec, Rgba, Theme, CLEAR};
use makepad_widgets::*;

/// How long a dropdown or a dialog takes to come and go.
const MOTION_MS: f64 = 140.0;

script_mod! {
    use mod.prelude.widgets_internal.*
    use mod.widgets.*

    mod.widgets.ZtInputBase = #(ZtInput::register_widget(vm))
    /** The bare text input; `ZtField` puts a frame and an icon around it. */
    mod.widgets.ZtInput = set_type_default() do mod.widgets.ZtInputBase{
        width: Fill
        height: Fit
        flow: Right {wrap: true}
        margin: 0
        padding: 0
        empty_text: ""
        cursor_size: 2.0
        draw_bg +: { pixel: fn() { return vec4(0.0, 0.0, 0.0, 0.0) } }
        draw_text +: {
            text_style: mod.widgets.InterRegular{ font_size: 8.25 }
        }
        draw_selection +: {
            // Direct premultiplied translucent blue: works reliably in both Dark & Light themes
            // regardless of TextInput's focus/hover/empty animator state.
            pixel: fn() {
                return vec4(0.09, 0.27, 0.55, 0.48)
            }
        }
    }

    mod.widgets.ZtFieldBase = #(ZtField::register_widget(vm))
    /** A framed input. Put more controls after `input`, such as a button at its right. */
    mod.widgets.ZtField = set_type_default() do mod.widgets.ZtFieldBase{
        width: Fill
        show_bg: true
        draw_bg: mod.widgets.PanelGround{}
        height: 32
        flow: Right
        spacing: 8
        padding: Inset{left: 10 right: 10}
        align: Align{x: 0.0 y: 0.5}
        surface: mod.widgets.Surface.Clear
        edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
        radius: 6
        icon := mod.widgets.ZtIcon{
            icon: mod.widgets.IconName.Search
            tone: mod.widgets.Tone.Muted
        }
        input := mod.widgets.ZtInput{}
    }

    /** A popover without its own ground: put a `ZtPanel` in `content`. */
    mod.widgets.ZtPopover = mod.widgets.PopoverFlat{
        offset: 5
        motion_ms: #(MOTION_MS)
        panel_padding: 0
        draw_panel +: {
            color: #0000
            border_color: #0000
            border_size: 0.0
            border_radius: 3.0
            // Nothing in this app casts a shadow (AGENTS.md); the SDK's popover would.
            shadow_color: #0000
            shadow_radius: 0.0
            shadow_offset: vec2(0.0, 0.0)
        }
    }

    /** Every dialog opens on this one. */
    mod.widgets.ZtModal = mod.widgets.Modal{ motion_ms: #(MOTION_MS) }

    /** A button that opens a list: fill it with `trigger.text` and the `menu` entries. */
    mod.widgets.ZtSelect = mod.widgets.ZtPopover{
        trigger_button := mod.widgets.ZtButton{
            width: 108
            variant: mod.widgets.ButtonVariant.Outline
            icon_end: mod.widgets.IconName.ChevronDown
            justify: 0.0
        }
        content := mod.widgets.ZtPanel{
            width: 132
            flow: Down
            padding: 4
            surface: mod.widgets.Surface.Card
            edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
            radius: 6
            search := mod.widgets.ZtField{ visible: false width: Fill height: 30 }
            menu := mod.widgets.ZtMenu{ row_height: 30 padding_x: 8 }
        }
    }

    /** A searchable select, sharing the same field, menu and flat surface. */
    mod.widgets.ZtSearchSelect = mod.widgets.ZtSelect{
        content.search.visible: true
    }
}

#[derive(Script, ScriptHook, Widget)]
pub struct ZtInput {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    input: TextInput,
    #[rust]
    select_on_release: Option<Vec2d>,
    #[rust]
    custom_colour: Option<Rgba>,
    #[rust]
    custom_size: Option<f64>,
}

impl Widget for ZtInput {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope<'_, '_>) {
        if let Event::MouseDown(press) = event {
            self.select_on_release = (press.button == MouseButton::PRIMARY
                && !cx.has_key_focus(self.input.area())
                && self.input.area().rect(cx).contains(press.abs)
                && !self.input.text().is_empty())
            .then_some(press.abs);
        }
        if let Event::KeyDown(KeyEvent {
            key_code: KeyCode::KeyA,
            modifiers,
            ..
        }) = event
        {
            if (modifiers.control || modifiers.logo)
                && !modifiers.alt
                && cx.has_key_focus(self.input.area())
            {
                self.input.select_all(cx);
                self.input.redraw(cx);
                return;
            }
        }
        self.input.handle_event(cx, event, scope);
        if let Event::MouseUp(press) = event {
            if let Some(start) = self.select_on_release.take() {
                if (press.abs - start).length() < 4.0 && cx.has_key_focus(self.input.area()) {
                    self.input.select_all(cx);
                }
            }
        }
    }

    fn draw_walk(
        &mut self,
        cx: &mut Cx2d<'_, '_>,
        scope: &mut Scope<'_, '_>,
        walk: Walk,
    ) -> DrawStep {
        let palette = Theme::current(cx).palette();
        self.input.draw_bg.color = vec(CLEAR);
        if let Some(px) = self.custom_size {
            self.input.draw_text.text_style.font_size = (px * 0.75) as f32;
        }
        let colour = if self.input.text().is_empty() {
            palette.muted
        } else {
            self.custom_colour.unwrap_or(palette.foreground)
        };
        self.input.draw_text.color = vec(colour);
        for id in [
            live_id!(color_hover),
            live_id!(color_focus),
            live_id!(color_down),
            live_id!(color_empty),
            live_id!(color_empty_hover),
            live_id!(color_empty_focus),
        ] {
            let ink = &mut self.input.draw_text.draw_vars;
            ink.set_uniform(cx, id, &colour);
        }
        let caret_ink = self.custom_colour.unwrap_or(palette.foreground);
        let caret = &mut self.input.draw_cursor.draw_vars;
        caret.set_uniform(cx, live_id!(color), &caret_ink);
        self.input.draw_walk(cx, scope, walk)
    }

    fn semantics(&self, cx: &Cx, node: &mut a11y_tree::Node) {
        self.input.semantics(cx, node);
    }

    /// The browser edits text through this path, so without it typing does nothing on Web.
    fn handle_action(
        &mut self,
        cx: &mut Cx,
        action: &a11y_tree::ActionRequest,
        scope: &mut Scope<'_, '_>,
    ) -> a11y_tree::ActionResult {
        self.input.handle_action(cx, action, scope)
    }

    fn text(&self) -> String {
        self.input.text()
    }

    fn set_text(&mut self, cx: &mut Cx, text: &str) {
        self.input.set_text(cx, text);
    }
}

/// A frame with an icon and an input. The frame takes the accent colour while the input has the
/// keyboard, and a press anywhere on it starts typing.
#[derive(Script, ScriptHook, Widget)]
pub struct ZtField {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    panel: ZtPanel,
}

impl Widget for ZtField {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope<'_, '_>) {
        self.panel.handle_event(cx, event, scope);
        if let Hit::FingerDown(press) = event.hits(cx, self.panel.area()) {
            if press.is_primary_hit() {
                // The press ends outside the text itself, which would take the keyboard away again.
                cx.fingers.mark_press_as_keeping_key_focus(press.digit_id);
                let input = self.panel.widget(cx, ids!(input)).as_zt_input();
                if !input.focused(cx) && !press.device.is_touch() {
                    input.edit(cx);
                } else {
                    input.focus(cx);
                }
            }
        }
    }

    fn draw_walk(
        &mut self,
        cx: &mut Cx2d<'_, '_>,
        scope: &mut Scope<'_, '_>,
        walk: Walk,
    ) -> DrawStep {
        let input = self.panel.widget(cx, ids!(input)).as_zt_input();
        self.panel.active = input.focused(cx);
        self.panel.draw_walk(cx, scope, walk)
    }
}

impl ZtInputRef {
    /// Clear both the real value and its editing history, then restore password rendering.
    pub fn clear_secret(&self, cx: &mut Cx) {
        if let Some(mut field) = self.borrow_mut() {
            field.input.set_text(cx, "");
            field.select_on_release = None;
            if !field.input.is_password() {
                field.input.set_is_password(cx, true);
            }
        }
    }

    pub fn focus(&self, cx: &mut Cx) {
        if let Some(mut field) = self.borrow_mut() {
            field.input.take_key_focus(cx);
        }
    }

    pub fn focused(&self, cx: &Cx) -> bool {
        self.borrow().is_some_and(|field| {
            // Before it is drawn its place is that of nothing, which has the keyboard too.
            let place = field.input.area();
            !place.is_empty() && cx.has_key_focus(place)
        })
    }

    /// Shows dots instead of what is typed.
    pub fn set_secret(&self, cx: &mut Cx, secret: bool) {
        if let Some(mut field) = self.borrow_mut() {
            // A mode change changes rendering only; keep the real text and selection.
            // Reapplying it on every draw invalidates the layout during multi-click selection.
            if field.input.is_password() != secret {
                field.input.set_is_password(cx, secret);
            }
        }
    }

    /// Starts editing with everything selected, ready to be typed over.
    pub fn edit(&self, cx: &mut Cx) {
        if let Some(mut field) = self.borrow_mut() {
            field.input.take_key_focus(cx);
            field.input.select_all(cx);
        }
    }

    /// Starts editing behind what is already there.
    pub fn focus_end(&self, cx: &mut Cx) {
        if let Some(mut field) = self.borrow_mut() {
            field.input.take_key_focus(cx);
            field.input.move_cursor_text_end(cx, false);
        }
    }

    pub fn set_placeholder(&self, cx: &mut Cx, text: &str) {
        if let Some(mut field) = self.borrow_mut() {
            field.input.set_empty_text(cx, text.to_string());
        }
    }

    /// Overrides the text colour and pixel font size (for WYSIWYG inline drawing text).
    pub fn set_style(&self, cx: &mut Cx, colour: Option<Rgba>, size: Option<f64>) {
        if let Some(mut field) = self.borrow_mut() {
            field.custom_colour = colour;
            field.custom_size = size;
            field.input.redraw(cx);
        }
    }

    /// Returns `(cursor_byte, anchor_byte)` of the current text selection.
    pub fn selection_bytes(&self) -> (usize, usize) {
        self.borrow()
            .map(|field| {
                let sel = field.input.selection();
                (sel.cursor.index, sel.anchor.index)
            })
            .unwrap_or((0, 0))
    }
}
