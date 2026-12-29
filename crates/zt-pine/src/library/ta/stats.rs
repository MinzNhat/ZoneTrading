//! Order statistics over a window: mode and percentiles.

/// The most frequent value; of equals, the smallest.
pub fn mode_of(values: &[f64]) -> f64 {
    let mut sorted: Vec<f64> = values.iter().copied().filter(|one| !one.is_nan()).collect();
    sorted.sort_by(f64::total_cmp);
    let (mut best, mut count) = (f64::NAN, 0usize);
    let mut at = 0;
    while at < sorted.len() {
        let mut end = at;
        while end < sorted.len() && sorted[end] == sorted[at] {
            end += 1;
        }
        if end - at > count {
            best = sorted[at];
            count = end - at;
        }
        at = end;
    }
    best
}

/// Nearest rank, or linear interpolation between the two closest ranks.
pub fn percentile(values: &[f64], share: f64, linear: bool) -> f64 {
    let mut sorted: Vec<f64> = values.iter().copied().filter(|one| !one.is_nan()).collect();
    if sorted.is_empty() || share.is_nan() {
        return f64::NAN;
    }
    sorted.sort_by(f64::total_cmp);
    if linear {
        let position = (share / 100.0).clamp(0.0, 1.0) * (sorted.len() - 1) as f64;
        let lower = position.floor() as usize;
        let upper = position.ceil() as usize;
        return sorted[lower] + (sorted[upper] - sorted[lower]) * (position - lower as f64);
    }
    let rank = ((share / 100.0) * sorted.len() as f64).ceil() as usize;
    sorted[rank.saturating_sub(1).min(sorted.len() - 1)]
}

/// The rank of each value from 1 for the smallest; equal values share their mean rank.
pub fn ranks(values: &[f64]) -> Vec<f64> {
    let mut order: Vec<usize> = (0..values.len()).collect();
    order.sort_by(|x, y| values[*x].total_cmp(&values[*y]));
    let mut ranks = vec![0.0; values.len()];
    let mut at = 0;
    while at < order.len() {
        let mut end = at;
        while end + 1 < order.len() && values[order[end + 1]] == values[order[at]] {
            end += 1;
        }
        let shared = (at + end) as f64 / 2.0 + 1.0;
        for one in &order[at..=end] {
            ranks[*one] = shared;
        }
        at = end + 1;
    }
    ranks
}
