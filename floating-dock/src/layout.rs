//! Dock magnification maths — pure functions, unit tested on every platform.
//!
//! The dock uses the same feel as macOS:
//!  * each icon's scale depends on the distance between the pointer and the
//!    icon's *resting* centre (smooth cosine falloff);
//!  * magnified icons are laid out around the pointer so the icon under the
//!    pointer stays anchored and its neighbours are pushed outward;
//!  * when the pointer is between two icons the layout point interpolates
//!    linearly between them, which keeps everything continuous (no jumps).

/// Scale for every icon given the pointer position (window coordinates).
/// Icons outside the influence radius stay at 1.0.
pub fn target_scales(
    base_centers: &[f32],
    cursor: Option<f32>,
    icon: f32,
    max_scale: f32,
    radius_icons: f32,
) -> Vec<f32> {
    let n = base_centers.len();
    let Some(cursor) = cursor else {
        return vec![1.0; n];
    };
    if n == 0 {
        return Vec::new();
    }
    let radius = (icon * radius_icons).max(1.0);
    let extra = (max_scale - 1.0).max(0.0);
    base_centers
        .iter()
        .map(|&cx| {
            let dx = (cursor - cx).abs();
            if dx >= radius {
                1.0
            } else {
                // cos² falloff: 1 at the centre, 0 at the edge, C¹ continuous.
                let t = dx / radius;
                let c = (std::f32::consts::FRAC_PI_2 * t).cos();
                1.0 + extra * c * c
            }
        })
        .collect()
}

/// Resting centres of `n` icons of resting size `icon` with spacing `gap`,
/// centred horizontally in a window of width `window_w`.
pub fn base_centers(n: usize, icon: f32, gap: f32, window_w: f32) -> Vec<f32> {
    if n == 0 {
        return Vec::new();
    }
    let total = n as f32 * icon + (n.saturating_sub(1)) as f32 * gap;
    let origin = (window_w - total) * 0.5;
    (0..n).map(|i| origin + icon * 0.5 + i as f32 * (icon + gap)).collect()
}

/// Total resting width of `n` icons.
pub fn base_total(n: usize, icon: f32, gap: f32) -> f32 {
    if n == 0 {
        0.0
    } else {
        n as f32 * icon + (n.saturating_sub(1)) as f32 * gap
    }
}

/// Lay icons out with their current (animated) scales.
/// Returns the centre x of every icon in window coordinates.
pub fn place(
    base: &[f32],
    scales: &[f32],
    cursor: Option<f32>,
    icon: f32,
    gap: f32,
    window_w: f32,
    margin: f32,
) -> Vec<f32> {
    let n = base.len();
    if n == 0 {
        return Vec::new();
    }
    let widths: Vec<f32> = (0..n)
        .map(|i| icon * scales.get(i).copied().unwrap_or(1.0).max(0.25))
        .collect();

    // Raw layout starting at 0.
    let mut raw = Vec::with_capacity(n);
    let mut x = widths[0] * 0.5;
    raw.push(x);
    for i in 1..n {
        x += (widths[i - 1] + widths[i]) * 0.5 + gap;
        raw.push(x);
    }
    let total = raw[n - 1] + widths[n - 1] * 0.5;

    // Anchor: map the resting point under the pointer to the pointer itself.
    let centred_delta = (window_w - total) * 0.5 - (raw[0] - widths[0] * 0.5);
    let mut delta = match cursor {
        Some(c) if n > 1 && c >= base[0] && c <= base[n - 1] => {
            // Find the resting segment [base[i], base[i+1]] containing the pointer.
            let mut i = 0;
            while i + 1 < n && c > base[i + 1] {
                i += 1;
            }
            let i = i.min(n - 2);
            let span = (base[i + 1] - base[i]).max(1e-3);
            let t = ((c - base[i]) / span).clamp(0.0, 1.0);
            let mapped = raw[i] + (raw[i + 1] - raw[i]) * t;
            c - mapped
        }
        Some(c) if n > 1 => {
            // Pointer outside the icon range: keep the edge icon anchored at its
            // resting spot while it magnifies in place.
            if c < base[0] {
                base[0] - raw[0]
            } else {
                base[n - 1] - raw[n - 1]
            }
        }
        _ => centred_delta,
    };

    // Keep the whole row inside [margin, window_w - margin].
    let min_delta = margin + widths[0] * 0.5 - raw[0];
    let max_delta = window_w - margin - widths[n - 1] * 0.5 - raw[n - 1];
    if min_delta <= max_delta {
        delta = delta.clamp(min_delta, max_delta);
    } else {
        delta = centred_delta;
    }

    raw.iter().map(|r| r + delta).collect()
}

/// Width of the window needed to show every icon fully magnified.
pub fn dock_window_width(n: usize, icon: f32, gap: f32, max_scale: f32, screen_w: f32, pad: f32) -> f32 {
    let base = base_total(n, icon, gap);
    let wanted = base * max_scale + pad * 2.0;
    wanted.min(screen_w * 0.96)
}

/// Scale down the magnification so a huge row still fits on small screens.
pub fn fit_max_scale(n: usize, icon: f32, gap: f32, max_scale: f32, screen_w: f32) -> f32 {
    let base = base_total(n, icon, gap);
    if base <= 0.0 {
        return max_scale;
    }
    let room = screen_w * 0.9 / base;
    if room >= max_scale {
        max_scale
    } else {
        room.max(1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resting_layout_matches_base() {
        let icon = 56.0;
        let gap = 6.0;
        let w = 800.0;
        let b = base_centers(7, icon, gap, w);
        let s = target_scales(&b, None, icon, 1.8, 3.2);
        assert!(s.iter().all(|&v| (v - 1.0).abs() < 1e-6));
        let p = place(&b, &s, None, icon, gap, w, 8.0);
        for i in 0..7 {
            assert!((p[i] - b[i]).abs() < 1e-3, "icon {i}: {} vs {}", p[i], b[i]);
        }
    }

    #[test]
    fn hovered_icon_is_anchored_and_maximised() {
        let icon = 56.0;
        let gap = 6.0;
        let w = 800.0;
        let b = base_centers(7, icon, gap, w);
        let c = b[3];
        let s = target_scales(&b, Some(c), icon, 1.8, 3.2);
        assert!((s[3] - 1.8).abs() < 1e-5);
        // symmetric falloff around icon 3
        assert!((s[2] - s[4]).abs() < 1e-5);
        assert!(s[2] > s[1] && s[1] > s[0]);
        assert!(s[1] > 1.0);
        assert!(s[0] >= 1.0);
        let p = place(&b, &s, Some(c), icon, gap, w, 8.0);
        // anchored
        assert!((p[3] - c).abs() < 1e-3, "anchor drifted: {} vs {c}", p[3]);
        // strictly increasing and non-overlapping
        for i in 1..7 {
            let min_sep = (icon * s[i - 1] + icon * s[i]) * 0.5 + gap - 1e-3;
            assert!(p[i] - p[i - 1] >= min_sep, "overlap at {i}");
        }
        // everything inside the window
        assert!(p[0] - icon * s[0] * 0.5 >= 8.0 - 1e-3);
        assert!(p[6] + icon * s[6] * 0.5 <= w - 8.0 + 1e-3);
    }

    #[test]
    fn continuity_between_icons() {
        let icon = 56.0;
        let gap = 6.0;
        let w = 800.0;
        let b = base_centers(7, icon, gap, w);
        let mid = (b[2] + b[3]) * 0.5;
        let mut prev: Option<Vec<f32>> = None;
        for step in -30..=30 {
            let c = mid + step as f32 * 0.1;
            let s = target_scales(&b, Some(c), icon, 1.8, 3.2);
            let p = place(&b, &s, Some(c), icon, gap, w, 8.0);
            if let Some(prev) = &prev {
                for i in 0..7 {
                    assert!((p[i] - prev[i]).abs() < 1.0, "jump at icon {i}, step {step}: {} -> {}", prev[i], p[i]);
                }
            }
            prev = Some(p);
        }
    }

    #[test]
    fn pointer_outside_shifts_smoothly_without_overflow() {
        let icon = 56.0;
        let gap = 6.0;
        let w = 800.0;
        let b = base_centers(4, icon, gap, w);
        let s = target_scales(&b, Some(-50.0), icon, 1.8, 3.2);
        let p = place(&b, &s, Some(-50.0), icon, gap, w, 8.0);
        assert!(p[0] - icon * s[0] * 0.5 >= 8.0 - 1e-3);
        assert!(p[3] + icon * s[3] * 0.5 <= w - 8.0 + 1e-3);
        assert!(p[0] < p[1] && p[1] < p[2] && p[2] < p[3]);
    }

    #[test]
    fn single_icon_magnifies_in_place() {
        let icon = 56.0;
        let gap = 6.0;
        let w = 200.0;
        let b = base_centers(1, icon, gap, w);
        let s = target_scales(&b, Some(10.0), icon, 1.8, 3.2);
        assert!((s[0] - 1.8).abs() < 1e-5 || s[0] >= 1.0);
        let p = place(&b, &s, Some(10.0), icon, gap, w, 8.0);
        // one icon: centred, never dragged to the pointer
        assert!((p[0] - b[0]).abs() < 1e-3);
    }

    #[test]
    fn empty_and_tiny_inputs_do_not_panic() {
        assert!(place(&[], &[], Some(10.0), 56.0, 6.0, 100.0, 4.0).is_empty());
        assert!(target_scales(&[], Some(1.0), 56.0, 1.8, 3.2).is_empty());
        let b = base_centers(2, 56.0, 6.0, 40.0);
        let p = place(&b, &[1.0, 1.0], Some(5.0), 56.0, 6.0, 40.0, 8.0);
        assert_eq!(p.len(), 2);
    }

    #[test]
    fn fit_max_scale_shrinks_only_when_needed() {
        assert!((fit_max_scale(5, 56.0, 6.0, 1.8, 1920.0) - 1.8).abs() < 1e-6);
        let s = fit_max_scale(30, 56.0, 6.0, 1.8, 1366.0);
        assert!(s >= 1.0 && s < 1.8);
    }
}
