use gpui::prelude::*;
use gpui::{
    AnyElement, Context, FontWeight, MouseButton, SharedString, Window, div, linear_color_stop,
    linear_gradient, px,
};
use laddaner_core::{
    SearchResult, SpeedPreset, TorrentSnapshot, TorrentStatus, format_bytes, format_eta,
    format_speed, parse_release,
};

use crate::app::{LaddanerApp, SortOrder, ToastTone};
use crate::graphics::{
    IconKind, hardware_toggle_switch, mini_spark_wave, piece_filmstrip_canvas, vector_icon,
    velocity_wave_canvas,
};
use crate::theme;

impl LaddanerApp {
    pub fn render_horizon_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let dl_only = self.config.protection.download_only;
        let out_bytes = self.snapshot.boundary.outbound_piece_payload_bytes
            + self.snapshot.boundary.outbound_extended_payload_bytes;
        let verified = self.self_test_report.as_ref().is_some_and(|r| r.passed);
        let accent_bright = if dl_only {
            theme::JADE_BRIGHT
        } else {
            theme::AMBER_BRIGHT
        };
        let enabled_sources = self.config.sources.iter().filter(|s| s.enabled).count();

        div()
            .flex()
            .items_center()
            .justify_between()
            .w_full()
            .h(px(88.))
            .px(px(44.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(30.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2p5()
                            .child(vector_icon(
                                IconKind::Spark,
                                px(18.),
                                theme::hex(accent_bright),
                            ))
                            .child(
                                div()
                                    .text_lg()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::hex(theme::INK_PRIMARY))
                                    .child("laddaner"),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .id("hdr-spotlight")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.open_spotlight(window, cx);
                                    }))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .h(px(36.))
                                    .px(px(14.))
                                    .rounded(px(18.))
                                    .bg(theme::hex_alpha(theme::SPECULAR, 0x0B))
                                    .hover(|s| s.bg(theme::hex_alpha(theme::SPECULAR, 0x16)))
                                    .child(vector_icon(
                                        IconKind::Search,
                                        px(14.),
                                        theme::hex(theme::INK_SECONDARY),
                                    ))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme::hex(theme::INK_PRIMARY))
                                            .child("Search"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme::hex(theme::INK_MUTED))
                                            .child("⌘K"),
                                    ),
                            )
                            .child(
                                div()
                                    .id("hdr-sources")
                                    .on_click(cx.listener(|this, _, _, cx| this.open_sources(cx)))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .h(px(36.))
                                    .px(px(14.))
                                    .rounded(px(18.))
                                    .bg(if self.sources_open {
                                        theme::hex_alpha(theme::SPECULAR, 0x18)
                                    } else {
                                        theme::hex_alpha(theme::SPECULAR, 0x06)
                                    })
                                    .hover(|s| s.bg(theme::hex_alpha(theme::SPECULAR, 0x14)))
                                    .child(vector_icon(
                                        IconKind::Sliders,
                                        px(14.),
                                        theme::hex(theme::INK_SECONDARY),
                                    ))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme::hex(theme::INK_SECONDARY))
                                            .child(format!("Sources · {enabled_sources}")),
                                    ),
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
                            .id("download-only-large-toggle")
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_download_only(cx)))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .gap(px(16.))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .items_end()
                                    .child(
                                        div()
                                            .text_base()
                                            .font_weight(FontWeight::SEMIBOLD)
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
                                            .text_color(theme::hex(accent_bright))
                                            .child(if dl_only {
                                                format!("{} out", format_bytes(out_bytes))
                                            } else {
                                                "Seeding open".to_string()
                                            }),
                                    ),
                            )
                            .child(hardware_toggle_switch(dl_only)),
                    )
                    .child(
                        div()
                            .id("shield-drawer-btn")
                            .on_click(cx.listener(|this, _, _, cx| this.open_shield(cx)))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(px(40.))
                            .h(px(40.))
                            .rounded(px(20.))
                            .bg(if self.shield_open || verified {
                                theme::hex_alpha(theme::JADE, 0x1E)
                            } else {
                                theme::hex_alpha(theme::SPECULAR, 0x0A)
                            })
                            .hover(|s| s.bg(theme::hex_alpha(theme::SPECULAR, 0x16)))
                            .child(vector_icon(
                                if verified {
                                    IconKind::Check
                                } else {
                                    IconKind::Shield
                                },
                                px(17.),
                                theme::hex(if verified {
                                    theme::JADE_BRIGHT
                                } else {
                                    theme::INK_SECONDARY
                                }),
                            )),
                    ),
            )
    }

    pub fn render_living_stage(
        &self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let focused = self
            .focused_id
            .as_ref()
            .and_then(|id| self.snapshot.torrents.iter().find(|t| &t.id == id))
            .or_else(|| self.snapshot.torrents.first());

        let Some(active) = focused else {
            return self.render_empty_atmosphere(cx).into_any_element();
        };

        self.render_focus_stage(active, cx).into_any_element()
    }

    fn render_empty_atmosphere(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let dl_only = self.config.protection.download_only;
        let accent = if dl_only { theme::JADE } else { theme::AMBER };

        div()
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .child(
                div()
                    .absolute()
                    .bottom_0()
                    .left_0()
                    .right_0()
                    .h(px(240.))
                    .child(velocity_wave_canvas(Vec::new(), true, accent)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(30.))
                    .pb(px(54.))
                    .child(
                        div()
                            .id("stage-spotlight-bar")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_spotlight(window, cx);
                            }))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .justify_between()
                            .w(px(680.))
                            .h(px(64.))
                            .px(px(24.))
                            .rounded(px(32.))
                            .bg(linear_gradient(
                                180.0,
                                linear_color_stop(theme::hsla(theme::BG_ELEVATED, 0.88), 0.0),
                                linear_color_stop(theme::hsla(theme::BG_GLASS, 0.92), 1.0),
                            ))
                            .border_t_1()
                            .border_color(theme::hex_alpha(theme::SPECULAR, 0x16))
                            .shadow(theme::sheet_shadow())
                            .hover(|s| {
                                s.bg(linear_gradient(
                                    180.0,
                                    linear_color_stop(theme::hsla(theme::BG_PILL, 0.92), 0.0),
                                    linear_color_stop(theme::hsla(theme::BG_ELEVATED, 0.94), 1.0),
                                ))
                            })
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(14.))
                                    .child(vector_icon(
                                        IconKind::Search,
                                        px(18.),
                                        theme::hex(theme::AZURE),
                                    ))
                                    .child(
                                        div()
                                            .text_base()
                                            .text_color(theme::hex(theme::INK_SECONDARY))
                                            .child("Search RuTracker, NNM-Club — or paste a magnet…"),
                                    ),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme::hex(theme::INK_MUTED))
                                    .child("⌘K"),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(28.))
                            .child(self.spatial_action(
                                "empty-open-torrent",
                                IconKind::Plus,
                                "Open .torrent",
                                theme::INK_PRIMARY,
                                cx.listener(|this, _, _, cx| this.pick_torrent_file(cx)),
                            ))
                            .child(self.spatial_action(
                                "empty-open-sources",
                                IconKind::Sliders,
                                "Connect Sources",
                                theme::INK_SECONDARY,
                                cx.listener(|this, _, _, cx| this.open_sources(cx)),
                            ))
                            .child(self.spatial_action(
                                "empty-live-demo",
                                IconKind::Spark,
                                "Run Live 0-Byte Stream",
                                theme::JADE_BRIGHT,
                                cx.listener(|this, _, _, cx| this.start_live_demo(cx)),
                            )),
                    ),
            )
    }

    fn render_focus_stage(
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
        let wave_accent = if completed {
            theme::JADE
        } else if paused {
            theme::INK_MUTED
        } else {
            theme::AZURE
        };

        let mut meta_bits = Vec::new();
        if let Some(res) = &t.parsed.resolution {
            meta_bits.push(res.clone());
        }
        for b in t.parsed.badges.iter().take(2) {
            meta_bits.push(b.clone());
        }
        meta_bits.push(format_bytes(t.selected_bytes));
        let subtitle = meta_bits.join("  ·  ");

        div()
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .justify_between()
            .child(
                div()
                    .absolute()
                    .bottom_0()
                    .left_0()
                    .right_0()
                    .h(px(340.))
                    .child(velocity_wave_canvas(
                        t.speed_history_bps.clone(),
                        completed || paused,
                        wave_accent,
                    )),
            )
            .child(
                div()
                    .id("stage-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(px(54.))
                    .pt(px(42.))
                    .pb(px(24.))
                    .flex()
                    .flex_col()
                    .gap(px(28.))
                    .child(
                        div()
                            .flex()
                            .items_end()
                            .justify_between()
                            .gap_6()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(8.))
                                    .min_w_0()
                                    .child(
                                        div()
                                            .text_3xl()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme::hex(theme::INK_PRIMARY))
                                            .truncate()
                                            .child(t.parsed.clean_title.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(theme::hex(theme::INK_SECONDARY))
                                            .child(subtitle),
                                    ),
                            )
                            .child(if completed {
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2p5()
                                    .child(vector_icon(
                                        IconKind::Check,
                                        px(22.),
                                        theme::hex(theme::JADE_BRIGHT),
                                    ))
                                    .child(
                                        div()
                                            .text_2xl()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme::hex(theme::JADE_BRIGHT))
                                            .child("Ready"),
                                    )
                            } else if paused {
                                div()
                                    .text_2xl()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme::hex(theme::INK_MUTED))
                                    .child("Paused")
                            } else {
                                div()
                                    .flex()
                                    .flex_col()
                                    .items_end()
                                    .child(
                                        div()
                                            .text_3xl()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme::hex(theme::AZURE_BRIGHT))
                                            .child(format_speed(t.speed_bps)),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme::hex(theme::INK_SECONDARY))
                                            .child(format!(
                                                "{} remaining",
                                                format_eta(remaining, t.speed_bps)
                                            )),
                                    )
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(12.))
                            .child(piece_filmstrip_canvas(
                                t.ribbon.clone(),
                                completed,
                                t.sequential,
                            ))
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
                                            .text_sm()
                                            .child(
                                                div()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(theme::hex(theme::INK_PRIMARY))
                                                    .child(format!("{pct}%")),
                                            )
                                            .child(
                                                div()
                                                    .text_color(theme::hex(theme::INK_SECONDARY))
                                                    .child(format!(
                                                        "{} / {}",
                                                        format_bytes(t.downloaded_bytes),
                                                        format_bytes(t.selected_bytes)
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .text_color(theme::hex(theme::INK_MUTED))
                                                    .child(t.status_detail.clone()),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(8.))
                                            .child({
                                                let seq_id = id.clone();
                                                let seq = t.sequential;
                                                self.control_pill(
                                                    "stage-seq",
                                                    IconKind::Bolt,
                                                    "Sequential",
                                                    seq,
                                                    theme::AZURE,
                                                    cx.listener(move |this, _, _, cx| {
                                                        this.engine.toggle_sequential(&seq_id);
                                                        cx.notify();
                                                    }),
                                                )
                                            })
                                            .when(!completed, |row| {
                                                let pid = id.clone();
                                                row.child(self.control_pill(
                                                    "stage-pause",
                                                    if paused {
                                                        IconKind::Play
                                                    } else {
                                                        IconKind::Pause
                                                    },
                                                    if paused { "Resume" } else { "Pause" },
                                                    false,
                                                    theme::INK_PRIMARY,
                                                    cx.listener(move |this, _, _, cx| {
                                                        this.engine.toggle_pause(&pid);
                                                        cx.notify();
                                                    }),
                                                ))
                                            })
                                            .child(self.control_pill(
                                                "stage-files",
                                                IconKind::Layers,
                                                format!("Files ({})", t.files.len()),
                                                self.files_drawer_open,
                                                theme::INK_PRIMARY,
                                                cx.listener(|this, _, _, cx| {
                                                    this.files_drawer_open =
                                                        !this.files_drawer_open;
                                                    cx.notify();
                                                }),
                                            ))
                                            .when(completed || t.sequential, |row| {
                                                row.child(self.control_pill(
                                                    "stage-open",
                                                    IconKind::OpenExt,
                                                    "Open",
                                                    true,
                                                    theme::JADE_BRIGHT,
                                                    cx.listener(move |this, _, _, cx| {
                                                        this.open_path(&primary_path, cx);
                                                    }),
                                                ))
                                            })
                                            .child({
                                                let rm_id = id.clone();
                                                div()
                                                    .id("stage-remove")
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.engine.remove_torrent(&rm_id);
                                                        this.files_drawer_open = false;
                                                        cx.notify();
                                                    }))
                                                    .cursor_pointer()
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .w(px(34.))
                                                    .h(px(34.))
                                                    .rounded(px(17.))
                                                    .bg(theme::hex_alpha(theme::SPECULAR, 0x08))
                                                    .hover(|s| {
                                                        s.bg(theme::hex_alpha(theme::CORAL, 0x26))
                                                    })
                                                    .child(vector_icon(
                                                        IconKind::Close,
                                                        px(13.),
                                                        theme::hex(theme::INK_MUTED),
                                                    ))
                                            }),
                                    ),
                            ),
                    )
                    .when(self.files_drawer_open, |stage| {
                        let tid = id.clone();
                        stage.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(6.))
                                .pt(px(12.))
                                .children(t.files.iter().map(|f| {
                                    let f_idx = f.index;
                                    let tid_inner = tid.clone();
                                    let pct_f = (f.progress * 100.0).round() as u32;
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
                                        .px(px(16.))
                                        .py(px(10.))
                                        .rounded(px(12.))
                                        .bg(theme::hex_alpha(theme::BG_GLASS, 0xB8))
                                        .hover(|s| s.bg(theme::hex_alpha(theme::BG_ELEVATED, 0xCC)))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_3()
                                                .min_w_0()
                                                .child(
                                                    div()
                                                        .w(px(8.))
                                                        .h(px(8.))
                                                        .rounded(px(4.))
                                                        .bg(if f.selected {
                                                            theme::hex(theme::JADE_BRIGHT)
                                                        } else {
                                                            theme::hex(theme::INK_MUTED)
                                                        }),
                                                )
                                                .child(
                                                    div()
                                                        .text_sm()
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
                                                .gap_4()
                                                .text_xs()
                                                .text_color(theme::hex(theme::INK_SECONDARY))
                                                .child(format_bytes(f.length))
                                                .child(format!("{pct_f}%")),
                                        )
                                })),
                        )
                    }),
            )
            .child(self.render_stream_dock(cx))
    }

    fn render_stream_dock(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap(px(10.))
            .w_full()
            .px(px(44.))
            .pb(px(16.))
            .children(self.snapshot.torrents.iter().map(|item| {
                let is_focused = self.focused_id.as_deref() == Some(item.id.as_str());
                let item_id = item.id.clone();
                let pct = (item.progress * 100.0).round() as u32;
                let done = item.status == TorrentStatus::Completed;

                div()
                    .id(SharedString::from(format!("dock-{}", item.id)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.focused_id = Some(item_id.clone());
                        cx.notify();
                    }))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .h(px(42.))
                    .px(px(16.))
                    .rounded(px(21.))
                    .bg(if is_focused {
                        theme::hex_alpha(theme::BG_ELEVATED, 0xEA)
                    } else {
                        theme::hex_alpha(theme::BG_GLASS, 0xA8)
                    })
                    .when(is_focused, |d| {
                        d.border_t_1()
                            .border_color(theme::hex_alpha(theme::SPECULAR, 0x1A))
                    })
                    .hover(|s| s.bg(theme::hex_alpha(theme::BG_ELEVATED, 0xEE)))
                    .child(
                        div()
                            .w(px(7.))
                            .h(px(7.))
                            .rounded(px(4.))
                            .bg(if done {
                                theme::hex(theme::JADE_BRIGHT)
                            } else {
                                theme::hex(theme::AZURE)
                            }),
                    )
                    .child(
                        div()
                            .max_w(px(190.))
                            .text_xs()
                            .font_weight(if is_focused {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::MEDIUM
                            })
                            .text_color(theme::hex(theme::INK_PRIMARY))
                            .truncate()
                            .child(item.parsed.clean_title.clone()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme::hex(theme::INK_MUTED))
                            .child(format!("{pct}%")),
                    )
            }))
            .child(
                div()
                    .id("dock-add-file")
                    .on_click(cx.listener(|this, _, _, cx| this.pick_torrent_file(cx)))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(px(42.))
                    .h(px(42.))
                    .rounded(px(21.))
                    .bg(theme::hex_alpha(theme::SPECULAR, 0x0A))
                    .hover(|s| s.bg(theme::hex_alpha(theme::SPECULAR, 0x18)))
                    .child(vector_icon(
                        IconKind::Plus,
                        px(15.),
                        theme::hex(theme::INK_SECONDARY),
                    )),
            )
    }

    pub fn render_spotlight_overlay(&self, cx: &mut Context<Self>) -> impl IntoElement {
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

        let busy = self.search_loading || self.preflight_loading;

        div()
            .id("spotlight-backdrop")
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                this.spotlight_open = false;
                cx.notify();
            }))
            .absolute()
            .inset_0()
            .flex()
            .justify_center()
            .pt(px(92.))
            .bg(theme::hex_alpha(0x050608, 0xB8))
            .child(
                div()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .flex()
                    .flex_col()
                    .w(px(780.))
                    .max_h(px(620.))
                    .rounded(px(26.))
                    .bg(linear_gradient(
                        180.0,
                        linear_color_stop(theme::hsla(theme::BG_ELEVATED, 0.98), 0.0),
                        linear_color_stop(theme::hsla(theme::BG_DEEP, 0.99), 1.0),
                    ))
                    .border_t_1()
                    .border_color(theme::hex_alpha(theme::SPECULAR, 0x1A))
                    .shadow(theme::sheet_shadow())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(14.))
                            .px(px(28.))
                            .py(px(20.))
                            .border_b_1()
                            .border_color(theme::hex(theme::RULE))
                            .child(vector_icon(
                                IconKind::Search,
                                px(19.),
                                theme::hex(theme::AZURE),
                            ))
                            .child(div().flex_1().min_w_0().child(self.omni_input.clone()))
                            .child(
                                div()
                                    .id("spot-paste")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.paste_from_clipboard(cx);
                                    }))
                                    .cursor_pointer()
                                    .text_xs()
                                    .text_color(theme::hex(theme::INK_MUTED))
                                    .hover(|s| s.text_color(theme::hex(theme::INK_PRIMARY)))
                                    .child("Paste"),
                            )
                            .child(
                                div()
                                    .id("spot-file")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.pick_torrent_file(cx);
                                    }))
                                    .cursor_pointer()
                                    .text_xs()
                                    .text_color(theme::hex(theme::INK_SECONDARY))
                                    .hover(|s| s.text_color(theme::hex(theme::INK_PRIMARY)))
                                    .child(".torrent"),
                            )
                            .child(
                                div()
                                    .id("spot-go")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let v = this.omni_input.read(cx).value().to_string();
                                        this.handle_omni_submit(v, cx);
                                    }))
                                    .cursor_pointer()
                                    .h(px(32.))
                                    .px(px(16.))
                                    .flex()
                                    .items_center()
                                    .rounded(px(16.))
                                    .bg(theme::hex(theme::AZURE))
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::hex(theme::BG_VOID))
                                    .child(if busy { "Searching…" } else { "Search" }),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .px(px(28.))
                            .py(px(12.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(18.))
                                    .child(self.filter_word("sf-all", "All", None, cx))
                                    .children(
                                        self.config
                                            .sources
                                            .iter()
                                            .filter(|s| s.enabled)
                                            .map(|s| {
                                                self.filter_word(
                                                    SharedString::from(format!("sf-{}", s.id)),
                                                    s.name.clone(),
                                                    Some(s.id.clone()),
                                                    cx,
                                                )
                                            }),
                                    ),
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
                    .child(
                        div()
                            .id("spotlight-results")
                            .flex_1()
                            .min_h(px(180.))
                            .max_h(px(420.))
                            .overflow_y_scroll()
                            .px(px(20.))
                            .pb(px(20.))
                            .child(if self.search_loading {
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .h(px(180.))
                                    .text_sm()
                                    .text_color(theme::hex(theme::AZURE))
                                    .child(format!(
                                        "Querying connected trackers for \"{}\"…",
                                        self.search_query
                                    ))
                                    .into_any_element()
                            } else if results.is_empty() {
                                div()
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .justify_center()
                                    .h(px(180.))
                                    .gap_3()
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(theme::hex(theme::INK_SECONDARY))
                                            .child(if self.search_query.is_empty() {
                                                "Type any title to search RuTracker, NNM-Club & Torznab"
                                            } else {
                                                "No releases returned — check source cookies or mirror"
                                            }),
                                    )
                                    .child(
                                        div()
                                            .id("spot-open-sources")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.open_sources(cx);
                                            }))
                                            .cursor_pointer()
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme::hex(theme::AZURE))
                                            .child("Configure connected sources"),
                                    )
                                    .into_any_element()
                            } else {
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(4.))
                                    .children(results.into_iter().enumerate().map(|(i, item)| {
                                        let click_item = item.clone();
                                        let seed_col = if item.seeders >= 10 {
                                            theme::JADE_BRIGHT
                                        } else if item.seeders > 0 {
                                            theme::AMBER_BRIGHT
                                        } else {
                                            theme::INK_MUTED
                                        };
                                        let mut tags = Vec::new();
                                        if let Some(res) = &item.parsed.resolution {
                                            tags.push(res.clone());
                                        }
                                        for b in item.parsed.badges.iter().take(2) {
                                            tags.push(b.clone());
                                        }
                                        tags.push(item.source_name.clone());

                                        div()
                                            .id(SharedString::from(format!("spot-res-{i}")))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.inspect_search_result(click_item.clone(), cx);
                                            }))
                                            .cursor_pointer()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap_4()
                                            .px(px(14.))
                                            .py(px(12.))
                                            .rounded(px(14.))
                                            .hover(|s| s.bg(theme::hex_alpha(theme::SPECULAR, 0x0C)))
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .gap(px(3.))
                                                    .min_w_0()
                                                    .flex_1()
                                                    .child(
                                                        div()
                                                            .text_sm()
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(theme::hex(
                                                                theme::INK_PRIMARY,
                                                            ))
                                                            .truncate()
                                                            .child(item.parsed.clean_title.clone()),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(theme::hex(
                                                                theme::INK_MUTED,
                                                            ))
                                                            .child(tags.join("  ·  ")),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(20.))
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .gap_1p5()
                                                            .child(
                                                                div()
                                                                    .w(px(6.))
                                                                    .h(px(6.))
                                                                    .rounded(px(3.))
                                                                    .bg(theme::hex(seed_col)),
                                                            )
                                                            .child(
                                                                div()
                                                                    .text_xs()
                                                                    .font_weight(
                                                                        FontWeight::SEMIBOLD,
                                                                    )
                                                                    .text_color(theme::hex(
                                                                        seed_col,
                                                                    ))
                                                                    .child(format!(
                                                                        "{}",
                                                                        item.seeders
                                                                    )),
                                                            ),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(theme::hex(
                                                                theme::INK_SECONDARY,
                                                            ))
                                                            .child(format_bytes(item.size_bytes)),
                                                    ),
                                            )
                                    }))
                                    .into_any_element()
                            }),
                    ),
            )
    }

    pub fn render_sources_sheet(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let cfg_path_open = self.config_path.clone();
        let save_dir_display = self.config.download_dir.display().to_string();
        let p = &self.config.protection;

        let guards: [(&str, bool); 6] = [
            ("Wire allowlist", p.wire_allowlist && p.download_only),
            ("0 B piece out", p.download_only),
            ("No DHT / PEX / uTP", p.disable_dht && p.disable_pex && p.disable_utp),
            ("No listen port", p.disable_incoming_port),
            ("Stripped handshake", p.strip_handshake_reserved),
            ("Random peer_id", p.randomize_peer_id),
        ];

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
            .bg(theme::hex_alpha(0x050608, 0xB8))
            .child(
                div()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .flex()
                    .flex_col()
                    .w(px(760.))
                    .max_h(px(660.))
                    .p(px(32.))
                    .gap(px(20.))
                    .rounded(px(26.))
                    .bg(linear_gradient(
                        180.0,
                        linear_color_stop(theme::hsla(theme::BG_ELEVATED, 0.98), 0.0),
                        linear_color_stop(theme::hsla(theme::BG_DEEP, 0.99), 1.0),
                    ))
                    .border_t_1()
                    .border_color(theme::hex_alpha(theme::SPECULAR, 0x1A))
                    .shadow(theme::sheet_shadow())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_xl()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("Connected Sources"),
                            )
                            .child(
                                div()
                                    .id("sources-close")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.sources_open = false;
                                        cx.notify();
                                    }))
                                    .cursor_pointer()
                                    .p_2()
                                    .child(vector_icon(
                                        IconKind::Close,
                                        px(15.),
                                        theme::hex(theme::INK_MUTED),
                                    )),
                            ),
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
                                    .py(px(18.))
                                    .border_b_1()
                                    .border_color(theme::hex(theme::RULE))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_baseline()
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
                                                        Ok(msg) => row.child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(theme::hex(
                                                                    theme::JADE_BRIGHT,
                                                                ))
                                                                .child(msg),
                                                        ),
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
                                                    .gap(px(18.))
                                                    .child(
                                                        div()
                                                            .id(SharedString::from(format!(
                                                                "test-{id}"
                                                            )))
                                                            .on_click(cx.listener(
                                                                move |this, _, _, cx| {
                                                                    this.test_source(
                                                                        id_test.clone(),
                                                                        cx,
                                                                    );
                                                                },
                                                            ))
                                                            .cursor_pointer()
                                                            .text_xs()
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(theme::hex(theme::AZURE))
                                                            .child(if testing {
                                                                "Testing…"
                                                            } else {
                                                                "Test"
                                                            }),
                                                    )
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
                                                            .w(px(38.))
                                                            .h(px(22.))
                                                            .p(px(3.))
                                                            .rounded(px(11.))
                                                            .bg(if src.enabled {
                                                                theme::hex(theme::JADE)
                                                            } else {
                                                                theme::hex(theme::BG_PILL)
                                                            })
                                                            .justify_end()
                                                            .when(!src.enabled, |el| {
                                                                el.justify_start()
                                                            })
                                                            .child(
                                                                div()
                                                                    .w(px(16.))
                                                                    .h(px(16.))
                                                                    .rounded(px(8.))
                                                                    .bg(theme::hex(
                                                                        theme::INK_PRIMARY,
                                                                    )),
                                                            ),
                                                    ),
                                            ),
                                    )
                                    .when_some(fields, |row, f| {
                                        row.child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(22.))
                                                .child(div().flex_1().min_w_0().child(f.url.clone()))
                                                .child(
                                                    div().flex_1().min_w_0().child(f.secret.clone()),
                                                )
                                                .child(div().w(px(170.)).child(f.proxy.clone())),
                                        )
                                    })
                            })),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_x(px(20.))
                            .gap_y(px(8.))
                            .children(guards.into_iter().map(|(name, active)| {
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .w(px(6.))
                                            .h(px(6.))
                                            .rounded(px(3.))
                                            .bg(if active {
                                                theme::hex(theme::JADE_BRIGHT)
                                            } else {
                                                theme::hex(theme::AMBER_BRIGHT)
                                            }),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme::hex(theme::INK_SECONDARY))
                                            .child(name),
                                    )
                            })),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .pt(px(8.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(20.))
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
                                            .child(vector_icon(
                                                IconKind::Folder,
                                                px(14.),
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
                                    .h(px(38.))
                                    .px(px(24.))
                                    .flex()
                                    .items_center()
                                    .rounded(px(19.))
                                    .bg(theme::hex(theme::JADE))
                                    .hover(|s| s.opacity(0.9))
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::hex(theme::BG_VOID))
                                    .child("Save"),
                            ),
                    ),
            )
    }

    pub fn render_proof_lens(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let b = &self.snapshot.boundary;
        let dl_only = self.config.protection.download_only;

        div()
            .id("shield-backdrop")
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                this.shield_open = false;
                cx.notify();
            }))
            .absolute()
            .inset_0()
            .flex()
            .justify_end()
            .pt(px(90.))
            .pr(px(44.))
            .bg(theme::hex_alpha(0x050608, 0x99))
            .child(
                div()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .flex()
                    .flex_col()
                    .gap(px(24.))
                    .w(px(380.))
                    .h(px(440.))
                    .p(px(28.))
                    .rounded(px(26.))
                    .bg(linear_gradient(
                        180.0,
                        linear_color_stop(theme::hsla(theme::BG_ELEVATED, 0.98), 0.0),
                        linear_color_stop(theme::hsla(theme::BG_DEEP, 0.99), 1.0),
                    ))
                    .border_t_1()
                    .border_color(theme::hex_alpha(theme::SPECULAR, 0x1A))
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
                                    .child(vector_icon(
                                        IconKind::Shield,
                                        px(17.),
                                        theme::hex(if dl_only {
                                            theme::JADE_BRIGHT
                                        } else {
                                            theme::AMBER_BRIGHT
                                        }),
                                    ))
                                    .child(
                                        div()
                                            .text_base()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme::hex(theme::INK_PRIMARY))
                                            .child(if dl_only {
                                                "Zero-Upload Boundary"
                                            } else {
                                                "Boundary Relaxed"
                                            }),
                                    ),
                            )
                            .child(
                                div()
                                    .id("shield-close")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.shield_open = false;
                                        cx.notify();
                                    }))
                                    .cursor_pointer()
                                    .p_1()
                                    .child(vector_icon(
                                        IconKind::Close,
                                        px(14.),
                                        theme::hex(theme::INK_MUTED),
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .pb(px(18.))
                            .border_b_1()
                            .border_color(theme::hex(theme::RULE))
                            .child(self.editorial_stat(
                                format_bytes(b.outbound_piece_payload_bytes),
                                "Piece out",
                                if b.outbound_piece_payload_bytes == 0 {
                                    theme::JADE_BRIGHT
                                } else {
                                    theme::AMBER_BRIGHT
                                },
                            ))
                            .child(self.editorial_stat(
                                format_bytes(b.outbound_extended_payload_bytes),
                                "Metadata out",
                                if b.outbound_extended_payload_bytes == 0 {
                                    theme::JADE_BRIGHT
                                } else {
                                    theme::AMBER_BRIGHT
                                },
                            ))
                            .child(self.editorial_stat(
                                format_bytes(b.download_piece_payload_bytes),
                                "Verified in",
                                theme::AZURE_BRIGHT,
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(10.))
                            .text_xs()
                            .child(self.kv_row("Blocked piece frames", b.blocked_piece_messages.to_string()))
                            .child(self.kv_row("Blocked have / bitfield", b.blocked_have_or_bitfield_messages.to_string()))
                            .child(self.kv_row(
                                "Blocked unchoke / ext",
                                (b.blocked_unchoke_messages
                                    + b.blocked_extended_or_unknown_messages)
                                    .to_string(),
                            ))
                            .child(self.kv_row(
                                "Opaque streams rejected",
                                b.opaque_connections_blocked.to_string(),
                            ))
                            .child(self.kv_row(
                                "Handshakes / rotated",
                                format!("{} / {}", b.peer_handshakes, b.idle_peers_rotated),
                            )),
                    )
                    .when_some(self.self_test_report.as_ref(), |panel, rep| {
                        panel.child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(if rep.passed {
                                    theme::hex(theme::JADE_BRIGHT)
                                } else {
                                    theme::hex(theme::CORAL)
                                })
                                .child(vector_icon(
                                    IconKind::Check,
                                    px(13.),
                                    theme::hex(if rep.passed {
                                        theme::JADE_BRIGHT
                                    } else {
                                        theme::CORAL
                                    }),
                                ))
                                .child(format!(
                                    "{} · {} verified · {} B out · {}ms",
                                    if rep.passed { "Verified" } else { "Failed" },
                                    format_bytes(rep.downloaded_bytes),
                                    rep.observed_uploaded_piece_bytes,
                                    rep.duration_ms
                                )),
                        )
                    })
                    .child(
                        div()
                            .id("run-self-test-btn")
                            .on_click(cx.listener(|this, _, _, cx| this.trigger_self_test(cx)))
                            .cursor_pointer()
                            .mt_auto()
                            .h(px(42.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(21.))
                            .bg(linear_gradient(
                                135.0,
                                linear_color_stop(theme::hsla(theme::JADE_BRIGHT, 1.0), 0.0),
                                linear_color_stop(theme::hsla(theme::JADE, 1.0), 1.0),
                            ))
                            .hover(|s| s.opacity(0.92))
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::hex(theme::BG_VOID))
                            .child(if self.self_test_running {
                                "Verifying loopback…"
                            } else {
                                "Run 0-Byte Loopback Proof"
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
        let junk_skipped = pf
            .meta
            .files
            .iter()
            .filter(|f| f.is_junk && !pf.selected_files.contains(&f.index))
            .count();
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
            .bg(theme::hex_alpha(0x050608, 0xC4))
            .child(
                div()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .flex()
                    .flex_col()
                    .gap(px(20.))
                    .w(px(640.))
                    .max_h(px(600.))
                    .p(px(32.))
                    .rounded(px(26.))
                    .bg(linear_gradient(
                        180.0,
                        linear_color_stop(theme::hsla(theme::BG_ELEVATED, 0.98), 0.0),
                        linear_color_stop(theme::hsla(theme::BG_DEEP, 0.99), 1.0),
                    ))
                    .border_t_1()
                    .border_color(theme::hex_alpha(theme::SPECULAR, 0x1A))
                    .shadow(theme::sheet_shadow())
                    .child(
                        div()
                            .flex()
                            .items_start()
                            .justify_between()
                            .gap_4()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1p5()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .text_2xl()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .truncate()
                                            .child(parsed.clean_title),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_3()
                                            .text_xs()
                                            .text_color(theme::hex(theme::INK_SECONDARY))
                                            .child(format_bytes(selected_bytes))
                                            .when_some(pf.seeders, |row, s| {
                                                row.child(format!("{s} seeders"))
                                            })
                                            .when(pf.scraping, |row| row.child("scraping seeders…"))
                                            .when(junk_skipped > 0, |row| {
                                                row.child(
                                                    div()
                                                        .text_color(theme::hex(theme::JADE_BRIGHT))
                                                        .child(format!(
                                                            "{junk_skipped} junk skipped"
                                                        )),
                                                )
                                            }),
                                    ),
                            )
                            .child(
                                div()
                                    .id("preflight-close")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.preflight = None;
                                        cx.notify();
                                    }))
                                    .cursor_pointer()
                                    .p_1()
                                    .child(vector_icon(
                                        IconKind::Close,
                                        px(15.),
                                        theme::hex(theme::INK_MUTED),
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .id("preflight-file-list")
                            .flex_1()
                            .min_h(px(140.))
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
                                    .border_color(theme::hex(theme::RULE))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_3()
                                            .min_w_0()
                                            .child(
                                                div()
                                                    .w(px(8.))
                                                    .h(px(8.))
                                                    .rounded(px(4.))
                                                    .bg(if selected {
                                                        theme::hex(theme::JADE_BRIGHT)
                                                    } else {
                                                        theme::hex(theme::INK_MUTED)
                                                    }),
                                            )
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
                            .child(
                                div()
                                    .id("preflight-seq-toggle")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if let Some(state) = this.preflight.as_mut() {
                                            state.sequential = !state.sequential;
                                            cx.notify();
                                        }
                                    }))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .text_sm()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(if pf.sequential {
                                        theme::hex(theme::AZURE)
                                    } else {
                                        theme::hex(theme::INK_MUTED)
                                    })
                                    .child(vector_icon(
                                        IconKind::Bolt,
                                        px(14.),
                                        theme::hex(if pf.sequential {
                                            theme::AZURE
                                        } else {
                                            theme::INK_MUTED
                                        }),
                                    ))
                                    .child(if pf.sequential {
                                        "Sequential stream-ready"
                                    } else {
                                        "Sequential off"
                                    }),
                            )
                            .child(
                                div()
                                    .id("preflight-confirm")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.confirm_preflight(cx);
                                    }))
                                    .cursor_pointer()
                                    .h(px(42.))
                                    .px(px(26.))
                                    .flex()
                                    .items_center()
                                    .rounded(px(21.))
                                    .bg(if dl_only {
                                        theme::hex(theme::JADE)
                                    } else {
                                        theme::hex(theme::AMBER)
                                    })
                                    .hover(|s| s.opacity(0.92))
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::hex(theme::BG_VOID))
                                    .child(if dl_only {
                                        "Pull · 0 B Upload"
                                    } else {
                                        "Pull Now"
                                    }),
                            ),
                    ),
            )
            .into_any_element()
    }

    pub fn render_whisper_footer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let save_dir = self.config.download_dir.clone();
        let save_label = save_dir
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("Downloads")
            .to_string();
        let peers = self.snapshot.boundary.active_peer_connections;

        div()
            .flex()
            .items_center()
            .justify_between()
            .w_full()
            .h(px(46.))
            .px(px(44.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(14.))
                    .child(mini_spark_wave(
                        self.snapshot.speed_history_bps.clone(),
                        if self.snapshot.total_speed_bps > 1.0 {
                            theme::AZURE
                        } else {
                            theme::INK_MUTED
                        },
                    ))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::hex(theme::INK_PRIMARY))
                            .child(format_speed(self.snapshot.total_speed_bps)),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme::hex(theme::INK_MUTED))
                            .child(format!(
                                "{peers} {}",
                                if peers == 1 { "peer" } else { "peers" }
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(20.))
                    .child(self.speed_word("spd-quiet", SpeedPreset::Quiet, cx))
                    .child(self.speed_word("spd-balanced", SpeedPreset::Balanced, cx))
                    .child(self.speed_word("spd-max", SpeedPreset::Max, cx)),
            )
            .child(
                div()
                    .id("footer-open-folder")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let _ = std::fs::create_dir_all(&save_dir);
                        this.open_path(&save_dir, cx);
                    }))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_xs()
                    .text_color(theme::hex(theme::INK_MUTED))
                    .hover(|s| s.text_color(theme::hex(theme::INK_PRIMARY)))
                    .child(vector_icon(
                        IconKind::Folder,
                        px(13.),
                        theme::hex(theme::INK_MUTED),
                    ))
                    .child(save_label),
            )
    }

    pub fn render_toasts(&self) -> impl IntoElement {
        div()
            .absolute()
            .bottom(px(58.))
            .right(px(44.))
            .flex()
            .flex_col()
            .gap_2()
            .children(self.toasts.iter().map(|t| {
                let accent = match t.tone {
                    ToastTone::Jade => theme::JADE_BRIGHT,
                    ToastTone::Azure => theme::AZURE_BRIGHT,
                    ToastTone::Amber => theme::AMBER_BRIGHT,
                    ToastTone::Coral => theme::CORAL,
                };
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .px(px(18.))
                    .py(px(11.))
                    .rounded(px(20.))
                    .bg(theme::hex_alpha(theme::BG_ELEVATED, 0xF0))
                    .border_t_1()
                    .border_color(theme::hex_alpha(theme::SPECULAR, 0x16))
                    .shadow(theme::sheet_shadow())
                    .child(
                        div()
                            .w(px(7.))
                            .h(px(7.))
                            .rounded(px(4.))
                            .bg(theme::hex(accent))
                            .shadow(theme::glow_shadow(accent, 0.75, px(8.))),
                    )
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme::hex(theme::INK_PRIMARY))
                            .child(t.message.clone()),
                    )
            }))
    }

    fn spatial_action(
        &self,
        id: &'static str,
        icon: IconKind,
        label: &'static str,
        color: u32,
        on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
    ) -> impl IntoElement {
        div()
            .id(id)
            .on_click(on_click)
            .cursor_pointer()
            .flex()
            .items_center()
            .gap_2()
            .px(px(14.))
            .h(px(38.))
            .rounded(px(19.))
            .hover(|s| s.bg(theme::hex_alpha(theme::SPECULAR, 0x0D)))
            .child(vector_icon(icon, px(14.), theme::hex(color)))
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme::hex(color))
                    .child(label),
            )
    }

    fn control_pill(
        &self,
        id: &'static str,
        icon: IconKind,
        label: impl Into<SharedString>,
        lit: bool,
        accent: u32,
        on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
    ) -> impl IntoElement {
        div()
            .id(id)
            .on_click(on_click)
            .cursor_pointer()
            .flex()
            .items_center()
            .gap_2()
            .h(px(34.))
            .px(px(14.))
            .rounded(px(17.))
            .bg(if lit {
                theme::hex_alpha(accent, 0x22)
            } else {
                theme::hex_alpha(theme::SPECULAR, 0x0A)
            })
            .hover(|s| {
                s.bg(if lit {
                    theme::hex_alpha(accent, 0x30)
                } else {
                    theme::hex_alpha(theme::SPECULAR, 0x16)
                })
            })
            .child(vector_icon(
                icon,
                px(13.),
                theme::hex(if lit { accent } else { theme::INK_SECONDARY }),
            ))
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme::hex(if lit { accent } else { theme::INK_PRIMARY }))
                    .child(label.into()),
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

    fn speed_word(
        &self,
        id: &'static str,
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
            .child(preset.label())
    }

    fn editorial_stat(&self, value: String, label: &'static str, color: u32) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(
                div()
                    .text_xl()
                    .font_weight(FontWeight::BOLD)
                    .text_color(theme::hex(color))
                    .child(value),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(theme::hex(theme::INK_MUTED))
                    .child(label),
            )
    }

    fn kv_row(&self, key: &'static str, value: String) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .justify_between()
            .child(div().text_color(theme::hex(theme::INK_MUTED)).child(key))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme::hex(theme::INK_PRIMARY))
                    .child(value),
            )
    }
}
