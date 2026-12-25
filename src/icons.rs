use crate::save_core::ProfileIcon;
use eframe::egui::{self, Color32, Mesh, Painter, Pos2, Rect, Rounding, Stroke, Vec2};
use std::f32::consts::{PI, TAU};

pub const PALETTE: &[(Color32, &str)] = &[
    (Color32::from_rgb(18, 198, 255), "Biru Neon"),
    (Color32::from_rgb(245, 66, 148), "Pink Neon"),
    (Color32::from_rgb(255, 148, 24), "Oranye Balap"),
    (Color32::from_rgb(46, 213, 115), "Hijau Turbo"),
    (Color32::from_rgb(168, 85, 247), "Ungu Malam"),
    (Color32::from_rgb(248, 72, 94), "Merah Sport"),
    (Color32::from_rgb(250, 204, 21), "Kuning Emas"),
    (Color32::from_rgb(38, 212, 198), "Toska Pantai"),
];

pub fn color_for(index: usize) -> Color32 {
    PALETTE[index % PALETTE.len()].0
}

pub fn tinted_card_bg(accent: Color32) -> Color32 {
    // Rich translucent-feeling dark tint inspired by the mockup cards
    Color32::from_rgb(
        ((accent.r() as f32) * 0.22 + 16.0).min(255.0) as u8,
        ((accent.g() as f32) * 0.22 + 20.0).min(255.0) as u8,
        ((accent.b() as f32) * 0.22 + 34.0).min(255.0) as u8,
    )
}

fn tri(painter: &Painter, a: Pos2, b: Pos2, c: Pos2, col: Color32) {
    painter.add(egui::Shape::convex_polygon(vec![a, b, c], col, Stroke::NONE));
}

pub fn draw_glowing_rounded_rect(
    painter: &Painter,
    rect: Rect,
    rounding: f32,
    fill: Color32,
    border: Color32,
    border_width: f32,
    glow_strength: u8,
) {
    // Multi-pass soft neon bloom for smooth, modern halo
    let layers: [(f32, f32, f32); 4] = [
        (8.5, 4.5, 0.16),
        (5.5, 3.2, 0.30),
        (3.0, 2.2, 0.52),
        (1.4, 1.5, 0.78),
    ];
    for (expand, width, factor) in layers {
        let a = ((glow_strength as f32) * factor).round().clamp(0.0, 255.0) as u8;
        if a > 0 {
            painter.rect_stroke(
                rect.expand(expand),
                rounding + expand,
                Stroke::new(
                    width,
                    Color32::from_rgba_unmultiplied(border.r(), border.g(), border.b(), a),
                ),
            );
        }
    }
    painter.rect_filled(rect, rounding, fill);
    painter.rect_stroke(rect, rounding, Stroke::new(border_width, border));
}

pub fn draw_avatar(
    painter: &Painter,
    center: Pos2,
    radius: f32,
    color: Color32,
    icon: &ProfileIcon,
) {
    painter.circle_filled(
        center,
        radius + 7.0,
        Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 26),
    );
    painter.circle_filled(
        center,
        radius + 3.0,
        Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 60),
    );
    painter.circle_filled(center, radius, color);
    draw_icon(painter, center, radius * 0.56, Color32::WHITE, icon);
}

pub fn draw_icon(painter: &Painter, center: Pos2, r: f32, col: Color32, icon: &ProfileIcon) {
    match icon {
        ProfileIcon::Star => {
            let mut pts = [Pos2::ZERO; 10];
            for (i, p) in pts.iter_mut().enumerate() {
                let angle = -std::f32::consts::FRAC_PI_2 + (i as f32) * (TAU / 10.0);
                let rad = if i % 2 == 0 { r } else { r * 0.46 };
                *p = Pos2::new(center.x + rad * angle.cos(), center.y + rad * angle.sin());
            }
            for i in 0..10 {
                tri(painter, center, pts[i], pts[(i + 1) % 10], col);
            }
        }
        ProfileIcon::Lightning => {
            tri(
                painter,
                center + Vec2::new(r * 0.18, -r * 1.00),
                center + Vec2::new(-r * 0.66, r * 0.10),
                center + Vec2::new(r * 0.24, r * 0.10),
                col,
            );
            tri(
                painter,
                center + Vec2::new(-r * 0.24, -r * 0.10),
                center + Vec2::new(r * 0.66, -r * 0.10),
                center + Vec2::new(-r * 0.18, r * 1.00),
                col,
            );
        }
        ProfileIcon::Flame => {
            painter.circle_filled(center + Vec2::new(0.0, r * 0.28), r * 0.58, col);
            tri(
                painter,
                center + Vec2::new(-r * 0.55, r * 0.22),
                center + Vec2::new(0.0, -r * 0.98),
                center + Vec2::new(r * 0.55, r * 0.22),
                col,
            );
            painter.circle_filled(
                center + Vec2::new(0.0, r * 0.42),
                r * 0.24,
                Color32::from_rgba_unmultiplied(255, 255, 255, 115),
            );
        }
        ProfileIcon::Crown => {
            let bl = center + Vec2::new(-r * 0.86, r * 0.48);
            let br = center + Vec2::new(r * 0.86, r * 0.48);
            painter.rect_filled(
                Rect::from_min_max(center + Vec2::new(-r * 0.84, r * 0.08), br),
                1.5,
                col,
            );
            tri(
                painter,
                bl,
                center + Vec2::new(-r * 0.92, -r * 0.46),
                center + Vec2::new(-r * 0.20, r * 0.12),
                col,
            );
            tri(
                painter,
                center + Vec2::new(-r * 0.42, r * 0.12),
                center + Vec2::new(0.0, -r * 0.74),
                center + Vec2::new(r * 0.42, r * 0.12),
                col,
            );
            tri(
                painter,
                center + Vec2::new(r * 0.20, r * 0.12),
                center + Vec2::new(r * 0.92, -r * 0.46),
                br,
                col,
            );
            // Tiny crown dots on tips
            painter.circle_filled(center + Vec2::new(-r * 0.90, -r * 0.52), r * 0.11, col);
            painter.circle_filled(center + Vec2::new(0.0, -r * 0.80), r * 0.12, col);
            painter.circle_filled(center + Vec2::new(r * 0.90, -r * 0.52), r * 0.11, col);
            painter.rect_filled(
                Rect::from_center_size(
                    center + Vec2::new(0.0, r * 0.69),
                    Vec2::new(r * 1.62, r * 0.20),
                ),
                2.0,
                col,
            );
        }
        ProfileIcon::Wheel => {
            painter.circle_stroke(center, r * 0.78, Stroke::new(r * 0.26, col));
            painter.circle_filled(center, r * 0.26, col);
            for i in 0..5 {
                let a = -std::f32::consts::FRAC_PI_2 + (i as f32) * (TAU / 5.0);
                let end = Pos2::new(center.x + r * 0.72 * a.cos(), center.y + r * 0.72 * a.sin());
                painter.line_segment([center, end], Stroke::new(r * 0.16, col));
            }
        }
        ProfileIcon::Heart => {
            painter.circle_filled(center + Vec2::new(-r * 0.37, -r * 0.22), r * 0.42, col);
            painter.circle_filled(center + Vec2::new(r * 0.37, -r * 0.22), r * 0.42, col);
            tri(
                painter,
                center + Vec2::new(-r * 0.76, -r * 0.04),
                center + Vec2::new(r * 0.76, -r * 0.04),
                center + Vec2::new(0.0, r * 0.88),
                col,
            );
        }
    }
}

pub fn draw_play_triangle(painter: &Painter, center: Pos2, size: f32, col: Color32) {
    tri(
        painter,
        center + Vec2::new(-size * 0.44, -size * 0.56),
        center + Vec2::new(-size * 0.44, size * 0.56),
        center + Vec2::new(size * 0.62, 0.0),
        col,
    );
}

pub fn draw_plus_icon(painter: &Painter, center: Pos2, half: f32, thickness: f32, col: Color32) {
    painter.rect_filled(
        Rect::from_center_size(center, Vec2::new(half * 2.0, thickness)),
        thickness * 0.45,
        col,
    );
    painter.rect_filled(
        Rect::from_center_size(center, Vec2::new(thickness, half * 2.0)),
        thickness * 0.45,
        col,
    );
}

pub fn draw_folder_icon(painter: &Painter, center: Pos2, s: f32, col: Color32) {
    let tab = Rect::from_min_max(
        center + Vec2::new(-s, -s * 0.75),
        center + Vec2::new(-s * 0.1, -s * 0.32),
    );
    let body = Rect::from_min_max(
        center + Vec2::new(-s, -s * 0.48),
        center + Vec2::new(s, s * 0.68),
    );
    painter.rect_filled(tab, 2.0, col);
    painter.rect_filled(body, 2.5, col);
}

pub fn draw_gear_icon(painter: &Painter, center: Pos2, r: f32, col: Color32) {
    for i in 0..8 {
        let a = (i as f32) * (TAU / 8.0);
        let p = Pos2::new(center.x + r * 0.78 * a.cos(), center.y + r * 0.78 * a.sin());
        painter.circle_filled(p, r * 0.24, col);
    }
    painter.circle_filled(center, r * 0.72, col);
    painter.circle_filled(center, r * 0.32, Color32::from_rgb(28, 34, 52));
}

pub fn draw_pencil_icon(painter: &Painter, center: Pos2, s: f32, col: Color32) {
    let a = center + Vec2::new(-s * 0.65, s * 0.65);
    let b = center + Vec2::new(s * 0.55, -s * 0.55);
    painter.line_segment([a, b], Stroke::new(s * 0.42, col));
    tri(
        painter,
        center + Vec2::new(-s * 0.85, s * 0.85),
        center + Vec2::new(-s * 0.72, s * 0.42),
        center + Vec2::new(-s * 0.42, s * 0.72),
        col,
    );
}

pub fn draw_neon_car_emblem(painter: &Painter, center: Pos2, radius: f32) {
    // Sunset gradient circle
    painter.circle_filled(
        center,
        radius + 4.0,
        Color32::from_rgba_unmultiplied(0, 198, 255, 38),
    );
    painter.circle_filled(center, radius, Color32::from_rgb(38, 24, 68));
    // Warm sunset disk inside badge
    let sun_c = center + Vec2::new(0.0, -radius * 0.08);
    painter.circle_filled(sun_c, radius * 0.68, Color32::from_rgb(255, 118, 92));
    painter.circle_filled(sun_c + Vec2::new(0.0, -radius * 0.14), radius * 0.48, Color32::from_rgb(255, 200, 96));
    // Neon outer ring split cyan/pink
    painter.circle_stroke(center, radius, Stroke::new(2.2_f32, Color32::from_rgb(0, 204, 255)));
    // Lower dark horizon inside badge
    painter.rect_filled(
        Rect::from_center_size(
            center + Vec2::new(0.0, radius * 0.42),
            Vec2::new(radius * 1.48, radius * 0.44),
        ),
        4.0,
        Color32::from_rgb(22, 18, 42),
    );
    // Crisp sports car silhouette
    let c = center + Vec2::new(0.0, radius * 0.24);
    let s = radius * 0.42;
    painter.rect_filled(
        Rect::from_min_max(c + Vec2::new(-s * 1.42, -s * 0.16), c + Vec2::new(s * 1.42, s * 0.32)),
        4.0,
        Color32::from_rgb(36, 178, 255),
    );
    let cabin = vec![
        c + Vec2::new(-s * 0.78, -s * 0.14),
        c + Vec2::new(-s * 0.30, -s * 0.78),
        c + Vec2::new(s * 0.56, -s * 0.76),
        c + Vec2::new(s * 1.02, -s * 0.14),
    ];
    painter.add(egui::Shape::convex_polygon(
        cabin,
        Color32::from_rgb(138, 224, 255),
        Stroke::NONE,
    ));
    let win = vec![
        c + Vec2::new(-s * 0.52, -s * 0.18),
        c + Vec2::new(-s * 0.22, -s * 0.58),
        c + Vec2::new(s * 0.44, -s * 0.56),
        c + Vec2::new(s * 0.74, -s * 0.18),
    ];
    painter.add(egui::Shape::convex_polygon(
        win,
        Color32::from_rgb(26, 20, 52),
        Stroke::NONE,
    ));
    // Pink headlight/accent stripe + wheels
    painter.rect_filled(
        Rect::from_min_max(c + Vec2::new(-s * 1.38, s * 0.04), c + Vec2::new(s * 1.38, s * 0.14)),
        1.0,
        Color32::from_rgb(255, 76, 172),
    );
    painter.circle_filled(c + Vec2::new(-s * 0.84, s * 0.36), s * 0.34, Color32::from_rgb(16, 18, 30));
    painter.circle_filled(c + Vec2::new(s * 0.84, s * 0.36), s * 0.34, Color32::from_rgb(16, 18, 30));
    painter.circle_filled(c + Vec2::new(-s * 0.84, s * 0.36), s * 0.15, Color32::from_rgb(0, 220, 255));
    painter.circle_filled(c + Vec2::new(s * 0.84, s * 0.36), s * 0.15, Color32::from_rgb(255, 86, 172));
}

pub fn draw_palm_city_backdrop(painter: &Painter, rect: Rect) {
    // Base midnight navy fill
    painter.rect_filled(rect, Rounding::ZERO, Color32::from_rgb(15, 19, 32));

    // Smooth sunset atmospheric glow on right side (header + upper body)
    let glow_rect = Rect::from_min_max(
        Pos2::new(rect.left() + rect.width() * 0.25, rect.top()),
        Pos2::new(rect.right(), rect.top() + rect.height() * 0.62),
    );
    let mut mesh = Mesh::default();
    let tl = Color32::from_rgba_unmultiplied(15, 19, 32, 0);
    let tr = Color32::from_rgba_unmultiplied(116, 46, 98, 120);
    let br = Color32::from_rgba_unmultiplied(28, 22, 48, 0);
    let bl = Color32::from_rgba_unmultiplied(15, 19, 32, 0);
    mesh.colored_vertex(glow_rect.left_top(), tl);
    mesh.colored_vertex(glow_rect.right_top(), tr);
    mesh.colored_vertex(glow_rect.right_bottom(), br);
    mesh.colored_vertex(glow_rect.left_bottom(), bl);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(egui::Shape::mesh(mesh));

    // Warm sunset horizon glow behind sun
    let sun_center = Pos2::new(rect.right() - rect.width() * 0.19, rect.top() + 120.0);
    painter.circle_filled(
        sun_center,
        130.0,
        Color32::from_rgba_unmultiplied(255, 108, 108, 28),
    );
    painter.circle_filled(
        sun_center,
        82.0,
        Color32::from_rgba_unmultiplied(255, 146, 86, 44),
    );
    // Synthwave sun disk clipped cleanly above horizon
    let sun_r = 56.0_f32;
    for i in 0..8 {
        let t = i as f32 / 8.0;
        let y_top = sun_center.y - sun_r + t * sun_r * 1.45;
        let y_bot = y_top + sun_r * 0.14;
        if y_top.abs() < 10000.0 {
            let dy = (y_top + y_bot) * 0.5 - sun_center.y;
            if dy.abs() < sun_r {
                let half_w = (sun_r * sun_r - dy * dy).sqrt();
                let r = 255;
                let g = (204.0 - t * 110.0) as u8;
                let b = (92.0 + t * 50.0) as u8;
                let alpha = (110.0 * (1.0 - t * 0.35)) as u8;
                painter.rect_filled(
                    Rect::from_min_max(
                        Pos2::new(sun_center.x - half_w, y_top),
                        Pos2::new(sun_center.x + half_w, y_bot),
                    ),
                    0.0,
                    Color32::from_rgba_unmultiplied(r, g, b, alpha),
                );
            }
        }
    }

    // Distant silhouette palm trees on the right side
    let palm_col = Color32::from_rgba_unmultiplied(16, 15, 30, 215);
    draw_palm_tree(
        painter,
        Pos2::new(rect.right() - 108.0, rect.top() + 340.0),
        Pos2::new(rect.right() - 128.0, rect.top() + 70.0),
        78.0,
        palm_col,
    );
    draw_palm_tree(
        painter,
        Pos2::new(rect.right() - 255.0, rect.top() + 320.0),
        Pos2::new(rect.right() - 285.0, rect.top() + 106.0),
        58.0,
        Color32::from_rgba_unmultiplied(20, 18, 36, 165),
    );
    draw_palm_tree(
        painter,
        Pos2::new(rect.right() - 18.0, rect.top() + 260.0),
        Pos2::new(rect.right() - 48.0, rect.top() + 48.0),
        68.0,
        Color32::from_rgba_unmultiplied(15, 14, 28, 190),
    );

    // Subtle lower fade so cards always pop cleanly
    let fade_rect = Rect::from_min_max(
        Pos2::new(rect.left(), rect.top() + rect.height() * 0.34),
        rect.max,
    );
    let mut fmesh = Mesh::default();
    let f_top = Color32::from_rgba_unmultiplied(15, 19, 32, 0);
    let f_bot = Color32::from_rgba_unmultiplied(15, 19, 32, 235);
    fmesh.colored_vertex(fade_rect.left_top(), f_top);
    fmesh.colored_vertex(fade_rect.right_top(), f_top);
    fmesh.colored_vertex(fade_rect.right_bottom(), f_bot);
    fmesh.colored_vertex(fade_rect.left_bottom(), f_bot);
    fmesh.add_triangle(0, 1, 2);
    fmesh.add_triangle(0, 2, 3);
    painter.add(egui::Shape::mesh(fmesh));
}

fn draw_palm_tree(painter: &Painter, base: Pos2, top: Pos2, frond_len: f32, col: Color32) {
    // Gently curved trunk
    let steps = 10;
    let ctrl = Pos2::new((base.x + top.x) * 0.5 + 16.0, (base.y + top.y) * 0.5);
    let mut prev = base;
    for i in 1..=steps {
        let t = i as f32 / steps as f32;
        let inv = 1.0 - t;
        let cur = Pos2::new(
            inv * inv * base.x + 2.0 * inv * t * ctrl.x + t * t * top.x,
            inv * inv * base.y + 2.0 * inv * t * ctrl.y + t * t * top.y,
        );
        let w = 10.5 * (1.0 - t * 0.55);
        painter.line_segment([prev, cur], Stroke::new(w, col));
        prev = cur;
    }
    // Radiating drooping fronds
    let angles: [f32; 8] = [-2.85, -2.25, -1.70, -1.15, -0.58, -0.05, 0.42, 2.55];
    for &ang in &angles {
        let mut fp = top;
        let segs = 6;
        for s in 1..=segs {
            let t = s as f32 / segs as f32;
            let len = frond_len * t;
            let droop = t * t * frond_len * 0.34;
            let next = Pos2::new(top.x + ang.cos() * len, top.y + ang.sin() * len + droop);
            let fw = (1.0 - t * 0.72) * 8.5;
            painter.line_segment([fp, next], Stroke::new(fw.max(1.5), col));
            fp = next;
        }
    }
}

pub fn draw_checkered_fade(painter: &Painter, rect: Rect) {
    // Very subtle checkered flag motif fading smoothly to the left,
    // staying clean and low-contrast behind the green PLAY button.
    let start_x = rect.left() + rect.width() * 0.44;
    let span = (rect.right() - start_x).max(1.0);
    let cell = 15.0_f32;
    let cols = (span / cell).ceil() as usize;
    let rows = (rect.height() / cell).ceil() as usize;
    for r in 0..rows {
        let vy = r as f32 * cell + cell * 0.5;
        let vt = (vy / rect.height().max(1.0)).clamp(0.0, 1.0);
        // Gentle vertical arc fade so top/bottom edges stay soft
        let v_fade = 1.0 - ((vt - 0.5).abs() * 1.4).powf(2.0).clamp(0.0, 0.75);
        for c in 0..cols {
            if (r + c) % 2 == 0 {
                let x = start_x + c as f32 * cell;
                let y = rect.top() + r as f32 * cell;
                let h_fade = ((x - start_x) / span).clamp(0.0, 1.0).powf(1.85);
                // Keep opacity low (~max 8/255) so hero & PLAY button stay crisp
                let alpha = (h_fade * v_fade * 8.5).round() as u8;
                if alpha == 0 {
                    continue;
                }
                let sq = Rect::from_min_max(
                    Pos2::new(x, y),
                    Pos2::new((x + cell).min(rect.right()), (y + cell).min(rect.bottom())),
                );
                painter.rect_filled(
                    sq,
                    0.0,
                    Color32::from_rgba_unmultiplied(220, 240, 255, alpha),
                );
            }
        }
    }
}

pub fn draw_dashed_rounded_rect(
    painter: &Painter,
    rect: Rect,
    rounding: f32,
    stroke: Stroke,
    dash: f32,
    gap: f32,
) {
    // Build closed perimeter points of rounded rect
    let mut pts = Vec::new();
    let r = rounding.min(rect.width() * 0.5).min(rect.height() * 0.5);
    let corner_steps = 5;
    let corners = [
        (Pos2::new(rect.right() - r, rect.top() + r), -PI * 0.5, 0.0),
        (Pos2::new(rect.right() - r, rect.bottom() - r), 0.0, PI * 0.5),
        (Pos2::new(rect.left() + r, rect.bottom() - r), PI * 0.5, PI),
        (Pos2::new(rect.left() + r, rect.top() + r), PI, PI * 1.5),
    ];
    for (center, a0, a1) in corners {
        for i in 0..=corner_steps {
            let a = a0 + (a1 - a0) * (i as f32 / corner_steps as f32);
            pts.push(Pos2::new(center.x + r * a.cos(), center.y + r * a.sin()));
        }
    }
    let n = pts.len();
    let mut accum = 0.0_f32;
    let period = dash + gap;
    for i in 0..n {
        let p0 = pts[i];
        let p1 = pts[(i + 1) % n];
        let seg = p0.distance(p1);
        if seg <= 0.001 {
            continue;
        }
        let mut d = 0.0_f32;
        while d < seg {
            let phase = (accum + d) % period;
            let remain = seg - d;
            if phase < dash {
                let draw_len = (dash - phase).min(remain);
                let t0 = d / seg;
                let t1 = (d + draw_len) / seg;
                let q0 = p0.lerp(p1, t0);
                let q1 = p0.lerp(p1, t1);
                painter.line_segment([q0, q1], stroke);
                d += draw_len;
            } else {
                let skip_len = (period - phase).min(remain);
                d += skip_len;
            }
        }
        accum += seg;
    }
}
