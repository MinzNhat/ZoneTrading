//! `array.*`: lists the script keeps, changed in place, plus their statistics.
use crate::{
    library::builtins::word,
    library::ta,
    run::eval::{same, Args, Done, Run, Value},
};
use std::{cell::RefCell, rc::Rc};

fn list(items: Vec<Value>) -> Value {
    Value::List(Rc::new(RefCell::new(items)))
}

/// The numbers of a list, its `na`s left out.
fn numbers(items: &[Value]) -> Vec<f64> {
    items
        .iter()
        .map(Value::num)
        .filter(|one| !one.is_nan())
        .collect()
}

fn mean(values: &[f64]) -> f64 {
    values.iter().sum::<f64>() / values.len() as f64
}

/// Biased divides by the count, unbiased by one less.
fn variance(values: &[f64], biased: bool) -> f64 {
    let average = mean(values);
    let total: f64 = values.iter().map(|one| (one - average).powi(2)).sum();
    total
        / if biased {
            values.len() as f64
        } else {
            values.len() as f64 - 1.0
        }
}

fn median(values: &[f64]) -> f64 {
    if values.is_empty() {
        return f64::NAN;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let middle = sorted.len() / 2;
    if sorted.len() % 2 == 1 {
        sorted[middle]
    } else {
        (sorted[middle - 1] + sorted[middle]) / 2.0
    }
}

/// Counting from the end when negative, as Pine does.
fn place(len: usize, index: f64) -> Option<usize> {
    let index = if index < 0.0 {
        len as f64 + index
    } else {
        index
    };
    (index >= 0.0 && (index as usize) < len).then_some(index as usize)
}

/// A start and end clamped into the list.
fn span(len: usize, args: &Args, from: usize, to: usize) -> (usize, usize) {
    let start = args.num_or(from, "index_from", 0.0).max(0.0) as usize;
    let end = args.num_or(to, "index_to", len as f64).max(0.0) as usize;
    (start.min(len), end.min(len).max(start.min(len)))
}

/// The `nth` greatest (or least) number, 0 for the extreme itself.
fn ranked(values: &[f64], nth: f64, most: bool) -> f64 {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    if most {
        sorted.reverse();
    }
    let nth = if nth.is_nan() {
        0
    } else {
        nth.max(0.0) as usize
    };
    sorted.get(nth).copied().unwrap_or(f64::NAN)
}

/// Where `value` is, or would go, in an ascending list: `leftmost` gives the first place.
fn search(values: &[Value], value: f64, leftmost: bool) -> usize {
    values.partition_point(|one| {
        if leftmost {
            one.num() < value
        } else {
            one.num() <= value
        }
    })
}

/// Pine's most elements in one array.
const MOST_ITEMS: usize = 100_000;
const TOO_MANY: &str = "An array can hold at most 100,000 elements";

pub fn call(run: &mut Run, action: &str, args: Args) -> Done<Value> {
    if let Some(_kind) = action.strip_prefix("new") {
        let size = args.num_or(0, "size", 0.0).max(0.0) as usize;
        if size > MOST_ITEMS {
            return run.fail(TOO_MANY);
        }
        let usual = args.get(1, "initial_value").unwrap_or_default();
        return Ok(list(vec![usual; size]));
    }
    if action == "from" {
        return Ok(list(args.list.clone()));
    }
    let Some(Value::List(shared)) = args.get(0, "id") else {
        return run.fail("Expected an array");
    };
    if action == "covariance" {
        let Some(Value::List(other)) = args.get(1, "id2") else {
            return run.fail("Expected an array");
        };
        let x = numbers(&shared.borrow());
        let y = numbers(&other.borrow());
        let count = x.len().min(y.len());
        let (mx, my) = (mean(&x[..count]), mean(&y[..count]));
        let total: f64 = (0..count).map(|at| (x[at] - mx) * (y[at] - my)).sum();
        let biased = args.flag(2, "biased", true);
        let divisor = if biased {
            count
        } else {
            count.saturating_sub(1)
        };
        return Ok(Value::Num(total / divisor as f64));
    }
    let growing = matches!(action, "push" | "unshift" | "insert" | "concat");
    if growing && shared.borrow().len() >= MOST_ITEMS {
        return run.fail(TOO_MANY);
    }
    let mut items = shared.borrow_mut();
    let found = match action {
        "push" => {
            items.push(args.get(1, "value").unwrap_or_default());
            Value::Na
        }
        "concat" => {
            if let Some(Value::List(other)) = args.get(1, "id2") {
                if Rc::ptr_eq(&shared, &other) {
                    let cloned = items.clone();
                    items.extend(cloned);
                } else {
                    items.extend(other.borrow().iter().cloned());
                }
            }
            if items.len() > MOST_ITEMS {
                return run.fail(TOO_MANY);
            }
            Value::List(shared.clone())
        }
        "unshift" => {
            items.insert(0, args.get(1, "value").unwrap_or_default());
            Value::Na
        }
        "pop" => items.pop().unwrap_or_default(),
        "shift" => {
            if items.is_empty() {
                Value::Na
            } else {
                items.remove(0)
            }
        }
        "get" => match place(items.len(), args.num(1, "index")) {
            Some(at) => items[at].clone(),
            None => return run.fail("Array index out of range"),
        },
        "set" => match place(items.len(), args.num(1, "index")) {
            Some(at) => {
                items[at] = args.get(2, "value").unwrap_or_default();
                Value::Na
            }
            None => return run.fail("Array index out of range"),
        },
        "insert" => {
            let at = (args.num(1, "index").max(0.0) as usize).min(items.len());
            items.insert(at, args.get(2, "value").unwrap_or_default());
            Value::Na
        }
        "remove" => match place(items.len(), args.num(1, "index")) {
            Some(at) => items.remove(at),
            None => Value::Na,
        },
        "clear" => {
            items.clear();
            Value::Na
        }
        "fill" => {
            let value = args.get(1, "value").unwrap_or_default();
            let (start, end) = span(items.len(), &args, 2, 3);
            for one in &mut items[start..end] {
                *one = value.clone();
            }
            Value::Na
        }
        "slice" => {
            let (start, end) = span(items.len(), &args, 1, 2);
            list(items[start..end].to_vec())
        }
        "join" => {
            let between = args.text(1, "separator").unwrap_or_default();
            let parts: Vec<String> = items.iter().map(Value::text).collect();
            Value::Text(Rc::from(parts.join(&between)))
        }
        "size" => Value::Num(items.len() as f64),
        "first" => items.first().cloned().unwrap_or_default(),
        "last" => items.last().cloned().unwrap_or_default(),
        "includes" => {
            let value = args.get(1, "value").unwrap_or_default();
            Value::Bool(items.iter().any(|one| same(one, &value)))
        }
        "indexof" | "lastindexof" => {
            let value = args.get(1, "value").unwrap_or_default();
            let hit = |one: &Value| same(one, &value);
            let found = if action == "indexof" {
                items.iter().position(hit)
            } else {
                items.iter().rposition(hit)
            };
            Value::Num(found.map_or(-1.0, |at| at as f64))
        }
        "every" => Value::Bool(items.iter().all(Value::truth)),
        "some" => Value::Bool(items.iter().any(Value::truth)),
        "copy" => list(items.clone()),
        "reverse" => {
            items.reverse();
            Value::Na
        }
        "sort" => {
            let down = word(&args, 1, "order", "ascending") == "descending";
            items.sort_by(ordered);
            if down {
                items.reverse();
            }
            Value::Na
        }
        // The places of the items in sorted order; the array itself stays as it is.
        "sort_indices" => {
            let down = word(&args, 1, "order", "ascending") == "descending";
            let mut places: Vec<usize> = (0..items.len()).collect();
            places.sort_by(|a, b| ordered(&items[*a], &items[*b]));
            if down {
                places.reverse();
            }
            list(places.into_iter().map(|at| Value::Num(at as f64)).collect())
        }
        "binary_search" => {
            let value = args.num(1, "val");
            let at = search(&items, value, true);
            let hit = items.get(at).is_some_and(|one| one.num() == value);
            Value::Num(if hit { at as f64 } else { -1.0 })
        }
        "binary_search_leftmost" | "binary_search_rightmost" => {
            let value = args.num(1, "val");
            let left = search(&items, value, true);
            let hit = items.get(left).is_some_and(|one| one.num() == value);
            let at = match (hit, action == "binary_search_leftmost") {
                (true, true) => left,
                (true, false) => search(&items, value, false) - 1,
                // Not there: the place before which it would go, or the one after it.
                (false, true) => left.saturating_sub(1),
                (false, false) => left,
            };
            Value::Num(at as f64)
        }
        "abs" => list(
            items
                .iter()
                .map(|one| Value::Num(one.num().abs()))
                .collect(),
        ),
        "standardize" => {
            let values = numbers(&items);
            let (average, deviation) = (mean(&values), variance(&values, true).sqrt());
            list(
                values
                    .into_iter()
                    .map(|one| Value::Num((one - average) / deviation))
                    .collect(),
            )
        }
        "percentrank" => {
            let values = numbers(&items);
            let value = match place(items.len(), args.num(1, "index")) {
                Some(at) => items[at].num(),
                None => return run.fail("Array index out of range"),
            };
            let below = values.iter().filter(|one| **one <= value).count();
            Value::Num((100.0 * below as f64 - 100.0) / (values.len() as f64 - 1.0))
        }
        _ => return statistic(run, action, &args, &numbers(&items)),
    };
    Ok(found)
}

/// One number from all the numbers of a list.
fn statistic(run: &mut Run, action: &str, args: &Args, values: &[f64]) -> Done<Value> {
    let biased = || args.flag(1, "biased", true);
    let found = match action {
        "sum" => values.iter().sum(),
        "avg" => mean(values),
        "max" => ranked(values, args.num(1, "nth"), true),
        "min" => ranked(values, args.num(1, "nth"), false),
        "range" if values.is_empty() => f64::NAN,
        "range" => ranked(values, 0.0, true) - ranked(values, 0.0, false),
        "median" => median(values),
        "mode" => ta::mode_of(values),
        "variance" => variance(values, biased()),
        "stdev" => variance(values, biased()).sqrt(),
        "percentile_nearest_rank" => ta::percentile(values, args.num(1, "percentage"), false),
        "percentile_linear_interpolation" => {
            ta::percentile(values, args.num(1, "percentage"), true)
        }
        _ => return run.fail(format!("array.{action} is not supported")),
    };
    Ok(Value::Num(found))
}

/// Numbers by value, texts alphabetically; `na` numbers go last like Pine's sort.
fn ordered(a: &Value, b: &Value) -> std::cmp::Ordering {
    match (a, b) {
        (Value::Text(x), Value::Text(y)) => x.cmp(y),
        _ => {
            let (x, y) = (a.num(), b.num());
            match (x.is_nan(), y.is_nan()) {
                (true, true) => std::cmp::Ordering::Equal,
                (true, false) => std::cmp::Ordering::Greater,
                (false, true) => std::cmp::Ordering::Less,
                _ => x.total_cmp(&y),
            }
        }
    }
}
