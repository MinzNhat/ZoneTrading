//! Eigenvalues and eigenvectors of a square matrix, for `matrix.eigenvalues` and
//! `matrix.eigenvectors`: Jacobi rotations when it is symmetric, QR steps otherwise.

/// The most sweeps or steps before the answer stands as it is.
const MOST_ROUNDS: usize = 500;

/// The eigenvalues, largest first, and a unit eigenvector for each as the columns.
pub fn eigen(a: &[Vec<f64>]) -> (Vec<f64>, Vec<Vec<f64>>) {
    let n = a.len();
    if n == 0
        || a.iter()
            .any(|row| row.len() != n || row.iter().any(|v| !v.is_finite()))
    {
        return (Vec::new(), Vec::new());
    }
    let symmetric = (0..n).all(|r| (0..n).all(|c| (a[r][c] - a[c][r]).abs() < 1e-12));
    let (values, columns) = if symmetric {
        jacobi(a)
    } else {
        let values = qr_values(a);
        let columns = values
            .iter()
            .map(|value| inverse_iteration(a, *value))
            .collect();
        (values, columns)
    };
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|x, y| values[*y].total_cmp(&values[*x]));
    let values = order.iter().map(|at| values[*at]).collect();
    // As rows of a matrix whose columns are the vectors.
    let rows = (0..n)
        .map(|r| order.iter().map(|at| columns[*at][r]).collect())
        .collect();
    (values, rows)
}

/// Symmetric matrices: the values on the diagonal and the vectors from the rotations.
fn jacobi(a: &[Vec<f64>]) -> (Vec<f64>, Vec<Vec<f64>>) {
    let n = a.len();
    let mut m = a.to_vec();
    let mut v: Vec<Vec<f64>> = (0..n)
        .map(|r| (0..n).map(|c| if r == c { 1.0 } else { 0.0 }).collect())
        .collect();
    for _ in 0..MOST_ROUNDS {
        let off: f64 = (0..n)
            .flat_map(|r| (0..n).filter(move |c| *c != r).map(move |c| (r, c)))
            .map(|(r, c)| m[r][c] * m[r][c])
            .sum();
        if off < 1e-22 {
            break;
        }
        for p in 0..n {
            for q in p + 1..n {
                if m[p][q].abs() < 1e-300 {
                    continue;
                }
                let theta = (m[q][q] - m[p][p]) / (2.0 * m[p][q]);
                let t = theta.signum() / (theta.abs() + (theta * theta + 1.0).sqrt());
                let t = if theta == 0.0 { 1.0 } else { t };
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = t * c;
                for row in m.iter_mut() {
                    let (mkp, mkq) = (row[p], row[q]);
                    row[p] = c * mkp - s * mkq;
                    row[q] = s * mkp + c * mkq;
                }
                for k in 0..n {
                    let (mpk, mqk) = (m[p][k], m[q][k]);
                    m[p][k] = c * mpk - s * mqk;
                    m[q][k] = s * mpk + c * mqk;
                }
                for row in v.iter_mut() {
                    let (vp, vq) = (row[p], row[q]);
                    row[p] = c * vp - s * vq;
                    row[q] = s * vp + c * vq;
                }
            }
        }
    }
    let values = (0..n).map(|i| m[i][i]).collect();
    let columns = (0..n)
        .map(|c| v.iter().map(|row| row[c]).collect())
        .collect();
    (values, columns)
}

/// Other matrices: QR steps until the part under the diagonal fades; the real parts.
fn qr_values(a: &[Vec<f64>]) -> Vec<f64> {
    let n = a.len();
    let mut m = a.to_vec();
    for _ in 0..MOST_ROUNDS {
        let (q, r) = qr(&m);
        m = (0..n)
            .map(|i| {
                (0..n)
                    .map(|j| (0..n).map(|k| r[i][k] * q[k][j]).sum())
                    .collect()
            })
            .collect();
        let below: f64 = (1..n).map(|i| m[i][i - 1].abs()).sum();
        if below < 1e-12 {
            break;
        }
    }
    (0..n).map(|i| m[i][i]).collect()
}

/// Gram-Schmidt: `m = q·r`.
fn qr(m: &[Vec<f64>]) -> (Vec<Vec<f64>>, Vec<Vec<f64>>) {
    let n = m.len();
    let mut q = vec![vec![0.0; n]; n];
    let mut r = vec![vec![0.0; n]; n];
    for j in 0..n {
        let mut v: Vec<f64> = (0..n).map(|i| m[i][j]).collect();
        for k in 0..j {
            let dot: f64 = (0..n).map(|i| q[i][k] * m[i][j]).sum();
            r[k][j] = dot;
            for (i, one) in v.iter_mut().enumerate() {
                *one -= dot * q[i][k];
            }
        }
        let norm = v.iter().map(|x| x * x).sum::<f64>().sqrt();
        r[j][j] = norm;
        for i in 0..n {
            q[i][j] = if norm > 1e-300 { v[i] / norm } else { 0.0 };
        }
    }
    (q, r)
}

/// The unit vector `a` stretches by `value`, found by solving near it a few times.
fn inverse_iteration(a: &[Vec<f64>], value: f64) -> Vec<f64> {
    let n = a.len();
    let shift = value + 1e-10 * value.abs().max(1.0);
    let shifted: Vec<Vec<f64>> = (0..n)
        .map(|r| {
            (0..n)
                .map(|c| a[r][c] - if r == c { shift } else { 0.0 })
                .collect()
        })
        .collect();
    let mut x = vec![1.0; n];
    for _ in 0..8 {
        let Some(next) = solve(&shifted, &x) else {
            break;
        };
        let norm = next.iter().map(|v| v * v).sum::<f64>().sqrt();
        if norm < 1e-300 || !norm.is_finite() {
            break;
        }
        x = next.iter().map(|v| v / norm).collect();
    }
    x
}

/// `a·x = b` by elimination with partial pivoting.
fn solve(a: &[Vec<f64>], b: &[f64]) -> Option<Vec<f64>> {
    let n = a.len();
    let mut m: Vec<Vec<f64>> = a
        .iter()
        .zip(b)
        .map(|(row, last)| row.iter().copied().chain([*last]).collect())
        .collect();
    for col in 0..n {
        let pivot = (col..n).max_by(|x, y| m[*x][col].abs().total_cmp(&m[*y][col].abs()))?;
        if m[pivot][col].abs() < 1e-300 {
            return None;
        }
        m.swap(pivot, col);
        for r in col + 1..n {
            let factor = m[r][col] / m[col][col];
            for c in col..=n {
                m[r][c] -= factor * m[col][c];
            }
        }
    }
    let mut x = vec![0.0; n];
    for r in (0..n).rev() {
        let rest: f64 = (r + 1..n).map(|c| m[r][c] * x[c]).sum();
        x[r] = (m[r][n] - rest) / m[r][r];
    }
    Some(x)
}
