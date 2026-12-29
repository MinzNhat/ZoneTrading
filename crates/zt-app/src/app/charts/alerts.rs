use crate::app::*;

impl App {
    pub(in crate::app) fn tell_crossed(
        &mut self,
        cx: &mut Cx,
        place: usize,
        id: &str,
        price: &str,
    ) {
        let mut found = None;
        self.with_chart(cx, place, |_, chart| found = chart.board().get(id).cloned());
        let Some(drawing) = found else {
            return;
        };
        let symbol = self.market.symbol(place).to_string();
        self.tell_alert(cx, &symbol, &drawing, price);
    }

    /// A line of a symbol no chart shows: told the same way, its price as the line's.
    pub(in crate::app) fn tell_far_crossed(&mut self, cx: &mut Cx, crossing: Crossing) {
        let line = crossing.drawing.number("price").unwrap_or(crossing.price);
        let text = format!("{line}");
        let digits = text.split('.').nth(1).map_or(0, str::len).clamp(2, 6);
        let price = format!("{:.*}", digits, crossing.price);
        self.tell_alert(cx, &crossing.symbol, &crossing.drawing, &price);
    }

    fn tell_alert(&mut self, cx: &mut Cx, full: &str, drawing: &Drawing, price: &str) {
        let id = drawing.id().to_string();
        let tool = Tool::made(drawing).map_or("", |tool| self.locale.drawing_tool(tool.id));
        let symbol = short_name(full);
        let text = match drawing.word("alertMessage") {
            Some(own) => own.to_string(),
            None => self
                .locale
                .text(Message::Crossed)
                .replace("{symbol}", symbol)
                .replace("{tool}", &tool.to_lowercase())
                .replace("{price}", price),
        };
        // A price alert is the one that must be seen: it waits longer, in the warning colour.
        let title = self
            .locale
            .text(Message::PriceAlertTitle)
            .replace("{symbol}", symbol);
        self.notify_as(cx, NoticeTone::Warning, &title, &text);
        self.app_notices.post(cx, &title, &text);
        let key = format!("{full}:{id}:{price}");
        self.telegram.alert(cx, &key, &text);
    }
}
