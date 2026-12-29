//! Pure Squarified Treemap layout engine (Bruls–Huizing–van Wijk) grouped by market sector.
use makepad_widgets::{dvec2, Rect};
use std::collections::BTreeMap;
use zt_ui::tokens::Rgba;

/// One instrument tile in the Market Map.
#[derive(Clone, Debug, PartialEq)]
pub struct MapTile {
    /// Full provider-qualified symbol ID (e.g. `binance-futures:BTCUSDT`).
    pub symbol_id: String,
    /// Short ticker displayed inside the tile (e.g. `BTC`).
    pub ticker: String,
    /// Sector / category name (e.g. `Layer 1`, `DeFi`, `AI & Data`).
    pub sector: &'static str,
    /// Latest traded price.
    pub price: f64,
    /// 24-hour percentage change (e.g. `4.25` for `+4.25%`).
    pub change_pct: f64,
    /// Sizing weight (24h quote volume in USD/USDT).
    pub weight: f64,
}

/// One placed sector box with its header and laid-out child tiles.
#[derive(Clone, Debug)]
pub struct PlacedSector {
    pub name: &'static str,
    pub avg_change: f64,
    pub rect: Rect,
    pub header: Rect,
    pub tiles: Vec<PlacedTile>,
}

/// One placed instrument tile inside its sector.
#[derive(Clone, Debug)]
pub struct PlacedTile {
    pub tile: MapTile,
    pub rect: Rect,
}

const SECTOR_HEADER_H: f64 = 18.0;
const SECTOR_GAP: f64 = 3.0;
const TILE_GAP: f64 = 1.5;

/// Lays out `tiles` grouped by sector inside `bounds` using a 2-level Squarified Treemap.
pub fn layout_sectors(tiles: &[MapTile], bounds: Rect) -> Vec<PlacedSector> {
    if tiles.is_empty() || bounds.size.x < 8.0 || bounds.size.y < 8.0 {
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

    let weights: Vec<f64> = groups.iter().map(|g| g.1).collect();
    let sector_rects = squarify(&weights, bounds);

    let mut out = Vec::with_capacity(groups.len());
    for ((name, _, avg_change, items), raw_rect) in groups.into_iter().zip(sector_rects) {
        let inset = SECTOR_GAP * 0.5;
        let rect = Rect {
            pos: dvec2(raw_rect.pos.x + inset, raw_rect.pos.y + inset),
            size: dvec2(
                (raw_rect.size.x - SECTOR_GAP).max(0.0),
                (raw_rect.size.y - SECTOR_GAP).max(0.0),
            ),
        };
        if rect.size.x < 4.0 || rect.size.y < 4.0 {
            continue;
        }
        let header_h = if rect.size.y >= SECTOR_HEADER_H + 16.0 && rect.size.x >= 44.0 {
            SECTOR_HEADER_H
        } else {
            0.0
        };
        let header = Rect {
            pos: rect.pos,
            size: dvec2(rect.size.x, header_h),
        };
        let inner = Rect {
            pos: dvec2(rect.pos.x + 1.0, rect.pos.y + header_h + 1.0),
            size: dvec2(
                (rect.size.x - 2.0).max(0.0),
                (rect.size.y - header_h - 2.0).max(0.0),
            ),
        };
        let child_weights: Vec<f64> = items.iter().map(|t| t.weight).collect();
        let child_rects = squarify(&child_weights, inner);
        let placed_tiles: Vec<PlacedTile> = items
            .into_iter()
            .zip(child_rects)
            .filter_map(|(tile, r)| {
                let g = TILE_GAP * 0.5;
                let tr = Rect {
                    pos: dvec2(r.pos.x + g, r.pos.y + g),
                    size: dvec2(
                        (r.size.x - TILE_GAP).max(0.0),
                        (r.size.y - TILE_GAP).max(0.0),
                    ),
                };
                (tr.size.x >= 1.0 && tr.size.y >= 1.0).then_some(PlacedTile { tile, rect: tr })
            })
            .collect();
        out.push(PlacedSector {
            name,
            avg_change,
            rect,
            header,
            tiles: placed_tiles,
        });
    }
    out
}

/// Squarifies `weights` (assumed sorted descending, positive) into `bounds`.
fn squarify(weights: &[f64], bounds: Rect) -> Vec<Rect> {
    let n = weights.len();
    if n == 0 || bounds.size.x <= 0.0 || bounds.size.y <= 0.0 {
        return Vec::new();
    }
    let total: f64 = weights.iter().sum();
    if total <= 0.0 {
        return Vec::new();
    }
    let total_area = bounds.size.x * bounds.size.y;
    let areas: Vec<f64> = weights.iter().map(|w| (*w / total) * total_area).collect();
    let mut rects = Vec::with_capacity(n);
    let mut rem = bounds;
    let mut idx = 0;

    while idx < n {
        let short = rem.size.x.min(rem.size.y).max(1e-6);
        let mut row_end = idx + 1;
        let mut row_sum = areas[idx];
        let mut best_worst = worst_ratio(&areas[idx..row_end], row_sum, short);

        while row_end < n {
            let next_sum = row_sum + areas[row_end];
            let next_worst = worst_ratio(&areas[idx..=row_end], next_sum, short);
            if next_worst <= best_worst {
                row_sum = next_sum;
                best_worst = next_worst;
                row_end += 1;
            } else {
                break;
            }
        }

        // Lay out `areas[idx..row_end]` along the shorter side of `rem`.
        let horizontal = rem.size.x >= rem.size.y;
        if horizontal {
            let strip_w = (row_sum / rem.size.y.max(1e-6)).min(rem.size.x);
            let mut y = rem.pos.y;
            for &a in &areas[idx..row_end] {
                let h = if strip_w > 1e-6 { a / strip_w } else { 0.0 };
                rects.push(Rect {
                    pos: dvec2(rem.pos.x, y),
                    size: dvec2(strip_w, h.min(rem.pos.y + rem.size.y - y).max(0.0)),
                });
                y += h;
            }
            rem.pos.x += strip_w;
            rem.size.x = (rem.size.x - strip_w).max(0.0);
        } else {
            let strip_h = (row_sum / rem.size.x.max(1e-6)).min(rem.size.y);
            let mut x = rem.pos.x;
            for &a in &areas[idx..row_end] {
                let w = if strip_h > 1e-6 { a / strip_h } else { 0.0 };
                rects.push(Rect {
                    pos: dvec2(x, rem.pos.y),
                    size: dvec2(w.min(rem.pos.x + rem.size.x - x).max(0.0), strip_h),
                });
                x += w;
            }
            rem.pos.y += strip_h;
            rem.size.y = (rem.size.y - strip_h).max(0.0);
        }
        idx = row_end;
    }
    rects
}

fn worst_ratio(row: &[f64], sum: f64, short_side: f64) -> f64 {
    if row.is_empty() || sum <= 0.0 || short_side <= 0.0 {
        return f64::INFINITY;
    }
    let mut min_a = f64::INFINITY;
    let mut max_a = 0.0f64;
    for &a in row {
        if a > 0.0 {
            min_a = min_a.min(a);
            max_a = max_a.max(a);
        }
    }
    if !min_a.is_finite() || min_a <= 0.0 {
        return f64::INFINITY;
    }
    let s2 = short_side * short_side;
    let sum2 = sum * sum;
    ((s2 * max_a) / sum2).max(sum2 / (s2 * min_a))
}

/// Customisable colour palette for Market Map tiles (Up, Down, Neutral/Flat).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MapPalette {
    pub up: u32,
    pub down: u32,
    pub neutral: u32,
}

impl Default for MapPalette {
    fn default() -> Self {
        Self {
            up: 0x10b981,
            down: 0xef4444,
            neutral: 0x2e3641,
        }
    }
}

impl MapPalette {
    pub const CLASSIC: Self = Self {
        up: 0x10b981,
        down: 0xef4444,
        neutral: 0x2e3641,
    };
    pub const BLUE_ORANGE: Self = Self {
        up: 0x2563eb,
        down: 0xf97316,
        neutral: 0x2e3641,
    };
    pub const CYAN_ROSE: Self = Self {
        up: 0x06b6d4,
        down: 0xe11d48,
        neutral: 0x2a313c,
    };
}

fn hex_to_rgb3(hex: u32) -> [f32; 3] {
    [
        (((hex >> 16) & 0xff) as f32) / 255.0,
        (((hex >> 8) & 0xff) as f32) / 255.0,
        ((hex & 0xff) as f32) / 255.0,
    ]
}

/// Maps 24h % change to a vivid, high-contrast Market Map tile fill colour using `palette`.
pub fn tile_colour_with(change_pct: f64, palette: MapPalette, dark: bool) -> Rgba {
    let flat_rgb = if dark {
        hex_to_rgb3(palette.neutral)
    } else {
        lerp3(hex_to_rgb3(palette.neutral), [0.68, 0.72, 0.78], 0.45)
    };
    let c = change_pct.clamp(-6.0, 6.0) as f32;
    if c.abs() < 0.08 {
        return [flat_rgb[0], flat_rgb[1], flat_rgb[2], 1.0];
    }
    let anchor = if dark {
        [0.06, 0.08, 0.11]
    } else {
        [0.18, 0.22, 0.27]
    };
    let target = if c > 0.0 {
        hex_to_rgb3(palette.up)
    } else {
        hex_to_rgb3(palette.down)
    };
    let t = (c.abs() / 6.0).clamp(0.0, 1.0);
    let low = lerp3(anchor, target, 0.42);
    let mid = lerp3(anchor, target, 0.74);
    let rgb = if t < 0.45 {
        lerp3(low, mid, t / 0.45)
    } else {
        lerp3(mid, target, (t - 0.45) / 0.55)
    };
    [rgb[0], rgb[1], rgb[2], 1.0]
}

/// Maps 24h % change to the default Market Map tile fill colour.
#[cfg(test)]
pub fn tile_colour(change_pct: f64, dark: bool) -> Rgba {
    tile_colour_with(change_pct, MapPalette::default(), dark)
}

fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn squarified_sectors_stay_within_bounds_and_keep_all_tiles() {
        let tiles = vec![
            MapTile {
                symbol_id: "binance-futures:BTCUSDT".into(),
                ticker: "BTC".into(),
                sector: "Layer 1",
                price: 95_000.0,
                change_pct: 3.4,
                weight: 500.0,
            },
            MapTile {
                symbol_id: "binance-futures:ETHUSDT".into(),
                ticker: "ETH".into(),
                sector: "Layer 1",
                price: 3_400.0,
                change_pct: 1.8,
                weight: 300.0,
            },
            MapTile {
                symbol_id: "binance-futures:AAVEUSDT".into(),
                ticker: "AAVE".into(),
                sector: "DeFi",
                price: 280.0,
                change_pct: -2.1,
                weight: 120.0,
            },
        ];
        let bounds = Rect {
            pos: dvec2(10.0, 20.0),
            size: dvec2(800.0, 500.0),
        };
        let sectors = layout_sectors(&tiles, bounds);
        assert_eq!(sectors.len(), 2);
        let placed_count: usize = sectors.iter().map(|s| s.tiles.len()).sum();
        assert_eq!(placed_count, 3);
        for s in &sectors {
            assert!(s.rect.pos.x >= bounds.pos.x);
            assert!(s.rect.pos.y >= bounds.pos.y);
            assert!(s.rect.pos.x + s.rect.size.x <= bounds.pos.x + bounds.size.x + 0.5);
            assert!(s.rect.pos.y + s.rect.size.y <= bounds.pos.y + bounds.size.y + 0.5);
        }
    }

    #[test]
    fn tile_colour_distinguishes_up_flat_and_down() {
        let up = tile_colour(4.0, true);
        let down = tile_colour(-4.0, true);
        assert!(up[1] > up[0]);
        assert!(down[0] > down[1]);
    }
}
