use crate::app::*;

impl App {
    /// A look kept on one chart is that of the next drawing on every chart.
    pub(in crate::app) fn learn_looks(&mut self, cx: &mut Cx, place: usize) {
        let mut looks = None;
        self.with_chart(cx, place, |_, chart| {
            looks = Some(chart.board().styles().clone());
        });
        if self.looks.learn(cx, &looks.unwrap_or_default()) {
            self.refresh_tools(cx);
        }
    }

    pub(in crate::app) fn keep_look(&mut self, cx: &mut Cx, change: LookChange) {
        self.looks.change(cx, change);
        self.refresh_looks(cx);
    }

    /// Every chart and every list of templates has the kept looks.
    pub(in crate::app) fn refresh_looks(&mut self, cx: &mut Cx) {
        cx.global::<KeptLooks>().0 = self.looks.looks().clone();
        self.refresh_tools(cx);
    }
}
