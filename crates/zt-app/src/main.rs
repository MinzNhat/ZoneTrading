//! ZoneTrading charting and trading application binary (self-hosted open-source build).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() {
    zt_app::makepad_widgets::run_app(zt_app::app_main);
}
