//! Names a script uses that the engine does not have warn once and give `na`;
//! the script keeps running.
use super::output;
use crate::*;

#[test]
fn an_unknown_member_warns_once_and_the_script_runs_on() {
    let out = output(
        "//@version=6\nindicator(\"w\")\nm = matrix.new<float>(2, 2, 1.0)\nx = m.frobnicate()\nt = table.new(position.top_right, 1, 1)\ntable.cell_set_sparkle(t, 0, 0, 1)\nr = request.financial(syminfo.tickerid, \"EPS\", \"FQ\")\nplot(close)\n",
    );
    let messages: Vec<&str> = out
        .warnings
        .iter()
        .map(|one| one.message.as_str())
        .collect();
    assert_eq!(
        messages,
        [
            "matrix.frobnicate is not supported: it returns na (no value)",
            "table.cell_set_sparkle is not supported: it returns na (no value)",
            "request.financial has no data here: it returns na (no value)",
        ]
    );
    assert_eq!(out.warnings[0].line, 4);
    assert_eq!(out.plots[0].values.len(), tests::candles().len());
    assert!(out.plots[0].values.iter().all(|v| !v.is_nan()));
}

#[test]
fn drawings_and_strategy_warn_on_methods_they_lack() {
    let out = output(
        "//@version=6\nstrategy(\"w\")\nvar l = label.new(bar_index, close, \"a\")\nl.set_glow(1)\nstrategy.teleport()\nplot(close)\n",
    );
    let messages: Vec<&str> = out
        .warnings
        .iter()
        .map(|one| one.message.as_str())
        .collect();
    assert_eq!(
        messages,
        [
            "label.set_glow is not supported: it returns na (no value)",
            "strategy.teleport is not supported: it returns na (no value)",
        ]
    );
}

#[test]
fn the_samples_raise_no_warnings() {
    for (name, source) in crate::editor::samples::STRESS {
        let out = output(source);
        assert!(out.warnings.is_empty(), "{name}: {:?}", out.warnings);
    }
}
