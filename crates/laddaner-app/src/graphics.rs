use gpui::prelude::*;
use gpui::{
    AnyElement, Bounds, PathBuilder, Pixels, Point, Rgba, canvas, div, fill, linear_color_stop,
    linear_gradient, point, px, size,
};

use crate::theme;

#[derive(Debug, Clone, Copy)]
pub enum IconKind {
    Search,
    Sliders,
    Shield,
    Play,
    Pause,
    Bolt,
    Layers,
    OpenExt,
    Folder,
    Close,
    Spark,
    Check,
    Plus,
}

pub fn vector_icon(kind: IconKind, icon_size: Pixels, color: Rgba) -> AnyElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let x = bounds.origin.x;
            let y = bounds.origin.y;
            let s = bounds.size.width.min(bounds.size.height);
            let p = |nx: f32, ny: f32| point(x + s * nx, y + s * ny);
            let stroke_w = (s * 0.115).max(px(1.5));

            match kind {
                IconKind::Search => {
                    let mut circle = PathBuilder::stroke(stroke_w);
                    add_circle(&mut circle, p(0.44, 0.44), s * 0.27);
                    if let Ok(path) = circle.build() {
                        window.paint_path(path, color);
                    }
                    let mut stem = PathBuilder::stroke(stroke_w);
                    stem.move_to(p(0.64, 0.64));
                    stem.line_to(p(0.86, 0.86));
                    if let Ok(path) = stem.build() {
                        window.paint_path(path, color);
                    }
                }
                IconKind::Sliders => {
                    for (ry, cx) in [(0.26, 0.36), (0.50, 0.68), (0.74, 0.42)] {
                        let mut line = PathBuilder::stroke(stroke_w);
                        line.move_to(p(0.14, ry));
                        line.line_to(p(0.86, ry));
                        if let Ok(path) = line.build() {
                            window.paint_path(path, color);
                        }
                        let mut dot = PathBuilder::fill();
                        add_circle(&mut dot, p(cx, ry), s * 0.09);
                        if let Ok(path) = dot.build() {
                            window.paint_path(path, color);
                        }
                    }
                }
                IconKind::Shield => {
                    let mut b = PathBuilder::stroke(stroke_w);
                    b.move_to(p(0.50, 0.12));
                    b.line_to(p(0.84, 0.24));
                    b.line_to(p(0.82, 0.54));
                    b.curve_to(p(0.50, 0.88), p(0.76, 0.78));
                    b.curve_to(p(0.18, 0.54), p(0.24, 0.78));
                    b.line_to(p(0.16, 0.24));
                    b.close();
                    if let Ok(path) = b.build() {
                        window.paint_path(path, color);
                    }
                }
                IconKind::Play => {
                    let mut b = PathBuilder::fill();
                    b.move_to(p(0.28, 0.18));
                    b.line_to(p(0.82, 0.50));
                    b.line_to(p(0.28, 0.82));
                    b.close();
                    if let Ok(path) = b.build() {
                        window.paint_path(path, color);
                    }
                }
                IconKind::Pause => {
                    for lx in [0.28, 0.60] {
                        let rect = Bounds {
                            origin: p(lx, 0.20),
                            size: size(s * 0.14, s * 0.60),
                        };
                        window.paint_quad(fill(rect, color).corner_radii(px(2.)));
                    }
                }
                IconKind::Bolt => {
                    let mut b = PathBuilder::fill();
                    b.move_to(p(0.56, 0.10));
                    b.line_to(p(0.22, 0.54));
                    b.line_to(p(0.48, 0.54));
                    b.line_to(p(0.42, 0.90));
                    b.line_to(p(0.78, 0.44));
                    b.line_to(p(0.52, 0.44));
                    b.close();
                    if let Ok(path) = b.build() {
                        window.paint_path(path, color);
                    }
                }
                IconKind::Layers => {
                    let mut top = PathBuilder::stroke(stroke_w);
                    top.move_to(p(0.50, 0.16));
                    top.line_to(p(0.86, 0.34));
                    top.line_to(p(0.50, 0.52));
                    top.line_to(p(0.14, 0.34));
                    top.close();
                    if let Ok(path) = top.build() {
                        window.paint_path(path, color);
                    }
                    for dy in [0.16, 0.32] {
                        let mut low = PathBuilder::stroke(stroke_w);
                        low.move_to(p(0.16, 0.36 + dy));
                        low.line_to(p(0.50, 0.54 + dy));
                        low.line_to(p(0.84, 0.36 + dy));
                        if let Ok(path) = low.build() {
                            window.paint_path(path, color);
                        }
                    }
                }
                IconKind::OpenExt => {
                    let mut b = PathBuilder::stroke(stroke_w);
                    b.move_to(p(0.32, 0.68));
                    b.line_to(p(0.80, 0.20));
                    b.move_to(p(0.44, 0.20));
                    b.line_to(p(0.80, 0.20));
                    b.line_to(p(0.80, 0.56));
                    if let Ok(path) = b.build() {
                        window.paint_path(path, color);
                    }
                }
                IconKind::Folder => {
                    let mut b = PathBuilder::stroke(stroke_w);
                    b.move_to(p(0.14, 0.24));
                    b.line_to(p(0.40, 0.24));
                    b.line_to(p(0.48, 0.34));
                    b.line_to(p(0.86, 0.34));
                    b.line_to(p(0.86, 0.78));
                    b.line_to(p(0.14, 0.78));
                    b.close();
                    if let Ok(path) = b.build() {
                        window.paint_path(path, color);
                    }
                }
                IconKind::Close => {
                    let mut b = PathBuilder::stroke(stroke_w);
                    b.move_to(p(0.24, 0.24));
                    b.line_to(p(0.76, 0.76));
                    b.move_to(p(0.76, 0.24));
                    b.line_to(p(0.24, 0.76));
                    if let Ok(path) = b.build() {
                        window.paint_path(path, color);
                    }
                }
                IconKind::Spark => {
                    let mut b = PathBuilder::fill();
                    b.move_to(p(0.50, 0.10));
                    b.curve_to(p(0.90, 0.50), p(0.56, 0.44));
                    b.curve_to(p(0.50, 0.90), p(0.56, 0.56));
                    b.curve_to(p(0.10, 0.50), p(0.44, 0.56));
                    b.curve_to(p(0.50, 0.10), p(0.44, 0.44));
                    b.close();
                    if let Ok(path) = b.build() {
                        window.paint_path(path, color);
                    }
                }
                IconKind::Check => {
                    let mut b = PathBuilder::stroke(stroke_w * 1.15);
                    b.move_to(p(0.18, 0.54));
                    b.line_to(p(0.42, 0.76));
                    b.line_to(p(0.84, 0.26));
                    if let Ok(path) = b.build() {
                        window.paint_path(path, color);
                    }
                }
                IconKind::Plus => {
                    let mut b = PathBuilder::stroke(stroke_w);
                    b.move_to(p(0.50, 0.18));
                    b.line_to(p(0.50, 0.82));
                    b.move_to(p(0.18, 0.50));
                    b.line_to(p(0.82, 0.50));
                    if let Ok(path) = b.build() {
                        window.paint_path(path, color);
                    }
                }
            }
        },
    )
    .w(icon_size)
    .h(icon_size)
    .into_any_element()
}

pub fn ambient_stage_backdrop(dl_only: bool) -> AnyElement {
    let primary_glow = if dl_only { theme::JADE } else { theme::AMBER };
    let secondary_glow = if dl_only {
        theme::AZURE
    } else {
        theme::AMBER_BRIGHT
    };

    div()
        .absolute()
        .inset_0()
        .overflow_hidden()
        .child(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, _| {
                    let w = bounds.size.width;
                    let h = bounds.size.height;

                    let bg_grad = linear_gradient(
                        180.0,
                        linear_color_stop(theme::hsla(0x13161E, 1.0), 0.0),
                        linear_color_stop(theme::hsla(theme::BG_VOID, 1.0), 1.0),
                    );
                    window.paint_quad(fill(bounds, bg_grad));

                    let top_wash = Bounds {
                        origin: bounds.origin,
                        size: size(w, h * 0.50),
                    };
                    let wash_grad = linear_gradient(
                        180.0,
                        linear_color_stop(theme::hsla(primary_glow, 0.14), 0.0),
                        linear_color_stop(theme::hsla(primary_glow, 0.0), 1.0),
                    );
                    window.paint_quad(fill(top_wash, wash_grad));
                },
            )
            .absolute()
            .inset_0(),
        )
        .child(
            div()
                .absolute()
                .top(px(-140.))
                .right(px(-40.))
                .w(px(360.))
                .h(px(360.))
                .rounded(px(180.))
                .shadow(theme::glow_shadow(primary_glow, 0.30, px(220.))),
        )
        .child(
            div()
                .absolute()
                .bottom(px(-180.))
                .left(px(80.))
                .w(px(360.))
                .h(px(360.))
                .rounded(px(180.))
                .shadow(theme::glow_shadow(secondary_glow, 0.20, px(220.))),
        )
        .into_any_element()
}

pub fn velocity_wave_canvas(
    history: Vec<f64>,
    idle_mode: bool,
    accent: u32,
) -> AnyElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let x0 = bounds.origin.x;
            let y0 = bounds.origin.y;
            let w = bounds.size.width;
            let h = bounds.size.height;
            if w <= px(4.) || h <= px(4.) {
                return;
            }

            let samples: Vec<f32> = if idle_mode || history.iter().all(|&v| v < 1.0) {
                (0..40)
                    .map(|i| {
                        let t = i as f32 / 39.0;
                        0.18 + 0.08 * (t * 5.2).sin() + 0.05 * (t * 11.4).cos()
                    })
                    .collect()
            } else {
                let peak = history.iter().copied().fold(65_536.0f64, f64::max);
                history
                    .iter()
                    .map(|&v| (v / peak).clamp(0.06, 0.94) as f32)
                    .collect()
            };

            let n = samples.len();
            if n < 2 {
                return;
            }

            let pts: Vec<Point<Pixels>> = samples
                .iter()
                .enumerate()
                .map(|(i, &val)| {
                    let tx = i as f32 / (n - 1) as f32;
                    let py = y0 + h * (1.0 - val * 0.82 - 0.06);
                    point(x0 + w * tx, py)
                })
                .collect();

            let mut area = PathBuilder::fill();
            area.move_to(point(x0, y0 + h));
            area.line_to(pts[0]);
            for pair in pts.windows(2) {
                let mid = point((pair[0].x + pair[1].x) * 0.5, (pair[0].y + pair[1].y) * 0.5);
                area.curve_to(mid, pair[0]);
            }
            area.line_to(*pts.last().unwrap());
            area.line_to(point(x0 + w, y0 + h));
            area.close();

            if let Ok(area_path) = area.build() {
                let area_grad = linear_gradient(
                    180.0,
                    linear_color_stop(theme::hsla(accent, if idle_mode { 0.10 } else { 0.28 }), 0.0),
                    linear_color_stop(theme::hsla(accent, 0.0), 1.0),
                );
                window.paint_path(area_path, area_grad);
            }

            let mut line = PathBuilder::stroke(if idle_mode { px(1.5) } else { px(2.4) });
            line.move_to(pts[0]);
            for pair in pts.windows(2) {
                let mid = point((pair[0].x + pair[1].x) * 0.5, (pair[0].y + pair[1].y) * 0.5);
                line.curve_to(mid, pair[0]);
            }
            line.line_to(*pts.last().unwrap());
            if let Ok(line_path) = line.build() {
                let line_grad = linear_gradient(
                    90.0,
                    linear_color_stop(theme::hsla(accent, 0.25), 0.0),
                    linear_color_stop(
                        theme::hsla(accent, if idle_mode { 0.45 } else { 0.95 }),
                        1.0,
                    ),
                );
                window.paint_path(line_path, line_grad);
            }

            if !idle_mode && let Some(&last) = pts.last() {
                paint_soft_orb(window, last, px(20.), accent, 0.35);
                let mut dot = PathBuilder::fill();
                add_circle(&mut dot, last, px(4.0));
                if let Ok(path) = dot.build() {
                    window.paint_path(path, theme::hex(theme::INK_PRIMARY));
                }
            }
        },
    )
    .size_full()
    .into_any_element()
}

pub fn piece_filmstrip_canvas(
    ribbon: Vec<u8>,
    completed: bool,
    sequential: bool,
) -> AnyElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let x0 = bounds.origin.x;
            let y0 = bounds.origin.y;
            let w = bounds.size.width;
            let h = bounds.size.height;
            if w <= px(4.) || h <= px(4.) || ribbon.is_empty() {
                return;
            }

            let track_h = px(12.);
            let track_y = y0 + (h - track_h) * 0.5;
            let track_bounds = Bounds {
                origin: point(x0, track_y),
                size: size(w, track_h),
            };
            let track_grad = linear_gradient(
                180.0,
                linear_color_stop(theme::hsla(0x0B0C10, 0.95), 0.0),
                linear_color_stop(theme::hsla(0x1B1E28, 0.85), 1.0),
            );
            window.paint_quad(fill(track_bounds, track_grad).corner_radii(px(6.)));

            let n = ribbon.len();
            let seg_w = w / n as f32;

            let mut run_start: Option<(usize, u8)> = None;
            let mut runs: Vec<(usize, usize, u8)> = Vec::new();
            for (i, &state) in ribbon.iter().enumerate() {
                match run_start {
                    Some((_start, kind)) if kind == state => {}
                    Some((start, kind)) => {
                        if kind >= 2 {
                            runs.push((start, i, kind));
                        }
                        run_start = (state >= 2).then_some((i, state));
                    }
                    None => {
                        if state >= 2 {
                            run_start = Some((i, state));
                        }
                    }
                }
            }
            if let Some((start, kind)) = run_start
                && kind >= 2
            {
                runs.push((start, n, kind));
            }

            for (start, end, kind) in runs {
                let rx = x0 + seg_w * start as f32;
                let rw = (seg_w * (end - start) as f32).max(px(4.));
                let seg_bounds = Bounds {
                    origin: point(rx, track_y),
                    size: size(rw, track_h),
                };

                if kind == 3 {
                    let grad = if completed {
                        linear_gradient(
                            90.0,
                            linear_color_stop(theme::hsla(theme::JADE, 0.95), 0.0),
                            linear_color_stop(theme::hsla(theme::JADE_BRIGHT, 0.98), 1.0),
                        )
                    } else {
                        linear_gradient(
                            90.0,
                            linear_color_stop(theme::hsla(theme::AZURE, 0.92), 0.0),
                            linear_color_stop(theme::hsla(theme::JADE_BRIGHT, 0.96), 1.0),
                        )
                    };
                    window.paint_quad(fill(seg_bounds, grad).corner_radii(px(6.)));
                } else if kind == 2 {
                    let active_grad = linear_gradient(
                        90.0,
                        linear_color_stop(theme::hsla(theme::JADE_BRIGHT, 0.92), 0.0),
                        linear_color_stop(theme::hsla(theme::AZURE_BRIGHT, 0.55), 1.0),
                    );
                    window.paint_quad(fill(seg_bounds, active_grad).corner_radii(px(6.)));
                    let head_center = point(rx + rw * 0.5, track_y + track_h * 0.5);
                    paint_soft_orb(window, head_center, px(26.), theme::JADE_BRIGHT, 0.28);
                }
            }

            if sequential && !completed {
                let mut lead_idx = 0usize;
                for &s in &ribbon {
                    if s == 3 {
                        lead_idx += 1;
                    } else {
                        break;
                    }
                }
                if lead_idx > 0 && lead_idx < n {
                    let lx = x0 + seg_w * lead_idx as f32;
                    let beam = Bounds {
                        origin: point(lx - px(1.5), track_y - px(5.)),
                        size: size(px(3.), track_h + px(10.)),
                    };
                    window.paint_quad(
                        fill(beam, theme::hex(theme::INK_PRIMARY)).corner_radii(px(2.)),
                    );
                    paint_soft_orb(
                        window,
                        point(lx, track_y + track_h * 0.5),
                        px(20.),
                        theme::AZURE_BRIGHT,
                        0.40,
                    );
                }
            }
        },
    )
    .w_full()
    .h(px(34.))
    .into_any_element()
}

pub fn mini_spark_wave(history: Vec<f64>, accent: u32) -> AnyElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let x0 = bounds.origin.x;
            let y0 = bounds.origin.y;
            let w = bounds.size.width;
            let h = bounds.size.height;
            let n = history.len();
            if n < 2 {
                return;
            }
            let peak = history.iter().copied().fold(32_768.0f64, f64::max);
            let pts: Vec<Point<Pixels>> = history
                .iter()
                .enumerate()
                .map(|(i, &v)| {
                    let tx = i as f32 / (n - 1) as f32;
                    let norm = (v / peak).clamp(0.05, 0.95) as f32;
                    point(x0 + w * tx, y0 + h * (1.0 - norm))
                })
                .collect();
            let mut path = PathBuilder::stroke(px(1.6));
            path.move_to(pts[0]);
            for pair in pts.windows(2) {
                let mid = point((pair[0].x + pair[1].x) * 0.5, (pair[0].y + pair[1].y) * 0.5);
                path.curve_to(mid, pair[0]);
            }
            path.line_to(*pts.last().unwrap());
            if let Ok(built) = path.build() {
                window.paint_path(built, theme::hex(accent));
            }
        },
    )
    .w(px(72.))
    .h(px(18.))
    .into_any_element()
}

pub fn hardware_toggle_switch(enabled: bool) -> AnyElement {
    let accent = if enabled { theme::JADE } else { theme::AMBER };
    let accent_deep = if enabled {
        theme::JADE_DEEP
    } else {
        theme::AMBER_DEEP
    };
    let accent_bright = if enabled {
        theme::JADE_BRIGHT
    } else {
        theme::AMBER_BRIGHT
    };

    div()
        .relative()
        .flex()
        .items_center()
        .w(px(90.))
        .h(px(46.))
        .p(px(5.))
        .rounded(px(23.))
        .bg(if enabled {
            linear_gradient(
                135.0,
                linear_color_stop(theme::hsla(theme::JADE, 1.0), 0.0),
                linear_color_stop(theme::hsla(accent_deep, 1.0), 1.0),
            )
        } else {
            linear_gradient(
                180.0,
                linear_color_stop(theme::hsla(0x171A22, 1.0), 0.0),
                linear_color_stop(theme::hsla(0x232734, 1.0), 1.0),
            )
        })
        .shadow(theme::glow_shadow(
            accent,
            if enabled { 0.42 } else { 0.22 },
            px(28.),
        ))
        .justify_end()
        .when(!enabled, |el| el.justify_start())
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .w(px(36.))
                .h(px(36.))
                .rounded(px(18.))
                .bg(linear_gradient(
                    180.0,
                    linear_color_stop(theme::hsla(0xFFFFFF, 1.0), 0.0),
                    linear_color_stop(theme::hsla(0xD8DCE6, 1.0), 1.0),
                ))
                .shadow(theme::knob_shadow())
                .child(
                    div()
                        .w(px(10.))
                        .h(px(10.))
                        .rounded(px(5.))
                        .bg(theme::hex(accent_bright))
                        .shadow(theme::glow_shadow(accent, 0.8, px(8.))),
                ),
        )
        .into_any_element()
}

fn paint_soft_orb(
    window: &mut gpui::Window,
    center: Point<Pixels>,
    radius: Pixels,
    color: u32,
    peak_alpha: f32,
) {
    let rings = 8;
    for i in (1..=rings).rev() {
        let t = i as f32 / rings as f32;
        let r = radius * t;
        let alpha = (peak_alpha / rings as f32) * (1.25 - t * 0.75);
        let mut pb = PathBuilder::fill();
        add_circle(&mut pb, center, r);
        if let Ok(path) = pb.build() {
            window.paint_path(path, theme::hsla(color, alpha));
        }
    }
}

fn add_circle(pb: &mut PathBuilder, center: Point<Pixels>, r: Pixels) {
    let k = r * 0.552_284_8;
    let cx = center.x;
    let cy = center.y;
    pb.move_to(point(cx, cy - r));
    pb.cubic_bezier_to(point(cx + r, cy), point(cx + k, cy - r), point(cx + r, cy - k));
    pb.cubic_bezier_to(point(cx, cy + r), point(cx + r, cy + k), point(cx + k, cy + r));
    pb.cubic_bezier_to(point(cx - r, cy), point(cx - k, cy + r), point(cx - r, cy + k));
    pb.cubic_bezier_to(point(cx, cy - r), point(cx - r, cy - k), point(cx - k, cy - r));
    pb.close();
}
