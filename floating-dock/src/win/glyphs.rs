//! Pure-Rust vector glyphs drawn with the software rasteriser.
//!
//! The menu bar, Spotlight, Launchpad and Settings use a small set of crisp
//! symbols that are generated procedurally (no font files, no icon fonts).

use crate::gfx::{round_rect_coverage, Color, Image};

/// Line coverage along a segment for pixel centre (px, py), thickness `w`.
fn seg_cov(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32, w: f32) -> f32 {
    let vx = bx - ax;
    let vy = by - ay;
    let len2 = vx * vx + vy * vy;
    let t = if len2 <= 1e-6 { 0.0 } else { (((px - ax) * vx + (py - ay) * vy) / len2).clamp(0.0, 1.0) };
    let cx = ax + vx * t;
    let cy = ay + vy * t;
    let d = ((px - cx) * (px - cx) + (py - cy) * (py - cy)).sqrt();
    (w * 0.5 - d + 0.5).clamp(0.0, 1.0)
}

/// Coverage of a (possibly rotated) rounded rectangle given by centre, half
/// sizes and rotation in radians.
fn rotated_round_rect_cov(px: f32, py: f32, cx: f32, cy: f32, hw: f32, hh: f32, angle: f32, r: f32) -> f32 {
    let (s, c) = angle.sin_cos();
    let dx = px - cx;
    let dy = py - cy;
    let lx = dx * c + dy * s;
    let ly = -dx * s + dy * c;
    let qx = lx.abs() - (hw - r);
    let qy = ly.abs() - (hh - r);
    let sd = if qx > 0.0 && qy > 0.0 { (qx * qx + qy * qy).sqrt() - r } else { qx.max(qy) - r };
    (0.5 - sd).clamp(0.0, 1.0)
}

fn blend_cov(img: &mut Image, x: i32, y: i32, c: Color, cov: f32) {
    if cov > 0.0 {
        img.blend(x, y, c, cov);
    }
}

/// Magnifying glass (Spotlight / search).
pub fn search(img: &mut Image, cx: f32, cy: f32, size: f32, color: Color) {
    let r = size * 0.32;
    let ox = cx - size * 0.08;
    let oy = cy - size * 0.08;
    img.ring(ox, oy, r - size * 0.09, r + 0.55, color);
    let ax = ox + r * 0.72;
    let ay = oy + r * 0.72;
    let bx = cx + size * 0.42;
    let by = cy + size * 0.42;
    let x0 = (ax.min(bx) - 2.0).floor() as i32;
    let y0 = (ay.min(by) - 2.0).floor() as i32;
    let x1 = (ax.max(bx) + 2.0).ceil() as i32;
    let y1 = (ay.max(by) + 2.0).ceil() as i32;
    for y in y0..=y1 {
        for x in x0..=x1 {
            let cov = seg_cov(x as f32 + 0.5, y as f32 + 0.5, ax, ay, bx, by, size * 0.11);
            blend_cov(img, x, y, color, cov);
        }
    }
}

/// Wi-Fi arcs (three arcs + dot).
pub fn wifi(img: &mut Image, cx: f32, cy: f32, size: f32, color: Color) {
    let base_y = cy + size * 0.28;
    let r = size * 0.42;
    let thick = size * 0.085;
    let x0 = (cx - size).floor() as i32;
    let y0 = (cy - size).floor() as i32;
    let x1 = (cx + size).ceil() as i32;
    let y1 = (cy + size).ceil() as i32;
    for y in y0..=y1 {
        for x in x0..=x1 {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let dx = px - cx;
            let dy = py - base_y;
            if dy > 0.0 {
                continue;
            }
            let d = (dx * dx + dy * dy).sqrt();
            let ang = (-dy).atan2(dx.abs());
            if ang <= 0.5 {
                continue;
            }
            let mut cov = 0.0f32;
            for scale in [1.0f32, 0.68, 0.36] {
                let rr = r * scale;
                let edge = (thick * 0.5 - (d - rr).abs() + 0.5).clamp(0.0, 1.0);
                cov = cov.max(edge);
            }
            blend_cov(img, x, y, color, cov);
        }
    }
    img.fill_circle(cx, base_y - size * 0.02, size * 0.085, color);
}

/// Speaker with sound waves.
pub fn volume(img: &mut Image, cx: f32, cy: f32, size: f32, color: Color) {
    let s = size;
    img.fill_round_rect(cx - s * 0.42, cy - s * 0.13, s * 0.2, s * 0.26, s * 0.03, color);
    let x0 = (cx - s * 0.5).floor() as i32;
    let y0 = (cy - s * 0.6).floor() as i32;
    let x1 = (cx + s * 0.3).ceil() as i32;
    let y1 = (cy + s * 0.6).ceil() as i32;
    for y in y0..=y1 {
        for x in x0..=x1 {
            let cov = rotated_round_rect_cov(x as f32 + 0.5, y as f32 + 0.5, cx - s * 0.17, cy, s * 0.25, s * 0.2, -0.62, s * 0.04);
            blend_cov(img, x, y, color, cov);
        }
    }
    for (scale, alpha) in [(0.34f32, 1.0f32), (0.56, 0.9)] {
        let rr = s * scale;
        let x0 = (cx + rr - 2.0).floor() as i32;
        let y0 = (cy - rr - 1.0).floor() as i32;
        let x1 = (cx + rr + 2.0).ceil() as i32;
        let y1 = (cy + rr + 1.0).ceil() as i32;
        for y in y0..=y1 {
            for x in x0..=x1 {
                let px = x as f32 + 0.5 - (cx + s * 0.02);
                let py = y as f32 + 0.5 - cy;
                if px <= 0.0 {
                    continue;
                }
                let d = (px * px + py * py).sqrt();
                let ang = py.atan2(px).abs();
                if ang > 0.95 {
                    continue;
                }
                let cov = (s * 0.07 - (d - rr).abs() + 0.5).clamp(0.0, 1.0);
                blend_cov(img, x, y, color.with_alpha((color.a() as f32 * alpha) as u8), cov);
            }
        }
    }
}

/// Battery outline with fill level 0..=1 and optional charging bolt.
pub fn battery(img: &mut Image, cx: f32, cy: f32, w: f32, h: f32, level: f32, color: Color, charging: bool) {
    let bw = w * 0.86;
    let bh = h * 0.56;
    let x = cx - w * 0.5;
    let y = cy - bh * 0.5;
    img.stroke_round_rect(x, y, bw, bh, bh * 0.28, h * 0.09, color);
    img.fill_round_rect(x + bw + h * 0.02, cy - bh * 0.19, h * 0.11, bh * 0.38, h * 0.04, color);
    let pad = h * 0.17;
    let inner_w = (bw - pad * 2.0) * level.clamp(0.0, 1.0);
    if inner_w > 0.5 {
        let fill = if level <= 0.2 && !charging { Color::rgb(255, 69, 58) } else { color };
        img.fill_round_rect(x + pad, y + pad, inner_w, bh - pad * 2.0, (bh - pad * 2.0) * 0.2, fill);
    }
    if charging {
        let bx = x + bw * 0.52;
        for y2 in (cy - h * 0.32).floor() as i32..=(cy + h * 0.32).ceil() as i32 {
            for x2 in (bx - h * 0.3).floor() as i32..=(bx + h * 0.3).ceil() as i32 {
                let px = x2 as f32 + 0.5;
                let py = y2 as f32 + 0.5;
                let c1 = rotated_round_rect_cov(px, py, bx + h * 0.03, cy - h * 0.09, h * 0.055, h * 0.15, 0.55, h * 0.02);
                let c2 = rotated_round_rect_cov(px, py, bx - h * 0.03, cy + h * 0.09, h * 0.055, h * 0.15, 0.55, h * 0.02);
                let cov = c1.max(c2) * 0.95;
                blend_cov(img, x2, y2, Color::rgb(255, 255, 255), cov);
            }
        }
    }
}

/// Control Centre sliders (two stacked toggles).
pub fn control_center(img: &mut Image, cx: f32, cy: f32, size: f32, color: Color) {
    let w = size * 0.92;
    for row in 0..2 {
        let y = cy - size * 0.2 + row as f32 * size * 0.4;
        img.fill_round_rect(cx - w * 0.5, y - size * 0.07, w, size * 0.14, size * 0.07, color);
        let kx = if row == 0 { cx - w * 0.18 } else { cx + w * 0.16 };
        img.fill_circle(kx, y, size * 0.13, Color::rgba(0, 0, 0, 90));
        img.fill_circle(kx, y, size * 0.09, Color::rgb(255, 255, 255));
    }
}

/// Small solid dot.
pub fn dot(img: &mut Image, cx: f32, cy: f32, r: f32, color: Color) {
    img.fill_circle(cx, cy, r, color);
}

/// App grid (Launchpad).
pub fn grid(img: &mut Image, cx: f32, cy: f32, size: f32, color: Color) {
    let cell = size * 0.22;
    let gap = size * 0.12;
    let start = -(cell * 1.5 + gap);
    for r in 0..3 {
        for c in 0..3 {
            let x = cx + start + c as f32 * (cell + gap);
            let y = cy + start + r as f32 * (cell + gap);
            img.fill_round_rect(x, y, cell, cell, cell * 0.3, color);
        }
    }
}

/// Chevron (left or right) for breadcrumbs.
pub fn chevron(img: &mut Image, cx: f32, cy: f32, size: f32, color: Color, right: bool) {
    let s = if right { 1.0 } else { -1.0 };
    let a = (cx - size * 0.22 * s, cy - size * 0.42);
    let b = (cx + size * 0.22 * s, cy);
    let d = (cx - size * 0.22 * s, cy + size * 0.42);
    let x0 = (cx - size * 0.6).floor() as i32;
    let y0 = (cy - size * 0.6).floor() as i32;
    let x1 = (cx + size * 0.6).ceil() as i32;
    let y1 = (cy + size * 0.6).ceil() as i32;
    for y in y0..=y1 {
        for x in x0..=x1 {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let cov = seg_cov(px, py, a.0, a.1, b.0, b.1, size * 0.14).max(seg_cov(px, py, b.0, b.1, d.0, d.1, size * 0.14));
            blend_cov(img, x, y, color, cov);
        }
    }
}

/// Plus sign.
pub fn plus(img: &mut Image, cx: f32, cy: f32, size: f32, color: Color) {
    let t = size * 0.14;
    let len = size * 0.42;
    img.fill_round_rect(cx - len, cy - t * 0.5, len * 2.0, t, t * 0.5, color);
    img.fill_round_rect(cx - t * 0.5, cy - len, t, len * 2.0, t * 0.5, color);
}

/// Check mark.
pub fn check(img: &mut Image, cx: f32, cy: f32, size: f32, color: Color) {
    let t = size * 0.13;
    let a = (cx - size * 0.38, cy + size * 0.02);
    let b = (cx - size * 0.08, cy + size * 0.3);
    let d = (cx + size * 0.42, cy - size * 0.34);
    let x0 = (cx - size * 0.7).floor() as i32;
    let y0 = (cy - size * 0.7).floor() as i32;
    let x1 = (cx + size * 0.7).ceil() as i32;
    let y1 = (cy + size * 0.7).ceil() as i32;
    for y in y0..=y1 {
        for x in x0..=x1 {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let cov = seg_cov(px, py, a.0, a.1, b.0, b.1, t).max(seg_cov(px, py, b.0, b.1, d.0, d.1, t));
            blend_cov(img, x, y, color, cov);
        }
    }
}

/// Rounded square "app" icon with a simple glyph (fallback & themed tiles).
pub fn app_tile(size: i32, c1: Color, c2: Color, seed: u8) -> Image {
    let s = size.max(8) as f32;
    let mut out = Image::new(size.max(8), size.max(8));
    out.fill_round_rect_grad(0.0, 0.0, s, s, s * 0.22, c1, c2);
    out.stroke_round_rect(0.5, 0.5, s - 1.0, s - 1.0, s * 0.22, 1.0, Color::rgba(255, 255, 255, 40));
    let cx = s * 0.5;
    let cy = s * 0.5;
    let g = Color::rgba(255, 255, 255, 240);
    match seed % 5 {
        0 => out.fill_circle(cx, cy, s * 0.24, g),
        1 => out.fill_round_rect(cx - s * 0.2, cy - s * 0.2, s * 0.4, s * 0.4, s * 0.08, g),
        2 => {
            out.fill_circle(cx, cy, s * 0.27, Color::rgba(255, 255, 255, 60));
            out.fill_circle(cx, cy, s * 0.1, g);
        }
        3 => {
            out.fill_circle(cx - s * 0.15, cy, s * 0.13, g);
            out.fill_circle(cx + s * 0.15, cy, s * 0.13, g);
        }
        _ => {
            out.fill_round_rect(cx - s * 0.26, cy - s * 0.06, s * 0.52, s * 0.12, s * 0.06, g);
            out.fill_round_rect(cx - s * 0.06, cy - s * 0.26, s * 0.12, s * 0.52, s * 0.06, g);
        }
    }
    out
}

/// Launchpad icon: a silver-blue gradient squircle with a 3×3 white grid.
pub fn launchpad_icon(size: i32) -> Image {
    let s = size.max(8) as f32;
    let mut img = Image::new(size.max(8), size.max(8));
    img.fill_round_rect_grad(0.0, 0.0, s, s, s * 0.23, Color::rgb(120, 190, 255), Color::rgb(36, 110, 235));
    img.stroke_round_rect(0.5, 0.5, s - 1.0, s - 1.0, s * 0.23, 1.0, Color::rgba(255, 255, 255, 70));
    grid(&mut img, s * 0.5, s * 0.5, s * 0.66, Color::rgba(255, 255, 255, 245));
    img
}

/// Spotlight icon: purple-blue gradient with a white magnifier.
pub fn spotlight_icon(size: i32) -> Image {
    let s = size.max(8) as f32;
    let mut img = Image::new(size.max(8), size.max(8));
    img.fill_round_rect_grad(0.0, 0.0, s, s, s * 0.23, Color::rgb(120, 140, 255), Color::rgb(60, 60, 200));
    img.stroke_round_rect(0.5, 0.5, s - 1.0, s - 1.0, s * 0.23, 1.0, Color::rgba(255, 255, 255, 70));
    search(&mut img, s * 0.5, s * 0.5, s * 0.62, Color::rgba(255, 255, 255, 250));
    img
}

/// Settings icon: gray gradient squircle with three sliders.
pub fn settings_icon(size: i32) -> Image {
    let s = size.max(8) as f32;
    let mut img = Image::new(size.max(8), size.max(8));
    img.fill_round_rect_grad(0.0, 0.0, s, s, s * 0.23, Color::rgb(168, 172, 182), Color::rgb(96, 100, 112));
    img.stroke_round_rect(0.5, 0.5, s - 1.0, s - 1.0, s * 0.23, 1.0, Color::rgba(255, 255, 255, 60));
    control_center(&mut img, s * 0.5, s * 0.5, s * 0.62, Color::rgba(255, 255, 255, 240));
    img
}

/// Rounded square "app" placeholder (kept for API compatibility).
pub fn app_placeholder(img: &mut Image, _sx: f32, _sy: f32, sw: f32, sh: f32, c1: Color, c2: Color, seed: u8) -> Image {
    let s = sw.min(sh).max(8.0) as i32;
    let _ = img;
    app_tile(s, c1, c2, seed)
}

/// Circular button (window close/minimise) with a symbol inside.
pub fn traffic_light(img: &mut Image, cx: f32, cy: f32, r: f32, bg: Color, fg: Color, symbol: &str) {
    img.fill_circle(cx, cy, r, bg);
    match symbol {
        "x" => {
            let t = r * 0.26;
            let s = r * 0.38;
            let x0 = (cx - r).floor() as i32;
            let y0 = (cy - r).floor() as i32;
            let x1 = (cx + r).ceil() as i32;
            let y1 = (cy + r).ceil() as i32;
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let px = x as f32 + 0.5;
                    let py = y as f32 + 0.5;
                    let cov = seg_cov(px, py, cx - s, cy - s, cx + s, cy + s, t).max(seg_cov(px, py, cx + s, cy - s, cx - s, cy + s, t));
                    blend_cov(img, x, y, fg, cov);
                }
            }
        }
        "-" => img.fill_round_rect(cx - r * 0.42, cy - r * 0.13, r * 0.84, r * 0.26, r * 0.1, fg),
        "+" => {
            img.fill_round_rect(cx - r * 0.42, cy - r * 0.13, r * 0.84, r * 0.26, r * 0.1, fg);
            img.fill_round_rect(cx - r * 0.13, cy - r * 0.42, r * 0.26, r * 0.84, r * 0.1, fg);
        }
        _ => {}
    }
}

/// Tiny coverage helper re-exported for panels that draw their own shapes.
pub fn round_cov(px: f32, py: f32, x: f32, y: f32, w: f32, h: f32, r: f32) -> f32 {
    round_rect_coverage(px, py, x, y, w, h, r)
}
