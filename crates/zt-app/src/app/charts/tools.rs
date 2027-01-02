use crate::app::*;
use serde_json::json;
use zt_core::drawings::{Tool, FIRST_STICKER};

impl App {
    /// Every chart gets the hand that draws, and the bar shows it.
    pub(in crate::app) fn refresh_tools(&mut self, cx: &mut Cx) {
        self.refresh_ring(cx);
        let place = self.place(cx);
        let mut steps = (false, false);
        self.with_chart(cx, place, |_, chart| {
            steps = (chart.board().can_undo(), chart.board().can_redo());
        });
        (self.chart.hand.can_undo, self.chart.hand.can_redo) = steps;
        let looks = &self.looks.looks().defaults.clone();
        let sticker = looks.get("sticker").and_then(|one| one.get("sticker"));
        let sticker = sticker.and_then(Value::as_str).unwrap_or(FIRST_STICKER);
        self.chart.hand.sticker = sticker.to_string();
        let hand = self.chart.hand.clone();
        for place in 0..self.charts(cx).len() {
            self.with_chart(cx, place, |cx, chart| {
                let board = chart.board();
                let same = board.tool() == hand.tool
                    && (board.stay, board.magnet) == (hand.stay, hand.magnet)
                    && board.styles() == looks;
                if !same {
                    chart.set_board(cx, |board| {
                        if board.tool() != hand.tool {
                            board.set_tool(hand.tool);
                        }
                        (board.stay, board.magnet) = (hand.stay, hand.magnet);
                        board.set_styles(looks.clone());
                    });
                }
            });
        }
        let (place, mut any) = (self.place(cx), false);
        self.with_chart(cx, place, |_, chart| {
            any = !chart.board().drawings().is_empty()
        });
        let tools = self.ui.drawing_tools(cx, ids!(drawing_tools));
        tools.show(cx, &hand, any, self.locale);
        self.refresh_rail(cx);
    }

    /// Where the drawing toolbar is, as the chart settings say for every chart.
    fn toolbar(&self, cx: &mut Cx) -> ToolbarLook {
        let place = self.place(cx);
        let symbol = self.market.symbol(place).to_string();
        let timeframe = self.workspaces.tabs().active().timeframe;
        Look::new(self.settings.settings(), &symbol, timeframe).toolbar
    }

    /// The drawing toolbar over the charts, and the room the charts keep for it.
    pub(in crate::app) fn refresh_rail(&mut self, cx: &mut Cx) {
        let toolbar = self.toolbar(cx);
        // Unless chosen, a phone keeps its small screen for the chart.
        let phone = self.with_grid(cx, |_, grid| grid.is_phone()) == Some(true);
        let shown = toolbar.shown.unwrap_or(!phone);
        let rail = self.ui.drawing_rail(cx, ids!(drawing_rail));
        rail.show(cx, shown.then_some(toolbar), &self.chart.hand, self.locale);
        let inset = rail.inset();
        self.with_grid(cx, |cx, grid| grid.set_inset(cx, inset));
    }

    pub(in crate::app) fn handle_tools(&mut self, cx: &mut Cx, actions: &Actions) {
        let tools = self.ui.drawing_tools(cx, ids!(drawing_tools));
        let rail = self.ui.drawing_rail(cx, ids!(drawing_rail));
        if rail.moved_room(actions) {
            let inset = rail.inset();
            self.with_grid(cx, |cx, grid| grid.set_inset(cx, inset));
        }
        if let Some(edge) = rail.docked(actions) {
            let mut changes = vec![SettingChange {
                scope: SettingScope::General,
                key: SettingKey::ToolbarDocked,
                value: Some(edge.is_some().into()),
            }];
            if let Some(edge) = edge {
                let word = match edge {
                    ToolbarSide::Left => "left",
                    ToolbarSide::Right => "right",
                    ToolbarSide::Top => "top",
                    ToolbarSide::Bottom => "bottom",
                };
                changes.push(SettingChange {
                    scope: SettingScope::General,
                    key: SettingKey::ToolbarEdge,
                    value: Some(word.into()),
                });
            }
            self.settings.edit(cx, changes);
            self.refresh_settings(cx);
        }
        let docked = self.toolbar(cx).docked;
        let mut all = tools.actions(actions);
        all.extend(rail.actions(actions));
        for action in all {
            let hand = &mut self.chart.hand;
            match action {
                ToolsAction::Pick(tool) => {
                    hand.tool = Some(tool).filter(|one| hand.tool != Some(*one));
                }
                ToolsAction::Magnet => hand.magnet = hand.magnet.next(),
                ToolsAction::Stay => hand.stay = !hand.stay,
                // Favourites belong to the floating bar: a docked one asks first.
                ToolsAction::Favour(tool) if docked && !hand.favourites.contains(&tool) => {
                    self.chart.asking = Some(tool);
                    self.ui.drawing_tools(cx, ids!(drawing_tools)).close(cx);
                    self.ui.drawing_rail(cx, ids!(drawing_rail)).close(cx);
                    let notice = self.ui.drawing_notice(cx, ids!(drawing_notice));
                    notice.ask_float(cx, self.locale);
                    continue;
                }
                ToolsAction::Favour(tool) => hand.favour(tool),
                ToolsAction::Sticker(emoji) => {
                    hand.tool = Tool::of("sticker");
                    let kept = self.looks.looks().defaults.get("sticker").cloned();
                    let mut look = kept.filter(Value::is_object).unwrap_or_else(|| json!({}));
                    look["sticker"] = emoji.into();
                    self.looks
                        .change(cx, LookChange::Default("sticker".into(), look));
                    cx.global::<KeptLooks>().0 = self.looks.looks().clone();
                }
                ToolsAction::Pointer => hand.tool = None,
                ToolsAction::Clear => {
                    let place = self.place(cx);
                    self.with_chart(cx, place, |cx, chart| {
                        chart.edit_board(cx, |board, _, _| board.clear());
                    });
                }
                ToolsAction::Undo | ToolsAction::Redo => {
                    let undo = matches!(action, ToolsAction::Undo);
                    let place = self.place(cx);
                    self.with_chart(cx, place, |cx, chart| {
                        chart.edit_board(cx, |board, _, _| {
                            if undo {
                                board.undo();
                            } else {
                                board.redo();
                            }
                        });
                    });
                    self.refresh_tools(cx);
                    continue;
                }
                ToolsAction::None => continue,
            }
            self.save_device(cx);
            self.refresh_tools(cx);
        }
        let notice = self.ui.drawing_notice(cx, ids!(drawing_notice));
        let picked = notice.picked(actions);
        if let (Some(picked), Some(tool)) = (picked, self.chart.asking) {
            self.chart.asking = None;
            if picked == NoticeAction::Copies {
                let change = SettingChange {
                    scope: SettingScope::General,
                    key: SettingKey::ToolbarDocked,
                    value: Some(false.into()),
                };
                self.settings.edit(cx, vec![change]);
                self.refresh_settings(cx);
                self.chart.hand.favour(tool);
                self.save_device(cx);
                self.refresh_tools(cx);
            }
            self.refresh_drawings(cx);
            return;
        }
        if let (Some(picked), Some(bearer)) = (picked, self.auth.bearer()) {
            let copies = picked == NoticeAction::Copies;
            self.drawings.resolve(cx, copies, &bearer);
            self.refresh_drawings(cx);
        }
    }
}
