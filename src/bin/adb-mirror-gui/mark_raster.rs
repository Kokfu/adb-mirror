//! Dependency-free rasterizer for the MirrorPilot mark (`assets/brand/mirrorpilot-mark.svg`).
//!
//! Shared by `build.rs` (multi-size `.exe` icon) and the GUI (window/taskbar icon), so
//! both always match the SVG master. Shapes are evaluated in the SVG's 256-unit space
//! with 4×4 supersampling.

const INK: [f32; 3] = [14.0, 21.0, 37.0];
const MIST: [f32; 3] = [230.0, 237.0, 245.0];
const TEAL: [f32; 3] = [25.0, 211.0, 180.0];
const ARROW: [(f32, f32); 4] = [
    (112.0, 104.0),
    (226.0, 154.0),
    (176.0, 172.0),
    (158.0, 224.0),
];

fn in_rrect(x: f32, y: f32, x0: f32, y0: f32, x1: f32, y1: f32, r: f32) -> bool {
    let cx = x.clamp(x0 + r, x1 - r);
    let cy = y.clamp(y0 + r, y1 - r);
    x >= x0 && x <= x1 && y >= y0 && y <= y1 && (x - cx).powi(2) + (y - cy).powi(2) <= r * r
}

fn in_poly(x: f32, y: f32, pts: &[(f32, f32)]) -> bool {
    let mut inside = false;
    let mut j = pts.len() - 1;
    for i in 0..pts.len() {
        let (xi, yi) = pts[i];
        let (xj, yj) = pts[j];
        if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn dist_to_poly_edges(x: f32, y: f32, pts: &[(f32, f32)]) -> f32 {
    let mut best = f32::MAX;
    for i in 0..pts.len() {
        let (ax, ay) = pts[i];
        let (bx, by) = pts[(i + 1) % pts.len()];
        let (dx, dy) = (bx - ax, by - ay);
        let t = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
        let d = ((x - ax - t * dx).powi(2) + (y - ay - t * dy).powi(2)).sqrt();
        best = best.min(d);
    }
    best
}

/// Color of one sample point, or `None` where the icon is transparent.
fn sample(x: f32, y: f32) -> Option<[f32; 3]> {
    if !in_rrect(x, y, 8.0, 8.0, 248.0, 248.0, 56.0) {
        return None;
    }
    let mut c = INK;
    // Phone outline: stroke width 20 centered on the 104×180 r24 rect.
    if in_rrect(x, y, 40.0, 28.0, 164.0, 228.0, 34.0)
        && !in_rrect(x, y, 60.0, 48.0, 144.0, 208.0, 14.0)
    {
        c = MIST;
    }
    let inside = in_poly(x, y, &ARROW);
    if inside {
        c = TEAL;
    } else if dist_to_poly_edges(x, y, &ARROW) <= 7.0 {
        c = INK; // keyline
    }
    Some(c)
}

/// Returns `size`×`size` straight-alpha RGBA pixels, rows top to bottom.
pub fn rasterize(size: u32) -> Vec<u8> {
    const SS: u32 = 4;
    let scale = 256.0 / size as f32;
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for py in 0..size {
        for px in 0..size {
            let mut acc = [0.0f32; 3];
            let mut cover = 0u32;
            for sy in 0..SS {
                for sx in 0..SS {
                    let x = (px as f32 + (sx as f32 + 0.5) / SS as f32) * scale;
                    let y = (py as f32 + (sy as f32 + 0.5) / SS as f32) * scale;
                    if let Some(c) = sample(x, y) {
                        for k in 0..3 {
                            acc[k] += c[k];
                        }
                        cover += 1;
                    }
                }
            }
            if cover == 0 {
                out.extend_from_slice(&[0, 0, 0, 0]);
            } else {
                for v in acc {
                    out.push((v / cover as f32).round() as u8);
                }
                out.push(((cover * 255) / (SS * SS)) as u8);
            }
        }
    }
    out
}
