//! Shared controls. They read the current theme while drawing, so switching it only needs a
//! redraw, and every size, colour role and icon is a parameter a screen can set.

// Makepad's `#[derive(Widget)]` and `script_mod!` make Ref and Set types, traits and functions
// without docs, so the modules that use them allow it. Their own items are documented.
#[allow(missing_docs)]
mod button;
#[allow(missing_docs)]
mod chat;
#[allow(missing_docs)]
mod colour;
#[allow(missing_docs)]
mod date_time;
#[allow(missing_docs)]
mod dialog;
mod eyedropper;
#[allow(missing_docs)]
mod field;
#[allow(missing_docs)]
mod guide;
mod icon_art;
mod icon_set;
mod icon_tools;
#[allow(missing_docs)]
mod loader;
#[allow(missing_docs)]
pub mod logo_art;
#[allow(missing_docs)]
mod menu;
mod notch;
#[allow(missing_docs)]
mod notices;
mod paint;
#[allow(missing_docs)]
mod presets;
#[allow(missing_docs)]
mod sheet;
#[allow(missing_docs)]
mod slide_tabs;
#[allow(missing_docs)]
mod strip;
#[allow(missing_docs)]
mod surface;
#[allow(missing_docs)]
mod switch;
#[allow(missing_docs)]
mod zoni;

pub use button::{ButtonVariant, ZtButtonRef, ZtButtonWidgetExt, ZtButtonWidgetRefExt};
pub use chat::{
    ChatBubble, ChatImage, ZtChatWidgetExt, ZtChatWidgetRefExt, ZtImageViewerWidgetExt,
    ZtImageViewerWidgetRefExt,
};
pub use colour::{ZtColourPickerWidgetExt, ZtColourPickerWidgetRefExt, PICKER_HEIGHT};
pub use date_time::{
    civil_from_days, days_from_civil, ZtDateTimeAction, ZtDateTimeWidgetExt,
    ZtDateTimeWidgetRefExt, DATE_TIME_HEIGHT,
};
pub use dialog::{ZtDialog, ZtDialogWidgetExt, ZtDialogWidgetRefExt};
pub use field::{ZtInputWidgetExt, ZtInputWidgetRefExt};
pub use guide::{GuideAction, GuideStep, GuideWords, ZtGuideWidgetExt, ZtGuideWidgetRefExt};
pub use icon_set::Icon;
pub use loader::{ZtLoaderWidgetExt, ZtLoaderWidgetRefExt};
pub use menu::{MenuEntry, MenuItem, Side, Trailing, ZtMenuWidgetExt, ZtMenuWidgetRefExt};
pub use notch::{ZtNotch, NOTCH_FOOT, NOTCH_HEIGHT};
pub use notices::{Notice, NoticeTone, ZtNoticesWidgetExt, ZtNoticesWidgetRefExt};
pub use paint::{centered, rect, DrawBox, Painter, Weight};
pub use presets::{ZtAccentPresetsWidgetExt, ZtAccentPresetsWidgetRefExt};
pub use sheet::{Block, Cell, Press, SheetAction, ZtSheetWidgetExt, ZtSheetWidgetRefExt};
pub use slide_tabs::{ZtSlideTabsWidgetExt, ZtSlideTabsWidgetRefExt};
pub use strip::{ZtChoice, ZtStripWidgetExt, ZtStripWidgetRefExt};
pub use surface::{Surface, Tone, ZtIconWidgetExt, ZtLabelWidgetExt, ZtLabelWidgetRefExt, ZtPanel};
pub use switch::{ZtSwitchWidgetExt, ZtSwitchWidgetRefExt};
pub use zoni::{Mood, ZtZoniWidgetExt};

use makepad_widgets::ScriptVm;

/// Registers every component with Makepad's script VM; called once at start.
pub fn script_mod(vm: &mut ScriptVm<'_>) {
    icon_set::script_mod(vm);
    icon_art::script_mod(vm);
    logo_art::script_mod(vm);
    paint::script_mod(vm);
    presets::script_mod(vm);
    notices::script_mod(vm);
    surface::script_mod(vm);
    notch::script_mod(vm);
    button::script_mod(vm);
    chat::script_mod(vm);
    menu::script_mod(vm);
    field::script_mod(vm);
    switch::script_mod(vm);
    date_time::script_mod(vm);
    colour::script_mod(vm);
    dialog::script_mod(vm);
    sheet::script_mod(vm);
    strip::script_mod(vm);
    slide_tabs::script_mod(vm);
    loader::script_mod(vm);
    zoni::script_mod(vm);
    guide::script_mod(vm);
}
