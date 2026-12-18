use gpui::prelude::*;
use gpui::{
    AnyElement, Context, FontWeight, MouseButton, SharedString, Window, div, linear_color_stop,
    linear_gradient, px,
};
use laddaner_core::{
    SearchResult, SpeedPreset, TorrentSnapshot, TorrentStatus, format_bytes, format_speed,
    parse_release,
};

use crate::app::{LaddanerApp, SortOrder, ToastTone};
use crate::graphics::{
    hardware_toggle_switch, mini_spark_wave, piece_filmstrip_canvas, velocity_wave_canvas,
};
use crate::icons::icon;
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

        div()
            .flex()
            .items_center()
            .justify_between()
            .w_full()
            .h(px(84.))
            .px(px(36.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(24.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2p5()
                            .child(icon("icons/brand.svg", px(22.), theme::hex(accent_bright)))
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
                            .gap(px(10.))
                            .child(self.keycap_icon(
                                "hdr-spotlight",
                                "icons/search.svg",
                                self.spotlight_open,
                                theme::AZURE,
                                cx.listener(|this, _, window, cx| {
                                    this.open_spotlight(window, cx);
                                }),
                            ))
                            .child(self.keycap_icon(
                                "hdr-sources",
                                "icons/globe.svg",
                                self.sources_open,
                                theme::AZURE,
                                cx.listener(|this, _, _, cx| this.open_sources(cx)),
                            ))
                            .child(self.keycap_icon(
                                "hdr-add-file",
                                "icons/file-plus.svg",
                                false,
                                theme::INK_PRIMARY,
                                cx.listener(|this, _, _, cx| this.pick_torrent_file(cx)),
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(16.))
                    .child(
                        div()
                            .id("download-only-large-toggle")
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_download_only(cx)))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .gap(px(14.))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .items_end()
                                    .child(
                                        div()
                                            .text_sm()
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
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme::hex(accent_bright))
                                            .child(if dl_only {
                                                format_bytes(out_bytes)
                                            } else {
                                                "Off".to_string()
                                            }),
                                    ),
                            )
                            .child(hardware_toggle_switch(dl_only)),
                    )
                    .child(self.keycap_icon(
                        "shield-drawer-btn",
                        if verified {
                            "icons/shield-check.svg"
                        } else {
                            "icons/shield-lock.svg"
                        },
                        self.shield_open || verified,
                        theme::JADE,
                        cx.listener(|this, _, _, cx| this.open_shield(cx)),
                    )),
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
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .justify_between()
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(32.))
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
                            .w(px(580.))
                            .h(px(62.))
                            .pl(px(24.))
                            .pr(px(12.))
                            .rounded(px(31.))
                            .bg(linear_gradient(
                                180.0,
                                linear_color_stop(theme::hsla(theme::BG_KEY_TOP, 0.94), 0.0),
                                linear_color_stop(theme::hsla(theme::BG_KEY_BOT, 0.96), 1.0),
                            ))
                            .border_t_1()
                            .border_color(theme::hex_alpha(theme::SPECULAR, 0x1C))
                            .shadow(theme::sheet_shadow())
                            .hover(|s| {
                                s.bg(linear_gradient(
                                    180.0,
                                    linear_color_stop(
                                        theme::hsla(theme::BG_KEY_HOVER_TOP, 0.96),
                                        0.0,
                                    ),
                                    linear_color_stop(
                                        theme::hsla(theme::BG_KEY_HOVER_BOT, 0.98),
                                        1.0,
                                    ),
                                ))
                            })
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(14.))
                                    .child(icon(
                                        "icons/search.svg",
                                        px(20.),
                                        theme::hex(theme::AZURE),
                                    ))
                                    .child(
                                        div()
                                            .text_base()
                                            .text_color(theme::hex(theme::INK_SECONDARY))
                                            .child("Search or paste magnet…"),
                                    ),
                            )
                            .child(
                                div()
                                    .id("empty-paste-magnet")
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation();
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.paste_from_clipboard(cx);
                                    }))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .w(px(40.))
                                    .h(px(40.))
                                    .rounded(px(20.))
                                    .bg(theme::hex_alpha(theme::SPECULAR, 0x0A))
                                    .hover(|s| s.bg(theme::hex_alpha(theme::SPECULAR, 0x18)))
                                    .child(icon(
                                        "icons/magnet.svg",
                                        px(18.),
                                        theme::hex(theme::INK_SECONDARY),
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(16.))
                            .child(self.icon_tile(
                                "empty-open-torrent",
                                "icons/file-plus.svg",
                                ".torrent",
                                theme::INK_PRIMARY,
                                cx.listener(|this, _, _, cx| this.pick_torrent_file(cx)),
                            ))
                            .child(self.icon_tile(
                                "empty-open-sources",
                                "icons/globe.svg",
                                "Sources",
                                theme::AZURE_BRIGHT,
                                cx.listener(|this, _, _, cx| this.open_sources(cx)),
                            ))
                            .child(self.icon_tile(
                                "empty-live-demo",
                                "icons/sparkles.svg",
                                "Demo",
                                theme::JADE_BRIGHT,
                                cx.listener(|this, _, _, cx| this.start_live_demo(cx)),
                            )),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .h(px(150.))
                    .child(velocity_wave_canvas(Vec::new(), true, accent)),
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
        let primary_path = t.primary_path.clone();
        let wave_accent = if completed {
            theme::JADE
        } else if paused {
            theme::INK_MUTED
        } else {
            theme::AZURE
        };

        let meta_short = match &t.parsed.resolution {
            Some(res) => format!("{res}  ·  {}", format_bytes(t.selected_bytes)),
            None => format_bytes(t.selected_bytes),
        };

        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .px(px(48.))
                    .pt(px(28.))
                    .pb(px(18.))
                    .flex()
                    .flex_col()
                    .gap(px(22.))
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .justify_between()
                            .gap_6()
                            .child(
                                div()
                                    .flex()
                                    .items_baseline()
                                    .gap(px(16.))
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
                                            .text_color(theme::hex(theme::INK_MUTED))
                                            .child(meta_short),
                                    ),
                            )
                            .child(if completed {
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(icon(
                                        "icons/check.svg",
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
                                    .text_3xl()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::hex(theme::AZURE_BRIGHT))
                                    .child(format_speed(t.speed_bps))
                            }),
                    )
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
                                    .gap(px(14.))
                                    .text_sm()
                                    .child(
                                        div()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme::hex(theme::INK_PRIMARY))
                                            .child(format!("{pct}%")),
                                    )
                                    .child(
                                        div()
                                            .text_color(theme::hex(theme::INK_MUTED))
                                            .child(format!(
                                                "{} {}",
                                                t.active_peers,
                                                if t.active_peers == 1 { "peer" } else { "peers" }
                                            )),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(10.))
                                    .child({
                                        let seq_id = id.clone();
                                        self.keycap_icon(
                                            "stage-seq",
                                            "icons/zap.svg",
                                            t.sequential,
                                            theme::AZURE,
                                            cx.listener(move |this, _, _, cx| {
                                                this.engine.toggle_sequential(&seq_id);
                                                cx.notify();
                                            }),
                                        )
                                    })
                                    .when(!completed, |row| {
                                        let pid = id.clone();
                                        row.child(self.keycap_icon(
                                            "stage-pause",
                                            if paused {
                                                "icons/play.svg"
                                            } else {
                                                "icons/pause.svg"
                                            },
                                            paused,
                                            theme::AZURE,
                                            cx.listener(move |this, _, _, cx| {
                                                this.engine.toggle_pause(&pid);
                                                cx.notify();
                                            }),
                                        ))
                                    })
                                    .child(self.keycap_icon(
                                        "stage-files",
                                        "icons/layers.svg",
                                        self.files_drawer_open,
                                        theme::AZURE,
                                        cx.listener(|this, _, _, cx| {
                                            this.files_drawer_open = !this.files_drawer_open;
                                            cx.notify();
                                        }),
                                    ))
                                    .when(completed || t.sequential, |row| {
                                        row.child(self.keycap_icon(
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
                                        self.keycap_icon(
                                            "stage-remove",
                                            "icons/trash.svg",
                                            false,
                                            theme::CORAL,
                                            cx.listener(move |this, _, _, cx| {
                                                this.engine.remove_torrent(&rm_id);
                                                this.files_drawer_open = false;
                                                cx.notify();
                                            }),
                                        )
                                    }),
                            ),
                    ),
            )
            .child(if self.files_drawer_open {
                let tid = id.clone();
                div()
                    .id("files-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(px(48.))
                    .py(px(8.))
                    .flex()
                    .flex_col()
                    .gap(px(6.))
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
                            .bg(theme::hex_alpha(theme::BG_GLASS, 0xCC))
                            .hover(|s| s.bg(theme::hex(theme::BG_ELEVATED)))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_3()
                                    .min_w_0()
                                    .child(icon(
                                        "icons/check.svg",
                                        px(14.),
                                        theme::hex(if f.selected {
                                            theme::JADE_BRIGHT
                                        } else {
                                            theme::INK_MUTED
                                        }),
                                    ))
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
                                    .text_color(theme::hex(theme::INK_MUTED))
                                    .child(format_bytes(f.length))
                                    .child(format!("{pct_f}%")),
                            )
                    }))
                    .into_any_element()
            } else {
                div()
                    .flex_1()
                    .min_h(px(140.))
                    .w_full()
                    .pt(px(12.))
                    .child(velocity_wave_canvas(
                        t.speed_history_bps.clone(),
                        completed || paused,
                        wave_accent,
                    ))
                    .into_any_element()
            })
            .child(self.render_queue_strip(cx))
    }

    fn render_queue_strip(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap(px(10.))
            .w_full()
            .h(px(58.))
            .px(px(36.))
            .bg(theme::hex_alpha(theme::BG_DEEP, 0xCC))
            .border_t_1()
            .border_color(theme::hex(theme::RULE))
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
                    .gap(px(10.))
                    .h(px(36.))
                    .px(px(14.))
                    .rounded(px(18.))
                    .bg(if is_focused {
                        linear_gradient(
                            180.0,
                            linear_color_stop(theme::hsla(theme::BG_KEY_TOP, 1.0), 0.0),
                            linear_color_stop(theme::hsla(theme::BG_KEY_BOT, 1.0), 1.0),
                        )
                    } else {
                        linear_gradient(
                            180.0,
                            linear_color_stop(theme::hsla(theme::BG_GLASS, 0.7), 0.0),
                            linear_color_stop(theme::hsla(theme::BG_DEEP, 0.7), 1.0),
                        )
                    })
                    .when(is_focused, |d| {
                        d.border_t_1()
                            .border_color(theme::hex_alpha(theme::SPECULAR, 0x18))
                            .shadow(theme::keycap_shadow())
                    })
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
                            .max_w(px(180.))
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
            .child(self.small_keycap_icon(
                "dock-add-file",
                "icons/plus.svg",
                false,
                theme::INK_SECONDARY,
                cx.listener(|this, _, _, cx| this.pick_torrent_file(cx)),
            ))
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
            .pt(px(90.))
            .bg(theme::hex_alpha(0x050608, 0xBA))
            .child(
                div()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .flex()
                    .flex_col()
                    .w(px(740.))
                    .max_h(px(600.))
                    .rounded(px(24.))
                    .bg(linear_gradient(
                        180.0,
                        linear_color_stop(theme::hsla(theme::BG_ELEVATED, 0.98), 0.0),
                        linear_color_stop(theme::hsla(theme::BG_DEEP, 0.99), 1.0),
                    ))
                    .border_t_1()
                    .border_color(theme::hex_alpha(theme::SPECULAR, 0x1C))
                    .shadow(theme::sheet_shadow())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(14.))
                            .px(px(24.))
                            .py(px(16.))
                            .border_b_1()
                            .border_color(theme::hex(theme::RULE))
                            .child(icon("icons/search.svg", px(20.), theme::hex(theme::AZURE)))
                            .child(div().flex_1().min_w_0().child(self.omni_input.clone()))
                            .child(self.small_keycap_icon(
                                "spot-paste",
                                "icons/magnet.svg",
                                false,
                                theme::INK_SECONDARY,
                                cx.listener(|this, _, _, cx| this.paste_from_clipboard(cx)),
                            ))
                            .child(self.small_keycap_icon(
                                "spot-file",
                                "icons/file-plus.svg",
                                false,
                                theme::INK_SECONDARY,
                                cx.listener(|this, _, _, cx| this.pick_torrent_file(cx)),
                            ))
                            .child(
                                div()
                                    .id("spot-go")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let v = this.omni_input.read(cx).value().to_string();
                                        this.handle_omni_submit(v, cx);
                                    }))
                                    .cursor_pointer()
                                    .h(px(36.))
                                    .px(px(18.))
                                    .flex()
                                    .items_center()
                                    .rounded(px(18.))
                                    .bg(linear_gradient(
                                        180.0,
                                        linear_color_stop(
                                            theme::hsla(theme::AZURE_BRIGHT, 1.0),
                                            0.0,
                                        ),
                                        linear_color_stop(theme::hsla(theme::AZURE, 1.0), 1.0),
                                    ))
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::hex(theme::BG_VOID))
                                    .child(if busy { "…" } else { "Go" }),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .px(px(24.))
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
                            .min_h(px(160.))
                            .max_h(px(400.))
                            .overflow_y_scroll()
                            .px(px(18.))
                            .pb(px(18.))
                            .child(if self.search_loading {
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .h(px(160.))
                                    .text_sm()
                                    .text_color(theme::hex(theme::AZURE))
                                    .child(format!("Searching \"{}\"…", self.search_query))
                                    .into_any_element()
                            } else if results.is_empty() {
                                div()
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .justify_center()
                                    .h(px(160.))
                                    .gap_3()
                                    .child(icon(
                                        "icons/globe.svg",
                                        px(26.),
                                        theme::hex(theme::INK_MUTED),
                                    ))
                                    .child(
                                        div()
                                            .id("spot-open-sources")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.open_sources(cx);
                                            }))
                                            .cursor_pointer()
                                            .text_xs()
                                            .text_color(theme::hex(theme::AZURE))
                                            .child("Sources"),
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
                                            .gap_4()
                                            .px(px(14.))
                                            .py(px(11.))
                                            .rounded(px(14.))
                                            .hover(|s| s.bg(theme::hex_alpha(theme::SPECULAR, 0x0C)))
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .gap(px(2.))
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
                                                            .child(sub),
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
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .text_color(theme::hex(seed_col))
                                                            .child(format!("{}", item.seeders)),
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
            .bg(theme::hex_alpha(0x050608, 0xBA))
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
                    .bg(linear_gradient(
                        180.0,
                        linear_color_stop(theme::hsla(theme::BG_ELEVATED, 0.98), 0.0),
                        linear_color_stop(theme::hsla(theme::BG_DEEP, 0.99), 1.0),
                    ))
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
                                        theme::hex(theme::AZURE),
                                    ))
                                    .child(
                                        div()
                                            .text_lg()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child("Sources"),
                                    ),
                            )
                            .child(self.small_keycap_icon(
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
                                    .border_color(theme::hex(theme::RULE))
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
                                                    .child(self.small_keycap_icon(
                                                        SharedString::from(format!("test-{id}")),
                                                        "icons/zap.svg",
                                                        testing,
                                                        theme::AZURE,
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
                                                                theme::hex(theme::BG_KEY_BOT)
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
                                                .gap(px(20.))
                                                .child(div().flex_1().min_w_0().child(f.url.clone()))
                                                .child(
                                                    div().flex_1().min_w_0().child(f.secret.clone()),
                                                )
                                                .child(div().w(px(160.)).child(f.proxy.clone())),
                                        )
                                    })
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
                                        180.0,
                                        linear_color_stop(
                                            theme::hsla(theme::JADE_BRIGHT, 1.0),
                                            0.0,
                                        ),
                                        linear_color_stop(theme::hsla(theme::JADE, 1.0), 1.0),
                                    ))
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::hex(theme::BG_VOID))
                                    .child(icon(
                                        "icons/check.svg",
                                        px(15.),
                                        theme::hex(theme::BG_VOID),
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
            .justify_end()
            .pt(px(88.))
            .pr(px(36.))
            .bg(theme::hex_alpha(0x050608, 0x99))
            .child(
                div()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .flex()
                    .flex_col()
                    .gap(px(24.))
                    .w(px(340.))
                    .h(px(270.))
                    .p(px(24.))
                    .rounded(px(24.))
                    .bg(linear_gradient(
                        180.0,
                        linear_color_stop(theme::hsla(theme::BG_ELEVATED, 0.98), 0.0),
                        linear_color_stop(theme::hsla(theme::BG_DEEP, 0.99), 1.0),
                    ))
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
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(if dl_only { "0 B Guard" } else { "Guard Off" }),
                                    ),
                            )
                            .child(self.small_keycap_icon(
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
                            .px(px(6.))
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
                                theme::AZURE_BRIGHT,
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
                                .font_weight(FontWeight::MEDIUM)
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
                            .mt_auto()
                            .h(px(42.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .gap_2()
                            .rounded(px(21.))
                            .bg(linear_gradient(
                                180.0,
                                linear_color_stop(theme::hsla(theme::JADE_BRIGHT, 1.0), 0.0),
                                linear_color_stop(theme::hsla(theme::JADE, 1.0), 1.0),
                            ))
                            .hover(|s| s.opacity(0.92))
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::hex(theme::BG_VOID))
                            .child(icon(
                                "icons/shield-check.svg",
                                px(16.),
                                theme::hex(theme::BG_VOID),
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
            .bg(theme::hex_alpha(0x050608, 0xC4))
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
                    .bg(linear_gradient(
                        180.0,
                        linear_color_stop(theme::hsla(theme::BG_ELEVATED, 0.98), 0.0),
                        linear_color_stop(theme::hsla(theme::BG_DEEP, 0.99), 1.0),
                    ))
                    .border_t_1()
                    .border_color(theme::hex_alpha(theme::SPECULAR, 0x1C))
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
                                    .gap_1()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .text_xl()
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
                                            .text_color(theme::hex(theme::INK_MUTED))
                                            .child(format_bytes(selected_bytes))
                                            .when_some(pf.seeders, |row, s| {
                                                row.child(format!("{s} seeders"))
                                            }),
                                    ),
                            )
                            .child(self.small_keycap_icon(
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
                                    .border_color(theme::hex(theme::RULE))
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
                            .child(self.keycap_icon(
                                "preflight-seq-toggle",
                                "icons/zap.svg",
                                pf.sequential,
                                theme::AZURE,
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
                                            180.0,
                                            linear_color_stop(
                                                theme::hsla(theme::JADE_BRIGHT, 1.0),
                                                0.0,
                                            ),
                                            linear_color_stop(theme::hsla(theme::JADE, 1.0), 1.0),
                                        )
                                    } else {
                                        linear_gradient(
                                            180.0,
                                            linear_color_stop(
                                                theme::hsla(theme::AMBER_BRIGHT, 1.0),
                                                0.0,
                                            ),
                                            linear_color_stop(theme::hsla(theme::AMBER, 1.0), 1.0),
                                        )
                                    })
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::hex(theme::BG_VOID))
                                    .child(icon(
                                        "icons/arrow-down.svg",
                                        px(16.),
                                        theme::hex(theme::BG_VOID),
                                    ))
                                    .child("Pull"),
                            ),
                    ),
            )
            .into_any_element()
    }

    pub fn render_whisper_footer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let save_dir = self.config.download_dir.clone();

        div()
            .flex()
            .items_center()
            .justify_between()
            .w_full()
            .h(px(46.))
            .px(px(36.))
            .bg(theme::hex(theme::BG_VOID))
            .border_t_1()
            .border_color(theme::hex(theme::RULE))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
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
                            .text_color(theme::hex(theme::INK_SECONDARY))
                            .child(format_speed(self.snapshot.total_speed_bps)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(self.speed_icon("spd-quiet", "icons/feather.svg", SpeedPreset::Quiet, cx))
                    .child(self.speed_icon("spd-balanced", "icons/gauge.svg", SpeedPreset::Balanced, cx))
                    .child(self.speed_icon("spd-max", "icons/flame.svg", SpeedPreset::Max, cx)),
            )
            .child(self.small_keycap_icon(
                "footer-open-folder",
                "icons/folder.svg",
                false,
                theme::INK_SECONDARY,
                cx.listener(move |this, _, _, cx| {
                    let _ = std::fs::create_dir_all(&save_dir);
                    this.open_path(&save_dir, cx);
                }),
            ))
    }

    pub fn render_toasts(&self) -> impl IntoElement {
        let Some(latest) = self.toasts.last() else {
            return div().into_any_element();
        };
        let accent = match latest.tone {
            ToastTone::Jade => theme::JADE_BRIGHT,
            ToastTone::Azure => theme::AZURE_BRIGHT,
            ToastTone::Amber => theme::AMBER_BRIGHT,
            ToastTone::Coral => theme::CORAL,
        };

        div()
            .absolute()
            .top(px(22.))
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .h(px(36.))
                    .px(px(16.))
                    .rounded(px(18.))
                    .bg(linear_gradient(
                        180.0,
                        linear_color_stop(theme::hsla(theme::BG_KEY_TOP, 0.96), 0.0),
                        linear_color_stop(theme::hsla(theme::BG_KEY_BOT, 0.98), 1.0),
                    ))
                    .border_t_1()
                    .border_color(theme::hex_alpha(theme::SPECULAR, 0x20))
                    .shadow(theme::sheet_shadow())
                    .child(
                        div()
                            .w(px(7.))
                            .h(px(7.))
                            .rounded(px(4.))
                            .bg(theme::hex(accent)),
                    )
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme::hex(theme::INK_PRIMARY))
                            .child(latest.message.clone()),
                    ),
            )
            .into_any_element()
    }

    fn keycap_icon(
        &self,
        id: impl Into<SharedString>,
        svg_path: &'static str,
        lit: bool,
        accent: u32,
        on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
    ) -> AnyElement {
        let deep = match accent {
            theme::JADE => theme::JADE_DEEP,
            theme::AZURE => theme::AZURE_DEEP,
            theme::AMBER => theme::AMBER_DEEP,
            _ => theme::BG_KEY_BOT,
        };
        let bright = match accent {
            theme::JADE => theme::JADE_BRIGHT,
            theme::AZURE => theme::AZURE_BRIGHT,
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
            .rounded(px(21.))
            .bg(if lit {
                linear_gradient(
                    180.0,
                    linear_color_stop(theme::hsla(accent, 0.34), 0.0),
                    linear_color_stop(theme::hsla(deep, 0.42), 1.0),
                )
            } else {
                linear_gradient(
                    180.0,
                    linear_color_stop(theme::hsla(theme::BG_KEY_TOP, 0.96), 0.0),
                    linear_color_stop(theme::hsla(theme::BG_KEY_BOT, 0.98), 1.0),
                )
            })
            .border_t_1()
            .border_color(theme::hex_alpha(
                theme::SPECULAR,
                if lit { 0x2A } else { 0x18 },
            ))
            .shadow(theme::keycap_shadow())
            .hover(|s| {
                s.bg(linear_gradient(
                    180.0,
                    linear_color_stop(theme::hsla(theme::BG_KEY_HOVER_TOP, 0.98), 0.0),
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

    fn small_keycap_icon(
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
            .rounded(px(17.))
            .bg(linear_gradient(
                180.0,
                linear_color_stop(theme::hsla(theme::BG_KEY_TOP, 0.92), 0.0),
                linear_color_stop(theme::hsla(theme::BG_KEY_BOT, 0.96), 1.0),
            ))
            .border_t_1()
            .border_color(theme::hex_alpha(theme::SPECULAR, 0x16))
            .shadow(theme::keycap_shadow())
            .hover(|s| {
                s.bg(linear_gradient(
                    180.0,
                    linear_color_stop(theme::hsla(theme::BG_KEY_HOVER_TOP, 0.98), 0.0),
                    linear_color_stop(theme::hsla(theme::BG_KEY_HOVER_BOT, 1.0), 1.0),
                ))
            })
            .child(icon(
                svg_path,
                px(16.),
                theme::hex(if lit { accent } else { theme::INK_SECONDARY }),
            ))
            .into_any_element()
    }

    fn icon_tile(
        &self,
        id: &'static str,
        svg_path: &'static str,
        label: &'static str,
        accent: u32,
        on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
    ) -> impl IntoElement {
        div()
            .id(id)
            .on_click(on_click)
            .cursor_pointer()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(10.))
            .w(px(104.))
            .h(px(86.))
            .rounded(px(20.))
            .bg(linear_gradient(
                180.0,
                linear_color_stop(theme::hsla(theme::BG_KEY_TOP, 0.92), 0.0),
                linear_color_stop(theme::hsla(theme::BG_KEY_BOT, 0.96), 1.0),
            ))
            .border_t_1()
            .border_color(theme::hex_alpha(theme::SPECULAR, 0x18))
            .shadow(theme::keycap_shadow())
            .hover(|s| {
                s.bg(linear_gradient(
                    180.0,
                    linear_color_stop(theme::hsla(theme::BG_KEY_HOVER_TOP, 0.98), 0.0),
                    linear_color_stop(theme::hsla(theme::BG_KEY_HOVER_BOT, 1.0), 1.0),
                ))
            })
            .child(icon(svg_path, px(22.), theme::hex(accent)))
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme::hex(theme::INK_SECONDARY))
                    .child(label),
            )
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
            .w(px(32.))
            .h(px(28.))
            .rounded(px(14.))
            .when(active, |el| {
                el.bg(linear_gradient(
                    180.0,
                    linear_color_stop(theme::hsla(theme::BG_KEY_TOP, 1.0), 0.0),
                    linear_color_stop(theme::hsla(theme::BG_KEY_BOT, 1.0), 1.0),
                ))
                .border_t_1()
                .border_color(theme::hex_alpha(theme::SPECULAR, 0x1C))
            })
            .child(icon(
                svg_path,
                px(15.),
                theme::hex(if active {
                    theme::INK_PRIMARY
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
