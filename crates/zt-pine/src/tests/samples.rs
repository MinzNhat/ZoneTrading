//! Every sample script, fed tick by tick and bar by bar to a session, gives what one full
//! run over the same candles gives.
use super::candles;
use crate::{compile, editor::samples::STRESS, run, Context, Output, Session};
use serde_json::Map;
use zt_core::market::Candle;

const CONTEXT: Context<'_> = Context {
    symbol: "TEST",
    period: "60",
    tick: 0.01,
};

fn fingerprint(out: &Output) -> (Vec<Vec<Option<i64>>>, [usize; 5]) {
    let plots = out
        .plots
        .iter()
        .map(|plot| {
            plot.values
                .iter()
                .map(|v| (!v.is_nan()).then_some((v * 1e6).round() as i64))
                .collect()
        })
        .collect();
    let live = [
        out.labels.iter().flatten().count(),
        out.lines.iter().flatten().count(),
        out.boxes.iter().flatten().count(),
        out.polylines.iter().flatten().count(),
        out.shapes.len(),
    ];
    (plots, live)
}

fn full(source: &str, candles: &[Candle]) -> Output {
    run(&compile(source).unwrap(), candles, &Map::new(), CONTEXT).unwrap()
}

#[test]
fn sessions_match_full_runs_for_every_sample() {
    let all = candles();
    for (name, source) in STRESS {
        let mut session = Session::new(compile(source).unwrap(), Map::new(), CONTEXT);
        let mut shown = all[..150].to_vec();
        session
            .update(&shown)
            .unwrap_or_else(|p| panic!("{name}: {}", p.message));
        for at in 150..158 {
            // Two ticks on the forming bar, then the next bar opens.
            for close in [all[at - 1].close + 0.7, all[at - 1].close - 0.3] {
                let last = shown.last_mut().unwrap();
                last.close = close;
                last.high = last.high.max(close);
                last.low = last.low.min(close);
                let ticked = session.update(&shown).unwrap();
                assert_eq!(
                    fingerprint(&ticked),
                    fingerprint(&full(source, &shown)),
                    "{name} tick at {at}"
                );
            }
            shown.push(all[at]);
            let grown = session.update(&shown).unwrap();
            assert_eq!(
                fingerprint(&grown),
                fingerprint(&full(source, &shown)),
                "{name} bar {at}"
            );
        }
    }
}
