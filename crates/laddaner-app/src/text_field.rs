use gpui::prelude::*;
use gpui::{
    Context, EventEmitter, FocusHandle, Focusable, KeyDownEvent, MouseButton, MouseDownEvent,
    Pixels, SharedString, Window, div, px,
};

use crate::theme;

#[derive(Debug, Clone)]
pub enum TextFieldEvent {
    Submit(String),
}

pub struct TextField {
    value: String,
    placeholder: SharedString,
    masked: bool,
    large: bool,
    cursor: usize,
    selected_all: bool,
    focus_handle: FocusHandle,
}

impl EventEmitter<TextFieldEvent> for TextField {}

impl Focusable for TextField {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl TextField {
    pub fn new(
        placeholder: impl Into<SharedString>,
        initial: impl Into<String>,
        masked: bool,
        large: bool,
        cx: &mut Context<Self>,
    ) -> Self {
        let value = initial.into();
        let cursor = value.chars().count();
        Self {
            value,
            placeholder: placeholder.into(),
            masked,
            large,
            cursor,
            selected_all: false,
            focus_handle: cx.focus_handle(),
        }
    }

    pub fn value(&self) -> &str {
        &self.value
    }

    pub fn set_value(&mut self, value: impl Into<String>, cx: &mut Context<Self>) {
        self.value = value.into();
        self.cursor = self.value.chars().count();
        self.selected_all = false;
        cx.notify();
    }

    fn byte_index_at_char(&self, char_idx: usize) -> usize {
        self.value
            .char_indices()
            .nth(char_idx)
            .map_or(self.value.len(), |(b, _)| b)
    }

    fn insert_text(&mut self, text: &str, cx: &mut Context<Self>) {
        let cleaned: String = text.chars().filter(|&c| c != '\n' && c != '\r').collect();
        if cleaned.is_empty() {
            return;
        }
        if self.selected_all {
            self.value.clear();
            self.cursor = 0;
            self.selected_all = false;
        }
        let byte_idx = self.byte_index_at_char(self.cursor);
        self.value.insert_str(byte_idx, &cleaned);
        self.cursor += cleaned.chars().count();
        cx.notify();
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let ks = &event.keystroke;
        let ctrl = ks.modifiers.control || ks.modifiers.platform;

        if ctrl {
            match ks.key.as_str() {
                "a" => {
                    self.selected_all = !self.value.is_empty();
                    cx.notify();
                    return;
                }
                "v" => {
                    if let Some(item) = cx.read_from_clipboard()
                        && let Some(text) = item.text()
                    {
                        self.insert_text(&text, cx);
                    }
                    return;
                }
                "c" => {
                    if !self.value.is_empty() && !self.masked {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(self.value.clone()));
                    }
                    return;
                }
                "u" => {
                    self.value.clear();
                    self.cursor = 0;
                    self.selected_all = false;
                    cx.notify();
                    return;
                }
                _ => return,
            }
        }

        match ks.key.as_str() {
            "enter" => {
                cx.emit(TextFieldEvent::Submit(self.value.clone()));
            }
            "backspace" => {
                if self.selected_all {
                    self.value.clear();
                    self.cursor = 0;
                    self.selected_all = false;
                } else if self.cursor > 0 {
                    let start = self.byte_index_at_char(self.cursor - 1);
                    let end = self.byte_index_at_char(self.cursor);
                    self.value.replace_range(start..end, "");
                    self.cursor -= 1;
                }
                cx.notify();
            }
            "delete" => {
                if self.selected_all {
                    self.value.clear();
                    self.cursor = 0;
                    self.selected_all = false;
                } else {
                    let total = self.value.chars().count();
                    if self.cursor < total {
                        let start = self.byte_index_at_char(self.cursor);
                        let end = self.byte_index_at_char(self.cursor + 1);
                        self.value.replace_range(start..end, "");
                    }
                }
                cx.notify();
            }
            "left" => {
                self.selected_all = false;
                self.cursor = self.cursor.saturating_sub(1);
                cx.notify();
            }
            "right" => {
                self.selected_all = false;
                let total = self.value.chars().count();
                self.cursor = (self.cursor + 1).min(total);
                cx.notify();
            }
            "home" => {
                self.selected_all = false;
                self.cursor = 0;
                cx.notify();
            }
            "end" => {
                self.selected_all = false;
                self.cursor = self.value.chars().count();
                cx.notify();
            }
            "space" => {
                self.insert_text(" ", cx);
            }
            _ => {
                if let Some(ch) = ks.key_char.as_deref() {
                    if !ch.chars().all(char::is_control) {
                        self.insert_text(ch, cx);
                    }
                } else if ks.key.chars().count() == 1 {
                    let ch = ks.key.chars().next().unwrap();
                    if !ch.is_control() {
                        let s = if ks.modifiers.shift {
                            ch.to_uppercase().to_string()
                        } else {
                            ch.to_string()
                        };
                        self.insert_text(&s, cx);
                    }
                }
            }
        }
    }

    fn on_mouse_down(
        &mut self,
        _event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.selected_all = false;
        self.cursor = self.value.chars().count();
        window.focus(&self.focus_handle, cx);
        cx.notify();
    }
}

impl Render for TextField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.focus_handle.is_focused(window);
        let display_value: String = if self.masked && !self.value.is_empty() {
            "•".repeat(self.value.chars().count().min(36))
        } else {
            self.value.clone()
        };

        let is_empty = display_value.is_empty();
        let (before, after) = if is_empty {
            (String::new(), String::new())
        } else {
            let chars: Vec<char> = display_value.chars().collect();
            let split = self.cursor.min(chars.len());
            (
                chars[..split].iter().collect::<String>(),
                chars[split..].iter().collect::<String>(),
            )
        };

        let height: Pixels = px(54.);
        let caret_h: Pixels = if self.large { px(24.) } else { px(22.) };

        div()
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::on_key_down))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .flex()
            .items_center()
            .w_full()
            .min_w_0()
            .h(height)
            .when(!self.large, |el| {
                el.px(px(18.))
                    .rounded(px(16.))
                    .bg(theme::hex(theme::CONTAINER_HIGH))
                    .border_2()
                    .border_color(if focused {
                        theme::hex(theme::PRIMARY)
                    } else {
                        theme::hex_alpha(theme::CONTAINER_HIGH, 0x00)
                    })
            })
            .overflow_hidden()
            .cursor_text()
            .when(self.large, |el| el.text_size(px(18.)))
            .when(!self.large, |el| el.text_size(px(17.)))
            .child(if is_empty {
                div()
                    .relative()
                    .flex()
                    .items_center()
                    .w_full()
                    .when(focused, |el| {
                        el.child(
                            div()
                                .absolute()
                                .left_0()
                                .w(px(2.))
                                .h(caret_h)
                                .rounded(px(1.))
                                .bg(theme::hex(theme::PRIMARY)),
                        )
                    })
                    .child(
                        div()
                            .text_color(theme::hex(theme::ON_SURFACE_MUTED))
                            .truncate()
                            .child(self.placeholder.clone()),
                    )
            } else if self.selected_all {
                div()
                    .px_1()
                    .rounded(px(4.))
                    .bg(theme::hex(theme::PRIMARY_CONTAINER))
                    .text_color(theme::hex(theme::ON_PRIMARY_CONTAINER))
                    .child(display_value)
            } else {
                div()
                    .flex()
                    .items_center()
                    .w_full()
                    .text_color(theme::hex(theme::ON_SURFACE))
                    .child(before)
                    .child(if focused {
                        div()
                            .w(px(2.))
                            .h(caret_h)
                            .rounded(px(1.))
                            .bg(theme::hex(theme::PRIMARY))
                    } else {
                        div()
                    })
                    .child(after)
            })
    }
}
