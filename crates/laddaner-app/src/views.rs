use gpui::prelude::*;
use gpui::{AnyElement, Context, FontWeight, MouseButton, SharedString, Window, div, px};
use laddaner_core::{
    SearchResult, SpeedPreset, TorrentSnapshot, TorrentStatus, format_bytes, format_eta,
    format_speed, parse_release,
};

use crate::app::{ActiveTab, LaddanerApp, SortOrder, ToastTone};
use crate::theme;

impl LaddanerApp {
    pub fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let dl_only = self.config.protection.download_only;
        let out_bytes = self.snapshot.boundary.outbound_piece_payload_bytes
            + self.snapshot.boundary.outbound_extended_payload_bytes;
        let guard_count = self.config.protection.active_guard_count();
        let active_count = self.snapshot.torrents.len();
        let enabled_sources = self.config.sources.iter().filter(|s| s.enabled).count();

        div()
            .flex()
            .items_center()
            .justify_between()
            .w_full()
            .h(px(76.))
            .px_6()
            .bg(theme::hex(theme::BG_SURFACE))
            .border_b_1()
            .border_color(theme::hex(theme::BORDER_SUBTLE))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_5()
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
                                    .w(px(34.))
                                    .h(px(34.))
                                    .rounded(px(10.))
                                    .bg(if dl_only {
                                        theme::hex_alpha(theme::EMERALD, 0x26)
                                    } else {
                                        theme::hex_alpha(theme::AMBER, 0x26)
                                    })
                                    .border_1()
                                    .border_color(if dl_only {
                                        theme::hex_alpha(theme::EMERALD, 0x70)
                                    } else {
                                        theme::hex_alpha(theme::AMBER, 0x70)
                                    })
                                    .child(
                                        div()
                                            .text_base()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(if dl_only {
                                                theme::hex(theme::EMERALD_BRIGHT)
                                            } else {
                                                theme::hex(theme::AMBER_BRIGHT)
                                            })
                                            .child("↓"),
                                    ),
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
                            .gap_1()
                            .p(px(4.))
                            .rounded(px(12.))
                            .bg(theme::hex(theme::BG_CANVAS))
                            .border_1()
                            .border_color(theme::hex(theme::BORDER_SUBTLE))
                            .child(self.nav_pill(
                                "nav-shelf",
                                if active_count > 0 {
                                    format!("Shelf · {active_count}")
                                } else {
                                    "Shelf".to_string()
                                },
                                ActiveTab::Shelf,
                                cx,
                            ))
                            .child(self.nav_pill("nav-discover", "Discover".to_string(), ActiveTab::Discover, cx))
                            .child(self.nav_pill(
                                "nav-sources",
                                format!("Sources · {enabled_sources}"),
                                ActiveTab::Sources,
                                cx,
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2p5()
                    .child(
                        div()
                            .id("download-only-large-toggle")
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_download_only(cx)))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .gap_3()
                            .h(px(48.))
                            .pl(px(8.))
                            .pr(px(16.))
                            .rounded(px(24.))
                            .bg(if dl_only {
                                theme::hex_alpha(theme::EMERALD, 0x20)
                            } else {
                                theme::hex_alpha(theme::AMBER, 0x20)
                            })
                            .border_1()
                            .border_color(if dl_only {
                                theme::hex_alpha(theme::EMERALD, 0x88)
                            } else {
                                theme::hex_alpha(theme::AMBER, 0x88)
                            })
                            .hover(|s| {
                                s.bg(if dl_only {
                                    theme::hex_alpha(theme::EMERALD, 0x2E)
                                } else {
                                    theme::hex_alpha(theme::AMBER, 0x2E)
                                })
                            })
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .w(px(62.))
                                    .h(px(32.))
                                    .p(px(3.))
                                    .rounded(px(16.))
                                    .bg(if dl_only {
                                        theme::hex(theme::EMERALD)
                                    } else {
                                        theme::hex(theme::BG_HOVER)
                                    })
                                    .border_1()
                                    .border_color(if dl_only {
                                        theme::hex(theme::EMERALD_BRIGHT)
                                    } else {
                                        theme::hex(theme::AMBER)
                                    })
                                    .justify_end()
                                    .when(!dl_only, |el| el.justify_start())
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .w(px(24.))
                                            .h(px(24.))
                                            .rounded(px(12.))
                                            .bg(theme::hex(theme::TEXT_PRIMARY))
                                            .child(
                                                div()
                                                    .w(px(8.))
                                                    .h(px(8.))
                                                    .rounded(px(4.))
                                                    .bg(if dl_only {
                                                        theme::hex(theme::EMERALD)
                                                    } else {
                                                        theme::hex(theme::AMBER)
                                                    }),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme::hex(theme::TEXT_PRIMARY))
                                            .child(if dl_only {
                                                "Download-Only"
                                            } else {
                                                "Download-Only Off"
                                            }),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(if dl_only {
                                                theme::hex(theme::EMERALD_BRIGHT)
                                            } else {
                                                theme::hex(theme::AMBER_BRIGHT)
                                            })
                                            .child(if dl_only {
                                                format!("{} out · {guard_count}/12", format_bytes(out_bytes))
                                            } else {
                                                "Click to lock 0 B upload".to_string()
                                            }),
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
                            .flex()
                            .items_center()
                            .justify_center()
                            .h(px(48.))
                            .px_3p5()
                            .rounded(px(14.))
                            .bg(if self.shield_open {
                                theme::hex(theme::BG_HOVER)
                            } else {
                                theme::hex(theme::BG_ELEVATED)
                            })
                            .border_1()
                            .border_color(if self.shield_open {
                                theme::hex(theme::EMERALD)
                            } else {
                                theme::hex(theme::BORDER_DEFAULT)
                            })
                            .hover(|s| s.bg(theme::hex(theme::BG_HOVER)))
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme::hex(theme::TEXT_SECONDARY))
                            .child(if self.self_test_report.as_ref().is_some_and(|r| r.passed) {
                                "Verified ✓"
                            } else {
                                "Proof"
                            }),
                    ),
            )
    }

    fn nav_pill(
        &self,
        id: &'static str,
        label: String,
        target: ActiveTab,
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
            .px_3p5()
            .h(px(32.))
            .flex()
            .items_center()
            .rounded(px(8.))
            .bg(if active {
                theme::hex(theme::BG_ELEVATED)
            } else {
                theme::hex_alpha(theme::BG_CANVAS, 0x00)
            })
            .text_sm()
            .font_weight(if active {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::MEDIUM
            })
            .text_color(if active {
                theme::hex(theme::TEXT_PRIMARY)
            } else {
                theme::hex(theme::TEXT_SECONDARY)
            })
            .hover(|s| s.text_color(theme::hex(theme::TEXT_PRIMARY)))
            .child(label)
    }

    pub fn render_omni_bar(
        &self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let busy = self.search_loading || self.preflight_loading;

        div()
            .flex()
            .items_center()
            .gap_2p5()
            .w_full()
            .px_6()
            .py_4()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(self.omni_input.clone()),
            )
            .child(
                div()
                    .id("omni-go-btn")
                    .on_click(cx.listener(|this, _, _, cx| {
                        let value = this.omni_input.read(cx).value().to_string();
                        this.handle_omni_submit(value, cx);
                    }))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_center()
                    .h(px(38.))
                    .px_4()
                    .rounded(px(10.))
                    .bg(theme::hex(theme::CYAN))
                    .hover(|s| s.opacity(0.9))
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme::hex(theme::BG_CANVAS))
                    .child(if busy { "Working…" } else { "Go" }),
            )
            .child(
                div()
                    .id("omni-paste-btn")
                    .on_click(cx.listener(|this, _, _, cx| this.paste_from_clipboard(cx)))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_center()
                    .h(px(38.))
                    .px_3p5()
                    .rounded(px(10.))
                    .bg(theme::hex(theme::BG_ELEVATED))
                    .border_1()
                    .border_color(theme::hex(theme::BORDER_DEFAULT))
                    .hover(|s| s.bg(theme::hex(theme::BG_HOVER)))
                    .text_sm()
                    .text_color(theme::hex(theme::TEXT_SECONDARY))
                    .child("Paste"),
            )
            .child(
                div()
                    .id("omni-file-btn")
                    .on_click(cx.listener(|this, _, _, cx| this.pick_torrent_file(cx)))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_center()
                    .h(px(38.))
                    .px_3p5()
                    .rounded(px(10.))
                    .bg(theme::hex(theme::BG_ELEVATED))
                    .border_1()
                    .border_color(theme::hex(theme::BORDER_DEFAULT))
                    .hover(|s| s.bg(theme::hex(theme::BG_HOVER)))
                    .text_sm()
                    .text_color(theme::hex(theme::TEXT_PRIMARY))
                    .child("+ .torrent"),
            )
    }

    pub fn render_shelf(&self, cx: &mut Context<Self>) -> impl IntoElement {
        if self.snapshot.torrents.is_empty() {
            let dl_only = self.config.protection.download_only;
            return div()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .w_full()
                .pt(px(84.))
                .gap_6()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .px_3p5()
                        .h(px(30.))
                        .rounded(px(15.))
                        .bg(if dl_only {
                            theme::hex_alpha(theme::EMERALD, 0x1A)
                        } else {
                            theme::hex_alpha(theme::AMBER, 0x1A)
                        })
                        .border_1()
                        .border_color(if dl_only {
                            theme::hex_alpha(theme::EMERALD, 0x55)
                        } else {
                            theme::hex_alpha(theme::AMBER, 0x55)
                        })
                        .child(
                            div()
                                .w(px(7.))
                                .h(px(7.))
                                .rounded(px(4.))
                                .bg(if dl_only {
                                    theme::hex(theme::EMERALD_BRIGHT)
                                } else {
                                    theme::hex(theme::AMBER_BRIGHT)
                                }),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(if dl_only {
                                    theme::hex(theme::EMERALD_BRIGHT)
                                } else {
                                    theme::hex(theme::AMBER_BRIGHT)
                                })
                                .child(if dl_only {
                                    "Zero-upload boundary armed · 0 B out"
                                } else {
                                    "Standard mode · flip Download-Only to lock 0 B out"
                                }),
                        ),
                )
                .child(
                    div()
                        .text_2xl()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::hex(theme::TEXT_PRIMARY))
                        .child("Clean shelf. Ready to pull."),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .id("empty-open-torrent")
                                .on_click(cx.listener(|this, _, _, cx| this.pick_torrent_file(cx)))
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .gap_2()
                                .h(px(44.))
                                .px_5()
                                .rounded(px(12.))
                                .bg(theme::hex(theme::BG_ELEVATED))
                                .border_1()
                                .border_color(theme::hex(theme::BORDER_DEFAULT))
                                .hover(|s| s.bg(theme::hex(theme::BG_HOVER)))
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .child("Open .torrent"),
                        )
                        .child(
                            div()
                                .id("empty-open-discover")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.tab = ActiveTab::Discover;
                                    cx.notify();
                                }))
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .gap_2()
                                .h(px(44.))
                                .px_5()
                                .rounded(px(12.))
                                .bg(theme::hex(theme::BG_ELEVATED))
                                .border_1()
                                .border_color(theme::hex(theme::BORDER_DEFAULT))
                                .hover(|s| s.bg(theme::hex(theme::BG_HOVER)))
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .child("Search RuTracker & NNM-Club"),
                        )
                        .child(
                            div()
                                .id("empty-live-demo")
                                .on_click(cx.listener(|this, _, _, cx| this.start_live_demo(cx)))
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .gap_2()
                                .h(px(44.))
                                .px_5()
                                .rounded(px(12.))
                                .bg(theme::hex_alpha(theme::EMERALD, 0x1E))
                                .border_1()
                                .border_color(theme::hex_alpha(theme::EMERALD, 0x70))
                                .hover(|s| s.bg(theme::hex_alpha(theme::EMERALD, 0x2C)))
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme::hex(theme::EMERALD_BRIGHT))
                                .child("Run Live 0-Byte Demo"),
                        ),
                )
                .into_any_element();
        }

        div()
            .flex()
            .flex_col()
            .gap_3p5()
            .w_full()
            .children(
                self.snapshot
                    .torrents
                    .iter()
                    .map(|t| self.render_torrent_card(t, cx)),
            )
            .into_any_element()
    }

    fn render_torrent_card(&self, t: &TorrentSnapshot, cx: &mut Context<Self>) -> AnyElement {
        let id = t.id.clone();
        let files_open = self.expanded_files.contains(&t.id);
        let pct = (t.progress * 100.0).round() as u32;
        let remaining = t.selected_bytes.saturating_sub(t.downloaded_bytes);
        let completed = t.status == TorrentStatus::Completed;
        let paused = t.status == TorrentStatus::Paused;
        let primary_path = t.primary_path.clone();

        let status_badge = if completed {
            div()
                .px_2p5()
                .py_1()
                .rounded(px(8.))
                .bg(theme::hex_alpha(theme::EMERALD, 0x22))
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme::hex(theme::EMERALD_BRIGHT))
                .child("Ready")
        } else if paused {
            div()
                .px_2p5()
                .py_1()
                .rounded(px(8.))
                .bg(theme::hex(theme::BG_HOVER))
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme::hex(theme::TEXT_SECONDARY))
                .child("Paused")
        } else {
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .text_sm()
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
        };

        div()
            .flex()
            .flex_col()
            .gap_3p5()
            .w_full()
            .p_5()
            .rounded(px(16.))
            .bg(theme::hex(theme::BG_SURFACE))
            .border_1()
            .border_color(if completed {
                theme::hex_alpha(theme::EMERALD, 0x44)
            } else {
                theme::hex(theme::BORDER_SUBTLE)
            })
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
                            .gap_2p5()
                            .min_w_0()
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::hex(theme::TEXT_PRIMARY))
                                    .truncate()
                                    .child(t.parsed.clean_title.clone()),
                            )
                            .when_some(t.parsed.resolution.clone(), |row, res| {
                                row.child(self.micro_chip(res, theme::CYAN))
                            })
                            .children(
                                t.parsed
                                    .badges
                                    .iter()
                                    .take(2)
                                    .map(|b| self.micro_chip(b.clone(), theme::TEXT_SECONDARY)),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme::hex(theme::TEXT_MUTED))
                                    .child(format_bytes(t.selected_bytes)),
                            ),
                    )
                    .child(status_badge),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .w_full()
                    .h(px(10.))
                    .children(t.ribbon.iter().map(|&state| {
                        let color = match state {
                            3 => {
                                if completed {
                                    theme::hex(theme::EMERALD)
                                } else {
                                    theme::hex(theme::CYAN)
                                }
                            }
                            2 => theme::hex(theme::EMERALD_BRIGHT),
                            1 => theme::hex(theme::BG_HOVER),
                            _ => theme::hex(theme::BG_INPUT),
                        };
                        div().flex_1().h_full().rounded(px(3.)).bg(color)
                    })),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .text_xs()
                            .text_color(theme::hex(theme::TEXT_SECONDARY))
                            .child(format!("{pct}%"))
                            .child("·")
                            .child(format!(
                                "{} / {}",
                                format_bytes(t.downloaded_bytes),
                                format_bytes(t.selected_bytes)
                            ))
                            .child("·")
                            .child(t.status_detail.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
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
                                    .h(px(28.))
                                    .px_2p5()
                                    .flex()
                                    .items_center()
                                    .rounded(px(8.))
                                    .bg(if is_seq {
                                        theme::hex_alpha(theme::CYAN, 0x24)
                                    } else {
                                        theme::hex(theme::BG_ELEVATED)
                                    })
                                    .border_1()
                                    .border_color(if is_seq {
                                        theme::hex_alpha(theme::CYAN, 0x66)
                                    } else {
                                        theme::hex(theme::BORDER_SUBTLE)
                                    })
                                    .text_xs()
                                    .text_color(if is_seq {
                                        theme::hex(theme::CYAN)
                                    } else {
                                        theme::hex(theme::TEXT_MUTED)
                                    })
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
                                        .h(px(28.))
                                        .px_2p5()
                                        .flex()
                                        .items_center()
                                        .rounded(px(8.))
                                        .bg(theme::hex(theme::BG_ELEVATED))
                                        .border_1()
                                        .border_color(theme::hex(theme::BORDER_SUBTLE))
                                        .hover(|s| s.bg(theme::hex(theme::BG_HOVER)))
                                        .text_xs()
                                        .text_color(theme::hex(theme::TEXT_PRIMARY))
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
                                    .h(px(28.))
                                    .px_2p5()
                                    .flex()
                                    .items_center()
                                    .rounded(px(8.))
                                    .bg(if files_open {
                                        theme::hex(theme::BG_HOVER)
                                    } else {
                                        theme::hex(theme::BG_ELEVATED)
                                    })
                                    .border_1()
                                    .border_color(theme::hex(theme::BORDER_SUBTLE))
                                    .hover(|s| s.bg(theme::hex(theme::BG_HOVER)))
                                    .text_xs()
                                    .text_color(theme::hex(theme::TEXT_SECONDARY))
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
                                        .h(px(28.))
                                        .px_2p5()
                                        .flex()
                                        .items_center()
                                        .rounded(px(8.))
                                        .bg(theme::hex_alpha(theme::EMERALD, 0x22))
                                        .border_1()
                                        .border_color(theme::hex_alpha(theme::EMERALD, 0x55))
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme::hex(theme::EMERALD_BRIGHT))
                                        .child("Open"),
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
                                    .h(px(28.))
                                    .w(px(28.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded(px(8.))
                                    .bg(theme::hex(theme::BG_ELEVATED))
                                    .hover(|s| s.bg(theme::hex_alpha(theme::ROSE, 0x26)))
                                    .text_xs()
                                    .text_color(theme::hex(theme::TEXT_MUTED))
                                    .child("×")
                            }),
                    ),
            )
            .when(files_open, |card| {
                let tid = id.clone();
                card.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .pt_3()
                        .border_t_1()
                        .border_color(theme::hex(theme::BORDER_SUBTLE))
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
                                .px_2p5()
                                .py_1p5()
                                .rounded(px(8.))
                                .bg(theme::hex(theme::BG_INPUT))
                                .hover(|s| s.bg(theme::hex(theme::BG_HOVER)))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .min_w_0()
                                        .child(
                                            div()
                                                .w(px(14.))
                                                .h(px(14.))
                                                .rounded(px(4.))
                                                .bg(if f.selected {
                                                    theme::hex(theme::EMERALD)
                                                } else {
                                                    theme::hex(theme::BG_HOVER)
                                                }),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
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
                                        .gap_3()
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
            .gap_4()
            .w_full()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .child(self.filter_pill("src-all", "All", None, cx))
                            .children(self.config.sources.iter().filter(|s| s.enabled).map(|s| {
                                self.filter_pill(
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
                            .gap_1p5()
                            .child(self.sort_pill("sort-seeders", "Seeders", SortOrder::Seeders, cx))
                            .child(self.sort_pill("sort-size", "Size", SortOrder::Size, cx)),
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
                        .gap_2()
                        .children(issues.into_iter().map(|o| {
                            let err = o.error.clone().unwrap_or_default();
                            div()
                                .id(SharedString::from(format!("issue-{}", o.source_id)))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.tab = ActiveTab::Sources;
                                    cx.notify();
                                }))
                                .cursor_pointer()
                                .px_3()
                                .py_1p5()
                                .rounded(px(9.))
                                .bg(theme::hex_alpha(theme::AMBER, 0x1A))
                                .border_1()
                                .border_color(theme::hex_alpha(theme::AMBER, 0x55))
                                .text_xs()
                                .text_color(theme::hex(theme::AMBER_BRIGHT))
                                .child(format!("{} · {err} → Configure", o.source_name))
                        })),
                )
            })
            .child(if self.search_loading {
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .pt(px(64.))
                    .text_sm()
                    .text_color(theme::hex(theme::CYAN))
                    .child(format!("Searching connected sources for \"{}\"…", self.search_query))
                    .into_any_element()
            } else if results.is_empty() {
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .pt(px(72.))
                    .gap_4()
                    .child(
                        div()
                            .text_lg()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme::hex(theme::TEXT_PRIMARY))
                            .child(if self.search_query.is_empty() {
                                "Type above to search RuTracker, NNM-Club & Torznab"
                            } else {
                                "No releases matched"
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
                            .px_4()
                            .h(px(36.))
                            .flex()
                            .items_center()
                            .rounded(px(10.))
                            .bg(theme::hex(theme::BG_ELEVATED))
                            .border_1()
                            .border_color(theme::hex(theme::BORDER_DEFAULT))
                            .hover(|s| s.bg(theme::hex(theme::BG_HOVER)))
                            .text_xs()
                            .text_color(theme::hex(theme::TEXT_SECONDARY))
                            .child("Connect RuTracker / NNM-Club cookies or Prowlarr"),
                    )
                    .into_any_element()
            } else {
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .children(results.into_iter().enumerate().map(|(i, item)| {
                        let item_for_click = item.clone();
                        let seed_color = if item.seeders >= 10 {
                            theme::EMERALD_BRIGHT
                        } else if item.seeders > 0 {
                            theme::AMBER_BRIGHT
                        } else {
                            theme::TEXT_MUTED
                        };
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_4()
                            .px_4()
                            .py_3p5()
                            .rounded(px(13.))
                            .bg(theme::hex(theme::BG_SURFACE))
                            .border_1()
                            .border_color(theme::hex(theme::BORDER_SUBTLE))
                            .hover(|s| s.bg(theme::hex(theme::BG_ELEVATED)))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .min_w_0()
                                    .flex_1()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .min_w_0()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(theme::hex(theme::TEXT_PRIMARY))
                                                    .truncate()
                                                    .child(item.parsed.clean_title.clone()),
                                            )
                                            .when_some(item.parsed.resolution.clone(), |r, res| {
                                                r.child(self.micro_chip(res, theme::CYAN))
                                            })
                                            .children(
                                                item.parsed
                                                    .badges
                                                    .iter()
                                                    .take(2)
                                                    .map(|b| self.micro_chip(b.clone(), theme::TEXT_SECONDARY)),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2p5()
                                            .text_xs()
                                            .text_color(theme::hex(theme::TEXT_MUTED))
                                            .child(item.source_name.clone())
                                            .child("·")
                                            .child(item.category_label.clone()),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_4()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_1p5()
                                            .child(
                                                div()
                                                    .w(px(7.))
                                                    .h(px(7.))
                                                    .rounded(px(4.))
                                                    .bg(theme::hex(seed_color)),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(theme::hex(seed_color))
                                                    .child(format!("{}", item.seeders)),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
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
                                            .h(px(32.))
                                            .px_3p5()
                                            .flex()
                                            .items_center()
                                            .rounded(px(9.))
                                            .bg(theme::hex_alpha(theme::EMERALD, 0x22))
                                            .border_1()
                                            .border_color(theme::hex_alpha(theme::EMERALD, 0x66))
                                            .hover(|s| s.bg(theme::hex_alpha(theme::EMERALD, 0x34)))
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme::hex(theme::EMERALD_BRIGHT))
                                            .child("Inspect"),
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

        let guards: [(&str, bool); 10] = [
            ("Wire allowlist (6 ctrl frames)", p.wire_allowlist && p.download_only),
            ("0 B piece & metadata out", p.download_only),
            ("DHT disabled", p.disable_dht),
            ("PEX disabled", p.disable_pex),
            ("uTP disabled", p.disable_utp),
            ("UPnP / NAT-PMP disabled", p.disable_upnp),
            ("LPD disabled", p.disable_lpd),
            ("No listening port", p.disable_incoming_port),
            ("Handshake reserved stripped", p.strip_handshake_reserved),
            ("Randomized peer_id", p.randomize_peer_id),
        ];

        div()
            .flex()
            .flex_col()
            .gap_4()
            .w_full()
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
                    .gap_3()
                    .p_5()
                    .rounded(px(16.))
                    .bg(theme::hex(theme::BG_SURFACE))
                    .border_1()
                    .border_color(theme::hex(theme::BORDER_SUBTLE))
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
                                    .child(
                                        div()
                                            .text_base()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(src.name.clone()),
                                    )
                                    .when(src.kind.label() != src.name, |row| {
                                        row.child(self.micro_chip(src.kind.label().to_string(), theme::TEXT_MUTED))
                                    })
                                    .when_some(test_status, |row, res| match res {
                                        Ok(msg) => row.child(self.micro_chip(msg, theme::EMERALD_BRIGHT)),
                                        Err(err) => row.child(self.micro_chip(err, theme::AMBER_BRIGHT)),
                                    }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("test-{id}")))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.test_source(id_test.clone(), cx);
                                            }))
                                            .cursor_pointer()
                                            .h(px(32.))
                                            .px_3()
                                            .flex()
                                            .items_center()
                                            .rounded(px(9.))
                                            .bg(theme::hex(theme::BG_ELEVATED))
                                            .border_1()
                                            .border_color(theme::hex(theme::BORDER_DEFAULT))
                                            .hover(|s| s.bg(theme::hex(theme::BG_HOVER)))
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme::hex(theme::TEXT_PRIMARY))
                                            .child(if testing { "Testing…" } else { "Test" }),
                                    )
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("toggle-src-{id}")))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.toggle_source_enabled(&id_toggle, cx);
                                            }))
                                            .cursor_pointer()
                                            .h(px(32.))
                                            .px_3()
                                            .flex()
                                            .items_center()
                                            .rounded(px(9.))
                                            .bg(if src.enabled {
                                                theme::hex_alpha(theme::EMERALD, 0x22)
                                            } else {
                                                theme::hex(theme::BG_ELEVATED)
                                            })
                                            .border_1()
                                            .border_color(if src.enabled {
                                                theme::hex_alpha(theme::EMERALD, 0x66)
                                            } else {
                                                theme::hex(theme::BORDER_SUBTLE)
                                            })
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(if src.enabled {
                                                theme::hex(theme::EMERALD_BRIGHT)
                                            } else {
                                                theme::hex(theme::TEXT_MUTED)
                                            })
                                            .child(if src.enabled { "Active" } else { "Off" }),
                                    ),
                            ),
                    )
                    .when_some(fields, |card, f| {
                        card.child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2p5()
                                .child(div().flex_1().min_w_0().child(f.url.clone()))
                                .child(div().flex_1().min_w_0().child(f.secret.clone()))
                                .child(div().w(px(230.)).child(f.proxy.clone())),
                        )
                    })
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .p_5()
                    .rounded(px(16.))
                    .bg(theme::hex(theme::BG_SURFACE))
                    .border_1()
                    .border_color(theme::hex(theme::BORDER_SUBTLE))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(
                                div()
                                    .id("pick-save-folder")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.pick_download_folder(cx);
                                    }))
                                    .cursor_pointer()
                                    .h(px(36.))
                                    .px_3p5()
                                    .flex()
                                    .items_center()
                                    .rounded(px(10.))
                                    .bg(theme::hex(theme::BG_ELEVATED))
                                    .border_1()
                                    .border_color(theme::hex(theme::BORDER_DEFAULT))
                                    .hover(|s| s.bg(theme::hex(theme::BG_HOVER)))
                                    .text_xs()
                                    .text_color(theme::hex(theme::TEXT_PRIMARY))
                                    .child(format!("Folder · {save_dir_display}")),
                            )
                            .child(
                                div()
                                    .id("open-config-toml")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.open_path(&cfg_path_open, cx);
                                    }))
                                    .cursor_pointer()
                                    .h(px(36.))
                                    .px_3p5()
                                    .flex()
                                    .items_center()
                                    .rounded(px(10.))
                                    .bg(theme::hex(theme::BG_ELEVATED))
                                    .border_1()
                                    .border_color(theme::hex(theme::BORDER_DEFAULT))
                                    .hover(|s| s.bg(theme::hex(theme::BG_HOVER)))
                                    .text_xs()
                                    .text_color(theme::hex(theme::TEXT_SECONDARY))
                                    .child("Open config.toml"),
                            ),
                    )
                    .child(
                        div()
                            .id("save-sources-btn")
                            .on_click(cx.listener(|this, _, _, cx| this.save_sources(cx)))
                            .cursor_pointer()
                            .h(px(36.))
                            .px_5()
                            .flex()
                            .items_center()
                            .rounded(px(10.))
                            .bg(theme::hex(theme::EMERALD))
                            .hover(|s| s.opacity(0.92))
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::hex(theme::BG_CANVAS))
                            .child("Save Config"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .p_4()
                    .rounded(px(16.))
                    .bg(theme::hex(theme::BG_SURFACE))
                    .border_1()
                    .border_color(theme::hex(theme::BORDER_SUBTLE))
                    .children(guards.into_iter().map(|(name, active)| {
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .px_3()
                            .py_1p5()
                            .rounded(px(9.))
                            .bg(if active {
                                theme::hex_alpha(theme::EMERALD, 0x18)
                            } else {
                                theme::hex_alpha(theme::AMBER, 0x16)
                            })
                            .border_1()
                            .border_color(if active {
                                theme::hex_alpha(theme::EMERALD, 0x44)
                            } else {
                                theme::hex_alpha(theme::AMBER, 0x44)
                            })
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
                                        theme::hex(theme::TEXT_PRIMARY)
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
            .bg(theme::hex_alpha(0x000000, 0xB8))
            .child(
                div()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .flex()
                    .flex_col()
                    .gap_4()
                    .w(px(660.))
                    .max_h(px(600.))
                    .p_6()
                    .rounded(px(20.))
                    .bg(theme::hex(theme::BG_SURFACE))
                    .border_1()
                    .border_color(theme::hex(theme::BORDER_STRONG))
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
                                            .text_lg()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .truncate()
                                            .child(parsed.clean_title),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .text_xs()
                                            .text_color(theme::hex(theme::TEXT_SECONDARY))
                                            .child(format_bytes(selected_bytes))
                                            .when_some(pf.seeders, |row, s| {
                                                row.child("·").child(format!("{s} seeders"))
                                            })
                                            .when(pf.scraping, |row| row.child("· checking seeders…"))
                                            .when(junk_skipped > 0, |row| {
                                                row.child(self.micro_chip(
                                                    format!("{junk_skipped} junk skipped"),
                                                    theme::EMERALD_BRIGHT,
                                                ))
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
                                    .w(px(30.))
                                    .h(px(30.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded(px(8.))
                                    .bg(theme::hex(theme::BG_ELEVATED))
                                    .text_color(theme::hex(theme::TEXT_SECONDARY))
                                    .child("×"),
                            ),
                    )
                    .child(
                        div()
                            .id("preflight-file-list")
                            .flex_1()
                            .min_h(px(140.))
                            .max_h(px(320.))
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .gap_1p5()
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
                                    .px_3()
                                    .py_2()
                                    .rounded(px(10.))
                                    .bg(theme::hex(theme::BG_INPUT))
                                    .hover(|s| s.bg(theme::hex(theme::BG_HOVER)))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2p5()
                                            .min_w_0()
                                            .child(
                                                div()
                                                    .w(px(15.))
                                                    .h(px(15.))
                                                    .rounded(px(4.))
                                                    .bg(if selected {
                                                        theme::hex(theme::EMERALD)
                                                    } else {
                                                        theme::hex(theme::BG_HOVER)
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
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
                            .pt_2()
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
                                    .h(px(36.))
                                    .px_3p5()
                                    .flex()
                                    .items_center()
                                    .rounded(px(10.))
                                    .bg(if pf.sequential {
                                        theme::hex_alpha(theme::CYAN, 0x22)
                                    } else {
                                        theme::hex(theme::BG_ELEVATED)
                                    })
                                    .border_1()
                                    .border_color(if pf.sequential {
                                        theme::hex_alpha(theme::CYAN, 0x66)
                                    } else {
                                        theme::hex(theme::BORDER_DEFAULT)
                                    })
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(if pf.sequential {
                                        theme::hex(theme::CYAN)
                                    } else {
                                        theme::hex(theme::TEXT_SECONDARY)
                                    })
                                    .child(if pf.sequential {
                                        "Sequential · Stream-ready"
                                    } else {
                                        "Sequential · Off"
                                    }),
                            )
                            .child(
                                div()
                                    .id("preflight-confirm")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.confirm_preflight(cx);
                                    }))
                                    .cursor_pointer()
                                    .h(px(40.))
                                    .px_5()
                                    .flex()
                                    .items_center()
                                    .rounded(px(12.))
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
            .pr_6()
            .bg(theme::hex_alpha(0x000000, 0x70))
            .child(
                div()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .flex()
                    .flex_col()
                    .gap_4()
                    .w(px(390.))
                    .h(px(460.))
                    .p_5()
                    .rounded(px(18.))
                    .bg(theme::hex(theme::BG_SURFACE))
                    .border_1()
                    .border_color(if dl_only {
                        theme::hex_alpha(theme::EMERALD, 0x70)
                    } else {
                        theme::hex_alpha(theme::AMBER, 0x70)
                    })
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
                                        "Zero-Upload Wire Boundary"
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
                                    .px_2()
                                    .text_color(theme::hex(theme::TEXT_MUTED))
                                    .child("×"),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2p5()
                            .child(self.stat_tile(
                                format_bytes(b.outbound_piece_payload_bytes),
                                "Piece out",
                                if b.outbound_piece_payload_bytes == 0 {
                                    theme::EMERALD_BRIGHT
                                } else {
                                    theme::AMBER_BRIGHT
                                },
                            ))
                            .child(self.stat_tile(
                                format_bytes(b.outbound_extended_payload_bytes),
                                "Metadata out",
                                if b.outbound_extended_payload_bytes == 0 {
                                    theme::EMERALD_BRIGHT
                                } else {
                                    theme::AMBER_BRIGHT
                                },
                            ))
                            .child(self.stat_tile(
                                format_bytes(b.download_piece_payload_bytes),
                                "Verified in",
                                theme::CYAN,
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .p_3p5()
                            .rounded(px(12.))
                            .bg(theme::hex(theme::BG_INPUT))
                            .text_xs()
                            .child(self.kv_row("Blocked piece frames", b.blocked_piece_messages.to_string()))
                            .child(self.kv_row("Blocked have / bitfield", b.blocked_have_or_bitfield_messages.to_string()))
                            .child(self.kv_row("Blocked unchoke / extended", (b.blocked_unchoke_messages + b.blocked_extended_or_unknown_messages).to_string()))
                            .child(self.kv_row("Opaque streams rejected", b.opaque_connections_blocked.to_string()))
                            .child(self.kv_row("Peer handshakes / rotated", format!("{} / {}", b.peer_handshakes, b.idle_peers_rotated))),
                    )
                    .when_some(self.self_test_report.as_ref(), |panel, rep| {
                        panel.child(
                            div()
                                .p_3p5()
                                .rounded(px(12.))
                                .bg(if rep.passed {
                                    theme::hex_alpha(theme::EMERALD, 0x1A)
                                } else {
                                    theme::hex_alpha(theme::ROSE, 0x1A)
                                })
                                .border_1()
                                .border_color(if rep.passed {
                                    theme::hex_alpha(theme::EMERALD, 0x66)
                                } else {
                                    theme::hex_alpha(theme::ROSE, 0x66)
                                })
                                .text_xs()
                                .text_color(if rep.passed {
                                    theme::hex(theme::EMERALD_BRIGHT)
                                } else {
                                    theme::hex(theme::ROSE_BRIGHT)
                                })
                                .child(format!(
                                    "{} · {} verified · {} B uploaded · {}ms",
                                    if rep.passed { "LOOPBACK PROOF PASSED" } else { "FAILED" },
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
                            .h(px(40.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(12.))
                            .bg(theme::hex(theme::EMERALD))
                            .hover(|s| s.opacity(0.92))
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::hex(theme::BG_CANVAS))
                            .child(if self.self_test_running {
                                "Running loopback proof…"
                            } else {
                                "Run 0-Byte Loopback Self-Test"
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

        div()
            .flex()
            .items_center()
            .justify_between()
            .w_full()
            .h(px(40.))
            .px_6()
            .bg(theme::hex(theme::BG_SURFACE))
            .border_t_1()
            .border_color(theme::hex(theme::BORDER_SUBTLE))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .items_end()
                            .gap(px(2.))
                            .h(px(18.))
                            .children(self.snapshot.speed_history_bps.iter().map(|&v| {
                                let ratio = (v / max_hist).clamp(0.12, 1.0) as f32;
                                div()
                                    .w(px(3.))
                                    .h(px(18. * ratio))
                                    .rounded(px(1.5))
                                    .bg(if v > 1.0 {
                                        theme::hex(theme::CYAN)
                                    } else {
                                        theme::hex(theme::BORDER_DEFAULT)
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
                            .child({
                                let n = self.snapshot.boundary.active_peer_connections;
                                format!("{n} {}", if n == 1 { "peer" } else { "peers" })
                            }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .p(px(2.))
                    .rounded(px(9.))
                    .bg(theme::hex(theme::BG_CANVAS))
                    .border_1()
                    .border_color(theme::hex(theme::BORDER_SUBTLE))
                    .child(self.speed_pill("spd-quiet", SpeedPreset::Quiet, cx))
                    .child(self.speed_pill("spd-balanced", SpeedPreset::Balanced, cx))
                    .child(self.speed_pill("spd-max", SpeedPreset::Max, cx)),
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
            .bottom(px(54.))
            .right_6()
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
                    .gap_2p5()
                    .px_4()
                    .py_2p5()
                    .rounded(px(12.))
                    .bg(theme::hex(theme::BG_ELEVATED))
                    .border_1()
                    .border_color(theme::hex_alpha(accent, 0x70))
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
                            .text_color(theme::hex(theme::TEXT_PRIMARY))
                            .child(t.message.clone()),
                    )
            }))
    }

    fn micro_chip(&self, text: String, color: u32) -> impl IntoElement {
        div()
            .px_2()
            .py(px(2.))
            .rounded(px(6.))
            .bg(theme::hex_alpha(color, 0x1A))
            .text_xs()
            .font_weight(FontWeight::MEDIUM)
            .text_color(theme::hex(color))
            .child(text)
    }

    fn filter_pill(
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
            .h(px(30.))
            .px_3()
            .flex()
            .items_center()
            .rounded(px(9.))
            .bg(if active {
                theme::hex(theme::BG_HOVER)
            } else {
                theme::hex(theme::BG_SURFACE)
            })
            .border_1()
            .border_color(if active {
                theme::hex(theme::BORDER_STRONG)
            } else {
                theme::hex(theme::BORDER_SUBTLE)
            })
            .text_xs()
            .text_color(if active {
                theme::hex(theme::TEXT_PRIMARY)
            } else {
                theme::hex(theme::TEXT_SECONDARY)
            })
            .child(label.into())
            .into_any_element()
    }

    fn sort_pill(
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
            .h(px(30.))
            .px_3()
            .flex()
            .items_center()
            .rounded(px(9.))
            .bg(if active {
                theme::hex(theme::BG_HOVER)
            } else {
                theme::hex(theme::BG_SURFACE)
            })
            .text_xs()
            .text_color(if active {
                theme::hex(theme::TEXT_PRIMARY)
            } else {
                theme::hex(theme::TEXT_MUTED)
            })
            .child(label)
    }

    fn speed_pill(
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
            .h(px(24.))
            .px_2p5()
            .flex()
            .items_center()
            .rounded(px(6.))
            .bg(if active {
                theme::hex(theme::BG_ELEVATED)
            } else {
                theme::hex_alpha(theme::BG_CANVAS, 0x00)
            })
            .text_xs()
            .text_color(if active {
                theme::hex(theme::TEXT_PRIMARY)
            } else {
                theme::hex(theme::TEXT_MUTED)
            })
            .child(preset.label())
    }

    fn stat_tile(&self, value: String, label: &'static str, color: u32) -> impl IntoElement {
        div()
            .flex_1()
            .flex()
            .flex_col()
            .gap_0p5()
            .p_3()
            .rounded(px(12.))
            .bg(theme::hex(theme::BG_INPUT))
            .child(
                div()
                    .text_base()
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
            .child(div().text_color(theme::hex(theme::TEXT_SECONDARY)).child(key))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme::hex(theme::TEXT_PRIMARY))
                    .child(value),
            )
    }
}
