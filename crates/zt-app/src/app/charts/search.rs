use crate::app::*;

impl App {
    pub(in crate::app) fn refresh_search(&mut self, cx: &mut Cx) {
        let place = self.place(cx);
        let tabs = self.workspaces.tabs();
        let closed = tabs.all().iter().filter(|one| !tabs.is_open(one.id));
        let all = tabs.open().into_iter().chain(closed);
        let workspaces = all.map(|one| {
            let symbol = match one.symbol.as_str() {
                "" => self.market.symbol(place),
                symbol => symbol,
            };
            FoundWorkspace {
                id: one.id,
                name: one.name.clone(),
                detail: format!("{} · {}", short_name(symbol), one.timeframe.as_str()),
                open: tabs.is_open(one.id),
                active: one.id == tabs.active().id,
            }
        });
        let state = SearchState {
            symbols: self.market.symbols(),
            failed: self.market.symbols_failed(),
            open: self.market.symbol(place),
            recent: self.market.recent(),
            workspaces: workspaces.collect(),
            locale: self.locale,
        };
        self.ui
            .symbol_search(cx, ids!(symbol_search))
            .show(cx, state);
    }

    pub(in crate::app) fn open_search(&mut self, cx: &mut Cx, typed: &str) {
        if self.market.symbols().is_none() {
            self.market.ask_symbols(cx);
        }
        self.refresh_search(cx);
        self.ui
            .symbol_search(cx, ids!(symbol_search))
            .open(cx, typed);
    }

    pub(in crate::app) fn pick_symbol(&mut self, cx: &mut Cx, symbol: String) {
        self.workspaces.edit(cx, |tabs| tabs.set_symbol(&symbol));
        let timeframe = self.workspaces.tabs().active().timeframe;
        self.page = Page::Chart;
        self.market.remember(cx, &symbol, timeframe);
        self.load_chart(cx);
        self.refresh(cx);
    }
}
