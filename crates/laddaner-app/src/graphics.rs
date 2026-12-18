use gpui::prelude::*;
use gpui::{
    AnyElement, Bounds, PathBuilder, Pixels, Point, canvas, div, fill, linear_color_stop,
    linear_gradient, point, px, size,
};

use crate::icons::icon;
use crate::theme;

pub fn ambient_stage_backdrop(dl_only: bool) -> AnyElement {
    let top_tint = if dl_only { 0x11201E } else { 0x211912 };

    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let bg = linear_gradient(
                168.0,
                linear_color_stop(theme::hsla(top_tint, 1.0), 0.0),
                linear_color_stop(theme::hsla(theme::BG_VOID, 1.0), 0.62),
            );
            window.paint_quad(fill(bounds, bg));
        },
    )
    .absolute()
    .inset_0()
    .into_any_element()
}

pub fn velocity_wave_canvas(history: Vec<f64>, idle_mode: bool, accent: u32) -> AnyElement {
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
                        0.22 + 0.09 * (t * 4.8).sin() + 0.05 * (t * 10.5).cos()
                    })
                    .collect()
            } else {
                let peak = history.iter().copied().fold(65_536.0f64, f64::max);
                history
                    .iter()
                    .map(|&v| (v / peak).clamp(0.06, 0.90) as f32)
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
                    let py = y0 + h * (1.0 - val * 0.78 - 0.08);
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
                    linear_color_stop(theme::hsla(accent, if idle_mode { 0.11 } else { 0.28 }), 0.0),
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
                    linear_color_stop(theme::hsla(accent, 0.20), 0.0),
                    linear_color_stop(
                        theme::hsla(accent, if idle_mode { 0.48 } else { 0.96 }),
                        1.0,
                    ),
                );
                window.paint_path(line_path, line_grad);
            }
        },
    )
    .size_full()
    .into_any_element()
}

pub fn piece_filmstrip_canvas(ribbon: Vec<u8>, completed: bool, sequential: bool) -> AnyElement {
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
                linear_color_stop(theme::hsla(0x0B0C10, 0.96), 0.0),
                linear_color_stop(theme::hsla(0x1C202B, 0.90), 1.0),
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
                            linear_color_stop(theme::hsla(theme::AZURE, 0.94), 0.0),
                            linear_color_stop(theme::hsla(theme::JADE_BRIGHT, 0.98), 1.0),
                        )
                    };
                    window.paint_quad(fill(seg_bounds, grad).corner_radii(px(6.)));
                } else if kind == 2 {
                    let active_grad = linear_gradient(
                        90.0,
                        linear_color_stop(theme::hsla(theme::JADE_BRIGHT, 0.85), 0.0),
                        linear_color_stop(theme::hsla(theme::AZURE_BRIGHT, 0.42), 1.0),
                    );
                    window.paint_quad(fill(seg_bounds, active_grad).corner_radii(px(6.)));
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
                        origin: point(lx - px(1.5), track_y - px(4.)),
                        size: size(px(3.), track_h + px(8.)),
                    };
                    window.paint_quad(
                        fill(beam, theme::hex(theme::INK_PRIMARY)).corner_radii(px(1.5)),
                    );
                }
            }
        },
    )
    .w_full()
    .h(px(28.))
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
    .w(px(64.))
    .h(px(16.))
    .into_any_element()
}

pub fn hardware_toggle_switch(enabled: bool) -> AnyElement {
    let accent = if enabled { theme::JADE } else { theme::AMBER };
    let accent_deep = if enabled {
        theme::JADE_DEEP
    } else {
        theme::AMBER_DEEP
    };

    div()
        .flex()
        .items_center()
        .w(px(96.))
        .h(px(48.))
        .p(px(5.))
        .rounded(px(24.))
        .bg(if enabled {
            linear_gradient(
                135.0,
                linear_color_stop(theme::hsla(theme::JADE, 1.0), 0.0),
                linear_color_stop(theme::hsla(accent_deep, 1.0), 1.0),
            )
        } else {
            linear_gradient(
                180.0,
                linear_color_stop(theme::hsla(0x161922, 1.0), 0.0),
                linear_color_stop(theme::hsla(0x252A38, 1.0), 1.0),
            )
        })
        .border_t_1()
        .border_color(theme::hex_alpha(
            theme::SPECULAR,
            if enabled { 0x30 } else { 0x18 },
        ))
        .shadow(theme::accent_shadow(
            accent,
            if enabled { 0.36 } else { 0.16 },
            px(20.),
        ))
        .justify_end()
        .when(!enabled, |el| el.justify_start())
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .w(px(38.))
                .h(px(38.))
                .rounded(px(19.))
                .bg(linear_gradient(
                    180.0,
                    linear_color_stop(theme::hsla(0xFFFFFF, 1.0), 0.0),
                    linear_color_stop(theme::hsla(0xD8DCE6, 1.0), 1.0),
                ))
                .shadow(theme::knob_shadow())
                .child(icon(
                    if enabled {
                        "icons/shield-lock.svg"
                    } else {
                        "icons/shield-off.svg"
                    },
                    px(18.),
                    theme::hex(accent_deep),
                )),
        )
        .into_any_element()
}
