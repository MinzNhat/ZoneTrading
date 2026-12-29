//! A Pine `table` as the chart shows it: a floating panel with the script's own cells.
use super::view::{colour, drawable};
use crate::market::{Grid, GridCell, Table};
use zt_pine::TableOut;

/// The panel of one table, or `None` when no cell was ever set (TradingView draws nothing).
pub fn table(tbl: &TableOut) -> Option<Table> {
    let used = |cell: &zt_pine::TableCellOut| {
        !cell.text.is_empty() || cell.bgcolor.is_some_and(|c| c & 0xff != 0)
    };
    if !tbl.cells.iter().any(|one| !one.text.is_empty()) {
        return None;
    }
    let at = |r: usize, c: usize| &tbl.cells[r * tbl.columns + c];
    // Rows and columns past the last cell set are left out.
    let rows = (0..tbl.rows)
        .rev()
        .find(|&r| (0..tbl.columns).any(|c| used(at(r, c))))
        .map_or(0, |r| r + 1);
    let columns = (0..tbl.columns)
        .rev()
        .find(|&c| (0..rows).any(|r| used(at(r, c))))
        .map_or(0, |c| c + 1);
    // A merge reaches past its own cell: the columns and rows it covers stay.
    let reach = tbl
        .merges
        .iter()
        .filter(|&&(sc, sr, _, _)| sr < tbl.rows && sc < tbl.columns && used(at(sr, sc)));
    let (columns, rows) = reach.fold((columns, rows), |(c, r), &(_, _, ec, er)| {
        (
            c.max((ec + 1).min(tbl.columns)),
            r.max((er + 1).min(tbl.rows)),
        )
    });
    // Rows merged across the whole table at its top read as its title, in the panel's header.
    let whole = |r: usize| {
        tbl.columns > 1
            && tbl
                .merges
                .iter()
                .any(|&(sc, sr, ec, er)| sc == 0 && ec + 1 >= columns && sr <= r && r <= er)
    };
    let mut title = Vec::new();
    let mut skip = 0;
    while skip < rows && whole(skip) {
        let text = &at(skip, 0).text;
        if !text.is_empty() {
            title.push(text.clone());
        }
        skip += 1;
    }
    let mut cells = Vec::with_capacity((rows - skip) * columns);
    for r in skip..rows {
        for c in 0..columns {
            cells.push(cell(at(r, c)));
        }
    }
    let spans = tbl
        .merges
        .iter()
        .filter(|&&(_, sr, _, er)| er >= skip && sr < rows && skip < rows)
        .map(|&(sc, sr, ec, er)| {
            let last_column = ec.min(columns.saturating_sub(1));
            let last_row = er.min(rows - 1).saturating_sub(skip);
            (sc, sr.max(skip) - skip, last_column, last_row)
        })
        .filter(|&(sc, sr, ec, er)| sc <= ec && sr <= er && (sc, sr) != (ec, er))
        .collect();
    let paint = |c: Option<u32>| c.filter(|one| one & 0xff != 0).map(colour);
    Some(Table {
        corner: tbl.position.replace('_', " "),
        title,
        head: Vec::new(),
        rows: Vec::new(),
        fresh: Vec::new(),
        grid: Some(Grid {
            columns,
            rows: rows - skip,
            cells,
            spans,
            back: paint(tbl.bgcolor),
            border: paint(tbl.border_colour),
            frame: paint(tbl.frame_colour),
        }),
    })
}

fn cell(one: &zt_pine::TableCellOut) -> GridCell {
    let size = match one.text_size.trim_start_matches("size.") {
        "tiny" => 8.0,
        "small" => 9.5,
        "large" => 13.0,
        "huge" => 16.0,
        _ => 10.5,
    };
    let align = match one
        .halign
        .trim_start_matches("text.")
        .trim_start_matches("align_")
    {
        "left" => 0.0,
        "right" => 1.0,
        _ => 0.5,
    };
    GridCell {
        text: drawable(&one.text),
        back: one.bgcolor.filter(|c| c & 0xff != 0).map(colour),
        ink: one.text_colour.map(colour),
        size,
        align,
        tooltip: one.tooltip.clone(),
    }
}
