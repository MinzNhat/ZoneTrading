//! `table.*`: grids of text a script pins to a corner of the chart.
use crate::{
    library::builtins::word,
    run::eval::{Args, Done, Run, Value},
    TableCellOut, TableOut,
};

const MAX_TABLE_DIM: usize = 64;

pub fn table(run: &mut Run, name: &str, args: Args) -> Done<Value> {
    if name == "new" {
        let columns = (args.num_or(1, "columns", 1.0).max(1.0) as usize).min(MAX_TABLE_DIM);
        let rows = (args.num_or(2, "rows", 1.0).max(1.0) as usize).min(MAX_TABLE_DIM);
        run.out.tables.push(Some(TableOut {
            position: word(&args, 0, "position", "top_right"),
            columns,
            rows,
            bgcolor: args.colour(3, "bgcolor"),
            frame_colour: args.colour(4, "frame_color"),
            border_colour: args.colour(6, "border_color"),
            cells: vec![TableCellOut::default(); columns * rows],
            merges: Vec::new(),
            forced: args.flag(usize::MAX, "force_overlay", false),
        }));
        return Ok(Value::Handle("table", run.out.tables.len() - 1));
    }
    let Some(Value::Handle("table", id)) = args.get(0, "table_id") else {
        return Ok(Value::Na);
    };
    if name == "delete" {
        if let Some(slot) = run.out.tables.get_mut(id) {
            *slot = None;
        }
        return Ok(Value::Na);
    }
    let Some(Some(tbl)) = run.out.tables.get_mut(id) else {
        return Ok(Value::Na);
    };
    if let Some(field) = name.strip_prefix("cell_set_") {
        let known = cell_at(tbl, &args).is_none_or(|cell| set_field(cell, field, &args, 3));
        if !known {
            run.unsupported("table", name);
        }
        return Ok(Value::Na);
    }
    let mut known = true;
    match name {
        "cell" => {
            if let Some(cell) = cell_at(tbl, &args) {
                if let Some(t) = args.text(3, "text") {
                    cell.text = t;
                }
                if let Some(c) = args.colour(6, "text_color") {
                    cell.text_colour = Some(c);
                }
                cell.halign = word(&args, 7, "text_halign", "center");
                cell.text_size = word(&args, 9, "text_size", "normal");
                if let Some(bg) = args.colour(10, "bgcolor") {
                    cell.bgcolor = Some(bg);
                }
                if let Some(tip) = args.text(11, "tooltip") {
                    cell.tooltip = tip;
                }
            }
        }
        "clear" => {
            let (sc, sr, ec, er) = span(tbl, &args);
            for r in sr..=er {
                for c in sc..=ec {
                    tbl.cells[r * tbl.columns + c] = TableCellOut::default();
                }
            }
            tbl.merges
                .retain(|m| m.0 > ec || m.2 < sc || m.1 > er || m.3 < sr);
        }
        // The top-left cell of the span covers the rest, which no longer show their own text.
        "merge_cells" => {
            let (sc, sr, ec, er) = span(tbl, &args);
            if (sc, sr) != (ec, er) {
                tbl.merges
                    .retain(|m| m.0 > ec || m.2 < sc || m.1 > er || m.3 < sr);
                tbl.merges.push((sc, sr, ec, er));
            }
        }
        "set_bgcolor" => tbl.bgcolor = args.colour(1, "bgcolor"),
        "set_border_color" => tbl.border_colour = args.colour(1, "border_color"),
        "set_frame_color" => tbl.frame_colour = args.colour(1, "frame_color"),
        "set_position" => tbl.position = word(&args, 1, "position", &tbl.position),
        _ => known = false,
    }
    if !known {
        run.unsupported("table", name);
    }
    Ok(Value::Na)
}

/// The cell a call names by its column and row, when it is inside the table.
fn cell_at<'a>(tbl: &'a mut TableOut, args: &Args) -> Option<&'a mut TableCellOut> {
    let col = usize::try_from(args.num_or(1, "column", -1.0) as isize).ok()?;
    let row = usize::try_from(args.num_or(2, "row", -1.0) as isize).ok()?;
    (col < tbl.columns && row < tbl.rows).then(|| &mut tbl.cells[row * tbl.columns + col])
}

/// Sets one field of a cell; false when the field is not one a cell has.
fn set_field(cell: &mut TableCellOut, field: &str, args: &Args, at: usize) -> bool {
    match field {
        "text" => cell.text = args.text(at, "text").unwrap_or_default(),
        "bgcolor" => cell.bgcolor = args.colour(at, "bgcolor"),
        "text_color" => cell.text_colour = args.colour(at, "text_color"),
        "text_size" => cell.text_size = word(args, at, "text_size", "normal"),
        "text_halign" => cell.halign = word(args, at, "text_halign", "center"),
        "tooltip" => cell.tooltip = args.text(at, "tooltip").unwrap_or_default(),
        _ => return false,
    }
    true
}

/// The columns and rows from `start_column, start_row` to `end_column, end_row`, inside the table.
fn span(tbl: &TableOut, args: &Args) -> (usize, usize, usize, usize) {
    let last_col = tbl.columns.saturating_sub(1);
    let last_row = tbl.rows.saturating_sub(1);
    let at = |i: usize, name: &str, usual: usize, most: usize| {
        (args.num_or(i, name, usual as f64).max(0.0) as usize).min(most)
    };
    let (sc, sr) = (
        at(1, "start_column", 0, last_col),
        at(2, "start_row", 0, last_row),
    );
    let (ec, er) = (
        at(3, "end_column", last_col, last_col),
        at(4, "end_row", last_row, last_row),
    );
    (sc.min(ec), sr.min(er), sc.max(ec), sr.max(er))
}
