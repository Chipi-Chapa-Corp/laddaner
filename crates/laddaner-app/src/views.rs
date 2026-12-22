use gpui::prelude::*;
use gpui::{AnyElement, Context, FontWeight, MouseButton, SharedString, Window, div, px};
use laddaner_core::{
    SearchResult, SpeedPreset, TorrentSnapshot, TorrentStatus, format_bytes, format_eta,
    format_speed, parse_release,
};

use crate::app::{LaddanerApp, SortOrder, StageMode, ToastTone};
use crate::graphics::{category_avatar, m3_switch, pixel_piece_bar, pixel_velocity_wave};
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
            .w(px(364.))
            .h_full()
            .p(px(18.))
            .gap(px(16.))
            .bg(theme::hex(theme::SURFACE_DIM))
            .child(
                div()
                    .id("download-only-large-toggle")
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_download_only(cx)))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_between()
                    .h(px(90.))
                    .px(px(20.))
                    .rounded(px(28.))
                    .bg(if dl_only {
                        theme::hex(theme::PRIMARY_CONTAINER)
                    } else {
                        theme::hex(theme::CONTAINER_HIGH)
                    })
                    .hover(|s| s.opacity(0.94))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(14.))
                            .child(icon(
                                if dl_only {
                                    "icons/shield-lock.svg"
                                } else {
                                    "icons/shield-off.svg"
                                },
                                px(26.),
                                theme::hex(if dl_only {
                                    theme::PRIMARY
                                } else {
                                    theme::TERTIARY
                                }),
                            ))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .child(
                                        div()
                                            .text_lg()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(theme::hex(if dl_only {
                                                theme::ON_PRIMARY_CONTAINER
                                            } else {
                                                theme::ON_SURFACE
                                            }))
                                            .child(if dl_only {
                                                "Download-Only"
                                            } else {
                                                "Standard"
                                            }),
                                    )
                                    .child(
                                        div()
                                            .text_base()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme::hex(if dl_only {
                                                theme::PRIMARY
                                            } else {
                                                theme::TERTIARY
                                            }))
                                            .child(if dl_only {
                                                format!("{} out", format_bytes(out_bytes))
                                            } else {
                                                "Upload open".to_string()
                                            }),
                                    ),
                            ),
                    )
                    .child(m3_switch(dl_only, false)),
            )
            .child(
                div()
                    .id("sidebar-torrents")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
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
                            .gap(px(14.))
                            .px(px(14.))
                            .py(px(14.))
                            .rounded(px(28.))
                            .bg(if selected {
                                theme::hex(theme::SECONDARY_CONTAINER)
                            } else {
                                theme::hex_alpha(theme::CONTAINER_LOW, 0x00)
                            })
                            .when(!selected, |el| {
                                el.hover(|s| s.bg(theme::hex(theme::CONTAINER)))
                            })
                            .child(category_avatar(t.parsed.category, px(46.), px(22.)))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(3.))
                                    .child(
                                        div()
                                            .text_size(px(17.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme::hex(if selected {
                                                theme::ON_SECONDARY_CONTAINER
                                            } else {
                                                theme::ON_SURFACE
                                            }))
                                            .truncate()
                                            .child(t.parsed.clean_title.clone()),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .text_base()
                                            .child(
                                                div()
                                                    .text_color(theme::hex(if done {
                                                        theme::ACCENT
                                                    } else {
                                                        theme::ON_SURFACE_VARIANT
                                                    }))
                                                    .child(if t.stream_only {
                                                        if t.speed_bps > 1024.0 {
                                                            format_speed(t.speed_bps)
                                                        } else {
                                                            "Streaming".to_string()
                                                        }
                                                    } else if done {
                                                        "Ready".to_string()
                                                    } else {
                                                        format_speed(t.speed_bps)
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .text_color(theme::hex(theme::ON_SURFACE_MUTED))
                                                    .child(if t.stream_only {
                                                        "RAM".to_string()
                                                    } else {
                                                        format!("{pct}%")
                                                    }),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .w_full()
                                            .h(px(4.))
                                            .mt(px(4.))
                                            .rounded(px(2.))
                                            .bg(theme::hex(theme::CONTAINER_HIGHEST))
                                            .overflow_hidden()
                                            .child(
                                                div()
                                                    .h_full()
                                                    .rounded(px(2.))
                                                    .w(px(224. * t.progress.clamp(0.0, 1.0)))
                                                    .bg(theme::hex(theme::PRIMARY)),
                                            ),
                                    ),
                            )
                    })),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(3.))
                            .h(px(50.))
                            .child(
                                div()
                                    .id("sb-sources")
                                    .on_click(cx.listener(|this, _, _, cx| this.open_sources(cx)))
                                    .cursor_pointer()
                                    .flex_1()
                                    .h_full()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .gap_2p5()
                                    .rounded_tl(px(24.))
                                    .rounded_bl(px(24.))
                                    .rounded_tr(px(8.))
                                    .rounded_br(px(8.))
                                    .bg(theme::hex(theme::CONTAINER_HIGH))
                                    .hover(|s| s.bg(theme::hex(theme::CONTAINER_HIGHEST)))
                                    .child(icon(
                                        "icons/globe.svg",
                                        px(19.),
                                        theme::hex(theme::PRIMARY),
                                    ))
                                    .child(
                                        div()
                                            .text_base()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme::hex(theme::ON_SURFACE))
                                            .child("Sources"),
                                    ),
                            )
                            .child(
                                div()
                                    .id("shield-drawer-btn")
                                    .on_click(cx.listener(|this, _, _, cx| this.open_shield(cx)))
                                    .cursor_pointer()
                                    .w(px(54.))
                                    .h_full()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded(px(8.))
                                    .bg(if self.shield_open || verified {
                                        theme::hex(theme::ACCENT_SOFT)
                                    } else {
                                        theme::hex(theme::CONTAINER_HIGH)
                                    })
                                    .when(!(self.shield_open || verified), |el| {
                                        el.hover(|s| s.bg(theme::hex(theme::CONTAINER_HIGHEST)))
                                    })
                                    .child(icon(
                                        if verified {
                                            "icons/shield-check.svg"
                                        } else {
                                            "icons/shield-lock.svg"
                                        },
                                        px(20.),
                                        theme::hex(if self.shield_open || verified {
                                            theme::ACCENT
                                        } else {
                                            theme::ON_SURFACE_VARIANT
                                        }),
                                    )),
                            )
                            .child(
                                div()
                                    .id("footer-open-folder")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let _ = std::fs::create_dir_all(&save_dir);
                                        this.open_path(&save_dir, cx);
                                    }))
                                    .cursor_pointer()
                                    .w(px(54.))
                                    .h_full()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded_tl(px(8.))
                                    .rounded_bl(px(8.))
                                    .rounded_tr(px(24.))
                                    .rounded_br(px(24.))
                                    .bg(theme::hex(theme::CONTAINER_HIGH))
                                    .hover(|s| s.bg(theme::hex(theme::CONTAINER_HIGHEST)))
                                    .child(icon(
                                        "icons/folder.svg",
                                        px(20.),
                                        theme::hex(theme::ON_SURFACE_VARIANT),
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(3.))
                            .h(px(48.))
                            .child(self.speed_chip(
                                "spd-quiet",
                                "icons/feather.svg",
                                "Quiet",
                                SpeedPreset::Quiet,
                                0,
                                cx,
                            ))
                            .child(self.speed_chip(
                                "spd-balanced",
                                "icons/gauge.svg",
                                "Mid",
                                SpeedPreset::Balanced,
                                1,
                                cx,
                            ))
                            .child(self.speed_chip(
                                "spd-max",
                                "icons/flame.svg",
                                "Max",
                                SpeedPreset::Max,
                                2,
                                cx,
                            )),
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
            .py(px(12.))
            .pr(px(12.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .size_full()
                    .rounded(px(28.))
                    .bg(theme::hex(theme::SURFACE))
                    .overflow_hidden()
                    .child(self.render_pixel_search_bar(cx))
                    .child(
                        div()
                            .id("stage-body")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .px(px(28.))
                            .pb(px(28.))
                            .child(if show_search {
                                self.render_discover_home(cx).into_any_element()
                            } else if let Some(active) = focused {
                                self.render_torrent_stage(active, cx).into_any_element()
                            } else {
                                self.render_discover_home(cx).into_any_element()
                            }),
                    ),
            )
    }

    fn render_pixel_search_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let busy = self.search_loading || self.preflight_loading;
        let active_sources: Vec<(String, String)> = self
            .config
            .sources
            .iter()
            .filter(|s| self.search_source_filters.contains(&s.id))
            .map(|s| (s.id.clone(), s.name.clone()))
            .collect();

        div()
            .w_full()
            .flex()
            .items_center()
            .gap(px(12.))
            .px(px(28.))
            .pt(px(22.))
            .pb(px(18.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(14.))
                    .h(px(60.))
                    .pl(px(22.))
                    .pr(px(8.))
                    .rounded(px(30.))
                    .bg(theme::hex(theme::CONTAINER_HIGH))
                    .child(icon(
                        "icons/search.svg",
                        px(21.),
                        theme::hex(theme::ON_SURFACE_VARIANT),
                    ))
                    .children(active_sources.into_iter().map(|(sid, name)| {
                        div()
                            .id(SharedString::from(format!("clear-source-chip-{sid}")))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.toggle_source_filter(Some(sid.clone()), cx);
                            }))
                            .cursor_pointer()
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .h(px(38.))
                            .px(px(14.))
                            .rounded(px(19.))
                            .bg(theme::hex(theme::PRIMARY_CONTAINER))
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::hex(theme::ON_PRIMARY_CONTAINER))
                            .child(name)
                            .child(icon(
                                "icons/x.svg",
                                px(15.),
                                theme::hex(theme::ON_PRIMARY_CONTAINER),
                            ))
                    }))
                    .child(div().flex_1().min_w_0().child(self.omni_input.clone()))
                    .child(
                        div()
                            .id("bar-go")
                            .on_click(cx.listener(|this, _, _, cx| {
                                let v = this.omni_input.read(cx).value().to_string();
                                this.handle_omni_submit(v, cx);
                            }))
                            .cursor_pointer()
                            .flex_shrink_0()
                            .h(px(46.))
                            .px(px(26.))
                            .flex()
                            .items_center()
                            .rounded(px(23.))
                            .bg(theme::hex(theme::PRIMARY))
                            .hover(|s| s.opacity(0.92))
                            .text_size(px(17.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::hex(theme::ON_PRIMARY))
                            .child(if busy { "…" } else { "Search" }),
                    ),
            )
            .child(
                div()
                    .id("sb-add-torrent")
                    .on_click(cx.listener(|this, _, _, cx| this.pick_torrent_file(cx)))
                    .cursor_pointer()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(px(60.))
                    .h(px(60.))
                    .rounded(px(20.))
                    .bg(theme::hex(theme::PRIMARY_CONTAINER))
                    .hover(|s| s.opacity(0.92))
                    .child(icon(
                        "icons/file-plus.svg",
                        px(24.),
                        theme::hex(theme::ON_PRIMARY_CONTAINER),
                    )),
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
        let stream_only = t.stream_only;
        let has_media = t.files.iter().any(|f| f.selected && f.is_media);
        let pct = (t.progress * 100.0).round() as u32;
        let remaining = t.selected_bytes.saturating_sub(t.downloaded_bytes);
        let primary_path = t.primary_path.clone();
        let clean_title_for_watch = t.parsed.clean_title.clone();

        let mut tags = Vec::new();
        if stream_only {
            tags.push("Stream · 0 B disk".to_string());
        }
        if let Some(res) = &t.parsed.resolution {
            tags.push(res.clone());
        }
        for b in t.parsed.badges.iter().take(2) {
            tags.push(b.clone());
        }
        tags.push(format_bytes(t.selected_bytes));

        let file_count = t.files.len();

        div()
            .flex()
            .flex_col()
            .gap(px(20.))
            .w_full()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(16.))
                            .w_full()
                            .min_w_0()
                            .child(category_avatar(t.parsed.category, px(58.), px(28.)))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(4.))
                                    .flex_1()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .text_size(px(26.))
                                            .line_height(px(32.))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(theme::hex(theme::ON_SURFACE))
                                            .child(t.parsed.clean_title.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_base()
                                            .text_color(theme::hex(theme::ON_SURFACE_VARIANT))
                                            .child(tags.join("  ·  ")),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(12.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .when(!stream_only && completed, |row| {
                                        row.child(
                                            div()
                                                .id("stage-open")
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.open_path(&primary_path, cx);
                                                }))
                                                .cursor_pointer()
                                                .flex()
                                                .items_center()
                                                .gap_2()
                                                .h(px(46.))
                                                .px(px(22.))
                                                .rounded(px(23.))
                                                .bg(theme::hex(theme::PRIMARY))
                                                .hover(|s| s.opacity(0.92))
                                                .text_base()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme::hex(theme::ON_PRIMARY))
                                                .child(icon(
                                                    "icons/open.svg",
                                                    px(18.),
                                                    theme::hex(theme::ON_PRIMARY),
                                                ))
                                                .child("Open"),
                                        )
                                    })
                                    .when(stream_only || has_media, |row| {
                                        let wid = id.clone();
                                        let wtitle = clean_title_for_watch.clone();
                                        let primary_watch = stream_only || !completed;
                                        row.child(
                                            div()
                                                .id("stage-watch")
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.watch_torrent_file(
                                                        &wid, None, &wtitle, cx,
                                                    );
                                                }))
                                                .cursor_pointer()
                                                .flex()
                                                .items_center()
                                                .gap_2()
                                                .h(px(46.))
                                                .px(px(22.))
                                                .rounded(px(23.))
                                                .bg(if primary_watch {
                                                    theme::hex(theme::PRIMARY)
                                                } else {
                                                    theme::hex(theme::PRIMARY_CONTAINER)
                                                })
                                                .hover(|s| s.opacity(0.92))
                                                .text_base()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme::hex(if primary_watch {
                                                    theme::ON_PRIMARY
                                                } else {
                                                    theme::ON_PRIMARY_CONTAINER
                                                }))
                                                .child(icon(
                                                    "icons/play.svg",
                                                    px(16.),
                                                    theme::hex(if primary_watch {
                                                        theme::ON_PRIMARY
                                                    } else {
                                                        theme::PRIMARY
                                                    }),
                                                ))
                                                .child("Watch"),
                                        )
                                    })
                                    .when(!completed, |row| {
                                        let pid = id.clone();
                                        let primary_pause = !stream_only && !has_media;
                                        row.child(
                                            div()
                                                .id("stage-pause")
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.engine.toggle_pause(&pid);
                                                    cx.notify();
                                                }))
                                                .cursor_pointer()
                                                .flex()
                                                .items_center()
                                                .gap_2()
                                                .h(px(46.))
                                                .px(px(20.))
                                                .rounded(px(23.))
                                                .bg(if primary_pause && paused {
                                                    theme::hex(theme::PRIMARY)
                                                } else if paused {
                                                    theme::hex(theme::ACCENT_SOFT)
                                                } else {
                                                    theme::hex(theme::CONTAINER_HIGH)
                                                })
                                                .hover(|s| s.opacity(0.92))
                                                .text_base()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme::hex(
                                                    if primary_pause && paused {
                                                        theme::ON_PRIMARY
                                                    } else if paused {
                                                        theme::ACCENT
                                                    } else {
                                                        theme::ON_SURFACE
                                                    },
                                                ))
                                                .child(icon(
                                                    if paused {
                                                        "icons/play.svg"
                                                    } else {
                                                        "icons/pause.svg"
                                                    },
                                                    px(17.),
                                                    theme::hex(if primary_pause && paused {
                                                        theme::ON_PRIMARY
                                                    } else if paused {
                                                        theme::ACCENT
                                                    } else {
                                                        theme::ON_SURFACE
                                                    }),
                                                ))
                                                .child(if paused { "Resume" } else { "Pause" }),
                                        )
                                    })
                                    .when(stream_only || has_media, |row| {
                                        let cid = id.clone();
                                        row.child(
                                            div()
                                                .id("stage-copy-stream")
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.copy_stream_url(&cid, None, cx);
                                                }))
                                                .cursor_pointer()
                                                .flex()
                                                .items_center()
                                                .gap_2()
                                                .h(px(46.))
                                                .px(px(18.))
                                                .rounded(px(23.))
                                                .bg(theme::hex(theme::CONTAINER_HIGH))
                                                .hover(|s| s.bg(theme::hex(theme::CONTAINER_HIGHEST)))
                                                .text_base()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme::hex(theme::ON_SURFACE_VARIANT))
                                                .child(icon(
                                                    "icons/link.svg",
                                                    px(17.),
                                                    theme::hex(theme::ON_SURFACE_VARIANT),
                                                ))
                                                .child("Copy URL"),
                                        )
                                    })
                                    .when(!stream_only && has_media && !completed, |row| {
                                        let seq_id = id.clone();
                                        row.child(
                                            div()
                                                .id("stage-seq")
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.engine.toggle_sequential(&seq_id);
                                                    cx.notify();
                                                }))
                                                .cursor_pointer()
                                                .flex_shrink_0()
                                                .flex()
                                                .items_center()
                                                .gap_2()
                                                .h(px(46.))
                                                .px(px(18.))
                                                .rounded(if t.sequential {
                                                    px(23.)
                                                } else {
                                                    px(16.)
                                                })
                                                .bg(if t.sequential {
                                                    theme::hex(theme::PRIMARY_CONTAINER)
                                                } else {
                                                    theme::hex(theme::CONTAINER_HIGH)
                                                })
                                                .hover(|s| s.opacity(0.92))
                                                .text_base()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme::hex(if t.sequential {
                                                    theme::ON_PRIMARY_CONTAINER
                                                } else {
                                                    theme::ON_SURFACE_VARIANT
                                                }))
                                                .child(icon(
                                                    "icons/zap.svg",
                                                    px(17.),
                                                    theme::hex(if t.sequential {
                                                        theme::PRIMARY
                                                    } else {
                                                        theme::ON_SURFACE_VARIANT
                                                    }),
                                                ))
                                                .child("In order"),
                                        )
                                    }),
                            )
                            .child({
                                let rm_id = id.clone();
                                self.m3_action_circle(
                                    "stage-remove",
                                    "icons/trash.svg",
                                    false,
                                    true,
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
                    .gap(px(16.))
                    .p(px(26.))
                    .rounded(px(32.))
                    .bg(theme::hex(theme::CONTAINER))
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_baseline()
                                    .gap(px(16.))
                                    .child(
                                        div()
                                            .text_size(px(48.))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(theme::hex(theme::ACCENT))
                                            .child(if stream_only {
                                                format_bytes(t.ram_cached_bytes)
                                            } else {
                                                format!("{pct}%")
                                            }),
                                    )
                                    .child(
                                        div()
                                            .text_base()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme::hex(theme::ON_SURFACE_VARIANT))
                                            .child(if stream_only {
                                                format!(
                                                    "in RAM  ·  0 B on disk  ·  {} {}",
                                                    t.active_peers,
                                                    if t.active_peers == 1 { "peer" } else { "peers" }
                                                )
                                            } else if t.active_peers > 0 || completed {
                                                format!(
                                                    "{} / {}  ·  {} {}",
                                                    format_bytes(t.downloaded_bytes),
                                                    format_bytes(t.selected_bytes),
                                                    t.active_peers,
                                                    if t.active_peers == 1 { "peer" } else { "peers" }
                                                )
                                            } else {
                                                format!(
                                                    "{} / {}  ·  {}",
                                                    format_bytes(t.downloaded_bytes),
                                                    format_bytes(t.selected_bytes),
                                                    t.status_detail
                                                )
                                            }),
                                    ),
                            )
                            .child(if completed {
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .px(px(16.))
                                    .h(px(38.))
                                    .rounded(px(19.))
                                    .bg(theme::hex(theme::ACCENT_SOFT))
                                    .child(icon(
                                        "icons/check.svg",
                                        px(17.),
                                        theme::hex(theme::ACCENT),
                                    ))
                                    .child(
                                        div()
                                            .text_base()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme::hex(theme::ACCENT))
                                            .child("Ready"),
                                    )
                            } else {
                                div()
                                    .flex()
                                    .items_baseline()
                                    .gap_2p5()
                                    .child(
                                        div()
                                            .text_size(px(26.))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(theme::hex(theme::ON_SURFACE))
                                            .child(format_speed(t.speed_bps)),
                                    )
                                    .child(
                                        div()
                                            .text_base()
                                            .text_color(theme::hex(theme::ON_SURFACE_MUTED))
                                            .child(if stream_only {
                                                "RAM buffer".to_string()
                                            } else {
                                                format_eta(remaining, t.speed_bps)
                                            }),
                                    )
                            }),
                    )
                    .child(pixel_piece_bar(t.ribbon.clone(), completed, t.sequential))
                    .child(
                        div()
                            .w_full()
                            .h(px(86.))
                            .rounded(px(16.))
                            .overflow_hidden()
                            .child(pixel_velocity_wave(
                                t.speed_history_bps.clone(),
                                completed || paused,
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .children(t.files.iter().enumerate().map(|(i, f)| {
                        let f_idx = f.index;
                        let tid_inner = id.clone();
                        let f_name = f.display_path.clone();
                        let f_is_media = f.is_media;
                        let is_streaming_file = t.stream_file_index == Some(f_idx);
                        let pct_f = (f.progress * 100.0).round() as u32;
                        let f_icon = file_icon_path(&f.display_path);
                        let done_f = f.progress >= 0.999;
                        let is_first = i == 0;
                        let is_last = i + 1 == file_count;
                        let top_r = if is_first { px(28.) } else { px(8.) };
                        let bot_r = if is_last { px(28.) } else { px(8.) };

                        div()
                            .id(SharedString::from(format!("f-row-{f_idx}")))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if stream_only && f_is_media {
                                    this.watch_torrent_file(&tid_inner, Some(f_idx), &f_name, cx);
                                } else {
                                    this.engine.toggle_file_selection(&tid_inner, f_idx);
                                    cx.notify();
                                }
                            }))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(18.))
                            .px(px(22.))
                            .py(px(18.))
                            .rounded_tl(top_r)
                            .rounded_tr(top_r)
                            .rounded_bl(bot_r)
                            .rounded_br(bot_r)
                            .bg(if is_streaming_file {
                                theme::hex(theme::PRIMARY_CONTAINER)
                            } else {
                                theme::hex(theme::CONTAINER)
                            })
                            .when(!is_streaming_file, |el| {
                                el.hover(|s| s.bg(theme::hex(theme::CONTAINER_HIGH)))
                            })
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(16.))
                                    .min_w_0()
                                    .flex_1()
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .w(px(44.))
                                            .h(px(44.))
                                            .rounded(px(22.))
                                            .bg(if is_streaming_file {
                                                theme::hex_alpha(theme::ON_PRIMARY_CONTAINER, 0x24)
                                            } else if done_f {
                                                theme::hex(theme::ACCENT_SOFT)
                                            } else {
                                                theme::hex(theme::CONTAINER_HIGH)
                                            })
                                            .child(icon(
                                                if is_streaming_file {
                                                    "icons/play.svg"
                                                } else {
                                                    f_icon
                                                },
                                                px(if is_streaming_file { 16. } else { 20. }),
                                                theme::hex(if is_streaming_file {
                                                    theme::PRIMARY
                                                } else if done_f {
                                                    theme::ACCENT
                                                } else if f.selected {
                                                    theme::ON_SURFACE
                                                } else {
                                                    theme::ON_SURFACE_MUTED
                                                }),
                                            )),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .text_size(px(17.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(if f.selected {
                                                theme::hex(theme::ON_SURFACE)
                                            } else {
                                                theme::hex(theme::ON_SURFACE_MUTED)
                                            })
                                            .child(f.display_path.clone()),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .flex()
                                    .items_center()
                                    .gap(px(18.))
                                    .when(!stream_only, |row| {
                                        row.child(
                                            div()
                                                .w(px(96.))
                                                .h(px(8.))
                                                .rounded(px(4.))
                                                .bg(if is_streaming_file {
                                                    theme::hex_alpha(
                                                        theme::ON_PRIMARY_CONTAINER,
                                                        0x29,
                                                    )
                                                } else {
                                                    theme::hex(theme::CONTAINER_HIGHEST)
                                                })
                                                .overflow_hidden()
                                                .child(
                                                    div()
                                                        .h_full()
                                                        .rounded(px(4.))
                                                        .w(px(96. * f.progress.clamp(0.0, 1.0)))
                                                        .bg(theme::hex(theme::ACCENT)),
                                                ),
                                        )
                                    })
                                    .child(
                                        div()
                                            .w(px(92.))
                                            .flex()
                                            .justify_end()
                                            .text_base()
                                            .text_color(if is_streaming_file {
                                                theme::hex(theme::ON_PRIMARY_CONTAINER)
                                            } else {
                                                theme::hex(theme::ON_SURFACE_VARIANT)
                                            })
                                            .child(format_bytes(f.length)),
                                    )
                                    .when(!stream_only, |row| {
                                        row.child(
                                            div()
                                                .w(px(52.))
                                                .flex()
                                                .justify_end()
                                                .text_base()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme::hex(if done_f {
                                                    theme::ACCENT
                                                } else {
                                                    theme::ON_SURFACE_VARIANT
                                                }))
                                                .child(format!("{pct_f}%")),
                                        )
                                    }),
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

        if !self.search_source_filters.is_empty() {
            results.retain(|r| self.search_source_filters.contains(&r.source_id));
        }
        match self.search_sort {
            SortOrder::Seeders => results.sort_by_key(|a| std::cmp::Reverse(a.seeders)),
            SortOrder::Size => results.sort_by_key(|a| std::cmp::Reverse(a.size_bytes)),
        }

        if self.search_loading {
            return div()
                .flex()
                .items_center()
                .justify_center()
                .pt(px(120.))
                .gap_3()
                .child(icon("icons/search.svg", px(20.), theme::hex(theme::PRIMARY)))
                .child(
                    div()
                        .text_base()
                        .text_color(theme::hex(theme::ON_SURFACE_VARIANT))
                        .child(format!("Searching \"{}\"…", self.search_query)),
                )
                .into_any_element();
        }

        if !results.is_empty() || self.search_response.is_some() {
            let count = results.len();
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
                                .gap(px(8.))
                                .child(self.m3_filter_chip("sf-all", "All", None, cx))
                                .children(self.config.sources.iter().filter(|s| s.enabled).map(
                                    |s| {
                                        self.m3_filter_chip(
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
                                .gap(px(8.))
                                .child(self.m3_sort_chip("ss-seeders", "Seeders", SortOrder::Seeders, cx))
                                .child(self.m3_sort_chip("ss-size", "Size", SortOrder::Size, cx)),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(3.))
                        .children(results.into_iter().enumerate().map(|(i, item)| {
                            let click_item = item.clone();
                            let top_r = if i == 0 { px(24.) } else { px(6.) };
                            let bot_r = if i + 1 == count { px(24.) } else { px(6.) };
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
                                .px(px(22.))
                                .py(px(18.))
                                .rounded_tl(top_r)
                                .rounded_tr(top_r)
                                .rounded_bl(bot_r)
                                .rounded_br(bot_r)
                                .bg(theme::hex(theme::CONTAINER))
                                .hover(|s| s.bg(theme::hex(theme::CONTAINER_HIGH)))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(16.))
                                        .min_w_0()
                                        .flex_1()
                                        .child(category_avatar(item.parsed.category, px(48.), px(22.)))
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap(px(4.))
                                                .flex_1()
                                                .min_w_0()
                                                .child(
                                                    div()
                                                        .text_size(px(17.))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(theme::hex(theme::ON_SURFACE))
                                                        .child(item.parsed.clean_title.clone()),
                                                )
                                                .child(
                                                    div()
                                                        .text_base()
                                                        .text_color(theme::hex(
                                                            theme::ON_SURFACE_MUTED,
                                                        ))
                                                        .child(sub),
                                                ),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .flex()
                                        .items_center()
                                        .gap(px(16.))
                                        .child(
                                            div()
                                                .min_w(px(64.))
                                                .h(px(36.))
                                                .px(px(14.))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .rounded(px(18.))
                                                .bg(theme::hex(theme::ACCENT_SOFT))
                                                .text_base()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme::hex(theme::ACCENT))
                                                .child(format!("{}", item.seeders)),
                                        )
                                        .child(
                                            div()
                                                .w(px(100.))
                                                .flex()
                                                .justify_end()
                                                .text_base()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme::hex(theme::ON_SURFACE_VARIANT))
                                                .child(format_bytes(item.size_bytes)),
                                        ),
                                )
                        })),
                )
                .into_any_element();
        }

        let src_count = self.config.sources.len();

        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .children(self.config.sources.iter().enumerate().map(|(i, s)| {
                        let sid = s.id.clone();
                        let top_r = if i == 0 { px(28.) } else { px(8.) };
                        let bot_r = if i + 1 == src_count { px(28.) } else { px(8.) };
                        let active_filter = self.search_source_filters.contains(&s.id);
                        let ready = s.enabled && (!s.requires_auth() || s.has_auth());
                        let subtitle = if s.requires_auth() && !s.has_auth() {
                            "Sign in to search & download".to_string()
                        } else {
                            s.base_url.clone()
                        };

                        div()
                            .id(SharedString::from(format!("home-src-{}", s.id)))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.select_source_for_search(sid.clone(), window, cx);
                            }))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .justify_between()
                            .px(px(22.))
                            .py(px(18.))
                            .rounded_tl(top_r)
                            .rounded_tr(top_r)
                            .rounded_bl(bot_r)
                            .rounded_br(bot_r)
                            .bg(if active_filter {
                                theme::hex(theme::PRIMARY_CONTAINER)
                            } else {
                                theme::hex(theme::CONTAINER)
                            })
                            .when(!active_filter, |el| {
                                el.hover(|st| st.bg(theme::hex(theme::CONTAINER_HIGH)))
                            })
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(16.))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .w(px(46.))
                                            .h(px(46.))
                                            .rounded(px(23.))
                                            .bg(if ready {
                                                theme::hex(theme::ACCENT_SOFT)
                                            } else {
                                                theme::hex(theme::CONTAINER_HIGH)
                                            })
                                            .child(icon(
                                                "icons/globe.svg",
                                                px(21.),
                                                theme::hex(if ready {
                                                    theme::ACCENT
                                                } else if s.requires_auth() && !s.has_auth() {
                                                    theme::TERTIARY
                                                } else {
                                                    theme::ON_SURFACE_MUTED
                                                }),
                                            )),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(2.))
                                            .child(
                                                div()
                                                    .text_size(px(17.))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(theme::hex(theme::ON_SURFACE))
                                                    .child(s.name.clone()),
                                            )
                                            .child(
                                                div()
                                                    .text_base()
                                                    .text_color(theme::hex(
                                                        if s.requires_auth() && !s.has_auth() {
                                                            theme::TERTIARY
                                                        } else {
                                                            theme::ON_SURFACE_MUTED
                                                        },
                                                    ))
                                                    .child(subtitle),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(12.))
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("cfg-src-{}", s.id)))
                                            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                cx.stop_propagation();
                                            })
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.open_sources(cx);
                                            }))
                                            .cursor_pointer()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .w(px(40.))
                                            .h(px(40.))
                                            .rounded(px(20.))
                                            .hover(|st| st.bg(theme::hex(theme::CONTAINER_HIGHEST)))
                                            .child(icon(
                                                "icons/sliders.svg",
                                                px(17.),
                                                theme::hex(theme::ON_SURFACE_MUTED),
                                            )),
                                    )
                                    .child(icon(
                                        "icons/search.svg",
                                        px(20.),
                                        theme::hex(if ready {
                                            theme::ACCENT
                                        } else {
                                            theme::ON_SURFACE_MUTED
                                        }),
                                    )),
                            )
                    }))
            .into_any_element()
    }

    pub fn render_sources_sheet(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let cfg_path_open = self.config_path.clone();
        let log_path_open = laddaner_core::Config::log_file_path();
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
            .bg(theme::hex_alpha(0x000000, 0x99))
            .child(
                div()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .flex()
                    .flex_col()
                    .w(px(780.))
                    .max_h(px(720.))
                    .p(px(28.))
                    .gap(px(20.))
                    .rounded(px(32.))
                    .bg(theme::hex(theme::SURFACE))
                    .shadow(theme::dialog_shadow())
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
                                    .child(icon(
                                        "icons/globe.svg",
                                        px(22.),
                                        theme::hex(theme::PRIMARY),
                                    ))
                                    .child(
                                        div()
                                            .text_2xl()
                                            .font_weight(FontWeight::BOLD)
                                            .child("Sources"),
                                    ),
                            )
                            .child(self.m3_icon_btn(
                                "sources-close",
                                "icons/x.svg",
                                false,
                                false,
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
                            .gap(px(12.))
                            .children(self.config.sources.iter().map(|src| {
                                let id = src.id.clone();
                                let id_toggle = id.clone();
                                let id_test = id.clone();
                                let id_auth = id.clone();
                                let is_rutracker =
                                    src.kind == laddaner_core::SourceKind::RuTracker;
                                let signed_in = !src.cookie.trim().is_empty();
                                let testing = self.source_testing.contains(&id);
                                let test_status = self.source_test_status.get(&id).cloned();
                                let test_ok = matches!(&test_status, Some(Ok(_)));
                                let test_err = match test_status {
                                    Some(Err(err)) => Some(err),
                                    _ => None,
                                };
                                let fields = self.source_fields.get(&id);

                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(14.))
                                    .p(px(20.))
                                    .rounded(px(24.))
                                    .bg(theme::hex(theme::CONTAINER))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap(px(12.))
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap_3()
                                                    .min_w_0()
                                                    .child(
                                                        div()
                                                            .text_xl()
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .text_color(if src.enabled {
                                                                theme::hex(theme::ON_SURFACE)
                                                            } else {
                                                                theme::hex(theme::ON_SURFACE_MUTED)
                                                            })
                                                            .child(src.name.clone()),
                                                    )
                                                    .when(test_ok, |row| {
                                                        row.child(icon(
                                                            "icons/check.svg",
                                                            px(20.),
                                                            theme::hex(theme::ACCENT),
                                                        ))
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .flex_shrink_0()
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(12.))
                                                    .when(is_rutracker, |row| {
                                                        row.child(
                                                            div()
                                                                .id(SharedString::from(format!(
                                                                    "auth-src-{id_auth}"
                                                                )))
                                                                .on_click(cx.listener(
                                                                    move |this, _, window, cx| {
                                                                        if signed_in {
                                                                            this.sign_out_source(
                                                                                &id_auth, cx,
                                                                            );
                                                                        } else {
                                                                            this.sources_open =
                                                                                false;
                                                                            this.open_auth_prompt(
                                                                                id_auth.clone(),
                                                                                window,
                                                                                cx,
                                                                            );
                                                                        }
                                                                    },
                                                                ))
                                                                .cursor_pointer()
                                                                .h(px(42.))
                                                                .px(px(18.))
                                                                .flex()
                                                                .items_center()
                                                                .rounded(px(21.))
                                                                .bg(if signed_in {
                                                                    theme::hex(theme::CONTAINER_HIGH)
                                                                } else {
                                                                    theme::hex(
                                                                        theme::PRIMARY_CONTAINER,
                                                                    )
                                                                })
                                                                .hover(|s| s.opacity(0.9))
                                                                .text_base()
                                                                .font_weight(FontWeight::SEMIBOLD)
                                                                .text_color(if signed_in {
                                                                    theme::hex(
                                                                        theme::ON_SURFACE_VARIANT,
                                                                    )
                                                                } else {
                                                                    theme::hex(
                                                                        theme::ON_PRIMARY_CONTAINER,
                                                                    )
                                                                })
                                                                .child(if signed_in {
                                                                    "Sign out"
                                                                } else {
                                                                    "Sign in"
                                                                }),
                                                        )
                                                    })
                                                    .child(self.m3_icon_btn(
                                                        SharedString::from(format!("test-{id}")),
                                                        "icons/activity.svg",
                                                        testing,
                                                        false,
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
                                                                move |this, _, window, cx| {
                                                                    this.toggle_source_enabled(
                                                                        &id_toggle,
                                                                        window,
                                                                        cx,
                                                                    );
                                                                },
                                                            ))
                                                            .cursor_pointer()
                                                            .child(m3_switch(src.enabled, false)),
                                                    ),
                                            ),
                                    )
                                    .when_some(fields, |row, f| {
                                        if let Some(api_key) = &f.api_key {
                                            row.child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .gap(px(10.))
                                                    .child(f.url.clone())
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .gap(px(10.))
                                                            .child(
                                                                div()
                                                                    .flex_1()
                                                                    .min_w_0()
                                                                    .child(api_key.clone()),
                                                            )
                                                            .child(
                                                                div()
                                                                    .w(px(220.))
                                                                    .child(f.proxy.clone()),
                                                            ),
                                                    ),
                                            )
                                        } else {
                                            row.child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(10.))
                                                    .child(
                                                        div()
                                                            .flex_1()
                                                            .min_w_0()
                                                            .child(f.url.clone()),
                                                    )
                                                    .child(
                                                        div()
                                                            .w(px(220.))
                                                            .child(f.proxy.clone()),
                                                    ),
                                            )
                                        }
                                    })
                                    .when_some(test_err, |card, err| {
                                        card.child(
                                            div()
                                                .px(px(16.))
                                                .py(px(12.))
                                                .rounded(px(16.))
                                                .bg(theme::hex(theme::ERROR_CONTAINER))
                                                .text_base()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme::hex(theme::ON_ERROR_CONTAINER))
                                                .child(err),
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
                                    .gap(px(10.))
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
                                            .h(px(46.))
                                            .px(px(18.))
                                            .rounded(px(23.))
                                            .bg(theme::hex(theme::CONTAINER_HIGH))
                                            .hover(|s| s.bg(theme::hex(theme::CONTAINER_HIGHEST)))
                                            .text_base()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme::hex(theme::ON_SURFACE))
                                            .child(icon(
                                                "icons/folder.svg",
                                                px(18.),
                                                theme::hex(theme::PRIMARY),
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
                                            .flex()
                                            .items_center()
                                            .h(px(46.))
                                            .px(px(18.))
                                            .rounded(px(23.))
                                            .bg(theme::hex(theme::CONTAINER_HIGH))
                                            .hover(|s| s.bg(theme::hex(theme::CONTAINER_HIGHEST)))
                                            .text_base()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme::hex(theme::ON_SURFACE_VARIANT))
                                            .child("config.toml"),
                                    )
                                    .child(
                                        div()
                                            .id("open-log-file")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.open_path(&log_path_open, cx);
                                            }))
                                            .cursor_pointer()
                                            .flex()
                                            .items_center()
                                            .h(px(46.))
                                            .px(px(18.))
                                            .rounded(px(23.))
                                            .bg(theme::hex(theme::CONTAINER_HIGH))
                                            .hover(|s| s.bg(theme::hex(theme::CONTAINER_HIGHEST)))
                                            .text_base()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(theme::hex(theme::ON_SURFACE_VARIANT))
                                            .child("Logs"),
                                    ),
                            )
                            .child(
                                div()
                                    .id("save-sources-btn")
                                    .on_click(cx.listener(|this, _, _, cx| this.save_sources(cx)))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .gap_2p5()
                                    .h(px(50.))
                                    .px(px(28.))
                                    .rounded(px(25.))
                                    .bg(theme::hex(theme::PRIMARY))
                                    .text_size(px(17.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::hex(theme::ON_PRIMARY))
                                    .child(icon(
                                        "icons/check.svg",
                                        px(19.),
                                        theme::hex(theme::ON_PRIMARY),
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
            .bg(theme::hex_alpha(0x000000, 0x99))
            .child(
                div()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .flex()
                    .flex_col()
                    .gap(px(20.))
                    .w(px(500.))
                    .p(px(28.))
                    .rounded(px(32.))
                    .bg(theme::hex(theme::SURFACE))
                    .shadow(theme::dialog_shadow())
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
                                    .child(icon(
                                        if dl_only {
                                            "icons/shield-lock.svg"
                                        } else {
                                            "icons/shield-off.svg"
                                        },
                                        px(24.),
                                        theme::hex(if dl_only {
                                            theme::PRIMARY
                                        } else {
                                            theme::TERTIARY
                                        }),
                                    ))
                                    .child(
                                        div()
                                            .text_2xl()
                                            .font_weight(FontWeight::BOLD)
                                            .child(if dl_only {
                                                "Download-Only Guard"
                                            } else {
                                                "Guard Off"
                                            }),
                                    ),
                            )
                            .child(self.m3_icon_btn(
                                "shield-close",
                                "icons/x.svg",
                                false,
                                false,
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
                            .gap(px(8.))
                            .child(self.icon_metric(
                                "icons/arrow-up.svg",
                                "Uploaded",
                                format_bytes(out_total),
                                if out_total == 0 {
                                    theme::PRIMARY
                                } else {
                                    theme::TERTIARY
                                },
                            ))
                            .child(self.icon_metric(
                                "icons/arrow-down.svg",
                                "Downloaded",
                                format_bytes(b.download_piece_payload_bytes),
                                theme::ON_SURFACE,
                            ))
                            .child(self.icon_metric(
                                "icons/shield-check.svg",
                                "Blocked",
                                blocked_total.to_string(),
                                theme::ON_SURFACE_VARIANT,
                            )),
                    )
                    .when_some(self.self_test_report.as_ref(), |panel, rep| {
                        panel.child(
                            div()
                                .flex()
                                .items_center()
                                .justify_center()
                                .gap_2()
                                .text_base()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme::hex(if rep.passed {
                                    theme::ACCENT
                                } else {
                                    theme::ERROR
                                }))
                                .child(icon(
                                    "icons/check.svg",
                                    px(18.),
                                    theme::hex(if rep.passed {
                                        theme::ACCENT
                                    } else {
                                        theme::ERROR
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
                            .h(px(54.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .gap_2p5()
                            .rounded(px(27.))
                            .bg(theme::hex(theme::PRIMARY))
                            .hover(|s| s.opacity(0.92))
                            .text_size(px(17.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::hex(theme::ON_PRIMARY))
                            .child(icon(
                                "icons/shield-check.svg",
                                px(19.),
                                theme::hex(theme::ON_PRIMARY),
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
        let has_media = pf
            .meta
            .files
            .iter()
            .any(|f| pf.selected_files.contains(&f.index) && f.is_media);
        let file_count = pf.meta.files.len();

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
            .bg(theme::hex_alpha(0x000000, 0xA8))
            .child(
                div()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .flex()
                    .flex_col()
                    .gap(px(20.))
                    .w(px(720.))
                    .max_h(px(680.))
                    .p(px(28.))
                    .rounded(px(32.))
                    .bg(theme::hex(theme::SURFACE))
                    .shadow(theme::dialog_shadow())
                    .child(
                        div()
                            .flex()
                            .items_start()
                            .justify_between()
                            .gap_4()
                            .child(
                                div()
                                    .flex()
                                    .items_start()
                                    .gap(px(16.))
                                    .flex_1()
                                    .min_w_0()
                                    .child(category_avatar(parsed.category, px(48.), px(22.)))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(4.))
                                            .flex_1()
                                            .min_w_0()
                                            .child(
                                                div()
                                                    .text_2xl()
                                                    .font_weight(FontWeight::BOLD)
                                                    .child(parsed.clean_title),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap_3()
                                                    .text_base()
                                                    .text_color(theme::hex(theme::ON_SURFACE_MUTED))
                                                    .child(format_bytes(selected_bytes))
                                                    .when_some(pf.seeders, |row, s| {
                                                        row.child(format!("·  {s} seeders"))
                                                    }),
                                            ),
                                    ),
                            )
                            .child(self.m3_icon_btn(
                                "preflight-close",
                                "icons/x.svg",
                                false,
                                false,
                                cx.listener(|this, _, _, cx| {
                                    this.preflight = None;
                                    cx.notify();
                                }),
                            )),
                    )
                    .child(
                        div()
                            .id("preflight-file-list")
                            .max_h(px(340.))
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .gap(px(3.))
                            .children(pf.meta.files.iter().enumerate().map(|(i, f)| {
                                let idx = f.index;
                                let selected = pf.selected_files.contains(&idx);
                                let top_r = if i == 0 { px(20.) } else { px(6.) };
                                let bot_r = if i + 1 == file_count { px(20.) } else { px(6.) };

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
                                    .gap_4()
                                    .px(px(18.))
                                    .py(px(14.))
                                    .rounded_tl(top_r)
                                    .rounded_tr(top_r)
                                    .rounded_bl(bot_r)
                                    .rounded_br(bot_r)
                                    .bg(theme::hex(theme::CONTAINER))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_3()
                                            .flex_1()
                                            .min_w_0()
                                            .child(
                                                div()
                                                    .flex_shrink_0()
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .w(px(26.))
                                                    .h(px(26.))
                                                    .rounded(px(8.))
                                                    .bg(if selected {
                                                        theme::hex(theme::PRIMARY)
                                                    } else {
                                                        theme::hex(theme::CONTAINER_HIGHEST)
                                                    })
                                                    .when(selected, |box_el| {
                                                        box_el.child(icon(
                                                            "icons/check.svg",
                                                            px(16.),
                                                            theme::hex(theme::ON_PRIMARY),
                                                        ))
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .text_size(px(17.))
                                                    .text_color(if selected {
                                                        theme::hex(theme::ON_SURFACE)
                                                    } else {
                                                        theme::hex(theme::ON_SURFACE_MUTED)
                                                    })
                                                    .child(f.display_path.clone()),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .text_base()
                                            .text_color(theme::hex(theme::ON_SURFACE_MUTED))
                                            .child(format_bytes(f.length)),
                                    )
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
                                    .gap_2p5()
                                    .h(px(52.))
                                    .px(px(20.))
                                    .rounded(if pf.sequential { px(26.) } else { px(16.) })
                                    .bg(if pf.sequential {
                                        theme::hex(theme::PRIMARY_CONTAINER)
                                    } else {
                                        theme::hex(theme::CONTAINER_HIGH)
                                    })
                                    .hover(|s| s.opacity(0.92))
                                    .text_base()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::hex(if pf.sequential {
                                        theme::ON_PRIMARY_CONTAINER
                                    } else {
                                        theme::ON_SURFACE_VARIANT
                                    }))
                                    .child(icon(
                                        "icons/zap.svg",
                                        px(18.),
                                        theme::hex(if pf.sequential {
                                            theme::PRIMARY
                                        } else {
                                            theme::ON_SURFACE_VARIANT
                                        }),
                                    ))
                                    .child("Stream in order"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(10.))
                                    .when(has_media, |row| {
                                        row.child(
                                            div()
                                                .id("preflight-stream")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.confirm_preflight_stream(cx);
                                                }))
                                                .cursor_pointer()
                                                .flex()
                                                .items_center()
                                                .gap_2()
                                                .h(px(52.))
                                                .px(px(24.))
                                                .rounded(px(26.))
                                                .bg(theme::hex(theme::PRIMARY_CONTAINER))
                                                .hover(|s| s.opacity(0.92))
                                                .text_size(px(17.))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(theme::hex(theme::ON_PRIMARY_CONTAINER))
                                                .child(icon(
                                                    "icons/play.svg",
                                                    px(16.),
                                                    theme::hex(theme::PRIMARY),
                                                ))
                                                .child("Stream"),
                                        )
                                    })
                                    .child(
                                        div()
                                            .id("preflight-confirm")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.confirm_preflight(cx);
                                            }))
                                            .cursor_pointer()
                                            .flex()
                                            .items_center()
                                            .gap_2p5()
                                            .h(px(52.))
                                            .px(px(28.))
                                            .rounded(px(26.))
                                            .bg(if dl_only {
                                                theme::hex(theme::PRIMARY)
                                            } else {
                                                theme::hex(theme::TERTIARY)
                                            })
                                            .hover(|s| s.opacity(0.92))
                                            .text_size(px(17.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(if dl_only {
                                                theme::hex(theme::ON_PRIMARY)
                                            } else {
                                                theme::hex(theme::ON_TERTIARY)
                                            })
                                            .child(icon(
                                                "icons/arrow-down.svg",
                                                px(19.),
                                                if dl_only {
                                                    theme::hex(theme::ON_PRIMARY)
                                                } else {
                                                    theme::hex(theme::ON_TERTIARY)
                                                },
                                            ))
                                            .child("Download"),
                                    ),
                            ),
                    ),
            )
            .into_any_element()
    }

    pub fn render_auth_prompt_sheet(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(source_id) = self.auth_prompt_source.as_ref() else {
            return div().into_any_element();
        };
        let source_name = self
            .config
            .sources
            .iter()
            .find(|s| &s.id == source_id)
            .map(|s| s.name.clone())
            .unwrap_or_else(|| "RuTracker".to_string());
        let busy = self.auth_busy;

        div()
            .id("auth-prompt-backdrop")
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                if !this.auth_busy {
                    this.auth_prompt_source = None;
                    cx.notify();
                }
            }))
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(theme::hex_alpha(0x000000, 0xA8))
            .child(
                div()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .flex()
                    .flex_col()
                    .gap(px(20.))
                    .w(px(540.))
                    .p(px(32.))
                    .rounded(px(32.))
                    .bg(theme::hex(theme::SURFACE))
                    .shadow(theme::dialog_shadow())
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
                                    .child(icon(
                                        "icons/globe.svg",
                                        px(24.),
                                        theme::hex(theme::ACCENT),
                                    ))
                                    .child(
                                        div()
                                            .text_2xl()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(theme::hex(theme::ON_SURFACE))
                                            .child(format!("Sign in to {source_name}")),
                                    ),
                            )
                            .child(self.m3_icon_btn(
                                "auth-prompt-close",
                                "icons/x.svg",
                                false,
                                false,
                                cx.listener(|this, _, _, cx| {
                                    this.auth_prompt_source = None;
                                    this.auth_busy = false;
                                    cx.notify();
                                }),
                            )),
                    )
                    .child(
                        div()
                            .id("auth-browser-btn")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.start_browser_signin(cx);
                            }))
                            .cursor_pointer()
                            .h(px(60.))
                            .px(px(28.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .gap_3()
                            .rounded(px(30.))
                            .bg(theme::hex(theme::PRIMARY))
                            .hover(|s| s.opacity(0.92))
                            .text_size(px(17.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme::hex(theme::ON_PRIMARY))
                            .child(icon(
                                "icons/log-in.svg",
                                px(21.),
                                theme::hex(theme::ON_PRIMARY),
                            ))
                            .child(if busy {
                                "Waiting for sign-in…"
                            } else {
                                "Sign in with browser"
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(14.))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(12.))
                                    .p(px(20.))
                                    .rounded(px(24.))
                                    .bg(theme::hex(theme::CONTAINER))
                                    .child(self.auth_user_input.clone())
                                    .child(self.auth_pass_input.clone()),
                            )
                            .child(
                                div()
                                    .id("auth-password-submit")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.submit_password_signin(cx);
                                    }))
                                    .cursor_pointer()
                                    .h(px(54.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded(px(27.))
                                    .bg(theme::hex(theme::CONTAINER))
                                    .hover(|s| s.bg(theme::hex(theme::CONTAINER_HIGHEST)))
                                    .text_base()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme::hex(theme::ON_SURFACE))
                                    .child("Sign in directly"),
                            ),
                    )
                    .when_some(self.auth_error.as_ref(), |modal, err| {
                        modal.child(
                            div()
                                .px(px(16.))
                                .py(px(12.))
                                .rounded(px(16.))
                                .bg(theme::hex(theme::ERROR_CONTAINER))
                                .text_base()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme::hex(theme::ON_ERROR_CONTAINER))
                                .child(err.clone()),
                        )
                    }),
            )
            .into_any_element()
    }

    pub fn render_toasts(&self) -> impl IntoElement {
        let Some(latest) = self.toasts.last() else {
            return div().into_any_element();
        };
        let (bg, fg) = match latest.tone {
            ToastTone::Jade => (theme::ACCENT_SOFT, theme::ON_PRIMARY_CONTAINER),
            ToastTone::Azure => (theme::SECONDARY_CONTAINER, theme::ON_SECONDARY_CONTAINER),
            ToastTone::Amber => (theme::CONTAINER_HIGH, theme::TERTIARY),
            ToastTone::Coral => (theme::ERROR_CONTAINER, theme::ON_ERROR_CONTAINER),
        };

        div()
            .absolute()
            .bottom(px(24.))
            .right(px(28.))
            .max_w(px(520.))
            .flex()
            .items_center()
            .gap(px(10.))
            .min_h(px(50.))
            .px(px(22.))
            .py(px(12.))
            .rounded(px(25.))
            .bg(theme::hex(bg))
            .shadow(theme::dialog_shadow())
            .child(
                div()
                    .text_base()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme::hex(fg))
                    .child(latest.message.clone()),
            )
            .into_any_element()
    }

    fn m3_action_circle(
        &self,
        id: impl Into<SharedString>,
        svg_path: &'static str,
        active: bool,
        danger: bool,
        on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
    ) -> AnyElement {
        let (bg, fg) = if danger {
            (theme::CONTAINER_HIGH, theme::ON_SURFACE_VARIANT)
        } else if active {
            (theme::ACCENT_SOFT, theme::ACCENT)
        } else {
            (theme::CONTAINER_HIGH, theme::ON_SURFACE)
        };

        div()
            .id(id.into())
            .on_click(on_click)
            .cursor_pointer()
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .w(px(52.))
            .h(px(52.))
            .rounded(px(26.))
            .bg(theme::hex(bg))
            .when(danger || !active, |el| {
                el.hover(|s| {
                    s.bg(if danger {
                        theme::hex(theme::ERROR_CONTAINER)
                    } else {
                        theme::hex(theme::CONTAINER_HIGHEST)
                    })
                })
            })
            .child(icon(svg_path, px(22.), theme::hex(fg)))
            .into_any_element()
    }

    fn m3_icon_btn(
        &self,
        id: impl Into<SharedString>,
        svg_path: &'static str,
        active: bool,
        _danger: bool,
        on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
    ) -> AnyElement {
        div()
            .id(id.into())
            .on_click(on_click)
            .cursor_pointer()
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .w(px(44.))
            .h(px(44.))
            .rounded(px(22.))
            .bg(if active {
                theme::hex(theme::ACCENT_SOFT)
            } else {
                theme::hex(theme::CONTAINER_HIGH)
            })
            .when(!active, |el| {
                el.hover(|s| s.bg(theme::hex(theme::CONTAINER_HIGHEST)))
            })
            .child(icon(
                svg_path,
                px(20.),
                theme::hex(if active {
                    theme::ACCENT
                } else {
                    theme::ON_SURFACE_VARIANT
                }),
            ))
            .into_any_element()
    }

    fn speed_chip(
        &self,
        id: &'static str,
        svg_path: &'static str,
        label: &'static str,
        preset: SpeedPreset,
        pos: u8,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let active = self.config.speed_preset == preset;
        let (tl, bl, tr, br) = if active {
            (px(22.), px(22.), px(22.), px(22.))
        } else {
            match pos {
                0 => (px(22.), px(22.), px(8.), px(8.)),
                2 => (px(8.), px(8.), px(22.), px(22.)),
                _ => (px(8.), px(8.), px(8.), px(8.)),
            }
        };

        div()
            .id(id)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.set_speed_preset(preset, cx);
            }))
            .cursor_pointer()
            .flex_1()
            .h_full()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(6.))
            .rounded_tl(tl)
            .rounded_bl(bl)
            .rounded_tr(tr)
            .rounded_br(br)
            .bg(if active {
                theme::hex(theme::PRIMARY)
            } else {
                theme::hex(theme::CONTAINER)
            })
            .when(!active, |el| {
                el.hover(|s| s.bg(theme::hex(theme::CONTAINER_HIGH)))
            })
            .child(icon(
                svg_path,
                px(16.),
                theme::hex(if active {
                    theme::ON_PRIMARY
                } else {
                    theme::ON_SURFACE_MUTED
                }),
            ))
            .when(active, |el| {
                el.child(
                    div()
                        .text_base()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::hex(theme::ON_PRIMARY))
                        .child(label),
                )
            })
    }

    fn m3_filter_chip(
        &self,
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        source_id: Option<String>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let active = match &source_id {
            None => self.search_source_filters.is_empty(),
            Some(id) => self.search_source_filters.contains(id),
        };
        div()
            .id(id.into())
            .on_click(cx.listener(move |this, _, _, cx| {
                this.toggle_source_filter(source_id.clone(), cx);
            }))
            .cursor_pointer()
            .flex_shrink_0()
            .h(px(44.))
            .px(px(20.))
            .flex()
            .items_center()
            .rounded(px(22.))
            .bg(if active {
                theme::hex(theme::ACCENT_SOFT)
            } else {
                theme::hex(theme::CONTAINER)
            })
            .when(!active, |el| {
                el.hover(|s| s.bg(theme::hex(theme::CONTAINER_HIGH)))
            })
            .text_base()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme::hex(if active {
                theme::ACCENT
            } else {
                theme::ON_SURFACE_VARIANT
            }))
            .child(label.into())
            .into_any_element()
    }

    fn m3_sort_chip(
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
            .flex_shrink_0()
            .h(px(44.))
            .px(px(20.))
            .flex()
            .items_center()
            .rounded(px(22.))
            .bg(if active {
                theme::hex(theme::SECONDARY_CONTAINER)
            } else {
                theme::hex(theme::CONTAINER)
            })
            .when(!active, |el| {
                el.hover(|s| s.bg(theme::hex(theme::CONTAINER_HIGH)))
            })
            .text_base()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme::hex(if active {
                theme::ON_SECONDARY_CONTAINER
            } else {
                theme::ON_SURFACE_VARIANT
            }))
            .child(label)
    }

    fn icon_metric(
        &self,
        svg_path: &'static str,
        label: &'static str,
        value: String,
        color: u32,
    ) -> impl IntoElement {
        div()
            .flex_1()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(6.))
            .py(px(18.))
            .px(px(10.))
            .rounded(px(22.))
            .bg(theme::hex(theme::CONTAINER))
            .child(icon(svg_path, px(22.), theme::hex(color)))
            .child(
                div()
                    .text_xl()
                    .font_weight(FontWeight::BOLD)
                    .text_color(theme::hex(color))
                    .child(value),
            )
            .child(
                div()
                    .text_base()
                    .text_color(theme::hex(theme::ON_SURFACE_MUTED))
                    .child(label),
            )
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
