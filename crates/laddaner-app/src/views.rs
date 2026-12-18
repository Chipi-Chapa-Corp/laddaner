use gpui::prelude::*;
use gpui::{AnyElement, Context, FontWeight, MouseButton, SharedString, Window, div, px};
use laddaner_core::{
    SearchResult, SpeedPreset, TorrentSnapshot, TorrentStatus, format_bytes, format_eta,
    format_speed, parse_release,
};

use crate::app::{ActiveTab, LaddanerApp, SortOrder, ToastTone};
use crate::theme;

impl LaddanerApp {
    pub fn render_ambient_wash(&self, dl_only: bool) -> impl IntoElement {
        let accent = if dl_only { theme::EMERALD } else { theme::AMBER };
        div()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .h(px(140.))
            .flex()
            .flex_col()
            .child(div().w_full().h(px(2.)).bg(theme::hex(accent)))
            .child(div().w_full().h(px(26.)).bg(theme::hex_alpha(accent, 0x16)))
            .child(div().w_full().h(px(40.)).bg(theme::hex_alpha(accent, 0x0B)))
            .child(div().w_full().h(px(72.)).bg(theme::hex_alpha(accent, 0x04)))
    }

    pub fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let dl_only = self.config.protection.download_only;
        let out_bytes = self.snapshot.boundary.outbound_piece_payload_bytes
            + self.snapshot.boundary.outbound_extended_payload_bytes;
        let active_count = self.snapshot.torrents.len();
        let enabled_sources = self.config.sources.iter().filter(|s| s.enabled).count();
        let accent = if dl_only { theme::EMERALD } else { theme::AMBER };
        let accent_bright = if dl_only {
            theme::EMERALD_BRIGHT
        } else {
            theme::AMBER_BRIGHT
        };

        div()
            .flex()
            .items_center()
            .justify_between()
            .w_full()
            .h(px(84.))
            .px(px(44.))
            .pt(px(8.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(40.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2p5()
                            .child(
                                div()
                                    .w(px(10.))
                                    .h(px(10.))
                                    .rounded(px(5.))
                                    .bg(theme::hex(accent_bright))
                                    .shadow(theme::glow_shadow(accent, 0.75, px(14.))),
                            )
                            .child(
                                div()
                                    .text_lg()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::hex(theme::TEXT_PRIMARY))
                                    .child("laddaner"),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(28.))
                            .child(self.nav_link(
                                "nav-shelf",
                                if active_count > 0 {
                                    format!("Shelf  {active_count}")
                                } else {
                                    "Shelf".to_string()
                                },
                                ActiveTab::Shelf,
                                accent_bright,
                                cx,
                            ))
                            .child(self.nav_link(
                                "nav-discover",
                                "Discover".to_string(),
                                ActiveTab::Discover,
                                accent_bright,
                                cx,
                            ))
                            .child(self.nav_link(
                                "nav-sources",
                                format!("Sources  {enabled_sources}"),
                                ActiveTab::Sources,
                                accent_bright,
                                cx,
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(24.))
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
                                            .text_base()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme::hex(theme::TEXT_PRIMARY))
                                            .child(if dl_only {
                                                "Download-Only"
                                            } else {
                                                "Standard Mode"
                                            }),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme::hex(accent_bright))
                                            .child(if dl_only {
                                                format!("{} uploaded", format_bytes(out_bytes))
                                            } else {
                                                "Upload guard off".to_string()
                                            }),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .w(px(78.))
                                    .h(px(40.))
                                    .p(px(5.))
                                    .rounded(px(20.))
                                    .bg(if dl_only {
                                        theme::hex(theme::EMERALD)
                                    } else {
                                        theme::hex(theme::BG_TRACK_OFF)
                                    })
                                    .shadow(theme::glow_shadow(
                                        accent,
                                        if dl_only { 0.42 } else { 0.25 },
                                        px(22.),
                                    ))
                                    .justify_end()
                                    .when(!dl_only, |el| el.justify_start())
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .w(px(30.))
                                            .h(px(30.))
                                            .rounded(px(15.))
                                            .bg(theme::hex(theme::TEXT_PRIMARY))
                                            .child(
                                                div()
                                                    .w(px(8.))
                                                    .h(px(8.))
                                                    .rounded(px(4.))
                                                    .bg(theme::hex(accent)),
                                            ),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .id("shield-drawer-btn")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.shield_open = !this.shield_open;
                                cx.notify();
                            }))
                            .cursor_pointer()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if self.self_test_report.as_ref().is_some_and(|r| r.passed) {
                                theme::hex(theme::EMERALD_BRIGHT)
                            } else if self.shield_open {
                                theme::hex(theme::TEXT_PRIMARY)
                            } else {
                                theme::hex(theme::TEXT_MUTED)
                            })
                            .hover(|s| s.text_color(theme::hex(theme::TEXT_PRIMARY)))
                            .child(if self.self_test_report.as_ref().is_some_and(|r| r.passed) {
                                "Verified ✓"
                            } else {
                                "Proof"
                            }),
                    ),
            )
    }

    fn nav_link(
        &self,
        id: &'static str,
        label: String,
        target: ActiveTab,
        accent: u32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let active = self.tab == target;
        div()
            .id(id)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.tab = target;
                cx.notify();
            }))
            .cursor_pointer()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(6.))
            .pt(px(6.))
            .child(
                div()
                    .text_sm()
                    .font_weight(if active {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::MEDIUM
                    })
                    .text_color(if active {
                        theme::hex(theme::TEXT_PRIMARY)
                    } else {
                        theme::hex(theme::TEXT_MUTED)
                    })
                    .hover(|s| s.text_color(theme::hex(theme::TEXT_PRIMARY)))
                    .child(label),
            )
            .child(
                div()
                    .w(px(18.))
                    .h(px(2.))
                    .rounded(px(1.))
                    .bg(if active {
                        theme::hex(accent)
                    } else {
                        theme::hex_alpha(accent, 0x00)
                    }),
            )
    }

    pub fn render_omni_bar(
        &self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let busy = self.search_loading || self.preflight_loading;

        div()
            .w_full()
            .px(px(44.))
            .pt(px(8.))
            .pb(px(18.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(20.))
                    .w_full()
                    .pb(px(10.))
                    .border_b_1()
                    .border_color(theme::hex(theme::HAIRLINE_STRONG))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(self.omni_input.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(20.))
                            .child(
                                div()
                                    .id("omni-paste-btn")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.paste_from_clipboard(cx);
                                    }))
                                    .cursor_pointer()
                                    .text_sm()
                                    .text_color(theme::hex(theme::TEXT_MUTED))
                                    .hover(|s| s.text_color(theme::hex(theme::TEXT_PRIMARY)))
                                    .child("Paste"),
                            )
                            .child(
                                div()
                                    .id("omni-file-btn")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.pick_torrent_file(cx);
                                    }))
                                    .cursor_pointer()
                                    .text_sm()
                                    .text_color(theme::hex(theme::TEXT_SECONDARY))
                                    .hover(|s| s.text_color(theme::hex(theme::TEXT_PRIMARY)))
                                    .child("Open .torrent"),
                            )
                            .child(
                                div()
                                    .id("omni-go-btn")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let value = this.omni_input.read(cx).value().to_string();
                                        this.handle_omni_submit(value, cx);
                                    }))
                                    .cursor_pointer()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::hex(theme::CYAN))
                                    .hover(|s| s.text_color(theme::hex(theme::CYAN_SOFT)))
                                    .child(if busy { "Working…" } else { "Go →" }),
                            ),
                    ),
            )
    }

    pub fn render_shelf(&self, cx: &mut Context<Self>) -> impl IntoElement {
        if self.snapshot.torrents.is_empty() {
            let dl_only = self.config.protection.download_only;
            return div()
                .flex()
                .flex_col()
                .items_start()
                .justify_center()
                .w_full()
                .pt(px(110.))
                .gap(px(28.))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(10.))
                        .child(
                            div()
                                .text_3xl()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme::hex(theme::TEXT_PRIMARY))
                                .child("Quiet shelf."),
                        )
                        .child(
                            div()
                                .text_base()
                                .text_color(theme::hex(theme::TEXT_SECONDARY))
                                .child(if dl_only {
                                    "Zero-upload boundary is armed. Search RuTracker & NNM-Club, paste a magnet, or drop a .torrent."
                                } else {
                                    "Standard mode active. Flip Download-Only above anytime to lock 0 B uploads."
                                }),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(32.))
                        .child(
                            div()
                                .id("empty-open-torrent")
                                .on_click(cx.listener(|this, _, _, cx| this.pick_torrent_file(cx)))
                                .cursor_pointer()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme::hex(theme::TEXT_PRIMARY))
                                .hover(|s| s.text_color(theme::hex(theme::CYAN)))
                                .child("Open .torrent  →"),
                        )
                        .child(
                            div()
                                .id("empty-open-discover")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.tab = ActiveTab::Discover;
                                    cx.notify();
                                }))
                                .cursor_pointer()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme::hex(theme::TEXT_SECONDARY))
                                .hover(|s| s.text_color(theme::hex(theme::TEXT_PRIMARY)))
                                .child("Discover on RuTracker & NNM-Club  →"),
                        )
                        .child(
                            div()
                                .id("empty-live-demo")
                                .on_click(cx.listener(|this, _, _, cx| this.start_live_demo(cx)))
                                .cursor_pointer()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme::hex(theme::EMERALD_BRIGHT))
                                .hover(|s| s.opacity(0.8))
                                .child("Run live 0-byte demo  →"),
                        ),
                )
                .into_any_element();
        }

        div()
            .flex()
            .flex_col()
            .w_full()
            .pt(px(8.))
            .children(
                self.snapshot
                    .torrents
                    .iter()
                    .map(|t| self.render_torrent_band(t, cx)),
            )
            .into_any_element()
    }

    fn render_torrent_band(&self, t: &TorrentSnapshot, cx: &mut Context<Self>) -> AnyElement {
        let id = t.id.clone();
        let files_open = self.expanded_files.contains(&t.id);
        let pct = (t.progress * 100.0).round() as u32;
        let remaining = t.selected_bytes.saturating_sub(t.downloaded_bytes);
        let completed = t.status == TorrentStatus::Completed;
        let paused = t.status == TorrentStatus::Paused;
        let primary_path = t.primary_path.clone();

        let mut meta_parts: Vec<String> = Vec::new();
        if let Some(res) = &t.parsed.resolution {
            meta_parts.push(res.clone());
        }
        for badge in t.parsed.badges.iter().take(2) {
            meta_parts.push(badge.clone());
        }
        meta_parts.push(format_bytes(t.selected_bytes));
        let meta_line = meta_parts.join("  ·  ");

        div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .w_full()
            .py(px(26.))
            .border_b_1()
            .border_color(theme::hex(theme::HAIRLINE))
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
                                    .text_2xl()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::hex(theme::TEXT_PRIMARY))
                                    .truncate()
                                    .child(t.parsed.clean_title.clone()),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme::hex(theme::TEXT_MUTED))
                                    .child(meta_line),
                            ),
                    )
                    .child(if completed {
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .w(px(8.))
                                    .h(px(8.))
                                    .rounded(px(4.))
                                    .bg(theme::hex(theme::EMERALD_BRIGHT))
                                    .shadow(theme::glow_shadow(theme::EMERALD, 0.7, px(10.))),
                            )
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::hex(theme::EMERALD_BRIGHT))
                                    .child("Ready"),
                            )
                    } else if paused {
                        div()
                            .text_base()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme::hex(theme::TEXT_MUTED))
                            .child("Paused")
                    } else {
                        div()
                            .flex()
                            .items_baseline()
                            .gap_3()
                            .child(
                                div()
                                    .text_2xl()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::hex(theme::CYAN))
                                    .child(format_speed(t.speed_bps)),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme::hex(theme::TEXT_MUTED))
                                    .child(format_eta(remaining, t.speed_bps)),
                            )
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_end()
                    .gap(px(4.))
                    .w_full()
                    .h(px(28.))
                    .children(t.ribbon.iter().enumerate().map(|(i, &state)| {
                        let (bar_h, color) = match state {
                            3 => (
                                if completed { px(14.) } else { px(18.) },
                                if completed {
                                    theme::hex(theme::EMERALD)
                                } else {
                                    theme::hex(theme::CYAN)
                                },
                            ),
                            2 => {
                                let wave = if i % 2 == 0 { px(28.) } else { px(23.) };
                                (wave, theme::hex(theme::EMERALD_BRIGHT))
                            }
                            1 => (px(6.), theme::hex(theme::HAIRLINE_STRONG)),
                            _ => (px(3.), theme::hex(theme::HAIRLINE)),
                        };
                        div()
                            .flex_1()
                            .h(bar_h)
                            .rounded(px(2.))
                            .bg(color)
                    })),
            )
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
                            .gap_3()
                            .text_xs()
                            .text_color(theme::hex(theme::TEXT_SECONDARY))
                            .child(format!("{pct}%"))
                            .child(
                                div()
                                    .text_color(theme::hex(theme::TEXT_MUTED))
                                    .child(format!(
                                        "{} / {}",
                                        format_bytes(t.downloaded_bytes),
                                        format_bytes(t.selected_bytes)
                                    )),
                            )
                            .child(
                                div()
                                    .text_color(theme::hex(theme::TEXT_MUTED))
                                    .child(t.status_detail.clone()),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(20.))
                            .child({
                                let seq_id = id.clone();
                                let is_seq = t.sequential;
                                div()
                                    .id(SharedString::from(format!("seq-{id}")))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.engine.toggle_sequential(&seq_id);
                                        cx.notify();
                                    }))
                                    .cursor_pointer()
                                    .text_xs()
                                    .font_weight(if is_seq {
                                        FontWeight::SEMIBOLD
                                    } else {
                                        FontWeight::MEDIUM
                                    })
                                    .text_color(if is_seq {
                                        theme::hex(theme::CYAN)
                                    } else {
                                        theme::hex(theme::TEXT_MUTED)
                                    })
                                    .hover(|s| s.text_color(theme::hex(theme::TEXT_PRIMARY)))
                                    .child("Sequential")
                            })
                            .when(!completed, |row| {
                                let pause_id = id.clone();
                                row.child(
                                    div()
                                        .id(SharedString::from(format!("pause-{id}")))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.engine.toggle_pause(&pause_id);
                                            cx.notify();
                                        }))
                                        .cursor_pointer()
                                        .text_xs()
                                        .text_color(theme::hex(theme::TEXT_SECONDARY))
                                        .hover(|s| s.text_color(theme::hex(theme::TEXT_PRIMARY)))
                                        .child(if paused { "Resume" } else { "Pause" }),
                                )
                            })
                            .child({
                                let files_id = id.clone();
                                div()
                                    .id(SharedString::from(format!("files-{id}")))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.toggle_expanded_files(&files_id, cx);
                                    }))
                                    .cursor_pointer()
                                    .text_xs()
                                    .text_color(if files_open {
                                        theme::hex(theme::TEXT_PRIMARY)
                                    } else {
                                        theme::hex(theme::TEXT_SECONDARY)
                                    })
                                    .hover(|s| s.text_color(theme::hex(theme::TEXT_PRIMARY)))
                                    .child(format!("Files ({})", t.files.len()))
                            })
                            .when(completed || t.sequential, |row| {
                                row.child(
                                    div()
                                        .id(SharedString::from(format!("open-{id}")))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.open_path(&primary_path, cx);
                                        }))
                                        .cursor_pointer()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme::hex(theme::EMERALD_BRIGHT))
                                        .hover(|s| s.opacity(0.8))
                                        .child("Open ↗"),
                                )
                            })
                            .child({
                                let rm_id = id.clone();
                                div()
                                    .id(SharedString::from(format!("rm-{id}")))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.engine.remove_torrent(&rm_id);
                                        cx.notify();
                                    }))
                                    .cursor_pointer()
                                    .text_xs()
                                    .text_color(theme::hex(theme::TEXT_MUTED))
                                    .hover(|s| s.text_color(theme::hex(theme::ROSE_BRIGHT)))
                                    .child("Remove")
                            }),
                    ),
            )
            .when(files_open, |band| {
                let tid = id.clone();
                band.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .pt(px(14.))
                        .pl(px(16.))
                        .border_l_2()
                        .border_color(theme::hex(theme::HAIRLINE_STRONG))
                        .children(t.files.iter().map(|f| {
                            let f_idx = f.index;
                            let tid_inner = tid.clone();
                            let pct_f = (f.progress * 100.0).round() as u32;
                            div()
                                .id(SharedString::from(format!("tfile-{tid}-{f_idx}")))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.engine.toggle_file_selection(&tid_inner, f_idx);
                                    cx.notify();
                                }))
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .justify_between()
                                .py(px(4.))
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
                                                    theme::hex(theme::EMERALD_BRIGHT)
                                                } else {
                                                    theme::hex(theme::HAIRLINE_STRONG)
                                                }),
                                        )
                                        .child(
                                            div()
                                                .text_sm()
                                                .text_color(if f.selected {
                                                    theme::hex(theme::TEXT_PRIMARY)
                                                } else {
                                                    theme::hex(theme::TEXT_MUTED)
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
                                        .text_color(theme::hex(theme::TEXT_MUTED))
                                        .child(format_bytes(f.length))
                                        .child(format!("{pct_f}%")),
                                )
                        })),
                )
            })
            .into_any_element()
    }

    pub fn render_discover(&self, cx: &mut Context<Self>) -> impl IntoElement {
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

        div()
            .flex()
            .flex_col()
            .gap(px(20.))
            .w_full()
            .pt(px(8.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(22.))
                            .child(self.filter_link("src-all", "All", None, cx))
                            .children(self.config.sources.iter().filter(|s| s.enabled).map(|s| {
                                self.filter_link(
                                    SharedString::from(format!("src-{}", s.id)),
                                    s.name.clone(),
                                    Some(s.id.clone()),
                                    cx,
                                )
                            })),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(18.))
                            .child(self.sort_link("sort-seeders", "Seeders", SortOrder::Seeders, cx))
                            .child(self.sort_link("sort-size", "Size", SortOrder::Size, cx)),
                    ),
            )
            .when_some(self.search_response.as_ref(), |col, resp| {
                let issues: Vec<_> = resp
                    .outcomes
                    .iter()
                    .filter(|o| o.error.is_some())
                    .collect();
                if issues.is_empty() {
                    return col;
                }
                col.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(24.))
                        .children(issues.into_iter().map(|o| {
                            let err = o.error.clone().unwrap_or_default();
                            div()
                                .id(SharedString::from(format!("issue-{}", o.source_id)))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.tab = ActiveTab::Sources;
                                    cx.notify();
                                }))
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .gap_2()
                                .text_xs()
                                .text_color(theme::hex(theme::AMBER_BRIGHT))
                                .child(
                                    div()
                                        .w(px(6.))
                                        .h(px(6.))
                                        .rounded(px(3.))
                                        .bg(theme::hex(theme::AMBER)),
                                )
                                .child(format!("{} · {err} →", o.source_name))
                        })),
                )
            })
            .child(if self.search_loading {
                div()
                    .pt(px(80.))
                    .text_base()
                    .text_color(theme::hex(theme::CYAN))
                    .child(format!("Searching connected sources for \"{}\"…", self.search_query))
                    .into_any_element()
            } else if results.is_empty() {
                div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .pt(px(84.))
                    .gap(px(14.))
                    .child(
                        div()
                            .text_2xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::hex(theme::TEXT_PRIMARY))
                            .child(if self.search_query.is_empty() {
                                "Search RuTracker, NNM-Club, or Torznab above."
                            } else {
                                "No matching releases."
                            }),
                    )
                    .child(
                        div()
                            .id("discover-setup-sources")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.tab = ActiveTab::Sources;
                                cx.notify();
                            }))
                            .cursor_pointer()
                            .text_sm()
                            .text_color(theme::hex(theme::CYAN))
                            .hover(|s| s.text_color(theme::hex(theme::CYAN_SOFT)))
                            .child("Configure source cookies or Prowlarr  →"),
                    )
                    .into_any_element()
            } else {
                div()
                    .flex()
                    .flex_col()
                    .children(results.into_iter().enumerate().map(|(i, item)| {
                        let item_for_click = item.clone();
                        let seed_color = if item.seeders >= 10 {
                            theme::EMERALD_BRIGHT
                        } else if item.seeders > 0 {
                            theme::AMBER_BRIGHT
                        } else {
                            theme::TEXT_MUTED
                        };
                        let mut tags: Vec<String> = Vec::new();
                        if let Some(res) = &item.parsed.resolution {
                            tags.push(res.clone());
                        }
                        for b in item.parsed.badges.iter().take(2) {
                            tags.push(b.clone());
                        }
                        tags.push(item.source_name.clone());
                        let subtitle = tags.join("  ·  ");

                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_6()
                            .py(px(18.))
                            .border_b_1()
                            .border_color(theme::hex(theme::HAIRLINE))
                            .hover(|s| s.bg(theme::hex_alpha(theme::BG_LIFT, 0x70)))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .min_w_0()
                                    .flex_1()
                                    .child(
                                        div()
                                            .text_base()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme::hex(theme::TEXT_PRIMARY))
                                            .truncate()
                                            .child(item.parsed.clean_title.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme::hex(theme::TEXT_MUTED))
                                            .child(subtitle),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(28.))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .w(px(7.))
                                                    .h(px(7.))
                                                    .rounded(px(4.))
                                                    .bg(theme::hex(seed_color)),
                                            )
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(theme::hex(seed_color))
                                                    .child(format!("{}", item.seeders)),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(theme::hex(theme::TEXT_SECONDARY))
                                            .child(format_bytes(item.size_bytes)),
                                    )
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("pull-res-{i}")))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.inspect_search_result(item_for_click.clone(), cx);
                                            }))
                                            .cursor_pointer()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme::hex(theme::EMERALD_BRIGHT))
                                            .hover(|s| s.opacity(0.78))
                                            .child("Pull →"),
                                    ),
                            )
                    }))
                    .into_any_element()
            })
    }

    pub fn render_sources(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let cfg_path_open = self.config_path.clone();
        let save_dir_display = self.config.download_dir.display().to_string();
        let p = &self.config.protection;

        let guards: [(&str, bool); 8] = [
            ("Wire allowlist", p.wire_allowlist && p.download_only),
            ("0 B piece out", p.download_only),
            ("No DHT", p.disable_dht),
            ("No PEX", p.disable_pex),
            ("No uTP", p.disable_utp),
            ("No listen port", p.disable_incoming_port),
            ("Stripped handshake", p.strip_handshake_reserved),
            ("Random peer_id", p.randomize_peer_id),
        ];

        div()
            .flex()
            .flex_col()
            .w_full()
            .pt(px(8.))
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
                    .gap(px(14.))
                    .py(px(24.))
                    .border_b_1()
                    .border_color(theme::hex(theme::HAIRLINE))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_baseline()
                                    .gap(px(14.))
                                    .child(
                                        div()
                                            .text_lg()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(if src.enabled {
                                                theme::hex(theme::TEXT_PRIMARY)
                                            } else {
                                                theme::hex(theme::TEXT_MUTED)
                                            })
                                            .child(src.name.clone()),
                                    )
                                    .when_some(test_status, |row, res| match res {
                                        Ok(msg) => row.child(
                                            div()
                                                .text_xs()
                                                .text_color(theme::hex(theme::EMERALD_BRIGHT))
                                                .child(msg),
                                        ),
                                        Err(err) => row.child(
                                            div()
                                                .text_xs()
                                                .text_color(theme::hex(theme::AMBER_BRIGHT))
                                                .child(err),
                                        ),
                                    }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(22.))
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("test-{id}")))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.test_source(id_test.clone(), cx);
                                            }))
                                            .cursor_pointer()
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme::hex(theme::CYAN))
                                            .hover(|s| s.text_color(theme::hex(theme::CYAN_SOFT)))
                                            .child(if testing { "Testing…" } else { "Test" }),
                                    )
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("toggle-src-{id}")))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.toggle_source_enabled(&id_toggle, cx);
                                            }))
                                            .cursor_pointer()
                                            .flex()
                                            .items_center()
                                            .w(px(40.))
                                            .h(px(22.))
                                            .p(px(3.))
                                            .rounded(px(11.))
                                            .bg(if src.enabled {
                                                theme::hex(theme::EMERALD)
                                            } else {
                                                theme::hex(theme::BG_TRACK_OFF)
                                            })
                                            .justify_end()
                                            .when(!src.enabled, |el| el.justify_start())
                                            .child(
                                                div()
                                                    .w(px(16.))
                                                    .h(px(16.))
                                                    .rounded(px(8.))
                                                    .bg(theme::hex(theme::TEXT_PRIMARY)),
                                            ),
                                    ),
                            ),
                    )
                    .when_some(fields, |row, f| {
                        row.child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(28.))
                                .child(div().flex_1().min_w_0().child(f.url.clone()))
                                .child(div().flex_1().min_w_0().child(f.secret.clone()))
                                .child(div().w(px(210.)).child(f.proxy.clone())),
                        )
                    })
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .py(px(26.))
                    .border_b_1()
                    .border_color(theme::hex(theme::HAIRLINE))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(28.))
                            .child(
                                div()
                                    .id("pick-save-folder")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.pick_download_folder(cx);
                                    }))
                                    .cursor_pointer()
                                    .text_sm()
                                    .text_color(theme::hex(theme::TEXT_PRIMARY))
                                    .hover(|s| s.text_color(theme::hex(theme::CYAN)))
                                    .child(format!("Save to  {save_dir_display}")),
                            )
                            .child(
                                div()
                                    .id("open-config-toml")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.open_path(&cfg_path_open, cx);
                                    }))
                                    .cursor_pointer()
                                    .text_sm()
                                    .text_color(theme::hex(theme::TEXT_MUTED))
                                    .hover(|s| s.text_color(theme::hex(theme::TEXT_PRIMARY)))
                                    .child("config.toml ↗"),
                            ),
                    )
                    .child(
                        div()
                            .id("save-sources-btn")
                            .on_click(cx.listener(|this, _, _, cx| this.save_sources(cx)))
                            .cursor_pointer()
                            .px(px(22.))
                            .h(px(38.))
                            .flex()
                            .items_center()
                            .rounded(px(19.))
                            .bg(theme::hex(theme::EMERALD))
                            .hover(|s| s.opacity(0.9))
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::hex(theme::BG_CANVAS))
                            .child("Save"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_x(px(24.))
                    .gap_y(px(10.))
                    .pt(px(22.))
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
                                        theme::hex(theme::EMERALD_BRIGHT)
                                    } else {
                                        theme::hex(theme::AMBER_BRIGHT)
                                    }),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(if active {
                                        theme::hex(theme::TEXT_SECONDARY)
                                    } else {
                                        theme::hex(theme::AMBER_BRIGHT)
                                    })
                                    .child(name),
                            )
                    })),
            )
    }

    pub fn render_preflight_modal(&self, cx: &mut Context<Self>) -> impl IntoElement {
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
            .bg(theme::hex_alpha(0x040609, 0xCC))
            .child(
                div()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .flex()
                    .flex_col()
                    .gap(px(22.))
                    .w(px(640.))
                    .max_h(px(600.))
                    .p(px(32.))
                    .rounded(px(22.))
                    .bg(theme::hex(theme::BG_SHEET))
                    .shadow(theme::soft_shadow())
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
                                            .text_color(theme::hex(theme::TEXT_SECONDARY))
                                            .child(format_bytes(selected_bytes))
                                            .when_some(pf.seeders, |row, s| {
                                                row.child(format!("{s} seeders"))
                                            })
                                            .when(pf.scraping, |row| row.child("checking seeders…"))
                                            .when(junk_skipped > 0, |row| {
                                                row.child(
                                                    div()
                                                        .text_color(theme::hex(theme::EMERALD_BRIGHT))
                                                        .child(format!("{junk_skipped} junk skipped")),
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
                                    .text_lg()
                                    .text_color(theme::hex(theme::TEXT_MUTED))
                                    .hover(|s| s.text_color(theme::hex(theme::TEXT_PRIMARY)))
                                    .child("×"),
                            ),
                    )
                    .child(
                        div()
                            .id("preflight-file-list")
                            .flex_1()
                            .min_h(px(140.))
                            .max_h(px(310.))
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
                                    .border_color(theme::hex(theme::HAIRLINE))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_3()
                                            .min_w_0()
                                            .child(
                                                div()
                                                    .w(px(9.))
                                                    .h(px(9.))
                                                    .rounded(px(5.))
                                                    .bg(if selected {
                                                        theme::hex(theme::EMERALD_BRIGHT)
                                                    } else {
                                                        theme::hex(theme::HAIRLINE_STRONG)
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .text_color(if selected {
                                                        theme::hex(theme::TEXT_PRIMARY)
                                                    } else {
                                                        theme::hex(theme::TEXT_MUTED)
                                                    })
                                                    .truncate()
                                                    .child(f.display_path.clone()),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme::hex(theme::TEXT_MUTED))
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
                                    .text_sm()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(if pf.sequential {
                                        theme::hex(theme::CYAN)
                                    } else {
                                        theme::hex(theme::TEXT_MUTED)
                                    })
                                    .child(if pf.sequential {
                                        "● Sequential stream-ready"
                                    } else {
                                        "○ Sequential off"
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
                                    .px(px(24.))
                                    .flex()
                                    .items_center()
                                    .rounded(px(21.))
                                    .bg(if dl_only {
                                        theme::hex(theme::EMERALD)
                                    } else {
                                        theme::hex(theme::AMBER)
                                    })
                                    .hover(|s| s.opacity(0.92))
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::hex(theme::BG_CANVAS))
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

    pub fn render_shield_drawer(&self, cx: &mut Context<Self>) -> impl IntoElement {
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
            .pt(px(86.))
            .pr(px(44.))
            .bg(theme::hex_alpha(0x040609, 0x99))
            .child(
                div()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .flex()
                    .flex_col()
                    .gap(px(24.))
                    .w(px(380.))
                    .h(px(440.))
                    .p(px(28.))
                    .rounded(px(22.))
                    .bg(theme::hex(theme::BG_SHEET))
                    .shadow(theme::soft_shadow())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(if dl_only {
                                        theme::hex(theme::EMERALD_BRIGHT)
                                    } else {
                                        theme::hex(theme::AMBER_BRIGHT)
                                    })
                                    .child(if dl_only {
                                        "Zero-Upload Boundary"
                                    } else {
                                        "Boundary Relaxed"
                                    }),
                            )
                            .child(
                                div()
                                    .id("shield-close")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.shield_open = false;
                                        cx.notify();
                                    }))
                                    .cursor_pointer()
                                    .text_lg()
                                    .text_color(theme::hex(theme::TEXT_MUTED))
                                    .hover(|s| s.text_color(theme::hex(theme::TEXT_PRIMARY)))
                                    .child("×"),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .pb(px(18.))
                            .border_b_1()
                            .border_color(theme::hex(theme::HAIRLINE))
                            .child(self.editorial_stat(
                                format_bytes(b.outbound_piece_payload_bytes),
                                "Piece out",
                                if b.outbound_piece_payload_bytes == 0 {
                                    theme::EMERALD_BRIGHT
                                } else {
                                    theme::AMBER_BRIGHT
                                },
                            ))
                            .child(self.editorial_stat(
                                format_bytes(b.outbound_extended_payload_bytes),
                                "Metadata out",
                                if b.outbound_extended_payload_bytes == 0 {
                                    theme::EMERALD_BRIGHT
                                } else {
                                    theme::AMBER_BRIGHT
                                },
                            ))
                            .child(self.editorial_stat(
                                format_bytes(b.download_piece_payload_bytes),
                                "Verified in",
                                theme::CYAN,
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
                                (b.blocked_unchoke_messages + b.blocked_extended_or_unknown_messages).to_string(),
                            ))
                            .child(self.kv_row("Opaque streams rejected", b.opaque_connections_blocked.to_string()))
                            .child(self.kv_row("Handshakes / rotated", format!("{} / {}", b.peer_handshakes, b.idle_peers_rotated))),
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
                                    theme::hex(theme::EMERALD_BRIGHT)
                                } else {
                                    theme::hex(theme::ROSE_BRIGHT)
                                })
                                .child(
                                    div()
                                        .w(px(7.))
                                        .h(px(7.))
                                        .rounded(px(4.))
                                        .bg(if rep.passed {
                                            theme::hex(theme::EMERALD_BRIGHT)
                                        } else {
                                            theme::hex(theme::ROSE_BRIGHT)
                                        }),
                                )
                                .child(format!(
                                    "{} · {} verified · {} B out · {}ms",
                                    if rep.passed { "Passed" } else { "Failed" },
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
                            .bg(theme::hex(theme::EMERALD))
                            .hover(|s| s.opacity(0.92))
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::hex(theme::BG_CANVAS))
                            .child(if self.self_test_running {
                                "Verifying loopback…"
                            } else {
                                "Run 0-Byte Loopback Proof"
                            }),
                    ),
            )
    }

    pub fn render_footer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let max_hist = self
            .snapshot
            .speed_history_bps
            .iter()
            .copied()
            .fold(1024.0f64, f64::max);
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
            .border_t_1()
            .border_color(theme::hex(theme::HAIRLINE))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(14.))
                    .child(
                        div()
                            .flex()
                            .items_end()
                            .gap(px(2.))
                            .h(px(16.))
                            .children(self.snapshot.speed_history_bps.iter().map(|&v| {
                                let ratio = (v / max_hist).clamp(0.14, 1.0) as f32;
                                div()
                                    .w(px(2.5))
                                    .h(px(16. * ratio))
                                    .rounded(px(1.5))
                                    .bg(if v > 1.0 {
                                        theme::hex(theme::CYAN)
                                    } else {
                                        theme::hex(theme::HAIRLINE_STRONG)
                                    })
                            })),
                    )
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::hex(theme::TEXT_PRIMARY))
                            .child(format_speed(self.snapshot.total_speed_bps)),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme::hex(theme::TEXT_MUTED))
                            .child(format!("{peers} {}", if peers == 1 { "peer" } else { "peers" })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(18.))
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
                    .text_xs()
                    .text_color(theme::hex(theme::TEXT_MUTED))
                    .hover(|s| s.text_color(theme::hex(theme::TEXT_PRIMARY)))
                    .child(format!("↗ {save_label}")),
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
                    ToastTone::Emerald => theme::EMERALD_BRIGHT,
                    ToastTone::Cyan => theme::CYAN,
                    ToastTone::Amber => theme::AMBER_BRIGHT,
                    ToastTone::Rose => theme::ROSE_BRIGHT,
                };
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .px(px(18.))
                    .py(px(12.))
                    .rounded(px(14.))
                    .bg(theme::hex(theme::BG_SHEET))
                    .shadow(theme::soft_shadow())
                    .child(
                        div()
                            .w(px(3.))
                            .h(px(16.))
                            .rounded(px(2.))
                            .bg(theme::hex(accent)),
                    )
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme::hex(theme::TEXT_PRIMARY))
                            .child(t.message.clone()),
                    )
            }))
    }

    fn filter_link(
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
                theme::hex(theme::TEXT_PRIMARY)
            } else {
                theme::hex(theme::TEXT_MUTED)
            })
            .hover(|s| s.text_color(theme::hex(theme::TEXT_PRIMARY)))
            .child(label.into())
            .into_any_element()
    }

    fn sort_link(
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
                theme::hex(theme::TEXT_PRIMARY)
            } else {
                theme::hex(theme::TEXT_MUTED)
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
                theme::hex(theme::TEXT_PRIMARY)
            } else {
                theme::hex(theme::TEXT_MUTED)
            })
            .hover(|s| s.text_color(theme::hex(theme::TEXT_PRIMARY)))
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
                    .text_color(theme::hex(theme::TEXT_MUTED))
                    .child(label),
            )
    }

    fn kv_row(&self, key: &'static str, value: String) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .justify_between()
            .child(div().text_color(theme::hex(theme::TEXT_MUTED)).child(key))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme::hex(theme::TEXT_PRIMARY))
                    .child(value),
            )
    }
}
