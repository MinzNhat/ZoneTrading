//! 2-level Weighted Voronoi (Power-Diagram / Laguerre) Treemap layout engine.
//!
//! Uses iterative Lloyd centroid relaxation with adaptive power weights (Balzer–Deussen–Lewerentz)
//! and exact Sutherland–Hodgman half-plane polygon clipping so every cell is a crisp convex
//! polygon whose area matches its 24h volume weight.
use super::treemap::MapTile;
use makepad_widgets::{dvec2, DVec2, Rect};
use std::collections::BTreeMap;

/// One sector region in the Voronoi Treemap.
#[derive(Clone, Debug)]
pub struct VoronoiSector {
    pub name: &'static str,
    pub avg_change: f64,
    pub polygon: Vec<DVec2>,
    pub centroid: DVec2,
    pub tiles: Vec<VoronoiTile>,
}

/// One instrument cell inside its sector's Voronoi polygon.
#[derive(Clone, Debug)]
pub struct VoronoiTile {
    pub tile: MapTile,
    pub polygon: Vec<DVec2>,
    pub centroid: DVec2,
    /// Minimum distance from `centroid` to any edge (used for clean adaptive label sizing).
    pub inner_radius: f64,
}

/// Lays out `tiles` as a 2-level sector-grouped Weighted Voronoi Treemap inside `bounds`.
pub fn layout_voronoi(tiles: &[MapTile], bounds: Rect) -> Vec<VoronoiSector> {
    if tiles.is_empty() || bounds.size.x < 16.0 || bounds.size.y < 16.0 {
        return Vec::new();
    }
    let mut by_sector: BTreeMap<&'static str, Vec<MapTile>> = BTreeMap::new();
    for tile in tiles {
        if tile.weight.is_finite() && tile.weight > 0.0 {
            by_sector.entry(tile.sector).or_default().push(tile.clone());
        }
    }
    if by_sector.is_empty() {
        return Vec::new();
    }
    let mut groups: Vec<(&'static str, f64, f64, Vec<MapTile>)> = by_sector
        .into_iter()
        .map(|(name, mut items)| {
            items.sort_by(|a, b| b.weight.total_cmp(&a.weight));
            let total: f64 = items.iter().map(|t| t.weight).sum();
            let weighted_chg: f64 = items.iter().map(|t| t.change_pct * t.weight).sum();
            let avg = if total > 0.0 {
                weighted_chg / total
            } else {
                0.0
            };
            (name, total, avg, items)
        })
        .collect();
    groups.sort_by(|a, b| b.1.total_cmp(&a.1));

    let outer = rect_polygon(bounds, 2.0);
    let sector_weights: Vec<f64> = groups.iter().map(|g| g.1).collect();
    let sector_cells = weighted_voronoi(&outer, &sector_weights, 14);

    let mut out = Vec::with_capacity(groups.len());
    for ((name, _, avg_change, items), poly) in groups.into_iter().zip(sector_cells) {
        if poly.len() < 3 || polygon_area(&poly) < 25.0 {
            continue;
        }
        let centroid = polygon_centroid(&poly);
        let item_weights: Vec<f64> = items.iter().map(|t| t.weight).collect();
        let child_cells = weighted_voronoi(&poly, &item_weights, 12);
        let mut placed = Vec::with_capacity(items.len());
        for (tile, cell_poly) in items.into_iter().zip(child_cells) {
            if cell_poly.len() < 3 || polygon_area(&cell_poly) < 6.0 {
                continue;
            }
            let c = polygon_centroid(&cell_poly);
            let r = inscribed_radius(c, &cell_poly);
            placed.push(VoronoiTile {
                tile,
                polygon: cell_poly,
                centroid: c,
                inner_radius: r,
            });
        }
        out.push(VoronoiSector {
            name,
            avg_change,
            polygon: poly,
            centroid,
            tiles: placed,
        });
    }
    out
}

/// Exact convex polygon hit-test (works for both CW and CCW vertex order).
pub fn point_in_polygon(p: DVec2, poly: &[DVec2]) -> bool {
    let n = poly.len();
    if n < 3 {
        return false;
    }
    let mut pos = false;
    let mut neg = false;
    for i in 0..n {
        let a = poly[i];
        let b = poly[(i + 1) % n];
        let cross = (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
        if cross > 1e-6 {
            pos = true;
        } else if cross < -1e-6 {
            neg = true;
        }
        if pos && neg {
            return false;
        }
    }
    true
}

fn rect_polygon(r: Rect, inset: f64) -> Vec<DVec2> {
    let x0 = r.pos.x + inset;
    let y0 = r.pos.y + inset;
    let x1 = (r.pos.x + r.size.x - inset).max(x0 + 1.0);
    let y1 = (r.pos.y + r.size.y - inset).max(y0 + 1.0);
    vec![dvec2(x0, y0), dvec2(x1, y0), dvec2(x1, y1), dvec2(x0, y1)]
}

/// Computes weighted power-diagram cells for `weights` inside convex polygon `boundary`.
fn weighted_voronoi(boundary: &[DVec2], weights: &[f64], iterations: usize) -> Vec<Vec<DVec2>> {
    let n = weights.len();
    if n == 0 || boundary.len() < 3 {
        return Vec::new();
    }
    if n == 1 {
        return vec![boundary.to_vec()];
    }
    let total_area = polygon_area(boundary);
    let total_weight: f64 = weights.iter().sum::<f64>().max(1e-9);
    let targets: Vec<f64> = weights
        .iter()
        .map(|w| (w / total_weight) * total_area)
        .collect();

    // Deterministic golden-angle seeds inside the polygon's inscribed disk so layout never jitters.
    let center = polygon_centroid(boundary);
    let radius = inscribed_radius(center, boundary).max(4.0) * 0.72;
    let golden = std::f64::consts::PI * (3.0 - 5.0f64.sqrt());
    let mut sites: Vec<DVec2> = (0..n)
        .map(|i| {
            let frac = ((i as f64 + 0.5) / n as f64).sqrt();
            let angle = i as f64 * golden;
            dvec2(
                center.x + radius * frac * angle.cos(),
                center.y + radius * frac * angle.sin(),
            )
        })
        .collect();
    let mut radii_sq: Vec<f64> = targets.iter().map(|a| a / std::f64::consts::PI).collect();

    let mut cells = vec![Vec::new(); n];
    for iter in 0..iterations {
        for (i, cell) in cells.iter_mut().enumerate() {
            *cell = power_cell(boundary, &sites, &radii_sq, i);
        }
        // Move each site toward its cell centroid and adjust power weight toward target area.
        let step = if iter < iterations / 2 { 0.75 } else { 0.45 };
        for i in 0..n {
            let area = polygon_area(&cells[i]);
            if cells[i].len() >= 3 && area > 1e-3 {
                let c = polygon_centroid(&cells[i]);
                sites[i] = dvec2(
                    sites[i].x + (c.x - sites[i].x) * 0.85,
                    sites[i].y + (c.y - sites[i].y) * 0.85,
                );
            } else {
                // Rescue collapsed cell by nudging toward center and boosting its weight slightly.
                sites[i] = dvec2(
                    sites[i].x + (center.x - sites[i].x) * 0.35,
                    sites[i].y + (center.y - sites[i].y) * 0.35,
                );
            }
            let diff = targets[i] - area;
            radii_sq[i] = (radii_sq[i] + step * diff / std::f64::consts::PI).max(0.0);
        }
        // Keep weights centered so numerical precision stays tight.
        let min_r = radii_sq.iter().copied().fold(f64::INFINITY, f64::min);
        if min_r.is_finite() && min_r > 0.0 {
            for r in &mut radii_sq {
                *r -= min_r;
            }
        }
    }
    for (i, cell) in cells.iter_mut().enumerate() {
        *cell = power_cell(boundary, &sites, &radii_sq, i);
    }
    cells
}

/// Exact power-diagram cell of `index` clipped against `boundary` via Sutherland–Hodgman.
fn power_cell(boundary: &[DVec2], sites: &[DVec2], radii_sq: &[f64], index: usize) -> Vec<DVec2> {
    let mut poly = boundary.to_vec();
    let si = sites[index];
    let ri2 = radii_sq[index];
    let si2 = si.x * si.x + si.y * si.y;
    for (j, &sj) in sites.iter().enumerate() {
        if j == index {
            continue;
        }
        let nx = sj.x - si.x;
        let ny = sj.y - si.y;
        let len2 = nx * nx + ny * ny;
        if len2 < 1e-9 {
            continue;
        }
        let sj2 = sj.x * sj.x + sj.y * sj.y;
        // Half-plane: p.x * nx + p.y * ny <= rhs
        let rhs = 0.5 * (sj2 - si2 + ri2 - radii_sq[j]);
        poly = clip_half_plane(&poly, nx, ny, rhs);
        if poly.len() < 3 {
            return Vec::new();
        }
    }
    poly
}

/// Clips convex polygon `poly` to the half-plane `nx * x + ny * y <= rhs`.
fn clip_half_plane(poly: &[DVec2], nx: f64, ny: f64, rhs: f64) -> Vec<DVec2> {
    let n = poly.len();
    if n < 3 {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(n + 1);
    let mut prev = poly[n - 1];
    let mut prev_d = prev.x * nx + prev.y * ny - rhs;
    for &cur in poly {
        let cur_d = cur.x * nx + cur.y * ny - rhs;
        let cur_in = cur_d <= 1e-7;
        let prev_in = prev_d <= 1e-7;
        if cur_in != prev_in {
            let denom = prev_d - cur_d;
            if denom.abs() > 1e-12 {
                let t = (prev_d / denom).clamp(0.0, 1.0);
                out.push(dvec2(
                    prev.x + (cur.x - prev.x) * t,
                    prev.y + (cur.y - prev.y) * t,
                ));
            }
        }
        if cur_in {
            out.push(cur);
        }
        prev = cur;
        prev_d = cur_d;
    }
    out
}

pub fn polygon_area(poly: &[DVec2]) -> f64 {
    let n = poly.len();
    if n < 3 {
        return 0.0;
    }
    let mut sum = 0.0;
    for i in 0..n {
        let a = poly[i];
        let b = poly[(i + 1) % n];
        sum += a.x * b.y - b.x * a.y;
    }
    0.5 * sum.abs()
}

pub fn polygon_centroid(poly: &[DVec2]) -> DVec2 {
    let n = poly.len();
    if n == 0 {
        return dvec2(0.0, 0.0);
    }
    let mut a2 = 0.0;
    let mut cx = 0.0;
    let mut cy = 0.0;
    for i in 0..n {
        let p = poly[i];
        let q = poly[(i + 1) % n];
        let cross = p.x * q.y - q.x * p.y;
        a2 += cross;
        cx += (p.x + q.x) * cross;
        cy += (p.y + q.y) * cross;
    }
    if a2.abs() < 1e-9 {
        let sum = poly.iter().fold(dvec2(0.0, 0.0), |acc, p| acc + *p);
        return sum / (n as f64);
    }
    dvec2(cx / (3.0 * a2), cy / (3.0 * a2))
}

fn inscribed_radius(center: DVec2, poly: &[DVec2]) -> f64 {
    let n = poly.len();
    if n < 3 {
        return 0.0;
    }
    let mut best = f64::INFINITY;
    for i in 0..n {
        let a = poly[i];
        let b = poly[(i + 1) % n];
        let dx = b.x - a.x;
        let dy = b.y - a.y;
        let len = (dx * dx + dy * dy).sqrt();
        if len > 1e-9 {
            let dist = ((center.x - a.x) * dy - (center.y - a.y) * dx).abs() / len;
            best = best.min(dist);
        }
    }
    if best.is_finite() {
        best
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voronoi_treemap_partitions_bounds_and_hit_tests_centroids() {
        let tiles = vec![
            MapTile {
                symbol_id: "binance-futures:BTCUSDT".into(),
                ticker: "BTC".into(),
                sector: "Layer 1",
                price: 95_000.0,
                change_pct: 3.2,
                weight: 500.0,
            },
            MapTile {
                symbol_id: "binance-futures:ETHUSDT".into(),
                ticker: "ETH".into(),
                sector: "Layer 1",
                price: 3_400.0,
                change_pct: 1.5,
                weight: 300.0,
            },
            MapTile {
                symbol_id: "binance-futures:DOGEUSDT".into(),
                ticker: "DOGE".into(),
                sector: "Meme",
                price: 0.32,
                change_pct: -2.8,
                weight: 200.0,
            },
        ];
        let bounds = Rect {
            pos: dvec2(0.0, 0.0),
            size: dvec2(800.0, 500.0),
        };
        let sectors = layout_voronoi(&tiles, bounds);
        assert_eq!(sectors.len(), 2);
        let mut total_area = 0.0;
        for s in &sectors {
            for t in &s.tiles {
                assert!(t.polygon.len() >= 3);
                assert!(point_in_polygon(t.centroid, &t.polygon));
                assert!(t.inner_radius > 5.0);
                total_area += polygon_area(&t.polygon);
            }
        }
        // Conservation of area inside the inset rectangle.
        let expected = 796.0 * 496.0;
        assert!((total_area - expected).abs() / expected < 0.02);
    }
}
