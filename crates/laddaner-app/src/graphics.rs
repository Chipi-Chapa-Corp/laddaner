use gpui::prelude::*;
use gpui::{
    AnyElement, Bounds, PathBuilder, Pixels, Point, canvas, div, fill, linear_color_stop,
    linear_gradient, point, px, size,
};
use laddaner_core::ReleaseCategory;

use crate::icons::icon;
use crate::theme;

pub fn category_avatar(cat: ReleaseCategory, box_size: Pixels, icon_size: Pixels) -> AnyElement {
    let (bg, fg, svg_path) = match cat {
        ReleaseCategory::Video => (
            theme::PRIMARY_CONTAINER,
            theme::ON_PRIMARY_CONTAINER,
            "icons/film.svg",
        ),
        ReleaseCategory::Audio => (
            theme::TERTIARY_CONTAINER,
            theme::ON_TERTIARY_CONTAINER,
            "icons/music.svg",
        ),
        ReleaseCategory::Game => (
            theme::SECONDARY_CONTAINER,
            theme::ON_SECONDARY_CONTAINER,
            "icons/gamepad.svg",
        ),
        ReleaseCategory::Software => (
            theme::SECONDARY_CONTAINER,
            theme::PRIMARY,
            "icons/disc.svg",
        ),
        ReleaseCategory::Archive => (
            theme::CONTAINER_HIGHEST,
            theme::ON_SURFACE,
            "icons/archive.svg",
        ),
        ReleaseCategory::Collection => (
            theme::SECONDARY_CONTAINER,
            theme::ON_SECONDARY_CONTAINER,
            "icons/folder.svg",
        ),
    };

    div()
        .flex()
        .items_center()
        .justify_center()
        .w(box_size)
        .h(box_size)
        .rounded(box_size * 0.5)
        .bg(theme::hex(bg))
        .child(icon(svg_path, icon_size, theme::hex(fg)))
        .into_any_element()
}

pub fn m3_switch(enabled: bool, on_primary_surface: bool) -> AnyElement {
    let track_bg = if on_primary_surface {
        if enabled {
            theme::ON_PRIMARY
        } else {
            theme::CONTAINER_HIGHEST
        }
    } else if enabled {
        theme::PRIMARY
    } else {
        theme::CONTAINER_HIGHEST
    };

    let thumb_bg = if on_primary_surface {
        if enabled {
            theme::PRIMARY
        } else {
            theme::ON_SURFACE_VARIANT
        }
    } else if enabled {
        theme::ON_PRIMARY
    } else {
        theme::ON_SURFACE_VARIANT
    };

    let icon_col = if on_primary_surface {
        if enabled {
            theme::ON_PRIMARY
        } else {
            theme::SURFACE
        }
    } else if enabled {
        theme::PRIMARY
    } else {
        theme::SURFACE
    };

    div()
        .flex()
        .items_center()
        .w(px(56.))
        .h(px(32.))
        .p(px(4.))
        .rounded(px(16.))
        .bg(theme::hex(track_bg))
        .justify_end()
        .when(!enabled, |el| el.justify_start())
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .w(px(24.))
                .h(px(24.))
                .rounded(px(12.))
                .bg(theme::hex(thumb_bg))
                .child(icon(
                    if enabled {
                        "icons/check.svg"
                    } else {
                        "icons/x.svg"
                    },
                    px(13.),
                    theme::hex(icon_col),
                )),
        )
        .into_any_element()
}

pub fn pixel_piece_bar(ribbon: Vec<u8>, completed: bool, sequential: bool) -> AnyElement {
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

            let track_h = px(14.);
            let track_y = y0 + (h - track_h) * 0.5;
            let track_bounds = Bounds {
                origin: point(x0, track_y),
                size: size(w, track_h),
            };
            window.paint_quad(
                fill(track_bounds, theme::hex(theme::CONTAINER_HIGHEST)).corner_radii(px(7.)),
            );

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
                let rw = (seg_w * (end - start) as f32).max(px(6.));
                let seg_bounds = Bounds {
                    origin: point(rx, track_y),
                    size: size(rw, track_h),
                };

                let color = if kind == 3 {
                    theme::hex(theme::PRIMARY)
                } else {
                    theme::hex(theme::PRIMARY_CONTAINER)
                };
                window.paint_quad(fill(seg_bounds, color).corner_radii(px(7.)));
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
                    let stop_dot = Bounds {
                        origin: point(lx - px(2.), track_y - px(3.)),
                        size: size(px(4.), track_h + px(6.)),
                    };
                    window.paint_quad(
                        fill(stop_dot, theme::hex(theme::ON_SURFACE)).corner_radii(px(2.)),
                    );
                }
            }
        },
    )
    .w_full()
    .h(px(24.))
    .into_any_element()
}

pub fn pixel_velocity_wave(history: Vec<f64>, idle_mode: bool) -> AnyElement {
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
                (0..36)
                    .map(|i| {
                        let t = i as f32 / 35.0;
                        0.28 + 0.08 * (t * 4.5).sin()
                    })
                    .collect()
            } else {
                let peak = history.iter().copied().fold(65_536.0f64, f64::max);
                history
                    .iter()
                    .map(|&v| (v / peak).clamp(0.10, 0.88) as f32)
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
                    linear_color_stop(
                        theme::hsla(theme::PRIMARY, if idle_mode { 0.14 } else { 0.28 }),
                        0.0,
                    ),
                    linear_color_stop(theme::hsla(theme::PRIMARY, 0.0), 1.0),
                );
                window.paint_path(area_path, area_grad);
            }

            let mut line = PathBuilder::stroke(if idle_mode { px(2.0) } else { px(2.6) });
            line.move_to(pts[0]);
            for pair in pts.windows(2) {
                let mid = point((pair[0].x + pair[1].x) * 0.5, (pair[0].y + pair[1].y) * 0.5);
                line.curve_to(mid, pair[0]);
            }
            line.line_to(*pts.last().unwrap());
            if let Ok(line_path) = line.build() {
                window.paint_path(
                    line_path,
                    theme::hsla(theme::PRIMARY, if idle_mode { 0.55 } else { 0.95 }),
                );
            }
        },
    )
    .size_full()
    .into_any_element()
}
