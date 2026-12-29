//! `matrix.*`: two-dimensional arrays of values.
use crate::{
    library::ta::{mode_of, percentile},
    run::eval::{Args, Done, MatrixData, Run, Value},
};
use std::{cell::RefCell, rc::Rc};

const MAX_MATRIX_CELLS: usize = 100_000;

/// The calls `maths` answers.
const MATHS: &[&str] = &[
    "sum",
    "diff",
    "mult",
    "reshape",
    "reverse",
    "submatrix",
    "concat",
    "trace",
    "is_identity",
    "is_diagonal",
    "is_symmetric",
    "avg",
    "min",
    "max",
    "median",
    "mode",
    "det",
    "rank",
    "eigenvalues",
    "eigenvectors",
    "inv",
    "pinv",
];

pub fn matrix(run: &mut Run, name: &str, args: Args) -> Done<Value> {
    if name == "new" || name.starts_with("new_") {
        let rows = (args.num_or(0, "rows", 0.0).max(0.0) as usize).min(1000);
        let cols = (args.num_or(1, "columns", 0.0).max(0.0) as usize).min(1000);
        let init = args.get(2, "initial_value").unwrap_or(Value::Na);
        let total = rows.saturating_mul(cols).min(MAX_MATRIX_CELLS);
        return Ok(Value::Matrix(Rc::new(RefCell::new(MatrixData {
            rows,
            cols,
            data: vec![init; total],
        }))));
    }
    let Some(Value::Matrix(mat)) = args.get(0, "id") else {
        return Ok(Value::Na);
    };
    let out = match name {
        "rows" => Value::Num(mat.borrow().rows as f64),
        "columns" => Value::Num(mat.borrow().cols as f64),
        "elements_count" => Value::Num(mat.borrow().data.len() as f64),
        "is_square" => {
            let m = mat.borrow();
            Value::Bool(m.rows == m.cols && m.rows > 0)
        }
        "is_zero" => {
            let m = mat.borrow();
            Value::Bool(m.data.iter().all(|v| v.num() == 0.0))
        }
        "get" => {
            let r = args.num_or(1, "row", -1.0) as isize;
            let c = args.num_or(2, "column", -1.0) as isize;
            let m = mat.borrow();
            if r >= 0 && c >= 0 && (r as usize) < m.rows && (c as usize) < m.cols {
                m.data
                    .get(r as usize * m.cols + c as usize)
                    .cloned()
                    .unwrap_or_default()
            } else {
                Value::Na
            }
        }
        "set" => {
            let r = args.num_or(1, "row", -1.0) as isize;
            let c = args.num_or(2, "column", -1.0) as isize;
            let val = args.get(3, "value").unwrap_or_default();
            let mut m = mat.borrow_mut();
            if r >= 0 && c >= 0 && (r as usize) < m.rows && (c as usize) < m.cols {
                let idx = r as usize * m.cols + c as usize;
                if idx < m.data.len() {
                    m.data[idx] = val;
                }
            }
            Value::Na
        }
        "fill" => {
            let val = args.get(1, "value").unwrap_or_default();
            let from_r = args.num_or(2, "from_row", 0.0).max(0.0) as usize;
            let mut m = mat.borrow_mut();
            let to_r = (args.num_or(3, "to_row", m.rows as f64).max(0.0) as usize).min(m.rows);
            let from_c = args.num_or(4, "from_column", 0.0).max(0.0) as usize;
            let to_c = (args.num_or(5, "to_column", m.cols as f64).max(0.0) as usize).min(m.cols);
            let cols = m.cols;
            for r in from_r..to_r {
                for c in from_c..to_c {
                    if let Some(slot) = m.data.get_mut(r * cols + c) {
                        *slot = val.clone();
                    }
                }
            }
            Value::Na
        }
        "copy" => Value::Matrix(Rc::new(RefCell::new(mat.borrow().clone()))),
        "row" => {
            let r = args.num_or(1, "row", -1.0) as isize;
            let m = mat.borrow();
            let items = if r >= 0 && (r as usize) < m.rows {
                let start = r as usize * m.cols;
                let end = (start + m.cols).min(m.data.len());
                m.data[start..end].to_vec()
            } else {
                Vec::new()
            };
            Value::List(Rc::new(RefCell::new(items)))
        }
        "col" => {
            let c = args.num_or(1, "column", -1.0) as isize;
            let m = mat.borrow();
            let mut items = Vec::new();
            if c >= 0 && (c as usize) < m.cols {
                for r in 0..m.rows {
                    if let Some(v) = m.data.get(r * m.cols + c as usize) {
                        items.push(v.clone());
                    }
                }
            }
            Value::List(Rc::new(RefCell::new(items)))
        }
        "add_row" => {
            let mut m = mat.borrow_mut();
            let at = (args.num_or(1, "row", m.rows as f64).max(0.0) as usize).min(m.rows);
            let mut row = match args.get(2, "array_id") {
                Some(Value::List(arr)) => arr.borrow().clone(),
                _ => vec![Value::Na; m.cols],
            };
            if m.cols == 0 && !row.is_empty() {
                m.cols = row.len();
            }
            row.resize(m.cols, Value::Na);
            let insert_at = (at * m.cols).min(m.data.len());
            m.data.splice(insert_at..insert_at, row);
            m.rows += 1;
            Value::Na
        }
        "remove_row" => {
            let mut m = mat.borrow_mut();
            let at = args.num_or(1, "row", (m.rows.saturating_sub(1)) as f64) as isize;
            if at >= 0 && (at as usize) < m.rows {
                let start = at as usize * m.cols;
                let end = (start + m.cols).min(m.data.len());
                let removed: Vec<Value> = m.data.drain(start..end).collect();
                m.rows -= 1;
                Value::List(Rc::new(RefCell::new(removed)))
            } else {
                Value::List(Rc::new(RefCell::new(Vec::new())))
            }
        }
        "add_col" => {
            let mut m = mat.borrow_mut();
            let at = (args.num_or(1, "column", m.cols as f64).max(0.0) as usize).min(m.cols);
            let mut col = match args.get(2, "array_id") {
                Some(Value::List(arr)) => arr.borrow().clone(),
                _ => vec![Value::Na; m.rows],
            };
            if m.rows == 0 && !col.is_empty() {
                m.rows = col.len();
            }
            col.resize(m.rows, Value::Na);
            let new_cols = m.cols + 1;
            let mut next = Vec::with_capacity(m.rows * new_cols);
            for (r, item) in col.iter().enumerate().take(m.rows) {
                for c in 0..new_cols {
                    if c == at {
                        next.push(item.clone());
                    } else {
                        let old_c = if c > at { c - 1 } else { c };
                        next.push(m.data.get(r * m.cols + old_c).cloned().unwrap_or_default());
                    }
                }
            }
            m.cols = new_cols;
            m.data = next;
            Value::Na
        }
        "remove_col" => {
            let mut m = mat.borrow_mut();
            let at = args.num_or(1, "column", (m.cols.saturating_sub(1)) as f64) as isize;
            if at >= 0 && (at as usize) < m.cols {
                let cut = at as usize;
                let mut removed = Vec::with_capacity(m.rows);
                let mut next = Vec::with_capacity(m.rows * (m.cols - 1));
                for r in 0..m.rows {
                    for c in 0..m.cols {
                        let v = m.data.get(r * m.cols + c).cloned().unwrap_or_default();
                        if c == cut {
                            removed.push(v);
                        } else {
                            next.push(v);
                        }
                    }
                }
                m.cols -= 1;
                m.data = next;
                Value::List(Rc::new(RefCell::new(removed)))
            } else {
                Value::List(Rc::new(RefCell::new(Vec::new())))
            }
        }
        "swap_rows" => {
            let r1 = args.num_or(1, "row1", -1.0) as isize;
            let r2 = args.num_or(2, "row2", -1.0) as isize;
            let mut m = mat.borrow_mut();
            if r1 >= 0 && r2 >= 0 && (r1 as usize) < m.rows && (r2 as usize) < m.rows && r1 != r2 {
                let cols = m.cols;
                for c in 0..cols {
                    m.data.swap(r1 as usize * cols + c, r2 as usize * cols + c);
                }
            }
            Value::Na
        }
        "swap_columns" => {
            let c1 = args.num_or(1, "column1", -1.0) as isize;
            let c2 = args.num_or(2, "column2", -1.0) as isize;
            let mut m = mat.borrow_mut();
            if c1 >= 0 && c2 >= 0 && (c1 as usize) < m.cols && (c2 as usize) < m.cols && c1 != c2 {
                let cols = m.cols;
                for r in 0..m.rows {
                    m.data.swap(r * cols + c1 as usize, r * cols + c2 as usize);
                }
            }
            Value::Na
        }
        "transpose" => {
            let m = mat.borrow();
            let mut data = Vec::with_capacity(m.data.len());
            for c in 0..m.cols {
                for r in 0..m.rows {
                    data.push(m.data.get(r * m.cols + c).cloned().unwrap_or_default());
                }
            }
            Value::Matrix(Rc::new(RefCell::new(MatrixData {
                rows: m.cols,
                cols: m.rows,
                data,
            })))
        }
        _ if MATHS.contains(&name) => {
            return Ok(maths(name, &mat.borrow(), &args).unwrap_or(Value::Na))
        }
        _ => {
            run.unsupported("matrix", name);
            Value::Na
        }
    };
    Ok(out)
}

fn wrap(rows: usize, cols: usize, data: Vec<Value>) -> Value {
    Value::Matrix(Rc::new(RefCell::new(MatrixData { rows, cols, data })))
}

fn numbers(m: &MatrixData) -> Vec<f64> {
    m.data
        .iter()
        .map(Value::num)
        .filter(|v| !v.is_nan())
        .collect()
}

/// The arithmetic and statistics of a matrix: `sum`, `mult`, `reshape`, `median`…
fn maths(name: &str, m: &MatrixData, args: &Args) -> Option<Value> {
    let cell = |at: usize| m.data.get(at).map_or(f64::NAN, Value::num);
    let other = args.get(1, "id2");
    let nums = numbers(m);
    let one = |value: f64| {
        Some(if value.is_nan() {
            Value::Na
        } else {
            Value::Num(value)
        })
    };
    match name {
        // A matrix plus a matrix of the same size, or plus a number.
        "sum" | "diff" => {
            let sign = if name == "sum" { 1.0 } else { -1.0 };
            let data = match other? {
                Value::Matrix(b) => {
                    let b = b.borrow();
                    if (b.rows, b.cols) != (m.rows, m.cols) {
                        return None;
                    }
                    (0..m.data.len())
                        .map(|at| Value::Num(cell(at) + sign * b.data[at].num()))
                        .collect()
                }
                value => {
                    let n = value.num();
                    (0..m.data.len())
                        .map(|at| Value::Num(cell(at) + sign * n))
                        .collect()
                }
            };
            Some(wrap(m.rows, m.cols, data))
        }
        "mult" => match other? {
            Value::Matrix(b) => {
                let b = b.borrow();
                if m.cols != b.rows {
                    return None;
                }
                let mut data = Vec::with_capacity(m.rows * b.cols);
                for r in 0..m.rows {
                    for c in 0..b.cols {
                        let total: f64 = (0..m.cols)
                            .map(|k| cell(r * m.cols + k) * b.data[k * b.cols + c].num())
                            .sum();
                        data.push(Value::Num(total));
                    }
                }
                Some(wrap(m.rows, b.cols, data))
            }
            // A matrix times a column of numbers gives an array.
            Value::List(list) => {
                let list = list.borrow();
                if list.len() != m.cols {
                    return None;
                }
                let out = (0..m.rows)
                    .map(|r| {
                        let total: f64 = (0..m.cols)
                            .map(|k| cell(r * m.cols + k) * list[k].num())
                            .sum();
                        Value::Num(total)
                    })
                    .collect();
                Some(Value::List(Rc::new(RefCell::new(out))))
            }
            value => {
                let n = value.num();
                let data = (0..m.data.len())
                    .map(|at| Value::Num(cell(at) * n))
                    .collect();
                Some(wrap(m.rows, m.cols, data))
            }
        },
        "reshape" => {
            let rows = args.num(1, "rows").max(0.0) as usize;
            let cols = args.num(2, "columns").max(0.0) as usize;
            (rows * cols == m.data.len()).then(|| wrap(rows, cols, m.data.clone()))
        }
        "reverse" => {
            let mut data = m.data.clone();
            data.reverse();
            Some(wrap(m.rows, m.cols, data))
        }
        "submatrix" => {
            let from_r = args.num_or(1, "from_row", 0.0).max(0.0) as usize;
            let to_r = (args.num_or(2, "to_row", m.rows as f64) as usize).min(m.rows);
            let from_c = args.num_or(3, "from_column", 0.0).max(0.0) as usize;
            let to_c = (args.num_or(4, "to_column", m.cols as f64) as usize).min(m.cols);
            let mut data = Vec::new();
            for r in from_r..to_r {
                for c in from_c..to_c {
                    data.push(m.data[r * m.cols + c].clone());
                }
            }
            Some(wrap(
                to_r.saturating_sub(from_r),
                to_c.saturating_sub(from_c),
                data,
            ))
        }
        "concat" => {
            let Value::Matrix(b) = other? else {
                return None;
            };
            let b = b.borrow();
            if b.cols != m.cols {
                return None;
            }
            let mut data = m.data.clone();
            data.extend(b.data.iter().cloned());
            Some(wrap(m.rows + b.rows, m.cols, data))
        }
        "trace" => one((0..m.rows.min(m.cols)).map(|i| cell(i * m.cols + i)).sum()),
        "is_identity" | "is_diagonal" => {
            let square = m.rows == m.cols && m.rows > 0;
            Some(Value::Bool(
                square
                    && (0..m.rows).all(|r| {
                        (0..m.cols).all(|c| {
                            let v = cell(r * m.cols + c);
                            if r == c {
                                name == "is_diagonal" || v == 1.0
                            } else {
                                v == 0.0
                            }
                        })
                    }),
            ))
        }
        "is_symmetric" => Some(Value::Bool(
            m.rows == m.cols
                && (0..m.rows)
                    .all(|r| (0..m.cols).all(|c| cell(r * m.cols + c) == cell(c * m.cols + r))),
        )),
        _ if nums.is_empty() => Some(Value::Na),
        "avg" => one(nums.iter().sum::<f64>() / nums.len() as f64),
        "min" => one(nums.iter().copied().fold(f64::INFINITY, f64::min)),
        "max" => one(nums.iter().copied().fold(f64::NEG_INFINITY, f64::max)),
        "median" => one(percentile(&nums, 50.0, true)),
        "mode" => one(mode_of(&nums)),
        "det" => {
            let square = (m.rows == m.cols).then(|| grid(m))?;
            one(eliminate(square, None).0)
        }
        "rank" => one(rank_of(grid(m)) as f64),
        "eigenvalues" => {
            let square = (m.rows == m.cols).then(|| grid(m))?;
            let (values, _) = super::eigen::eigen(&square);
            let items = values.into_iter().map(Value::Num).collect();
            Some(Value::List(Rc::new(RefCell::new(items))))
        }
        "eigenvectors" => {
            let square = (m.rows == m.cols).then(|| grid(m))?;
            let (_, rows) = super::eigen::eigen(&square);
            let data = rows.into_iter().flatten().map(Value::Num).collect();
            Some(wrap(m.rows, m.cols, data))
        }
        "inv" | "pinv" => {
            let square = (m.rows == m.cols).then(|| grid(m))?;
            let n = m.rows;
            let mut unit = vec![vec![0.0; n]; n];
            for (i, row) in unit.iter_mut().enumerate() {
                row[i] = 1.0;
            }
            let (det, inverse) = eliminate(square, Some(unit));
            let inverse = inverse.filter(|_| det.abs() > 1e-12)?;
            let data = inverse.into_iter().flatten().map(Value::Num).collect();
            Some(wrap(n, n, data))
        }
        _ => None,
    }
}

/// The cells as rows of numbers.
fn grid(m: &MatrixData) -> Vec<Vec<f64>> {
    (0..m.rows)
        .map(|r| {
            (0..m.cols)
                .map(|c| m.data.get(r * m.cols + c).map_or(f64::NAN, Value::num))
                .collect()
        })
        .collect()
}

/// Gauss-Jordan elimination with partial pivoting: the determinant, and `with` turned into
/// the inverse when one is given.
fn eliminate(
    mut a: Vec<Vec<f64>>,
    mut with: Option<Vec<Vec<f64>>>,
) -> (f64, Option<Vec<Vec<f64>>>) {
    let n = a.len();
    let mut det = 1.0;
    for col in 0..n {
        let pivot = (col..n).max_by(|&x, &y| a[x][col].abs().total_cmp(&a[y][col].abs()));
        let Some(pivot) = pivot.filter(|&p| a[p][col].abs() > 1e-12) else {
            return (0.0, None);
        };
        if pivot != col {
            a.swap(pivot, col);
            if let Some(w) = &mut with {
                w.swap(pivot, col);
            }
            det = -det;
        }
        let lead = a[col][col];
        det *= lead;
        for cell in a[col].iter_mut() {
            *cell /= lead;
        }
        if let Some(w) = &mut with {
            for cell in w[col].iter_mut() {
                *cell /= lead;
            }
        }
        for r in 0..n {
            if r == col {
                continue;
            }
            let factor = a[r][col];
            if factor == 0.0 {
                continue;
            }
            for c in 0..n {
                a[r][c] -= factor * a[col][c];
            }
            if let Some(w) = &mut with {
                for c in 0..n {
                    let v = w[col][c];
                    w[r][c] -= factor * v;
                }
            }
        }
    }
    (det, with)
}

/// How many rows stay independent after elimination.
fn rank_of(mut a: Vec<Vec<f64>>) -> usize {
    let (rows, cols) = (a.len(), a.first().map_or(0, Vec::len));
    let mut rank = 0;
    for col in 0..cols {
        let pivot = (rank..rows).max_by(|&x, &y| a[x][col].abs().total_cmp(&a[y][col].abs()));
        let Some(pivot) = pivot.filter(|&p| a[p][col].abs() > 1e-9) else {
            continue;
        };
        a.swap(pivot, rank);
        for r in 0..rows {
            if r != rank {
                let factor = a[r][col] / a[rank][col];
                for c in 0..cols {
                    a[r][c] -= factor * a[rank][c];
                }
            }
        }
        rank += 1;
        if rank == rows {
            break;
        }
    }
    rank
}
