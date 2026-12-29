use crate::app::*;

impl App {
    /// The place in the document of a chart on screen.
    pub(in crate::app) fn kept_place(&self, cx: &mut Cx, place: usize) -> usize {
        if self.is_narrow(cx) {
            return self.workspaces.tabs().active().place;
        }
        place
    }

    /// Where an account keeps the drawings of a chart. Those of a terminal are only known
    /// once the list of symbols is here.
    fn drawing_place(&self, place: usize) -> Option<Place> {
        let symbol = self.market.symbol(place);
        match self.market.details(place) {
            Some(found) => Some(Place::of(found, self.market.symbols().unwrap_or_default())),
            None if symbol.is_empty() || is_terminal(source_of(symbol)) => None,
            None => Some(Place::new(symbol)),
        }
    }

    /// A guest's drawings join the account's set of each symbol on screen, once, beside the
    /// ones already there (an import never replaces).
    fn import_guest_drawings(&mut self, cx: &mut Cx, places: &[Option<Place>], bearer: &str) {
        if self.chart.guest_drawings.is_empty() {
            return;
        }
        let layout = self.workspaces.tabs().active().layout().clone();
        let charts = layout::shown_charts(&layout);
        for (index, place) in places.iter().enumerate() {
            let Some(place) = place else {
                continue;
            };
            // A chart that follows the default symbol is stored without one.
            let stored = charts
                .get(index)
                .map(|chart| layout::symbol_of(chart))
                .unwrap_or("");
            let shown = self.market.symbol(index).to_string();
            let key = place.key();
            let mut taken = Vec::new();
            self.chart.guest_drawings.retain(|(symbol, list)| {
                let mine = symbol == &shown || (symbol.is_empty() && stored.is_empty());
                if mine {
                    taken.extend(list.iter().cloned());
                }
                !mine
            });
            if taken.is_empty() {
                continue;
            }
            let have: Vec<String> = self
                .drawings
                .drawings(&key)
                .iter()
                .map(|one| one.id().to_string())
                .collect();
            let changes: Vec<Mutation> = read_all(&serde_json::Value::Array(taken))
                .into_iter()
                .filter(|one| !have.iter().any(|id| id == one.id()))
                .map(|one| Mutation {
                    id: one.id().to_string(),
                    before: None,
                    after: Some(one),
                })
                .collect();
            if !changes.is_empty() {
                self.drawings.edit(cx, &key, changes, bearer);
            }
        }
    }

    /// Gives every chart on screen its drawings.
    pub(in crate::app) fn refresh_drawings(&mut self, cx: &mut Cx) {
        let count = self.charts(cx).len();
        let mut wanted: Vec<(String, Vec<Drawing>)> = Vec::new();
        if let Some(bearer) = self.auth.bearer() {
            let places: Vec<_> = (0..count).map(|place| self.drawing_place(place)).collect();
            let known = places.iter().flatten().cloned().collect();
            self.drawings.show(cx, known, &bearer);
            self.import_guest_drawings(cx, &places, &bearer);
            for place in places {
                let key = place.map(|place| place.key()).unwrap_or_default();
                let drawings = self.drawings.drawings(&key);
                wanted.push((key, drawings));
            }
        } else {
            let id = self.workspaces.tabs().active().id;
            for place in 0..count {
                let place = self.kept_place(cx, place);
                let layout = self.workspaces.tabs().active().layout();
                let found = layout::drawings_at(layout, place);
                let found = found.map(|(key, all)| (format!("{id:?}/{key}"), read_all(all)));
                wanted.push(found.unwrap_or_default());
            }
        }
        self.chart.drawn.resize(count, String::new());
        // While Zoni draws, its shapes wait unsaved: a sync now would take them off the chart.
        let drawing_key = self
            .zoni
            .zoni_draw_batch
            .as_ref()
            .map(|batch| batch.key.clone());
        for (place, (key, drawings)) in wanted.into_iter().enumerate() {
            if drawing_key.as_deref() == Some(key.as_str()) && self.chart.drawn[place] == key {
                continue;
            }
            let other = self.chart.drawn[place] != key;
            self.chart.drawn[place] = key;
            self.with_pane(cx, place, |cx, pane| {
                let mut changed = false;
                pane.with_chart(cx, |cx, chart| {
                    if other {
                        chart.open_drawings(cx, drawings);
                    } else if chart.board().drawings() != drawings {
                        chart.replace_drawings(cx, drawings);
                    } else {
                        return;
                    }
                    changed = true;
                });
                if changed {
                    pane.show_drawing(cx);
                }
            });
        }
        let notice = self.ui.drawing_notice(cx, ids!(drawing_notice));
        let asks = !self.workspaces.is_guest() && self.drawings.conflicts() > 0;
        if self.chart.asking.is_none() {
            notice.show(cx, asks, self.locale);
        }
    }

    pub(crate) fn begin_zoni_draw_batch(&mut self, cx: &mut Cx, place: usize) {
        let key = self.chart.drawn.get(place).cloned().unwrap_or_default();
        self.with_chart(cx, place, |_, chart| chart.begin_zoni_batch());
        self.zoni.zoni_draw_batch = Some(zoni::desk::ZoniDrawBatch {
            place,
            key,
            changes: Vec::new(),
        });
    }

    /// Saves a Zoni batch once. The drawings belong to the symbol the batch began on: when
    /// the chart moved to another symbol meanwhile, an account still saves them under the
    /// first one, and a guest (who keeps the board itself) has nothing left to save.
    pub(crate) fn flush_zoni_draw_batch(&mut self, cx: &mut Cx) {
        let Some(mut batch) = self.zoni.zoni_draw_batch.take() else {
            return;
        };
        let mut synced = Vec::new();
        self.with_chart(cx, batch.place, |_, chart| {
            synced = chart.end_zoni_batch();
        });
        batch.changes.extend(synced);
        let mut changes = zt_assistant::analysis::coalesce_mutations(batch.changes);
        let same = self.chart.drawn.get(batch.place) == Some(&batch.key);
        // Belt-and-suspenders: if the chart is still on the same symbol and live board
        // drawings differ from what is stored, capture the exact diff so `refresh_drawings`
        // can never wipe unsaved Zoni drawings.
        if same && changes.is_empty() {
            let mut live = Vec::new();
            self.with_chart(cx, batch.place, |_, chart| {
                live = chart
                    .board()
                    .drawings()
                    .iter()
                    .filter(|one| !one.is_blank())
                    .cloned()
                    .collect();
            });
            let stored = if self.auth.bearer().is_some() {
                self.drawings.drawings(&batch.key)
            } else {
                let kept_place = self.kept_place(cx, batch.place);
                let layout = self.workspaces.tabs().active().layout();
                layout::drawings_at(layout, kept_place)
                    .map(|(_, all)| read_all(all))
                    .unwrap_or_default()
            };
            changes = diff_drawings(&stored, &live);
        }
        if changes.is_empty() {
            self.refresh_drawings(cx);
            self.refresh_tools(cx);
        } else if same {
            self.keep_drawings(cx, batch.place, changes);
        } else if let Some(bearer) = self.auth.bearer() {
            self.drawings.edit(cx, &batch.key, changes, &bearer);
            self.refresh_drawings(cx);
            self.refresh_tools(cx);
        }
    }

    pub(in crate::app) fn keep_drawings(
        &mut self,
        cx: &mut Cx,
        place: usize,
        changes: Vec<Mutation>,
    ) {
        if let Some(batch) = self.zoni.zoni_draw_batch.as_mut() {
            if batch.place == place && self.chart.drawn.get(place) == Some(&batch.key) {
                batch.changes.extend(changes);
                self.refresh_tools(cx);
                return;
            }
        }
        if let Some(bearer) = self.auth.bearer() {
            let key = self.chart.drawn.get(place).cloned().unwrap_or_default();
            self.drawings.edit(cx, &key, changes, &bearer);
        } else {
            let mut all = Vec::new();
            self.with_chart(cx, place, |_, chart| {
                let kept = chart.board().drawings().iter();
                all = kept
                    .filter(|one| !one.is_blank())
                    .map(Drawing::value)
                    .collect();
            });
            let place = self.kept_place(cx, place);
            self.workspaces
                .edit(cx, |tabs| tabs.set_drawings(place, all));
        }
        self.refresh_drawings(cx);
        self.refresh_tools(cx);
    }
}

/// Computes the exact mutations needed to turn `stored` into `live`, ignoring blank drawings.
fn diff_drawings(stored: &[Drawing], live: &[Drawing]) -> Vec<Mutation> {
    let mut changes = Vec::new();
    for one in live.iter().filter(|d| !d.is_blank()) {
        match stored.iter().find(|s| s.id() == one.id()) {
            Some(before) if before == one => {}
            Some(before) => changes.push(Mutation {
                id: one.id().to_string(),
                before: Some(before.clone()),
                after: Some(one.clone()),
            }),
            None => changes.push(Mutation {
                id: one.id().to_string(),
                before: None,
                after: Some(one.clone()),
            }),
        }
    }
    for before in stored {
        if !live
            .iter()
            .any(|one| !one.is_blank() && one.id() == before.id())
        {
            changes.push(Mutation {
                id: before.id().to_string(),
                before: Some(before.clone()),
                after: None,
            });
        }
    }
    changes
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hline(id: &str, price: f64) -> Drawing {
        Drawing::read(&serde_json::json!({
            "id": id,
            "type": "horizontal_line",
            "price": price,
        }))
        .unwrap()
    }

    #[test]
    fn diff_drawings_tracks_added_updated_and_removed() {
        let a1 = hline("a", 100.0);
        let a2 = hline("a", 105.0);
        let b = hline("b", 200.0);
        let c = hline("c", 300.0);
        let kept = hline("k", 50.0);

        let changes = diff_drawings(
            &[a1.clone(), b.clone(), kept.clone()],
            &[a2.clone(), c.clone(), kept],
        );
        assert_eq!(changes.len(), 3);
        assert!(changes
            .iter()
            .any(|m| m.id == "a" && m.before == Some(a1.clone()) && m.after == Some(a2.clone())));
        assert!(changes
            .iter()
            .any(|m| m.id == "c" && m.before.is_none() && m.after == Some(c.clone())));
        assert!(changes
            .iter()
            .any(|m| m.id == "b" && m.before == Some(b.clone()) && m.after.is_none()));
    }
}
