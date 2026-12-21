//! Tiny software rasteriser (BGRA, premultiplied alpha, straight rows).
//!
//! Everything visible in Floating Dock — glass panels, rounded rectangles,
//! shadows, gradients, magnified icon bitmaps — is drawn through this module
//! into a 32-bit top-down DIB that is blitted to a layered window. No GPU
//! context, no external crates: just fast integer/f32 loops over a `Vec<u32>`.

/// A 0xAARRGGBB colour (straight alpha).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Color(pub u32);

impl Color {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Color {
        Color((0xFF << 24) | ((r as u32) << 16) | ((g as u32) << 8) | b as u32)
    }
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color {
        Color(((a as u32) << 24) | ((r as u32) << 16) | ((g as u32) << 8) | b as u32)
    }
    pub const fn a(self) -> u8 {
        (self.0 >> 24) as u8
    }
    pub const fn r(self) -> u8 {
        (self.0 >> 16) as u8
    }
    pub const fn g(self) -> u8 {
        (self.0 >> 8) as u8
    }
    pub const fn b(self) -> u8 {
        self.0 as u8
    }
    /// Same colour with a new alpha.
    pub const fn with_alpha(self, a: u8) -> Color {
        Color((self.0 & 0x00FF_FFFF) | ((a as u32) << 24))
    }
    /// Scale the existing alpha by `f` (0..=1).
    pub fn fade(self, f: f32) -> Color {
        let a = ((self.a() as f32) * f.clamp(0.0, 1.0)).round() as u8;
        self.with_alpha(a)
    }
    /// Linear interpolation in straight RGBA space.
    pub fn lerp(self, other: Color, t: f32) -> Color {
        let t = t.clamp(0.0, 1.0);
        let m = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
        Color::rgba(m(self.r(), other.r()), m(self.g(), other.g()), m(self.b(), other.b()), m(self.a(), other.a()))
    }
}

/// An owned software surface. Pixels are premultiplied BGRA, top-down.
#[derive(Clone)]
pub struct Image {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u32>,
}

impl Image {
    pub fn new(w: i32, h: i32) -> Image {
        let (w, h) = (w.max(1), h.max(1));
        Image { w, h, px: vec![0; (w * h) as usize] }
    }

    #[inline]
    pub fn in_bounds(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && x < self.w && y < self.h
    }

    #[inline]
    pub fn get(&self, x: i32, y: i32) -> u32 {
        if self.in_bounds(x, y) {
            self.px[(y * self.w + x) as usize]
        } else {
            0
        }
    }

    /// Fill with a straight colour (clears alpha too). Premultiplies.
    pub fn clear(&mut self, c: Color) {
        let v = premul(c);
        self.px.iter_mut().for_each(|p| *p = v);
    }

    /// Source-over blend one premultiplied pixel.
    #[inline]
    pub fn blend_px(&mut self, x: i32, y: i32, src: u32) {
        if !self.in_bounds(x, y) || src == 0 {
            return;
        }
        let idx = (y * self.w + x) as usize;
        self.px[idx] = over_premul(self.px[idx], src);
    }

    /// Straight-alpha pixel with coverage `cov` (0..=1) blended source-over.
    #[inline]
    pub fn blend(&mut self, x: i32, y: i32, c: Color, cov: f32) {
        if cov <= 0.0 || c.a() == 0 || !self.in_bounds(x, y) {
            return;
        }
        let a = (c.a() as f32) * cov.clamp(0.0, 1.0);
        if a <= 0.5 {
            return;
        }
        let idx = (y * self.w + x) as usize;
        let dst = self.px[idx];
        let sa = a as u32;
        let ia = 255 - sa;
        let r = (c.r() as u32 * sa + (dst >> 16 & 0xFF) * ia) / 255;
        let g = (c.g() as u32 * sa + (dst >> 8 & 0xFF) * ia) / 255;
        let b = (c.b() as u32 * sa + (dst & 0xFF) * ia) / 255;
        let oa = sa + (dst >> 24) * ia / 255;
        self.px[idx] = (oa.min(255) << 24) | (r.min(255) << 16) | (g.min(255) << 8) | b.min(255);
    }

    /// Blend `src` (a straight-alpha or premultiplied BGRA image already
    /// rasterised with coverage in its alpha) at (dx, dy) with an extra
    /// opacity multiplier.
    pub fn draw_image(&mut self, src: &Image, dx: i32, dy: i32, opacity: f32) {
        if opacity <= 0.0 {
            return;
        }
        let x0 = dx.max(0);
        let y0 = dy.max(0);
        let x1 = (dx + src.w).min(self.w);
        let y1 = (dy + src.h).min(self.h);
        for y in y0..y1 {
            let srow = (y - dy) * src.w;
            let drow = y * self.w;
            for x in x0..x1 {
                let s = src.px[(srow + x - dx) as usize];
                if s == 0 {
                    continue;
                }
                let s = if opacity < 1.0 {
                    let a = (s >> 24) as f32 * opacity.clamp(0.0, 1.0);
                    let ia = a / 255.0;
                    let a8 = a.round() as u32;
                    (a8 << 24)
                        | (((s >> 16 & 0xFF) as f32 * ia).round() as u32) << 16
                        | (((s >> 8 & 0xFF) as f32 * ia).round() as u32) << 8
                        | ((s & 0xFF) as f32 * ia).round() as u32
                } else {
                    s
                };
                let i = (drow + x) as usize;
                self.px[i] = over_premul(self.px[i], s);
            }
        }
    }

    /// Copy `src` into `self` at (dx, dy) replacing pixels (no blending).
    /// Used for the root window whose pixels are already correct.
    pub fn blit(&mut self, src: &Image, dx: i32, dy: i32) {
        let x0 = dx.max(0);
        let y0 = dy.max(0);
        let x1 = (dx + src.w).min(self.w);
        let y1 = (dy + src.h).min(self.h);
        for y in y0..y1 {
            let srow = ((y - dy) * src.w) as usize;
            let drow = (y * self.w) as usize;
            for x in x0..x1 {
                self.px[drow + x as usize] = src.px[srow + (x - dx) as usize];
            }
        }
    }

    // ----------------------------------------------------------------------
    // Shape primitives
    // ----------------------------------------------------------------------

    pub fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Color) {
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + w).min(self.w);
        let y1 = (y + h).min(self.h);
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let v = premul(c);
        for yy in y0..y1 {
            let row = (yy * self.w) as usize;
            for xx in x0..x1 {
                self.px[row + xx as usize] = over_premul(self.px[row + xx as usize], v);
            }
        }
    }

    pub fn fill_rect_f(&mut self, x: f32, y: f32, w: f32, h: f32, c: Color) {
        self.fill_rect(x.round() as i32, y.round() as i32, w.round() as i32, h.round() as i32, c);
    }

    /// Rounded rectangle with anti-aliased corners, filled with a vertical
    /// gradient (per-row colour = lerp(top, bottom, (y - y0) / h)).
    pub fn fill_round_rect_grad(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, top: Color, bottom: Color) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let r = r.min(w * 0.5).min(h * 0.5).max(0.0);
        let x0 = (x.floor() as i32).max(0);
        let y0 = (y.floor() as i32).max(0);
        let x1 = ((x + w).ceil() as i32).min(self.w);
        let y1 = ((y + h).ceil() as i32).min(self.h);
        for yy in y0..y1 {
            let py = yy as f32 + 0.5;
            let ty = ((py - y) / h).clamp(0.0, 1.0);
            let c = top.lerp(bottom, ty);
            if c.a() == 0 {
                continue;
            }
            for xx in x0..x1 {
                let px = xx as f32 + 0.5;
                let cov = round_rect_coverage(px, py, x, y, w, h, r);
                if cov > 0.0 {
                    self.blend(xx, yy, c, cov);
                }
            }
        }
    }

    pub fn fill_round_rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Color) {
        self.fill_round_rect_grad(x, y, w, h, r, c, c);
    }

    /// 1px (logical) rounded-rect outline drawn inside the given rect.
    pub fn stroke_round_rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, thickness: f32, c: Color) {
        if w <= 0.0 || h <= 0.0 || thickness <= 0.0 {
            return;
        }
        let r = r.min(w * 0.5).min(h * 0.5).max(0.0);
        let x0 = (x.floor() as i32).max(0);
        let y0 = (y.floor() as i32).max(0);
        let x1 = ((x + w).ceil() as i32).min(self.w);
        let y1 = ((y + h).ceil() as i32).min(self.h);
        for yy in y0..y1 {
            let py = yy as f32 + 0.5;
            for xx in x0..x1 {
                let px = xx as f32 + 0.5;
                let outer = round_rect_coverage(px, py, x, y, w, h, r);
                if outer <= 0.0 {
                    continue;
                }
                let inner = round_rect_coverage(
                    px,
                    py,
                    x + thickness,
                    y + thickness,
                    w - thickness * 2.0,
                    h - thickness * 2.0,
                    (r - thickness).max(0.0),
                );
                let cov = (outer - inner).max(0.0);
                if cov > 0.0 {
                    self.blend(xx, yy, c, cov);
                }
            }
        }
    }

    /// Filled circle with anti-aliased edge.
    pub fn fill_circle(&mut self, cx: f32, cy: f32, r: f32, c: Color) {
        if r <= 0.0 || c.a() == 0 {
            return;
        }
        let x0 = ((cx - r - 1.0).floor() as i32).max(0);
        let y0 = ((cy - r - 1.0).floor() as i32).max(0);
        let x1 = ((cx + r + 1.0).ceil() as i32).min(self.w);
        let y1 = ((cy + r + 1.0).ceil() as i32).min(self.h);
        for yy in y0..y1 {
            let dy = yy as f32 + 0.5 - cy;
            for xx in x0..x1 {
                let dx = xx as f32 + 0.5 - cx;
                let d = (dx * dx + dy * dy).sqrt();
                let cov = (r - d + 0.5).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend(xx, yy, c, cov);
                }
            }
        }
    }

    pub fn stroke_circle(&mut self, cx: f32, cy: f32, r: f32, thickness: f32, c: Color) {
        self.ring(cx, cy, r - thickness, r, c);
    }

    /// Annulus between radii `r_in` and `r_out` with anti-aliased edges.
    pub fn ring(&mut self, cx: f32, cy: f32, r_in: f32, r_out: f32, c: Color) {
        if r_out <= 0.0 || c.a() == 0 || r_out <= r_in {
            return;
        }
        let x0 = ((cx - r_out - 1.0).floor() as i32).max(0);
        let y0 = ((cy - r_out - 1.0).floor() as i32).max(0);
        let x1 = ((cx + r_out + 1.0).ceil() as i32).min(self.w);
        let y1 = ((cy + r_out + 1.0).ceil() as i32).min(self.h);
        for yy in y0..y1 {
            let dy = yy as f32 + 0.5 - cy;
            for xx in x0..x1 {
                let dx = xx as f32 + 0.5 - cx;
                let d = (dx * dx + dy * dy).sqrt();
                let outer = (r_out - d + 0.5).clamp(0.0, 1.0);
                let inner = (r_in - d + 0.5).clamp(0.0, 1.0);
                let cov = (outer - inner).max(0.0);
                if cov > 0.0 {
                    self.blend(xx, yy, c, cov);
                }
            }
        }
    }

    /// Linear horizontal gradient inside a rectangle (for subtle highlights).
    pub fn fill_rect_hgrad(&mut self, x: i32, y: i32, w: i32, h: i32, left: Color, right: Color) {
        if w <= 0 || h <= 0 {
            return;
        }
        for xx in x.max(0)..(x + w).min(self.w) {
            let t = ((xx - x) as f32 / w as f32).clamp(0.0, 1.0);
            let c = left.lerp(right, t);
            let v = premul(c);
            for yy in y.max(0)..(y + h).min(self.h) {
                let idx = (yy * self.w + xx) as usize;
                self.px[idx] = over_premul(self.px[idx], v);
            }
        }
    }

    /// Soft drop shadow: a rounded rectangle blurred by drawing concentric
    /// expanding rounded rects with decaying alpha. Cheap and good enough for
    /// a floating dock (no extra buffer needed).
    pub fn shadow_round_rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, blur: f32, c: Color) {
        if w <= 0.0 || h <= 0.0 || blur <= 0.0 || c.a() == 0 {
            return;
        }
        let steps = blur.ceil().max(1.0) as i32;
        for i in (0..steps).rev() {
            let t = (i as f32 + 0.5) / steps as f32; // 0 = outermost
            let grow = t * blur;
            let a = c.a() as f32 * (1.0 - t).powf(1.6) / steps as f32 * 2.0;
            let layer = c.with_alpha(a.min(255.0).round() as u8);
            self.fill_round_rect(x - grow, y - grow, w + grow * 2.0, h + grow * 2.0, r + grow, layer);
        }
        self.fill_round_rect(x, y, w, h, r, c);
    }

    /// Additive glow (bright ring) around a rounded rect: draws expanding
    /// outlines that fade out. Used behind magnified dock icons.
    pub fn glow_round_rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, blur: f32, c: Color) {
        let steps = blur.ceil().max(1.0) as i32;
        for i in 1..=steps {
            let t = i as f32 / steps as f32;
            let grow = t * blur;
            let a = c.a() as f32 * (1.0 - t).powf(2.0) / steps as f32;
            self.fill_round_rect(x - grow, y - grow, w + grow * 2.0, h + grow * 2.0, r + grow, c.with_alpha(a.min(255.0).round() as u8));
        }
    }

    /// Resize the image with a simple box/bilinear scale (used to magnify icons
    /// smoothly — icons are cached at 2× and down/up-sampled with bilinear).
    pub fn scaled(&self, dst_w: i32, dst_h: i32) -> Image {
        let dst_w = dst_w.max(1);
        let dst_h = dst_h.max(1);
        let mut out = Image::new(dst_w, dst_h);
        if self.w <= 0 || self.h <= 0 {
            return out;
        }
        let sx = self.w as f32 / dst_w as f32;
        let sy = self.h as f32 / dst_h as f32;
        for y in 0..dst_h {
            let fy = (y as f32 + 0.5) * sy - 0.5;
            let y0 = fy.floor() as i32;
            let ty = fy - y0 as f32;
            let y0c = y0.clamp(0, self.h - 1);
            let y1c = (y0 + 1).clamp(0, self.h - 1);
            for x in 0..dst_w {
                let fx = (x as f32 + 0.5) * sx - 0.5;
                let x0 = fx.floor() as i32;
                let tx = fx - x0 as f32;
                let x0c = x0.clamp(0, self.w - 1);
                let x1c = (x0 + 1).clamp(0, self.w - 1);
                let p00 = self.px[(y0c * self.w + x0c) as usize];
                let p10 = self.px[(y0c * self.w + x1c) as usize];
                let p01 = self.px[(y1c * self.w + x0c) as usize];
                let p11 = self.px[(y1c * self.w + x1c) as usize];
                out.px[(y * dst_w + x) as usize] = bilerp4(p00, p10, p01, p11, tx, ty);
            }
        }
        out
    }

    /// Composite the image over a solid background colour, returning a new
    /// opaque image (for icons drawn onto opaque tiles).
    pub fn flatten_over(&self, bg: Color) -> Image {
        let mut out = Image::new(self.w, self.h);
        out.clear(bg);
        out.draw_image(self, 0, 0, 1.0);
        out
    }

    /// Multiply every alpha by `f` and fade the colour channels accordingly.
    pub fn multiply_alpha(&self, f: f32) -> Image {
        let mut out = self.clone();
        let f = f.clamp(0.0, 1.0);
        for p in out.px.iter_mut() {
            let a = ((*p >> 24) as f32 * f).round() as u32;
            let ia = a as f32 / 255.0;
            *p = (a << 24)
                | (((*p >> 16 & 0xFF) as f32 * ia).round() as u32) << 16
                | (((*p >> 8 & 0xFF) as f32 * ia).round() as u32) << 8
                | ((*p & 0xFF) as f32 * ia).round() as u32;
        }
        out
    }
}

/// Premultiply a straight-alpha 0xAARRGGBB colour into the native BGRA layout.
#[inline]
pub fn premul(c: Color) -> u32 {
    let a = c.a() as u32;
    let r = c.r() as u32 * a / 255;
    let g = c.g() as u32 * a / 255;
    let b = c.b() as u32 * a / 255;
    (a << 24) | (r << 16) | (g << 8) | b
}

/// Source-over for two premultiplied pixels (same layout as `Image::px`).
#[inline]
pub fn over_premul(dst: u32, src: u32) -> u32 {
    let sa = (src >> 24) & 0xFF;
    if sa == 255 {
        return src;
    }
    let ia = 255 - sa;
    let r = ((src >> 16 & 0xFF) * 255 + (dst >> 16 & 0xFF) * ia) / 255;
    let g = ((src >> 8 & 0xFF) * 255 + (dst >> 8 & 0xFF) * ia) / 255;
    let b = ((src & 0xFF) * 255 + (dst & 0xFF) * ia) / 255;
    let a = sa + ((dst >> 24) & 0xFF) * ia / 255;
    (a.min(255) << 24) | (r.min(255) << 16) | (g.min(255) << 8) | b.min(255)
}

#[inline]
fn bilerp4(p00: u32, p10: u32, p01: u32, p11: u32, tx: f32, ty: f32) -> u32 {
    // Bilinear interpolation on premultiplied components.
    let w00 = (1.0 - tx) * (1.0 - ty);
    let w10 = tx * (1.0 - ty);
    let w01 = (1.0 - tx) * ty;
    let w11 = tx * ty;
    let mix = |shift: u32| -> u32 {
        let a = (p00 >> shift & 0xFF) as f32;
        let b = (p10 >> shift & 0xFF) as f32;
        let c = (p01 >> shift & 0xFF) as f32;
        let d = (p11 >> shift & 0xFF) as f32;
        (a * w00 + b * w10 + c * w01 + d * w11).round().clamp(0.0, 255.0) as u32
    };
    (mix(24) << 24) | (mix(16) << 16) | (mix(8) << 8) | mix(0)
}

/// Anti-aliased coverage (0..=1) of a rounded rectangle at pixel centre (px, py).
#[inline]
pub fn round_rect_coverage(px: f32, py: f32, x: f32, y: f32, w: f32, h: f32, r: f32) -> f32 {
    if w <= 0.0 || h <= 0.0 {
        return 0.0;
    }
    let cx = x + w * 0.5;
    let cy = y + h * 0.5;
    let hx = w * 0.5;
    let hy = h * 0.5;
    let r = r.min(hx).min(hy).max(0.0);
    let qx = (px - cx).abs();
    let qy = (py - cy).abs();
    let dx = qx - (hx - r);
    let dy = qy - (hy - r);
    // Signed distance to the rounded rect (negative inside).
    let sd = if dx > 0.0 && dy > 0.0 {
        (dx * dx + dy * dy).sqrt() - r
    } else {
        dx.max(dy) - r
    };
    (0.5 - sd).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn premultiply_and_blend() {
        let c = Color::rgba(255, 0, 0, 128);
        let p = premul(c);
        assert_eq!(p >> 24, 128);
        assert_eq!(p >> 16 & 0xFF, 128);
        assert_eq!(p & 0xFF, 0);

        let mut img = Image::new(4, 4);
        img.fill_rect(0, 0, 4, 4, Color::rgb(0, 0, 0));
        img.blend(1, 1, Color::rgb(255, 255, 255), 1.0);
        let px = img.px[(4 + 1) as usize];
        assert_eq!(px, 0xFFFF_FFFF);
        // half coverage over black gives ~50% grey
        img.blend(2, 2, Color::rgb(255, 255, 255), 0.5);
        let px = img.px[(8 + 2) as usize];
        let r = px >> 16 & 0xFF;
        assert!((126..=129).contains(&r), "r={r}");
        assert_eq!(px >> 24, 255);
    }

    #[test]
    fn rounded_corner_is_transparent_outside() {
        let mut img = Image::new(20, 20);
        img.fill_round_rect(0.0, 0.0, 20.0, 20.0, 8.0, Color::rgb(255, 255, 255));
        assert_eq!(img.get(0, 0) >> 24, 0); // corner cut away
        assert_eq!(img.get(10, 10), 0xFFFF_FFFF); // centre solid
        let edge_alpha = img.get(1, 1) >> 24;
        assert!(edge_alpha < 255);
    }

    #[test]
    fn gradient_interpolates() {
        let mut img = Image::new(10, 10);
        img.fill_round_rect_grad(0.0, 0.0, 10.0, 10.0, 0.0, Color::rgb(0, 0, 0), Color::rgb(200, 0, 0));
        let top = img.get(5, 1) >> 16 & 0xFF;
        let bottom = img.get(5, 9) >> 16 & 0xFF;
        assert!(top < bottom, "{top} < {bottom}");
    }

    #[test]
    fn scale_preserves_size_and_averages() {
        let mut img = Image::new(2, 2);
        img.px = vec![0xFFFF_FFFF, 0xFFFF_FFFF, 0xFFFF_FFFF, 0xFFFF_FFFF];
        let s = img.scaled(4, 4);
        assert_eq!((s.w, s.h), (4, 4));
        assert_eq!(s.px[0], 0xFFFF_FFFF);
        let mut half = Image::new(2, 2);
        half.px = vec![0x80FF_FFFF, 0x80FF_FFFF, 0x80FF_FFFF, 0x80FF_FFFF];
        let up = half.scaled(8, 8);
        let a = up.px[0] >> 24;
        assert!((127..=129).contains(&a), "alpha {a}");
    }

    #[test]
    fn circle_is_round() {
        let mut img = Image::new(40, 40);
        img.fill_circle(20.0, 20.0, 10.0, Color::rgb(255, 255, 255));
        assert_eq!(img.get(20, 20), 0xFFFF_FFFF);
        assert_eq!(img.get(20, 5) >> 24, 0); // outside
        assert!(img.get(13, 13) >> 24 > 0); // inside the diagonal
    }

    #[test]
    fn colours_lerp() {
        let a = Color::rgb(0, 0, 0);
        let b = Color::rgb(100, 200, 250);
        let m = a.lerp(b, 0.5);
        assert_eq!(m.r(), 50);
        assert_eq!(m.g(), 100);
        assert_eq!(m.b(), 125);
    }
}
