//! Paper trading on the device, for hosts that keep no paper accounts (the Cloudflare host
//! says so in `/api/auth/config`). The book lives in this controller and is saved by the app;
//! prices come from the chart and from Binance directly. Nothing here reaches a broker.
use super::{Note, TradingController};
use makepad_widgets::*;
use zt_core::trading::device_paper::DevicePaper;
use zt_core::trading::order_planning::Spec;
use zt_core::trading::replay_trading::Command;
use zt_core::trading::replay_trading::Quote;

impl TradingController {
    /// Starts or stops the device book; `saved` is what the app kept for this owner.
    pub fn use_device_paper(&mut self, on: bool, saved: Option<&str>) {
        self.device = on.then(|| saved.and_then(DevicePaper::read).unwrap_or_default());
        self.device_dirty = false;
        if self.device_active() {
            self.show_device();
        }
    }

    pub fn is_device_paper(&self) -> bool {
        self.device.is_some()
    }

    /// Outside replay and with no MT5 account chosen: orders go to the device book.
    /// The book lives here, not on the host: replay, or paper trading on the device. Every
    /// order, change and close then goes to it and never to the host.
    pub(super) fn local(&self) -> bool {
        self.replay.is_some() || self.device_active()
    }

    pub(super) fn device_active(&self) -> bool {
        self.replay.is_none() && self.device.is_some() && self.target_instance.is_none()
    }

    /// The book to save, once after each change.
    pub fn take_device_save(&mut self) -> Option<String> {
        if !std::mem::take(&mut self.device_dirty) {
            return None;
        }
        self.device.as_ref().map(DevicePaper::write)
    }

    /// The symbols with positions or orders on the device: they need prices even when no chart
    /// shows them.
    pub fn device_symbols(&self) -> Vec<String> {
        self.device
            .as_ref()
            .map(DevicePaper::symbols)
            .unwrap_or_default()
    }

    pub(super) fn show_device(&mut self) {
        if let Some(device) = &self.device {
            self.snapshot = Some(device.snapshot());
            self.history = device.history();
        }
    }

    /// A price of `symbol`, from the chart or a tick: fills and stops happen here.
    pub fn device_quote(&mut self, symbol: &str, bid: f64, ask: f64) {
        if !self.device_active() {
            return;
        }
        let Some(spec) = self.device_specs.get(symbol).copied() else {
            return;
        };
        let quote = Quote {
            symbol: symbol.to_string(),
            bid,
            ask,
            spec,
        };
        let held = self.device_symbols().iter().any(|one| one == symbol);
        let Some(device) = &mut self.device else {
            return;
        };
        let at = Cx::time_now() as i64;
        if held {
            if device.tick(quote, at) {
                self.device_dirty = true;
                self.show_device();
            }
        } else {
            device.quote(quote, at);
        }
    }

    /// What sizing needs of each symbol the device trades, as the app's symbol list says.
    pub fn know_device_spec(&mut self, symbol: &str, spec: Spec) {
        self.device_specs.insert(symbol.to_string(), spec);
    }

    /// An order or change for the device book; false when the device does not take it.
    pub(super) fn device_command(&mut self, command: Command) -> bool {
        if !self.device_active() {
            return false;
        }
        let Some(device) = &mut self.device else {
            return false;
        };
        self.note = Some(match device.submit(command, Cx::time_now() as i64) {
            Ok(()) => Note::Sent,
            Err(why) => Note::Wrong(why),
        });
        self.device_dirty = true;
        self.show_device();
        true
    }
}
