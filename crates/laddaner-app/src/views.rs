use gpui::prelude::*;
use gpui::{
    AnyElement, Context, FontWeight, MouseButton, SharedString, Window, div, linear_color_stop,
    linear_gradient, px,
};
use laddaner_core::{
    ReleaseCategory, SearchResult, SpeedPreset, TorrentSnapshot, TorrentStatus, format_bytes,
    format_eta, format_speed, parse_release,
};

use crate::app::{LaddanerApp, SortOrder, StageMode, ToastTone};
use crate::graphics::{
    category_artwork, large_download_only_switch, piece_filmstrip_canvas, velocity_wave_canvas,
};
use crate::icons::icon;
use crate::theme;

impl LaddanerApp {
    pub fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let dl_only = self.config.protection.download_only;
        let out_bytes = self.snapshot.boundary.outbound_piece_payload_bytes
            + self.snapshot.boundary.outbound_extended_payload_bytes;
        let verified = self.self_test_report.as_ref().is_some_and(|r| r.passed);
        let save_dir = self.config.download_dir.clone();

        div()
            .flex()
            .flex_col()
            .w(px(300.))
            .h_full()
            .bg(theme::hex(theme::BG_SIDEBAR))
            .border_r_1()
            .border_color(theme::hex(theme::DIVIDER))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(20.))
                    .pt(px(20.))
                    .pb(px(14.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2p5()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .w(px(30.))
                                    .h(px(30.))
                                    .rounded(px(9.))
                                    .bg(linear_gradient(
                                        135.0,
                                        linear_color_stop(
                                            theme::hsla(
                                                if dl_only { theme::JADE } else { theme::AMBER },
                                                1.0,
                                            ),
                                            0.0,
                                        ),
                                        linear_color_stop(
                                            theme::hsla(
                                                if dl_only {
                                                    theme::COBALT
                                                } else {
                                                    theme::CORAL
                                                },
                                                1.0,
                                            ),
                                            1.0,
                                        ),
                                    ))
                                    .child(icon("icons/brand.svg", px(17.), theme::hex(0xFFFFFF))),
                            )
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme::hex(theme::INK_PRIMARY))
                                    .child("laddaner"),
                            ),
                    )
                    .child(self.small_keycap(
                        "sb-add-torrent",
                        "icons/file-plus.svg",
                        false,
                        theme::COBALT,
                        cx.listener(|this, _, _, cx| this.pick_torrent_file(cx)),
                    )),
            )
            .child(
                div()
                    .px(px(16.))
                    .pb(px(16.))
                    .child(
                        div()
                            .id("download-only-large-toggle")
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_download_only(cx)))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .justify_between()
                            .p(px(14.))
                            .rounded(px(18.))
                            .bg(if dl_only {
                                linear_gradient(
                                    135.0,
                                    linear_color_stop(theme::hsla(theme::JADE, 0.22), 0.0),
                                    linear_color_stop(theme::hsla(theme::BG_PANEL, 0.95), 1.0),
                                )
                            } else {
                                linear_gradient(
                                    135.0,
                                    linear_color_stop(theme::hsla(theme::AMBER, 0.22), 0.0),
                                    linear_color_stop(theme::hsla(theme::BG_PANEL, 0.95), 1.0),
                                )
                            })
                            .border_t_1()
                            .border_color(theme::hex_alpha(
                                if dl_only {
                                    theme::JADE_BRIGHT
                                } else {
                                    theme::AMBER_BRIGHT
                                },
                                0x3A,
                            ))
                            .shadow(theme::soft_lift())
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(theme::hex(theme::INK_PRIMARY))
                                            .child(if dl_only {
                                                "Download-Only"
                                            } else {
                                                "Standard"
                                            }),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme::hex(if dl_only {
                                                theme::JADE_BRIGHT
                                            } else {
                                                theme::AMBER_BRIGHT
                                            }))
                                            .child(if dl_only {
                                                format!("{} out", format_bytes(out_bytes))
                                            } else {
                                                "Upload open".to_string()
                                            }),
                                    ),
                            )
                            .child(large_download_only_switch(dl_only)),
                    ),
            )
            .child(
                div()
                    .id("sidebar-torrents")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(px(12.))
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(if self.snapshot.torrents.is_empty() {
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_center()
                            .pt(px(64.))
                            .gap(px(12.))
                            .child(icon(
                                "icons/sparkles.svg",
                                px(26.),
                                theme::hex(theme::INK_MUTED),
                            ))
                            .child(
                                div()
                                    .id("sb-demo-btn")
                                    .on_click(cx.listener(|this, _, _, cx| this.start_live_demo(cx)))
                                    .cursor_pointer()
                                    .px(px(14.))
                                    .h(px(32.))
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .rounded(px(16.))
                                    .bg(theme::hex(theme::BG_PANEL))
                                    .hover(|s| s.bg(theme::hex(theme::BG_PANEL_HOVER)))
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme::hex(theme::JADE_BRIGHT))
                                    .child("Try Live Stream"),
                            )
                            .into_any_element()
                    } else {
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .children(self.snapshot.torrents.iter().map(|t| {
                                let selected = self.stage_mode == StageMode::Focus
                                    && self.focused_id.as_deref() == Some(t.id.as_str());
                                let tid = t.id.clone();
                                let pct = (t.progress * 100.0).round() as u32;
                                let done = t.status == TorrentStatus::Completed;

                                div()
                                    .id(SharedString::from(format!("sb-t-{}", t.id)))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.focused_id = Some(tid.clone());
                                        this.stage_mode = StageMode::Focus;
                                        cx.notify();
                                    }))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .gap(px(12.))
                                    .p(px(10.))
                                    .rounded(px(14.))
                                    .bg(if selected {
                                        theme::hex(theme::BG_PANEL_HOVER)
                                    } else {
                                        theme::hex_alpha(theme::BG_PANEL, 0x00)
                                    })
                                    .hover(|s| s.bg(theme::hex(theme::BG_PANEL)))
                                    .child(category_artwork(t.parsed.category, px(40.), px(19.)))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .flex()
                                            .flex_col()
                                            .gap(px(4.))
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(theme::hex(theme::INK_PRIMARY))
                                                    .truncate()
                                                    .child(t.parsed.clean_title.clone()),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .justify_between()
                                                    .text_xs()
                                                    .child(
                                                        div()
                                                            .text_color(if done {
                                                                theme::hex(theme::JADE_BRIGHT)
                                                            } else {
                                                                theme::hex(theme::COBALT_BRIGHT)
                                                            })
                                                            .child(if done {
                                                                "Ready".to_string()
                                                            } else {
                                                                format_speed(t.speed_bps)
                                                            }),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_color(theme::hex(theme::INK_MUTED))
                                                            .child(format!("{pct}%")),
                                                    ),
                                            ),
                                    )
                            }))
                            .into_any_element()
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .p(px(16.))
                    .border_t_1()
                    .border_color(theme::hex(theme::DIVIDER))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .id("sb-sources")
                                    .on_click(cx.listener(|this, _, _, cx| this.open_sources(cx)))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .px(px(10.))
                                    .h(px(34.))
                                    .rounded(px(10.))
                                    .bg(theme::hex(theme::BG_PANEL))
                                    .hover(|s| s.bg(theme::hex(theme::BG_PANEL_HOVER)))
                                    .child(icon(
                                        "icons/globe.svg",
                                        px(15.),
                                        theme::hex(theme::COBALT_BRIGHT),
                                    ))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme::hex(theme::INK_PRIMARY))
                                            .child("Sources"),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(4.))
                                            .children(self.config.sources.iter().map(|s| {
                                                div()
                                                    .w(px(6.))
                                                    .h(px(6.))
                                                    .rounded(px(3.))
                                                    .bg(if s.enabled {
                                                        theme::hex(theme::JADE_BRIGHT)
                                                    } else {
                                                        theme::hex(theme::INK_MUTED)
                                                    })
                                            })),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.))
                                    .child(self.small_keycap(
                                        "shield-drawer-btn",
                                        if verified {
                                            "icons/shield-check.svg"
                                        } else {
                                            "icons/shield-lock.svg"
                                        },
                                        self.shield_open || verified,
                                        theme::JADE,
                                        cx.listener(|this, _, _, cx| this.open_shield(cx)),
                                    ))
                                    .child(self.small_keycap(
                                        "footer-open-folder",
                                        "icons/folder.svg",
                                        false,
                                        theme::INK_SECONDARY,
                                        cx.listener(move |this, _, _, cx| {
                                            let _ = std::fs::create_dir_all(&save_dir);
                                            this.open_path(&save_dir, cx);
                                        }),
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::hex(theme::INK_SECONDARY))
                                    .child(format_speed(self.snapshot.total_speed_bps)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(4.))
                                    .child(self.speed_icon(
                                        "spd-quiet",
                                        "icons/feather.svg",
                                        SpeedPreset::Quiet,
                                        cx,
                                    ))
                                    .child(self.speed_icon(
                                        "spd-balanced",
                                        "icons/gauge.svg",
                                        SpeedPreset::Balanced,
                                        cx,
                                    ))
                                    .child(self.speed_icon(
                                        "spd-max",
                                        "icons/flame.svg",
                                        SpeedPreset::Max,
                                        cx,
                                    )),
                            ),
                    ),
            )
    }

    pub fn render_main_stage(
        &self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let focused = self
            .focused_id
            .as_ref()
            .and_then(|id| self.snapshot.torrents.iter().find(|t| &t.id == id))
            .or_else(|| self.snapshot.torrents.first());

        let show_search = self.stage_mode == StageMode::Search || focused.is_none();

        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .bg(linear_gradient(
                160.0,
                linear_color_stop(theme::hsla(0x181C2A, 1.0), 0.0),
                linear_color_stop(theme::hsla(theme::BG_STAGE, 1.0), 0.55),
            ))
            .child(self.render_stage_search_bar(cx))
            .child(
                div()
                    .id("stage-body")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(px(32.))
                    .pb(px(28.))
                    .child(if show_search {
                        self.render_discover_home(cx).into_any_element()
                    } else if let Some(active) = focused {
                        self.render_torrent_stage(active, cx).into_any_element()
                    } else {
                        self.render_discover_home(cx).into_any_element()
                    }),
            )
    }

    fn render_stage_search_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let busy = self.search_loading || self.preflight_loading;

        div()
            .flex()
            .items_center()
            .gap(px(12.))
            .w_full()
            .px(px(32.))
            .py(px(20.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .h(px(48.))
                    .px(px(16.))
                    .rounded(px(16.))
                    .bg(theme::hex(theme::BG_PANEL))
                    .border_t_1()
                    .border_color(theme::hex_alpha(theme::SPECULAR, 0x16))
                    .shadow(theme::soft_lift())
                    .child(icon(
                        "icons/search.svg",
                        px(18.),
                        theme::hex(theme::COBALT_BRIGHT),
                    ))
                    .child(div().flex_1().min_w_0().child(self.omni_input.clone()))
                    .child(self.small_keycap(
                        "bar-paste",
                        "icons/magnet.svg",
                        false,
                        theme::INK_SECONDARY,
                        cx.listener(|this, _, _, cx| this.paste_from_clipboard(cx)),
                    ))
                    .child(
                        div()
                            .id("bar-go")
                            .on_click(cx.listener(|this, _, _, cx| {
                                let v = this.omni_input.read(cx).value().to_string();
                                this.handle_omni_submit(v, cx);
                            }))
                            .cursor_pointer()
                            .h(px(32.))
                            .px(px(16.))
                            .flex()
                            .items_center()
                            .rounded(px(12.))
                            .bg(linear_gradient(
                                135.0,
                                linear_color_stop(theme::hsla(theme::COBALT, 1.0), 0.0),
                                linear_color_stop(theme::hsla(theme::VIOLET, 1.0), 1.0),
                            ))
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::hex(0xFFFFFF))
                            .child(if busy { "…" } else { "Search" }),
                    ),
            )
    }

    fn render_torrent_stage(
        &self,
        t: &TorrentSnapshot,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let id = t.id.clone();
        let completed = t.status == TorrentStatus::Completed;
        let paused = t.status == TorrentStatus::Paused;
        let pct = (t.progress * 100.0).round() as u32;
        let remaining = t.selected_bytes.saturating_sub(t.downloaded_bytes);
        let primary_path = t.primary_path.clone();

        let mut tags = Vec::new();
        if let Some(res) = &t.parsed.resolution {
            tags.push(res.clone());
        }
        for b in t.parsed.badges.iter().take(2) {
            tags.push(b.clone());
        }
        tags.push(format_bytes(t.selected_bytes));

        div()
            .flex()
            .flex_col()
            .gap(px(22.))
            .w_full()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(20.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(18.))
                            .min_w_0()
                            .child(category_artwork(t.parsed.category, px(68.), px(30.)))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(6.))
                                    .min_w_0()
                                    .child(
                                        div()
                                            .text_2xl()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(theme::hex(theme::INK_PRIMARY))
                                            .truncate()
                                            .child(t.parsed.clean_title.clone()),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(10.))
                                            .text_xs()
                                            .text_color(theme::hex(theme::INK_SECONDARY))
                                            .child(tags.join("  ·  ")),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .child({
                                let seq_id = id.clone();
                                self.keycap_btn(
                                    "stage-seq",
                                    "icons/zap.svg",
                                    t.sequential,
                                    theme::COBALT,
                                    cx.listener(move |this, _, _, cx| {
                                        this.engine.toggle_sequential(&seq_id);
                                        cx.notify();
                                    }),
                                )
                            })
                            .when(!completed, |row| {
                                let pid = id.clone();
                                row.child(self.keycap_btn(
                                    "stage-pause",
                                    if paused {
                                        "icons/play.svg"
                                    } else {
                                        "icons/pause.svg"
                                    },
                                    paused,
                                    theme::COBALT,
                                    cx.listener(move |this, _, _, cx| {
                                        this.engine.toggle_pause(&pid);
                                        cx.notify();
                                    }),
                                ))
                            })
                            .when(completed || t.sequential, |row| {
                                row.child(self.keycap_btn(
                                    "stage-open",
                                    "icons/open.svg",
                                    true,
                                    theme::JADE,
                                    cx.listener(move |this, _, _, cx| {
                                        this.open_path(&primary_path, cx);
                                    }),
                                ))
                            })
                            .child({
                                let rm_id = id.clone();
                                self.keycap_btn(
                                    "stage-remove",
                                    "icons/trash.svg",
                                    false,
                                    theme::CORAL,
                                    cx.listener(move |this, _, _, cx| {
                                        this.engine.remove_torrent(&rm_id);
                                        cx.notify();
                                    }),
                                )
                            }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .p(px(20.))
                    .rounded(px(20.))
                    .bg(theme::hex(theme::BG_PANEL))
                    .border_t_1()
                    .border_color(theme::hex_alpha(theme::SPECULAR, 0x14))
                    .shadow(theme::soft_lift())
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_baseline()
                                    .gap(px(12.))
                                    .child(
                                        div()
                                            .text_2xl()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(if completed {
                                                theme::hex(theme::JADE_BRIGHT)
                                            } else {
                                                theme::hex(theme::INK_PRIMARY)
                                            })
                                            .child(format!("{pct}%")),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme::hex(theme::INK_SECONDARY))
                                            .child(format!(
                                                "{} / {}  ·  {} {}",
                                                format_bytes(t.downloaded_bytes),
                                                format_bytes(t.selected_bytes),
                                                t.active_peers,
                                                if t.active_peers == 1 { "peer" } else { "peers" }
                                            )),
                                    ),
                            )
                            .child(if completed {
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .child(icon(
                                        "icons/check.svg",
                                        px(16.),
                                        theme::hex(theme::JADE_BRIGHT),
                                    ))
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme::hex(theme::JADE_BRIGHT))
                                            .child("Ready"),
                                    )
                            } else {
                                div()
                                    .flex()
                                    .items_baseline()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_lg()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(theme::hex(theme::COBALT_BRIGHT))
                                            .child(format_speed(t.speed_bps)),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme::hex(theme::INK_MUTED))
                                            .child(format_eta(remaining, t.speed_bps)),
                                    )
                            }),
                    )
                    .child(piece_filmstrip_canvas(
                        t.ribbon.clone(),
                        completed,
                        t.sequential,
                    ))
                    .child(
                        div()
                            .w_full()
                            .h(px(96.))
                            .rounded(px(12.))
                            .overflow_hidden()
                            .child(velocity_wave_canvas(
                                t.speed_history_bps.clone(),
                                completed || paused,
                                if completed { theme::JADE } else { theme::COBALT },
                                if completed {
                                    theme::JADE_BRIGHT
                                } else {
                                    theme::VIOLET
                                },
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .children(t.files.iter().map(|f| {
                        let f_idx = f.index;
                        let tid_inner = id.clone();
                        let pct_f = (f.progress * 100.0).round() as u32;
                        let f_icon = file_icon_path(&f.display_path);
                        let f_accent = if f.progress >= 0.999 {
                            theme::JADE_BRIGHT
                        } else if f.selected {
                            theme::COBALT_BRIGHT
                        } else {
                            theme::INK_MUTED
                        };

                        div()
                            .id(SharedString::from(format!("f-row-{f_idx}")))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.engine.toggle_file_selection(&tid_inner, f_idx);
                                cx.notify();
                            }))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(16.))
                            .px(px(16.))
                            .py(px(12.))
                            .rounded(px(14.))
                            .bg(theme::hex(theme::BG_PANEL))
                            .hover(|s| s.bg(theme::hex(theme::BG_PANEL_HOVER)))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(12.))
                                    .min_w_0()
                                    .flex_1()
                                    .child(icon(f_icon, px(17.), theme::hex(f_accent)))
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(if f.selected {
                                                theme::hex(theme::INK_PRIMARY)
                                            } else {
                                                theme::hex(theme::INK_MUTED)
                                            })
                                            .truncate()
                                            .child(f.display_path.clone()),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(16.))
                                    .child(
                                        div()
                                            .w(px(72.))
                                            .h(px(5.))
                                            .rounded(px(3.))
                                            .bg(theme::hex(theme::BG_WELL))
                                            .overflow_hidden()
                                            .child(
                                                div()
                                                    .h_full()
                                                    .w(px(72. * f.progress.clamp(0.0, 1.0)))
                                                    .bg(theme::hex(f_accent)),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .w(px(62.))
                                            .text_xs()
                                            .text_color(theme::hex(theme::INK_SECONDARY))
                                            .child(format_bytes(f.length)),
                                    )
                                    .child(
                                        div()
                                            .w(px(36.))
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme::hex(f_accent))
                                            .child(format!("{pct_f}%")),
                                    ),
                            )
                    })),
            )
    }

    fn render_discover_home(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut results: Vec<SearchResult> = self
            .search_response
            .as_ref()
            .map(|r| r.results.clone())
            .unwrap_or_default();

        if let Some(filter) = &self.search_source_filter {
            results.retain(|r| &r.source_id == filter);
        }
        match self.search_sort {
            SortOrder::Seeders => results.sort_by(|a, b| b.seeders.cmp(&a.seeders)),
            SortOrder::Size => results.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes)),
        }

        if self.search_loading {
            return div()
                .flex()
                .items_center()
                .justify_center()
                .pt(px(120.))
                .gap_3()
                .child(icon(
                    "icons/search.svg",
                    px(20.),
                    theme::hex(theme::COBALT_BRIGHT),
                ))
                .child(
                    div()
                        .text_base()
                        .text_color(theme::hex(theme::COBALT_BRIGHT))
                        .child(format!("Searching \"{}\"…", self.search_query)),
                )
                .into_any_element();
        }

        if !results.is_empty() || self.search_response.is_some() {
            return div()
                .flex()
                .flex_col()
                .gap(px(14.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(16.))
                                .child(self.filter_word("sf-all", "All", None, cx))
                                .children(self.config.sources.iter().filter(|s| s.enabled).map(
                                    |s| {
                                        self.filter_word(
                                            SharedString::from(format!("sf-{}", s.id)),
                                            s.name.clone(),
                                            Some(s.id.clone()),
                                            cx,
                                        )
                                    },
                                )),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(14.))
                                .child(self.sort_word("ss-seeders", "Seeders", SortOrder::Seeders, cx))
                                .child(self.sort_word("ss-size", "Size", SortOrder::Size, cx)),
                        ),
                )
                .children(results.into_iter().enumerate().map(|(i, item)| {
                    let click_item = item.clone();
                    let seed_col = if item.seeders >= 10 {
                        theme::JADE_BRIGHT
                    } else if item.seeders > 0 {
                        theme::AMBER_BRIGHT
                    } else {
                        theme::INK_MUTED
                    };
                    let sub = match &item.parsed.resolution {
                        Some(r) => format!("{r} · {}", item.source_name),
                        None => item.source_name.clone(),
                    };

                    div()
                        .id(SharedString::from(format!("spot-res-{i}")))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.inspect_search_result(click_item.clone(), cx);
                        }))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(16.))
                        .p(px(12.))
                        .rounded(px(14.))
                        .bg(theme::hex(theme::BG_PANEL))
                        .hover(|s| s.bg(theme::hex(theme::BG_PANEL_HOVER)))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(14.))
                                .min_w_0()
                                .flex_1()
                                .child(category_artwork(item.parsed.category, px(40.), px(18.)))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.))
                                        .min_w_0()
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme::hex(theme::INK_PRIMARY))
                                                .truncate()
                                                .child(item.parsed.clean_title.clone()),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(theme::hex(theme::INK_MUTED))
                                                .child(sub),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(18.))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(theme::hex(seed_col))
                                        .child(format!("{}", item.seeders)),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme::hex(theme::INK_SECONDARY))
                                        .child(format_bytes(item.size_bytes)),
                                ),
                        )
                }))
                .into_any_element();
        }

        div()
            .flex()
            .flex_col()
            .gap(px(24.))
            .pt(px(20.))
            .child(
                div()
                    .flex()
                    .gap(px(16.))
                    .child(self.hero_action_tile(
                        "home-open-file",
                        ReleaseCategory::Collection,
                        "Open .torrent",
                        "Pick local file",
                        cx.listener(|this, _, _, cx| this.pick_torrent_file(cx)),
                    ))
                    .child(self.hero_action_tile(
                        "home-paste",
                        ReleaseCategory::Video,
                        "Paste Magnet",
                        "From clipboard",
                        cx.listener(|this, _, _, cx| this.paste_from_clipboard(cx)),
                    ))
                    .child(self.hero_action_tile(
                        "home-demo",
                        ReleaseCategory::Game,
                        "Live 0-Byte Demo",
                        "4-file stream",
                        cx.listener(|this, _, _, cx| this.start_live_demo(cx)),
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .children(self.config.sources.iter().map(|s| {
                        div()
                            .id(SharedString::from(format!("home-src-{}", s.id)))
                            .on_click(cx.listener(|this, _, _, cx| this.open_sources(cx)))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .justify_between()
                            .px(px(18.))
                            .py(px(14.))
                            .rounded(px(14.))
                            .bg(theme::hex(theme::BG_PANEL))
                            .hover(|st| st.bg(theme::hex(theme::BG_PANEL_HOVER)))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(12.))
                                    .child(icon(
                                        "icons/globe.svg",
                                        px(17.),
                                        theme::hex(if s.enabled {
                                            theme::COBALT_BRIGHT
                                        } else {
                                            theme::INK_MUTED
                                        }),
                                    ))
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme::hex(theme::INK_PRIMARY))
                                            .child(s.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme::hex(theme::INK_MUTED))
                                            .child(s.base_url.clone()),
                                    ),
                            )
                            .child(
                                div()
                                    .w(px(8.))
                                    .h(px(8.))
                                    .rounded(px(4.))
                                    .bg(if s.enabled {
                                        theme::hex(theme::JADE_BRIGHT)
                                    } else {
                                        theme::hex(theme::INK_MUTED)
                                    }),
                            )
                    })),
            )
            .into_any_element()
    }

    pub fn render_sources_sheet(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let cfg_path_open = self.config_path.clone();
        let save_dir_display = self
            .config
            .download_dir
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("Laddaner")
            .to_string();

        div()
            .id("sources-backdrop")
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                this.sources_open = false;
                cx.notify();
            }))
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(theme::hex_alpha(0x070910, 0xB8))
            .child(
                div()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .flex()
                    .flex_col()
                    .w(px(720.))
                    .max_h(px(620.))
                    .p(px(28.))
                    .gap(px(18.))
                    .rounded(px(24.))
                    .bg(theme::hex(theme::BG_PANEL))
                    .border_t_1()
                    .border_color(theme::hex_alpha(theme::SPECULAR, 0x1C))
                    .shadow(theme::sheet_shadow())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2p5()
                                    .child(icon(
                                        "icons/globe.svg",
                                        px(19.),
                                        theme::hex(theme::COBALT_BRIGHT),
                                    ))
                                    .child(
                                        div()
                                            .text_lg()
                                            .font_weight(FontWeight::BOLD)
                                            .child("Sources"),
                                    ),
                            )
                            .child(self.small_keycap(
                                "sources-close",
                                "icons/x.svg",
                                false,
                                theme::INK_MUTED,
                                cx.listener(|this, _, _, cx| {
                                    this.sources_open = false;
                                    cx.notify();
                                }),
                            )),
                    )
                    .child(
                        div()
                            .id("sources-scroll")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .children(self.config.sources.iter().map(|src| {
                                let id = src.id.clone();
                                let id_toggle = id.clone();
                                let id_test = id.clone();
                                let testing = self.source_testing.contains(&id);
                                let test_status = self.source_test_status.get(&id).cloned();
                                let fields = self.source_fields.get(&id);

                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(12.))
                                    .py(px(16.))
                                    .border_b_1()
                                    .border_color(theme::hex(theme::DIVIDER))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap_3()
                                                    .child(
                                                        div()
                                                            .text_base()
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .text_color(if src.enabled {
                                                                theme::hex(theme::INK_PRIMARY)
                                                            } else {
                                                                theme::hex(theme::INK_MUTED)
                                                            })
                                                            .child(src.name.clone()),
                                                    )
                                                    .when_some(test_status, |row, res| match res {
                                                        Ok(_) => row.child(icon(
                                                            "icons/check.svg",
                                                            px(15.),
                                                            theme::hex(theme::JADE_BRIGHT),
                                                        )),
                                                        Err(err) => row.child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(theme::hex(
                                                                    theme::AMBER_BRIGHT,
                                                                ))
                                                                .child(err),
                                                        ),
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(14.))
                                                    .child(self.small_keycap(
                                                        SharedString::from(format!("test-{id}")),
                                                        "icons/zap.svg",
                                                        testing,
                                                        theme::COBALT,
                                                        cx.listener(move |this, _, _, cx| {
                                                            this.test_source(id_test.clone(), cx);
                                                        }),
                                                    ))
                                                    .child(
                                                        div()
                                                            .id(SharedString::from(format!(
                                                                "toggle-src-{id}"
                                                            )))
                                                            .on_click(cx.listener(
                                                                move |this, _, _, cx| {
                                                                    this.toggle_source_enabled(
                                                                        &id_toggle,
                                                                        cx,
                                                                    );
                                                                },
                                                            ))
                                                            .cursor_pointer()
                                                            .flex()
                                                            .items_center()
                                                            .w(px(40.))
                                                            .h(px(24.))
                                                            .p(px(3.))
                                                            .rounded(px(12.))
                                                            .bg(if src.enabled {
                                                                theme::hex(theme::JADE)
                                                            } else {
                                                                theme::hex(theme::BG_WELL)
                                                            })
                                                            .justify_end()
                                                            .when(!src.enabled, |el| {
                                                                el.justify_start()
                                                            })
                                                            .child(
                                                                div()
                                                                    .w(px(18.))
                                                                    .h(px(18.))
                                                                    .rounded(px(9.))
                                                                    .bg(theme::hex(0xFFFFFF)),
                                                            ),
                                                    ),
                                            ),
                                    )
                                    .when_some(fields, |row, f| {
                                        row.child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(18.))
                                                .child(div().flex_1().min_w_0().child(f.url.clone()))
                                                .child(
                                                    div().flex_1().min_w_0().child(f.secret.clone()),
                                                )
                                                .child(div().w(px(150.)).child(f.proxy.clone())),
                                        )
                                    })
                            })),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .pt(px(4.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(16.))
                                    .child(
                                        div()
                                            .id("pick-save-folder")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.pick_download_folder(cx);
                                            }))
                                            .cursor_pointer()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .text_xs()
                                            .text_color(theme::hex(theme::INK_SECONDARY))
                                            .hover(|s| s.text_color(theme::hex(theme::INK_PRIMARY)))
                                            .child(icon(
                                                "icons/folder.svg",
                                                px(15.),
                                                theme::hex(theme::INK_MUTED),
                                            ))
                                            .child(save_dir_display),
                                    )
                                    .child(
                                        div()
                                            .id("open-config-toml")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.open_path(&cfg_path_open, cx);
                                            }))
                                            .cursor_pointer()
                                            .text_xs()
                                            .text_color(theme::hex(theme::INK_MUTED))
                                            .hover(|s| s.text_color(theme::hex(theme::INK_PRIMARY)))
                                            .child("config.toml"),
                                    ),
                            )
                            .child(
                                div()
                                    .id("save-sources-btn")
                                    .on_click(cx.listener(|this, _, _, cx| this.save_sources(cx)))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .h(px(38.))
                                    .px(px(20.))
                                    .rounded(px(19.))
                                    .bg(linear_gradient(
                                        135.0,
                                        linear_color_stop(
                                            theme::hsla(theme::JADE_BRIGHT, 1.0),
                                            0.0,
                                        ),
                                        linear_color_stop(theme::hsla(theme::JADE, 1.0), 1.0),
                                    ))
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::hex(theme::BG_WELL))
                                    .child(icon(
                                        "icons/check.svg",
                                        px(15.),
                                        theme::hex(theme::BG_WELL),
                                    ))
                                    .child("Save"),
                            ),
                    ),
            )
    }

    pub fn render_proof_lens(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let b = &self.snapshot.boundary;
        let dl_only = self.config.protection.download_only;
        let out_total = b.outbound_piece_payload_bytes + b.outbound_extended_payload_bytes;
        let blocked_total = b.blocked_piece_messages
            + b.blocked_have_or_bitfield_messages
            + b.blocked_unchoke_messages
            + b.blocked_extended_or_unknown_messages
            + b.opaque_connections_blocked;

        div()
            .id("shield-backdrop")
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                this.shield_open = false;
                cx.notify();
            }))
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(theme::hex_alpha(0x070910, 0xA8))
            .child(
                div()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .flex()
                    .flex_col()
                    .gap(px(22.))
                    .w(px(360.))
                    .p(px(26.))
                    .rounded(px(24.))
                    .bg(theme::hex(theme::BG_PANEL))
                    .border_t_1()
                    .border_color(theme::hex_alpha(theme::SPECULAR, 0x1C))
                    .shadow(theme::sheet_shadow())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(icon(
                                        if dl_only {
                                            "icons/shield-lock.svg"
                                        } else {
                                            "icons/shield-off.svg"
                                        },
                                        px(18.),
                                        theme::hex(if dl_only {
                                            theme::JADE_BRIGHT
                                        } else {
                                            theme::AMBER_BRIGHT
                                        }),
                                    ))
                                    .child(
                                        div()
                                            .text_base()
                                            .font_weight(FontWeight::BOLD)
                                            .child(if dl_only { "0 B Guard" } else { "Guard Off" }),
                                    ),
                            )
                            .child(self.small_keycap(
                                "shield-close",
                                "icons/x.svg",
                                false,
                                theme::INK_MUTED,
                                cx.listener(|this, _, _, cx| {
                                    this.shield_open = false;
                                    cx.notify();
                                }),
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .px(px(10.))
                            .child(self.icon_metric(
                                "icons/arrow-up.svg",
                                format_bytes(out_total),
                                if out_total == 0 {
                                    theme::JADE_BRIGHT
                                } else {
                                    theme::AMBER_BRIGHT
                                },
                            ))
                            .child(self.icon_metric(
                                "icons/arrow-down.svg",
                                format_bytes(b.download_piece_payload_bytes),
                                theme::COBALT_BRIGHT,
                            ))
                            .child(self.icon_metric(
                                "icons/shield-check.svg",
                                blocked_total.to_string(),
                                theme::INK_PRIMARY,
                            )),
                    )
                    .when_some(self.self_test_report.as_ref(), |panel, rep| {
                        panel.child(
                            div()
                                .flex()
                                .items_center()
                                .justify_center()
                                .gap_2()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme::hex(if rep.passed {
                                    theme::JADE_BRIGHT
                                } else {
                                    theme::CORAL
                                }))
                                .child(icon(
                                    "icons/check.svg",
                                    px(14.),
                                    theme::hex(if rep.passed {
                                        theme::JADE_BRIGHT
                                    } else {
                                        theme::CORAL
                                    }),
                                ))
                                .child(format!(
                                    "{} B out · {}ms",
                                    rep.observed_uploaded_piece_bytes, rep.duration_ms
                                )),
                        )
                    })
                    .child(
                        div()
                            .id("run-self-test-btn")
                            .on_click(cx.listener(|this, _, _, cx| this.trigger_self_test(cx)))
                            .cursor_pointer()
                            .h(px(42.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .gap_2()
                            .rounded(px(21.))
                            .bg(linear_gradient(
                                135.0,
                                linear_color_stop(theme::hsla(theme::JADE_BRIGHT, 1.0), 0.0),
                                linear_color_stop(theme::hsla(theme::JADE, 1.0), 1.0),
                            ))
                            .hover(|s| s.opacity(0.92))
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::hex(theme::BG_WELL))
                            .child(icon(
                                "icons/shield-check.svg",
                                px(16.),
                                theme::hex(theme::BG_WELL),
                            ))
                            .child(if self.self_test_running {
                                "Verifying…"
                            } else {
                                "Verify 0 B"
                            }),
                    ),
            )
    }

    pub fn render_preflight_sheet(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(pf) = self.preflight.as_ref() else {
            return div().into_any_element();
        };
        let parsed = parse_release(&pf.meta.name);
        let selected_bytes: u64 = pf
            .meta
            .files
            .iter()
            .filter(|f| pf.selected_files.contains(&f.index))
            .map(|f| f.length)
            .sum();
        let dl_only = self.config.protection.download_only;

        div()
            .id("preflight-backdrop")
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                this.preflight = None;
                cx.notify();
            }))
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(theme::hex_alpha(0x070910, 0xC0))
            .child(
                div()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .flex()
                    .flex_col()
                    .gap(px(18.))
                    .w(px(620.))
                    .max_h(px(580.))
                    .p(px(28.))
                    .rounded(px(24.))
                    .bg(theme::hex(theme::BG_PANEL))
                    .border_t_1()
                    .border_color(theme::hex_alpha(theme::SPECULAR, 0x1C))
                    .shadow(theme::sheet_shadow())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_4()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(14.))
                                    .min_w_0()
                                    .child(category_artwork(parsed.category, px(44.), px(20.)))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(2.))
                                            .min_w_0()
                                            .child(
                                                div()
                                                    .text_lg()
                                                    .font_weight(FontWeight::BOLD)
                                                    .truncate()
                                                    .child(parsed.clean_title),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap_3()
                                                    .text_xs()
                                                    .text_color(theme::hex(theme::INK_MUTED))
                                                    .child(format_bytes(selected_bytes))
                                                    .when_some(pf.seeders, |row, s| {
                                                        row.child(format!("{s} seeders"))
                                                    }),
                                            ),
                                    ),
                            )
                            .child(self.small_keycap(
                                "preflight-close",
                                "icons/x.svg",
                                false,
                                theme::INK_MUTED,
                                cx.listener(|this, _, _, cx| {
                                    this.preflight = None;
                                    cx.notify();
                                }),
                            )),
                    )
                    .child(
                        div()
                            .id("preflight-file-list")
                            .flex_1()
                            .min_h(px(120.))
                            .max_h(px(300.))
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .children(pf.meta.files.iter().map(|f| {
                                let idx = f.index;
                                let selected = pf.selected_files.contains(&idx);
                                div()
                                    .id(SharedString::from(format!("pf-file-{idx}")))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(state) = this.preflight.as_mut() {
                                            if !state.selected_files.remove(&idx) {
                                                state.selected_files.insert(idx);
                                            }
                                            cx.notify();
                                        }
                                    }))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_3()
                                    .py(px(10.))
                                    .border_b_1()
                                    .border_color(theme::hex(theme::DIVIDER))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_3()
                                            .min_w_0()
                                            .child(icon(
                                                "icons/check.svg",
                                                px(14.),
                                                theme::hex(if selected {
                                                    theme::JADE_BRIGHT
                                                } else {
                                                    theme::INK_MUTED
                                                }),
                                            ))
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .text_color(if selected {
                                                        theme::hex(theme::INK_PRIMARY)
                                                    } else {
                                                        theme::hex(theme::INK_MUTED)
                                                    })
                                                    .truncate()
                                                    .child(f.display_path.clone()),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme::hex(theme::INK_MUTED))
                                            .child(format_bytes(f.length)),
                                    )
                            })),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .pt(px(6.))
                            .child(self.keycap_btn(
                                "preflight-seq-toggle",
                                "icons/zap.svg",
                                pf.sequential,
                                theme::COBALT,
                                cx.listener(|this, _, _, cx| {
                                    if let Some(state) = this.preflight.as_mut() {
                                        state.sequential = !state.sequential;
                                        cx.notify();
                                    }
                                }),
                            ))
                            .child(
                                div()
                                    .id("preflight-confirm")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.confirm_preflight(cx);
                                    }))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .h(px(42.))
                                    .px(px(24.))
                                    .rounded(px(21.))
                                    .bg(if dl_only {
                                        linear_gradient(
                                            135.0,
                                            linear_color_stop(
                                                theme::hsla(theme::JADE_BRIGHT, 1.0),
                                                0.0,
                                            ),
                                            linear_color_stop(theme::hsla(theme::JADE, 1.0), 1.0),
                                        )
                                    } else {
                                        linear_gradient(
                                            135.0,
                                            linear_color_stop(
                                                theme::hsla(theme::AMBER_BRIGHT, 1.0),
                                                0.0,
                                            ),
                                            linear_color_stop(theme::hsla(theme::AMBER, 1.0), 1.0),
                                        )
                                    })
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::hex(theme::BG_WELL))
                                    .child(icon(
                                        "icons/arrow-down.svg",
                                        px(16.),
                                        theme::hex(theme::BG_WELL),
                                    ))
                                    .child("Pull"),
                            ),
                    ),
            )
            .into_any_element()
    }

    pub fn render_toasts(&self) -> impl IntoElement {
        let Some(latest) = self.toasts.last() else {
            return div().into_any_element();
        };
        let accent = match latest.tone {
            ToastTone::Jade => theme::JADE_BRIGHT,
            ToastTone::Azure => theme::COBALT_BRIGHT,
            ToastTone::Amber => theme::AMBER_BRIGHT,
            ToastTone::Coral => theme::CORAL,
        };

        div()
            .absolute()
            .bottom(px(20.))
            .right(px(28.))
            .flex()
            .items_center()
            .gap(px(10.))
            .h(px(38.))
            .px(px(16.))
            .rounded(px(19.))
            .bg(theme::hex(theme::BG_KEY_TOP))
            .border_t_1()
            .border_color(theme::hex_alpha(theme::SPECULAR, 0x22))
            .shadow(theme::sheet_shadow())
            .child(
                div()
                    .w(px(8.))
                    .h(px(8.))
                    .rounded(px(4.))
                    .bg(theme::hex(accent)),
            )
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme::hex(theme::INK_PRIMARY))
                    .child(latest.message.clone()),
            )
            .into_any_element()
    }

    fn hero_action_tile(
        &self,
        id: &'static str,
        cat: ReleaseCategory,
        title: &'static str,
        sub: &'static str,
        on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
    ) -> impl IntoElement {
        div()
            .id(id)
            .on_click(on_click)
            .cursor_pointer()
            .flex_1()
            .flex()
            .items_center()
            .gap(px(14.))
            .p(px(18.))
            .rounded(px(18.))
            .bg(theme::hex(theme::BG_PANEL))
            .border_t_1()
            .border_color(theme::hex_alpha(theme::SPECULAR, 0x16))
            .shadow(theme::soft_lift())
            .hover(|s| s.bg(theme::hex(theme::BG_PANEL_HOVER)))
            .child(category_artwork(cat, px(46.), px(22.)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::hex(theme::INK_PRIMARY))
                            .child(title),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme::hex(theme::INK_MUTED))
                            .child(sub),
                    ),
            )
    }

    fn keycap_btn(
        &self,
        id: impl Into<SharedString>,
        svg_path: &'static str,
        lit: bool,
        accent: u32,
        on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
    ) -> AnyElement {
        let bright = match accent {
            theme::JADE => theme::JADE_BRIGHT,
            theme::COBALT => theme::COBALT_BRIGHT,
            theme::AMBER => theme::AMBER_BRIGHT,
            _ => accent,
        };

        div()
            .id(id.into())
            .on_click(on_click)
            .cursor_pointer()
            .flex()
            .items_center()
            .justify_center()
            .w(px(42.))
            .h(px(42.))
            .rounded(px(14.))
            .bg(if lit {
                linear_gradient(
                    135.0,
                    linear_color_stop(theme::hsla(accent, 0.35), 0.0),
                    linear_color_stop(theme::hsla(theme::BG_KEY_BOT, 0.95), 1.0),
                )
            } else {
                linear_gradient(
                    180.0,
                    linear_color_stop(theme::hsla(theme::BG_KEY_TOP, 1.0), 0.0),
                    linear_color_stop(theme::hsla(theme::BG_KEY_BOT, 1.0), 1.0),
                )
            })
            .border_t_1()
            .border_color(theme::hex_alpha(
                theme::SPECULAR,
                if lit { 0x2C } else { 0x18 },
            ))
            .shadow(theme::soft_lift())
            .hover(|s| {
                s.bg(linear_gradient(
                    180.0,
                    linear_color_stop(theme::hsla(theme::BG_KEY_HOVER_TOP, 1.0), 0.0),
                    linear_color_stop(theme::hsla(theme::BG_KEY_HOVER_BOT, 1.0), 1.0),
                ))
            })
            .child(icon(
                svg_path,
                px(18.),
                theme::hex(if lit { bright } else { theme::INK_SECONDARY }),
            ))
            .into_any_element()
    }

    fn small_keycap(
        &self,
        id: impl Into<SharedString>,
        svg_path: &'static str,
        lit: bool,
        accent: u32,
        on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
    ) -> AnyElement {
        div()
            .id(id.into())
            .on_click(on_click)
            .cursor_pointer()
            .flex()
            .items_center()
            .justify_center()
            .w(px(34.))
            .h(px(34.))
            .rounded(px(10.))
            .bg(if lit {
                theme::hex_alpha(accent, 0x28)
            } else {
                theme::hex(theme::BG_PANEL)
            })
            .hover(|s| s.bg(theme::hex(theme::BG_PANEL_HOVER)))
            .child(icon(
                svg_path,
                px(16.),
                theme::hex(if lit { accent } else { theme::INK_SECONDARY }),
            ))
            .into_any_element()
    }

    fn speed_icon(
        &self,
        id: &'static str,
        svg_path: &'static str,
        preset: SpeedPreset,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let active = self.config.speed_preset == preset;
        div()
            .id(id)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.set_speed_preset(preset, cx);
            }))
            .cursor_pointer()
            .flex()
            .items_center()
            .justify_center()
            .w(px(30.))
            .h(px(28.))
            .rounded(px(9.))
            .when(active, |el| el.bg(theme::hex(theme::BG_KEY_TOP)))
            .child(icon(
                svg_path,
                px(14.),
                theme::hex(if active {
                    theme::COBALT_BRIGHT
                } else {
                    theme::INK_MUTED
                }),
            ))
    }

    fn icon_metric(&self, svg_path: &'static str, value: String, color: u32) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(8.))
            .child(icon(svg_path, px(20.), theme::hex(color)))
            .child(
                div()
                    .text_lg()
                    .font_weight(FontWeight::BOLD)
                    .text_color(theme::hex(color))
                    .child(value),
            )
    }

    fn filter_word(
        &self,
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        source_id: Option<String>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let active = self.search_source_filter == source_id;
        div()
            .id(id.into())
            .on_click(cx.listener(move |this, _, _, cx| {
                this.search_source_filter = source_id.clone();
                cx.notify();
            }))
            .cursor_pointer()
            .text_xs()
            .font_weight(if active {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::MEDIUM
            })
            .text_color(if active {
                theme::hex(theme::INK_PRIMARY)
            } else {
                theme::hex(theme::INK_MUTED)
            })
            .hover(|s| s.text_color(theme::hex(theme::INK_PRIMARY)))
            .child(label.into())
            .into_any_element()
    }

    fn sort_word(
        &self,
        id: &'static str,
        label: &'static str,
        order: SortOrder,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let active = self.search_sort == order;
        div()
            .id(id)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.search_sort = order;
                cx.notify();
            }))
            .cursor_pointer()
            .text_xs()
            .font_weight(if active {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::MEDIUM
            })
            .text_color(if active {
                theme::hex(theme::INK_PRIMARY)
            } else {
                theme::hex(theme::INK_MUTED)
            })
            .child(label)
    }
}

fn file_icon_path(path: &str) -> &'static str {
    let lower = path.to_ascii_lowercase();
    if [".mkv", ".mp4", ".avi", ".mov", ".webm"]
        .iter()
        .any(|e| lower.ends_with(e))
    {
        "icons/film.svg"
    } else if [".flac", ".mp3", ".opus", ".m4a", ".wav"]
        .iter()
        .any(|e| lower.ends_with(e))
    {
        "icons/music.svg"
    } else if [".zip", ".7z", ".rar", ".tar", ".gz"]
        .iter()
        .any(|e| lower.ends_with(e))
    {
        "icons/archive.svg"
    } else if lower.ends_with(".iso") {
        "icons/disc.svg"
    } else {
        "icons/file.svg"
    }
}
