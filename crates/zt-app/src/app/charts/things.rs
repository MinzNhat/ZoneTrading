use crate::app::*;

impl App {
    pub(in crate::app) fn open_drawing(
        &mut self,
        cx: &mut Cx,
        place: usize,
        id: String,
        page: DrawingPage,
    ) {
        self.activate(cx, place);
        let mut found = None;
        self.with_chart(cx, place, |_, chart| {
            found = chart.board().get(&id).cloned()
        });
        if let Some(drawing) = found {
            let interval = self.workspaces.tabs().active().timeframe;
            let dialog = self.ui.settings_dialog(cx, ids!(thing_settings));
            let subject = Subject::Drawing(drawing);
            let page = subject.place_of(page);
            dialog.open(cx, subject, page, interval, self.locale);
            (self.chart.open_thing, self.chart.open_indicator) = (id, false);
        }
    }

    /// What the open dialog did to a drawing or an indicator.
    pub(in crate::app) fn handle_thing_settings(&mut self, cx: &mut Cx, actions: &Actions) {
        let dialog = self.ui.settings_dialog(cx, ids!(thing_settings));
        let (place, id) = (self.place(cx), self.chart.open_thing.clone());
        for change in dialog.changes(actions) {
            let change = match change {
                SettingsChange::Template(TemplateAction::Keep(change)) => {
                    self.keep_look(cx, change);
                    continue;
                }
                SettingsChange::Changed(_, Subject::Indicator(one)) => {
                    self.change_indicators(cx, place, IndicatorChange::Put(one));
                    continue;
                }
                SettingsChange::Delete if self.chart.open_indicator => {
                    self.change_indicators(cx, place, IndicatorChange::Remove(id.clone()));
                    continue;
                }
                change => change,
            };
            let dressed = matches!(change, SettingsChange::Template(_));
            let mut remembered: Option<(String, serde_json::Map<String, serde_json::Value>)> = None;
            self.with_chart(cx, place, |cx, chart| {
                chart.edit_board(cx, |board, _, plane| match change {
                    SettingsChange::Template(TemplateAction::Dress(style)) => {
                        board.dress(&id, style.as_ref(), plane);
                    }
                    SettingsChange::Changed(path, Subject::Drawing(one)) => {
                        if let Some(tool) = zt_core::drawings::Tool::made(&one) {
                            remembered = Some((
                                tool.id.to_string(),
                                zt_core::drawings::templates::look(&one),
                            ));
                        }
                        board.renew(one, &path);
                    }
                    SettingsChange::KeepLook => {
                        board.keep_look(&id);
                        if let Some(one) = board.get(&id) {
                            if let Some(tool) = zt_core::drawings::Tool::made(one) {
                                remembered = Some((
                                    tool.id.to_string(),
                                    zt_core::drawings::templates::look(one),
                                ));
                            }
                        }
                    }
                    SettingsChange::Delete => {
                        board.choose(&id);
                        board.delete();
                    }
                    _ => {}
                });
            });
            if let Some((tool_id, style)) = remembered {
                self.keep_look(
                    cx,
                    LookChange::Default(tool_id, serde_json::Value::Object(style)),
                );
            }
            if dressed {
                let mut found = None;
                self.with_chart(cx, place, |_, chart| {
                    found = chart.board().get(&id).cloned()
                });
                if let Some(drawing) = found {
                    dialog.renew(cx, Subject::Drawing(drawing));
                }
            }
            self.learn_looks(cx, place);
        }
    }
}
