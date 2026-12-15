//! Điều hướng bàn phím cho người dùng trình đọc màn hình trong cửa sổ chính.
//!
//! Danh sách hội thoại và danh sách tin nhắn được ảo hoá (chỉ dựng phần đang thấy) nên
//! không thể Tab qua từng mục. Thay vào đó, khi người dùng vào một vùng (F6, Alt+1, Alt+2),
//! tiêu điểm chuyển tới một phần tử proxy ẩn có vai trò `List`; mục đang chọn là con của nó
//! với `aria_active_descendant`, nên NVDA/JAWS/Narrator đọc "tên, mục danh sách, 3 trên 40"
//! như một danh sách gốc của Windows. Phím mũi tên đổi mục, Enter mở/đọc chi tiết.

use gpui::{
    AnyElement, App, Context, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Role,
    SharedString, StatefulInteractiveElement as _, Styled, Window, div, px,
};
use gpui_component::live_region::LiveRegion;

use super::a11y::{self, NavThread, tr};
use super::{NavPane, RootShell, msg_key};
use crate::app::{AppEvent, chat_actions};

const PAGE: isize = 10;

enum Move {
    By(isize),
    First,
    Last,
}

impl RootShell {
    /// Xử lý phím tắt accessibility. Trả `true` nếu đã dùng phím.
    pub(super) fn handle_a11y_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let ks = &event.keystroke;
        let key = ks.key.as_str();
        let m = &ks.modifiers;
        let ctrl = m.control || m.platform;
        let alt = m.alt;
        let shift = m.shift;
        let logged_in = self.store.read(cx).logged_in;

        // Ctrl+Alt+A: bật/tắt thủ công chế độ trình đọc màn hình.
        if ctrl && alt && !shift && key.eq_ignore_ascii_case("a") {
            let turning_on = !a11y::is_forced();
            if !turning_on {
                // Đọc trước khi tắt: sau khi tắt, vùng live không còn được dựng.
                self.store.update(cx, |s, cx| {
                    s.announce(
                        tr(
                            "Đã tắt chế độ trình đọc màn hình thủ công. Chế độ vẫn tự bật khi trình đọc màn hình đang chạy.",
                            "Manual screen reader mode off. It still turns on automatically while a screen reader is running.",
                        ),
                        true,
                        cx,
                    );
                });
            }
            a11y::set_forced(turning_on);
            if turning_on {
                self.store.update(cx, |s, cx| {
                    s.announce(
                        tr("Đã bật chế độ trình đọc màn hình", "Screen reader mode on"),
                        true,
                        cx,
                    );
                });
            }
            if !a11y::active() {
                self.nav_pane = None;
            }
            window.refresh();
            cx.notify();
            return true;
        }

        // F1: đọc hướng dẫn phím tắt.
        if key == "f1" && !ctrl && !alt && !shift {
            self.store
                .update(cx, |s, cx| s.announce(a11y::help_text(), false, cx));
            return true;
        }

        if !logged_in {
            return false;
        }

        // F6 / Shift+F6: chuyển vùng.
        if key == "f6" && !ctrl && !alt {
            self.cycle_region(!shift, window, cx);
            return true;
        }

        if alt && !ctrl && !shift {
            match key {
                "1" => {
                    self.enter_threads(window, cx);
                    return true;
                }
                "2" => {
                    self.enter_messages(window, cx);
                    return true;
                }
                "3" => {
                    self.focus_composer(cx);
                    return true;
                }
                "l" => {
                    self.read_last_message(cx);
                    return true;
                }
                "u" => {
                    self.open_next_unread(window, cx);
                    return true;
                }
                _ => {}
            }
        }

        let plain_nav = !ctrl && !alt && !shift;
        if self.nav_pane.is_none()
            && plain_nav
            && matches!(key, "up" | "down")
            && (self.focus_handle.is_focused(window) || window.focused(cx).is_none())
        {
            // Chưa có gì được chọn: mũi tên đưa thẳng vào danh sách hội thoại.
            self.enter_threads(window, cx);
            return true;
        }

        let Some(pane) = self.nav_pane else {
            return false;
        };
        if self.nav_focused(window) != Some(pane) {
            return false;
        }

        let plain = !ctrl && !alt;
        match (pane, key) {
            (_, "up") if plain => self.nav_move(pane, Move::By(-1), cx),
            (_, "down") if plain => self.nav_move(pane, Move::By(1), cx),
            (_, "pageup") if plain => self.nav_move(pane, Move::By(-PAGE), cx),
            (_, "pagedown") if plain => self.nav_move(pane, Move::By(PAGE), cx),
            (_, "home") if plain => self.nav_move(pane, Move::First, cx),
            (_, "end") if plain => self.nav_move(pane, Move::Last, cx),
            (_, "escape") if plain => {
                if self.store.read(cx).active.is_some() {
                    self.focus_composer(cx);
                } else {
                    return false;
                }
            }
            (NavPane::Threads, "enter" | "right") if plain => self.activate_thread(window, cx),
            (NavPane::Messages, "left") if plain => self.enter_threads(window, cx),
            (NavPane::Messages, "enter") if plain => self.activate_current_message(cx),
            (NavPane::Messages, "space") if plain => self.read_current_message(cx),
            (NavPane::Messages, "d") if plain => self.save_current_attachment(cx),
            (NavPane::Messages, "c") if ctrl && !alt && !shift => self.copy_current_message(cx),
            (NavPane::Messages, "r") if plain && !shift => self.reply_current_message(cx),
            (NavPane::Threads, k) if plain && k.chars().count() == 1 => {
                let ch = k.chars().next().unwrap_or(' ');
                if !ch.is_alphanumeric() {
                    return false;
                }
                self.typeahead_thread(ch, cx);
            }
            _ => return false,
        }
        true
    }

    fn cycle_region(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        // Vòng vùng: 0 = Hội thoại, 1 = Tin nhắn, 2 = Ô soạn tin (hai vùng sau cần hội thoại đang mở).
        let has_active = self.store.read(cx).active.is_some();
        let regions: &[u8] = if has_active { &[0, 1, 2] } else { &[0] };
        let current = match self.nav_focused(window) {
            Some(NavPane::Threads) => 0,
            Some(NavPane::Messages) => 1,
            None => 2,
        };
        let next = match regions.iter().position(|&r| r == current) {
            Some(p) => {
                let n = regions.len();
                regions[if forward { (p + 1) % n } else { (p + n - 1) % n }]
            }
            None => regions[0],
        };
        match next {
            0 => self.enter_threads(window, cx),
            1 => self.enter_messages(window, cx),
            _ => self.focus_composer(cx),
        }
    }

    fn focus_composer(&mut self, cx: &mut Context<Self>) {
        let has_active = self.store.read(cx).active.is_some();
        if !has_active {
            self.store.update(cx, |s, cx| {
                s.announce(
                    tr(
                        "Chưa mở hội thoại nào. Nhấn Alt 1 để chọn hội thoại.",
                        "No conversation open. Press Alt 1 to choose one.",
                    ),
                    false,
                    cx,
                );
            });
            return;
        }
        self.nav_pane = None;
        self.store.update(cx, |_, cx| cx.emit(AppEvent::FocusComposer));
        cx.notify();
    }

    /// Danh sách hội thoại theo đúng thứ tự sidebar đang hiển thị.
    fn nav_thread_list(&self, cx: &App) -> Vec<NavThread> {
        let list = a11y::nav_threads();
        if !list.is_empty() {
            return list;
        }
        self.store
            .read(cx)
            .threads
            .iter()
            .filter(|t| !t.hidden && !t.archived)
            .map(|t| NavThread::Thread(t.id.clone()))
            .collect()
    }

    /// Lần Tab đầu tiên: bật chế độ bàn phím, đưa tiêu điểm vào danh sách hội thoại.
    pub(super) fn start_keyboard_nav(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        window.refresh();
        if !self.store.read(cx).logged_in || self.nav_focused(window).is_some() {
            return false;
        }
        self.enter_threads(window, cx);
        self.nav_pane.is_some()
    }

    fn enter_threads(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if a11y::enable_keyboard_nav() {
            window.refresh();
        }
        self.store.update(cx, |s, cx| {
            if s.rail_tab != 0 {
                s.rail_tab = 0;
                cx.notify();
            }
        });
        let list = self.nav_thread_list(cx);
        if list.is_empty() {
            self.store.update(cx, |s, cx| {
                s.announce(tr("Chưa có hội thoại nào", "No conversations yet"), false, cx);
            });
            return;
        }
        let keep = self
            .nav_thread_cursor
            .as_ref()
            .is_some_and(|c| list.contains(c));
        if !keep {
            let active = self.store.read(cx).active.clone();
            self.nav_thread_cursor = active
                .map(NavThread::Thread)
                .filter(|c| list.contains(c))
                .or_else(|| list.first().cloned());
        }
        self.nav_pane = Some(NavPane::Threads);
        self.scroll_sidebar_to_cursor(cx);
        window.focus(&self.nav_focus, cx);
        cx.notify();
    }

    fn scroll_sidebar_to_cursor(&mut self, cx: &mut Context<Self>) {
        let list = self.nav_thread_list(cx);
        if let Some(ix) = self
            .nav_thread_cursor
            .as_ref()
            .and_then(|c| list.iter().position(|x| x == c))
        {
            self.store
                .update(cx, |_, cx| cx.emit(AppEvent::ScrollSidebarToIndex(ix)));
        }
    }

    /// Proxy danh sách nào đang giữ tiêu điểm.
    pub(super) fn nav_focused(&self, window: &Window) -> Option<NavPane> {
        if self.nav_focus.is_focused(window) {
            Some(NavPane::Threads)
        } else if self.nav_msg_focus.is_focused(window) {
            Some(NavPane::Messages)
        } else {
            None
        }
    }

    fn enter_messages(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if a11y::enable_keyboard_nav() {
            window.refresh();
        }
        let (has_active, rail_tab) = {
            let s = self.store.read(cx);
            (s.active.is_some(), s.rail_tab)
        };
        if !has_active {
            self.store.update(cx, |s, cx| {
                s.announce(
                    tr(
                        "Chưa mở hội thoại nào. Nhấn Alt 1 để chọn hội thoại.",
                        "No conversation open. Press Alt 1 to choose one.",
                    ),
                    false,
                    cx,
                );
            });
            return;
        }
        if rail_tab != 0 {
            self.store.update(cx, |s, cx| {
                s.rail_tab = 0;
                cx.notify();
            });
        }
        let still_there = self.nav_msg_cursor.as_ref().is_some_and(|k| {
            self.store
                .read(cx)
                .messages
                .iter()
                .any(|m| !m.hidden && &msg_key(m) == k)
        });
        if !still_there {
            self.nav_msg_cursor = None;
        }
        self.nav_pane = Some(NavPane::Messages);
        window.focus(&self.nav_msg_focus, cx);
        cx.notify();
    }

    /// Chỉ số (trong `store.messages`) của các tin hiển thị được.
    fn visible_msg_indices(&self, cx: &App) -> Vec<usize> {
        self.store
            .read(cx)
            .messages
            .iter()
            .enumerate()
            .filter(|(_, m)| !m.hidden)
            .map(|(i, _)| i)
            .collect()
    }

    /// Vị trí con trỏ tin nhắn trong danh sách hiển thị (mặc định: tin mới nhất).
    fn msg_cursor_pos(&self, visible: &[usize], cx: &App) -> Option<usize> {
        if visible.is_empty() {
            return None;
        }
        let msgs = &self.store.read(cx).messages;
        self.nav_msg_cursor
            .as_ref()
            .and_then(|k| visible.iter().position(|&i| &msg_key(&msgs[i]) == k))
            .or(Some(visible.len() - 1))
    }

    fn nav_move(&mut self, pane: NavPane, mv: Move, cx: &mut Context<Self>) {
        match pane {
            NavPane::Threads => {
                let list = self.nav_thread_list(cx);
                if list.is_empty() {
                    return;
                }
                let cur = self
                    .nav_thread_cursor
                    .as_ref()
                    .and_then(|c| list.iter().position(|x| x == c))
                    .unwrap_or(0);
                let next = step(cur, list.len(), &mv);
                if next == cur && matches!(mv, Move::By(_)) {
                    self.boundary_cue(cx);
                }
                self.nav_thread_cursor = list.get(next).cloned();
                self.store
                    .update(cx, |_, cx| cx.emit(AppEvent::ScrollSidebarToIndex(next)));
            }
            NavPane::Messages => {
                let visible = self.visible_msg_indices(cx);
                let Some(cur) = self.msg_cursor_pos(&visible, cx) else {
                    return;
                };
                let next = step(cur, visible.len(), &mv);
                if next == cur && matches!(mv, Move::By(d) if d < 0) {
                    // Đã ở tin cũ nhất: nạp thêm lịch sử.
                    let has_older = self.store.read(cx).has_older;
                    if has_older {
                        chat_actions::load_older(self.store.clone(), cx);
                        self.store.update(cx, |s, cx| {
                            s.announce(
                                tr("Đang tải tin nhắn cũ hơn", "Loading older messages"),
                                false,
                                cx,
                            );
                        });
                    } else {
                        self.store.update(cx, |s, cx| {
                            s.announce(
                                tr("Đầu cuộc trò chuyện", "Start of conversation"),
                                false,
                                cx,
                            );
                        });
                    }
                } else if next == cur && matches!(mv, Move::By(_)) {
                    self.boundary_cue(cx);
                }
                let idx = visible[next];
                let key = msg_key(&self.store.read(cx).messages[idx]);
                self.nav_msg_cursor = Some(key);
                // Cuộn khung chat theo để người nhìn kém cũng thấy tin đang đọc.
                self.store
                    .update(cx, |_, cx| cx.emit(AppEvent::ScrollChatToIndex(idx)));
            }
        }
        cx.notify();
    }

    fn boundary_cue(&self, cx: &mut Context<Self>) {
        self.store.update(cx, |s, cx| {
            s.announce(tr("Hết danh sách", "End of list"), false, cx);
        });
    }

    fn typeahead_thread(&mut self, ch: char, cx: &mut Context<Self>) {
        let list = self.nav_thread_list(cx);
        if list.is_empty() {
            return;
        }
        let needle: String = super::sidebar::fold_vi_search(&ch.to_string());
        let cur = self
            .nav_thread_cursor
            .as_ref()
            .and_then(|c| list.iter().position(|x| x == c))
            .unwrap_or(0);
        let found = {
            let s = self.store.read(cx);
            (1..=list.len()).map(|o| (cur + o) % list.len()).find(|&i| {
                let name = match &list[i] {
                    NavThread::Thread(tid) => s
                        .threads
                        .iter()
                        .find(|t| &t.id == tid)
                        .map(a11y::thread_display_name)
                        .unwrap_or_default(),
                    NavThread::Strangers { .. } => tr("Tin nhắn từ người lạ", "Stranger messages").to_string(),
                };
                super::sidebar::fold_vi_search(&name).starts_with(&needle)
            })
        };
        if let Some(i) = found {
            self.nav_thread_cursor = list.get(i).cloned();
            cx.notify();
        }
    }

    fn activate_thread(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(cursor) = self.nav_thread_cursor.clone() else {
            return;
        };
        match cursor {
            NavThread::Thread(tid) => {
                self.open_thread(tid, window, cx);
            }
            NavThread::Strangers { .. } => {
                self.store.update(cx, |s, cx| {
                    s.stranger_filter = true;
                    cx.notify();
                });
                a11y::set_nav_threads(Vec::new());
                self.nav_thread_cursor = None;
                self.store.update(cx, |s, cx| {
                    s.announce(tr("Tin nhắn từ người lạ", "Stranger messages"), false, cx);
                });
                cx.notify();
            }
        }
    }

    fn open_thread(&mut self, tid: String, window: &mut Window, cx: &mut Context<Self>) {
        let name = self
            .store
            .read(cx)
            .threads
            .iter()
            .find(|t| t.id == tid)
            .map(a11y::thread_display_name)
            .unwrap_or_default();
        chat_actions::select_thread(self.store.clone(), tid.clone(), cx);
        if self.store.read(cx).active.as_deref() != Some(tid.as_str()) {
            // Bị chặn (ví dụ hội thoại khoá PIN): toast đã được đọc.
            return;
        }
        self.nav_thread_cursor = Some(NavThread::Thread(tid));
        self.nav_msg_cursor = None;
        self.store.update(cx, |s, cx| {
            let msg = if a11y::is_en() {
                format!("Opened {name}")
            } else {
                format!("Đã mở hội thoại {name}")
            };
            s.announce(msg, false, cx);
        });
        self.enter_messages(window, cx);
    }

    fn open_next_unread(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let list = self.nav_thread_list(cx);
        let target = {
            let s = self.store.read(cx);
            let active = s.active.clone();
            list.iter().find_map(|e| match e {
                NavThread::Thread(tid) if Some(tid) != active.as_ref() => s
                    .threads
                    .iter()
                    .find(|t| &t.id == tid && t.unread > 0 && !t.muted)
                    .map(|t| t.id.clone()),
                _ => None,
            })
        };
        match target {
            Some(tid) => self.open_thread(tid, window, cx),
            None => self.store.update(cx, |s, cx| {
                s.announce(
                    tr("Không còn hội thoại chưa đọc", "No unread conversations"),
                    false,
                    cx,
                );
            }),
        }
    }

    fn current_message(&self, cx: &App) -> Option<(usize, crate::api::Message)> {
        let visible = self.visible_msg_indices(cx);
        let pos = self.msg_cursor_pos(&visible, cx)?;
        let idx = visible[pos];
        Some((idx, self.store.read(cx).messages[idx].clone()))
    }

    fn peer_info(&self, cx: &App) -> (bool, String) {
        let s = self.store.read(cx);
        s.active_thread()
            .map(|t| (t.group, a11y::thread_display_name(t)))
            .unwrap_or((false, String::new()))
    }

    /// Enter trên một tin: phát/dừng tin thoại, mở tệp (tải về nếu chưa có), mở ảnh/video,
    /// mở liên kết. Tin chữ thì đọc toàn bộ nội dung.
    fn activate_current_message(&mut self, cx: &mut Context<Self>) {
        let Some((_, m)) = self.current_message(cx) else {
            return;
        };
        let Some(att) = m.attachment.clone() else {
            self.read_current_message(cx);
            return;
        };
        let store = self.store.clone();
        let lang = store.read(cx).lang();
        let url = attachment_url(&att);
        match att.kind.as_str() {
            "voice" => {
                let was_playing = store.read(cx).playing_voice_url.as_deref() == Some(url.as_str());
                crate::ui::bubbles::toggle_voice_playback(
                    store.clone(),
                    url.clone(),
                    m.id.clone(),
                    lang,
                    cx,
                );
                if !url.is_empty() {
                    let text = if was_playing {
                        tr("Đã dừng tin nhắn thoại", "Voice message stopped")
                    } else {
                        tr("Đang phát tin nhắn thoại", "Playing voice message")
                    };
                    store.update(cx, |s, cx| s.announce(text, false, cx));
                }
            }
            "file" => {
                let name = crate::ui::media::file_name_hint("file", &att.title, &url);
                let local = self.local_file_for(&att, &url, cx);
                let text = if !local.is_empty() {
                    format!("{} {name}", tr("Đang mở tệp", "Opening file"))
                } else {
                    format!(
                        "{} {name}. {}",
                        tr("Đang tải tệp", "Downloading file"),
                        tr("Tệp sẽ tự mở khi tải xong.", "It opens when the download finishes.")
                    )
                };
                if !url.is_empty() || !local.is_empty() {
                    store.update(cx, |s, cx| s.announce(text, false, cx));
                }
                chat_actions::open_or_download_file(store, url, name, local, true, cx);
            }
            "image" | "gif" | "video" => {
                let ms = crate::ui::media::media_src(&att.kind, &att.thumb, &att.url, &att.href);
                let is_video = att.kind == "video" || ms.video;
                let full = [&ms.full, &ms.preview, &ms.poster, &att.url, &att.href, &att.thumb]
                    .into_iter()
                    .map(|u| u.trim())
                    .find(|u| !u.is_empty())
                    .unwrap_or_default()
                    .to_string();
                if full.is_empty() {
                    self.read_current_message(cx);
                    return;
                }
                let thumb = if is_video && !ms.poster.is_empty() {
                    ms.poster.clone()
                } else {
                    full.clone()
                };
                store.update(cx, |s, cx| {
                    s.announce(
                        if is_video {
                            tr("Đang mở video. Nhấn Esc để đóng.", "Opening video. Press Escape to close.")
                        } else {
                            tr("Đang mở ảnh. Nhấn Esc để đóng.", "Opening image. Press Escape to close.")
                        },
                        false,
                        cx,
                    )
                });
                chat_actions::open_media_lightbox(
                    store,
                    crate::app::LightboxItem::media(full, thumb, is_video),
                    cx,
                );
            }
            "link" if !url.is_empty() => {
                store.update(cx, |s, cx| {
                    s.announce(tr("Đang mở liên kết", "Opening link"), false, cx)
                });
                crate::app::open_external(&url);
            }
            _ => self.read_current_message(cx),
        }
    }

    /// D: lưu tệp/ảnh/tin thoại về máy (hộp thoại "Lưu thành").
    fn save_current_attachment(&mut self, cx: &mut Context<Self>) {
        let Some((_, m)) = self.current_message(cx) else {
            return;
        };
        let att = m.attachment.clone().filter(|a| {
            matches!(a.kind.as_str(), "file" | "voice" | "image" | "gif" | "video")
        });
        let Some(att) = att else {
            self.store.update(cx, |s, cx| {
                s.announce(
                    tr("Tin này không có tệp để lưu", "This message has no file to save"),
                    false,
                    cx,
                )
            });
            return;
        };
        let url = attachment_url(&att);
        let name = crate::ui::media::file_name_hint(&att.kind, &att.title, &url);
        self.store.update(cx, |s, cx| {
            s.announce(tr("Chọn nơi lưu tệp", "Choose where to save the file"), false, cx)
        });
        chat_actions::open_or_download_file(self.store.clone(), url, name, String::new(), false, cx);
    }

    fn local_file_for(&self, att: &crate::api::Attachment, url: &str, cx: &App) -> String {
        let s = self.store.read(cx);
        s.saved_files
            .get(url)
            .or_else(|| s.saved_files.get(&att.title))
            .cloned()
            .filter(|p| !p.is_empty() && crate::app::is_openable_local(p))
            .unwrap_or_default()
    }

    fn read_current_message(&mut self, cx: &mut Context<Self>) {
        let Some((_, m)) = self.current_message(cx) else {
            return;
        };
        let (is_group, peer) = self.peer_info(cx);
        let mut text = a11y::message_label(&m, is_group, &peer);
        if let Some(a) = m.attachment.as_ref() {
            let title = a.title.trim();
            if !title.is_empty() && !text.contains(title) {
                text.push_str(". ");
                text.push_str(title);
            }
        }
        let reacts = crate::reaction::reaction_preview(&m, 8);
        if !reacts.is_empty() {
            text.push_str(". ");
            text.push_str(&reacts.join(", "));
        }
        self.store.update(cx, |s, cx| s.announce(text, true, cx));
    }

    fn read_last_message(&mut self, cx: &mut Context<Self>) {
        let last = self
            .store
            .read(cx)
            .messages
            .iter()
            .rev()
            .find(|m| !m.hidden)
            .cloned();
        let (is_group, peer) = self.peer_info(cx);
        let text = match last {
            Some(m) => a11y::message_label(&m, is_group, &peer),
            None => tr("Chưa có tin nhắn", "No messages").to_string(),
        };
        self.store.update(cx, |s, cx| s.announce(text, true, cx));
    }

    fn copy_current_message(&mut self, cx: &mut Context<Self>) {
        let Some((_, m)) = self.current_message(cx) else {
            return;
        };
        let body = if m.text.trim().is_empty() {
            a11y::message_body(&m)
        } else {
            m.text.clone()
        };
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(body));
        self.store.update(cx, |s, cx| {
            s.announce(tr("Đã sao chép tin nhắn", "Message copied"), false, cx);
        });
    }

    fn reply_current_message(&mut self, cx: &mut Context<Self>) {
        let Some((idx, _)) = self.current_message(cx) else {
            return;
        };
        self.nav_pane = None;
        chat_actions::reply_to_msg(self.store.clone(), idx, cx);
        self.store.update(cx, |s, cx| {
            s.announce(tr("Đang trả lời tin nhắn", "Replying to message"), false, cx);
        });
        cx.notify();
    }

    /// Đồng bộ trạng thái mỗi khung hình: phát hiện trình đọc màn hình, thông báo đăng nhập,
    /// thoát chế độ duyệt khi tiêu điểm đã đi nơi khác.
    pub(super) fn sync_a11y_state(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let lang = self.store.read(cx).lang();
        a11y::set_lang(lang);
        let logged_in = self.store.read(cx).logged_in;
        if a11y::set_detected(window.is_a11y_active()) {
            // Nút bấm cần dựng lại để nhận/khước từ tiêu điểm Tab.
            window.refresh();
            if a11y::active() {
                let text = if logged_in {
                    tr(
                        "Zalux. Nhấn Alt 1 để vào danh sách hội thoại, F1 để nghe hướng dẫn phím tắt.",
                        "Zalux. Press Alt 1 for the conversation list, F1 for keyboard help.",
                    )
                } else {
                    tr(
                        "Màn hình đăng nhập Zalux. Nhấn Tab để tới nút Lấy mã QR, sau đó dùng Zalo trên điện thoại để quét mã.",
                        "Zalux sign-in screen. Press Tab to reach the Get QR code button, then scan the code with Zalo on your phone.",
                    )
                };
                self.store.update(cx, |s, cx| s.announce(text, false, cx));
            }
        }
        if logged_in != self.last_logged_in {
            self.last_logged_in = logged_in;
            if logged_in {
                self.store.update(cx, |s, cx| {
                    s.announce(
                        tr(
                            "Đăng nhập thành công. Nhấn Alt 1 để vào danh sách hội thoại, F1 để nghe hướng dẫn phím tắt.",
                            "Signed in. Press Alt 1 for the conversation list, F1 for keyboard help.",
                        ),
                        false,
                        cx,
                    );
                });
            } else {
                self.nav_pane = None;
                self.nav_thread_cursor = None;
                self.nav_msg_cursor = None;
            }
        }
        // Vùng đang duyệt = proxy đang giữ tiêu điểm (tới bằng Tab, phím tắt hoặc chuột).
        let focused = if logged_in { self.nav_focused(window) } else { None };
        if focused != self.nav_pane {
            match focused {
                Some(NavPane::Threads) => {
                    let list = self.nav_thread_list(cx);
                    if !self.nav_thread_cursor.as_ref().is_some_and(|c| list.contains(c)) {
                        let active = self.store.read(cx).active.clone();
                        self.nav_thread_cursor = active
                            .map(NavThread::Thread)
                            .filter(|c| list.contains(c))
                            .or_else(|| list.first().cloned());
                    }
                }
                Some(NavPane::Messages) => {
                    let still_there = self.nav_msg_cursor.as_ref().is_some_and(|k| {
                        self.store
                            .read(cx)
                            .messages
                            .iter()
                            .any(|m| !m.hidden && &msg_key(m) == k)
                    });
                    if !still_there {
                        self.nav_msg_cursor = None;
                    }
                }
                None => {}
            }
            self.nav_pane = focused;
        }

        // Viền vàng cho mục đang duyệt (sidebar & khung chat đọc trong cùng khung hình).
        let (vis_thread, vis_msg) = match self.nav_pane {
            Some(NavPane::Threads) => (self.nav_thread_cursor.clone(), None),
            Some(NavPane::Messages) => {
                let visible = self.visible_msg_indices(cx);
                (None, self.msg_cursor_pos(&visible, cx).map(|p| visible[p]))
            }
            None => (None, None),
        };
        a11y::set_visual_cursor(vis_thread, vis_msg);
    }

    /// Phần tử ẩn: vùng live đọc thông báo + proxy danh sách đang duyệt.
    pub(super) fn render_a11y_layer(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let mut layer = div()
            .absolute()
            .top_0()
            .left_0()
            .size(px(1.0))
            .overflow_hidden();

        let (announce, seq, urgent) = {
            let s = self.store.read(cx);
            (s.a11y_announce.clone(), s.a11y_announce_seq, s.a11y_announce_assertive)
        };
        if a11y::active() && !announce.is_empty() {
            let region = LiveRegion::new(
                SharedString::from(format!("a11y-live-{seq}")),
                announce,
            )
            .size(px(1.0));
            layer = layer.child(if urgent { region.assertive() } else { region });
        }

        // Hai proxy luôn có mặt (khi đã đăng nhập / đang mở hội thoại) để Tab tới được.
        let (logged_in, has_active) = {
            let s = self.store.read(cx);
            (s.logged_in, s.active.is_some())
        };
        if logged_in {
            layer = layer.child(self.render_nav_proxy(NavPane::Threads, cx));
            if has_active {
                layer = layer.child(self.render_nav_proxy(NavPane::Messages, cx));
            }
        }
        layer.into_any_element()
    }

    fn render_nav_proxy(&mut self, pane: NavPane, cx: &mut Context<Self>) -> AnyElement {
        let (container_id, container_label, item_key, item_label, pos, total) = match pane {
            NavPane::Threads => {
                let list = self.nav_thread_list(cx);
                let pos = self
                    .nav_thread_cursor
                    .as_ref()
                    .and_then(|c| list.iter().position(|x| x == c))
                    .unwrap_or(0);
                if self.nav_thread_cursor.is_none() {
                    self.nav_thread_cursor = list.first().cloned();
                }
                let s = self.store.read(cx);
                let (key, label) = match list.get(pos) {
                    Some(NavThread::Thread(tid)) => (
                        format!("t-{tid}"),
                        s.threads
                            .iter()
                            .find(|t| &t.id == tid)
                            .map(a11y::thread_label)
                            .unwrap_or_else(|| tr("Hội thoại", "Conversation").to_string()),
                    ),
                    Some(NavThread::Strangers { count, unread }) => {
                        ("strangers".to_string(), a11y::strangers_label(*count, *unread))
                    }
                    None => (
                        "empty".to_string(),
                        tr("Chưa có hội thoại nào", "No conversations yet").to_string(),
                    ),
                };
                (
                    "a11y-nav-threads".to_string(),
                    tr("Danh sách hội thoại", "Conversation list").to_string(),
                    key,
                    label,
                    pos,
                    list.len().max(1),
                )
            }
            NavPane::Messages => {
                let visible = self.visible_msg_indices(cx);
                let pos = self.msg_cursor_pos(&visible, cx);
                let (is_group, peer) = self.peer_info(cx);
                let s = self.store.read(cx);
                let active = s.active.clone().unwrap_or_default();
                let container_label = if a11y::is_en() {
                    format!("Messages with {peer}")
                } else {
                    format!("Tin nhắn với {peer}")
                };
                let (key, label, p) = match pos {
                    Some(p) => {
                        let m = &s.messages[visible[p]];
                        let mut label = a11y::message_label(m, is_group, &peer);
                        if let Some(hint) = action_hint(m) {
                            label.push_str(". ");
                            label.push_str(hint);
                        }
                        (format!("m-{}", msg_key(m)), label, p)
                    }
                    None => {
                        let text = if s.loading_chat {
                            tr("Đang tải tin nhắn", "Loading messages")
                        } else {
                            tr("Chưa có tin nhắn", "No messages")
                        };
                        ("empty".to_string(), text.to_string(), 0)
                    }
                };
                (
                    format!("a11y-nav-msgs-{active}"),
                    container_label,
                    key,
                    label,
                    p,
                    visible.len().max(1),
                )
            }
        };

        div()
            .id(SharedString::from(container_id))
            .track_focus(match pane {
                NavPane::Threads => &self.nav_focus,
                NavPane::Messages => &self.nav_msg_focus,
            })
            .role(Role::List)
            .aria_label(container_label)
            .size(px(1.0))
            .child(
                div()
                    .id(SharedString::from(item_key))
                    .role(Role::ListItem)
                    .aria_label(item_label)
                    .aria_selected(true)
                    .aria_position_in_set(pos + 1)
                    .aria_size_of_set(total)
                    .aria_active_descendant()
                    .size(px(1.0)),
            )
            .into_any_element()
    }
}

/// Phím tắt cuộc gọi, dùng được ở mọi cửa sổ (cửa sổ chính, cửa sổ cuộc gọi, popup cuộc gọi đến):
/// Ctrl+Shift+H kết thúc/rời/từ chối, Ctrl+Shift+S trả lời, Ctrl+Shift+D từ chối,
/// Ctrl+Shift+M bật/tắt micro, Ctrl+Shift+O bật/tắt camera. Trả `true` nếu đã xử lý.
pub(crate) fn handle_call_shortcut(
    store: &gpui::Entity<crate::app::AppStore>,
    key: &str,
    cx: &mut App,
) -> bool {
    use crate::app::call_actions as ca;
    let (one, group) = {
        let s = store.read(cx);
        let one = s
            .call_state
            .as_ref()
            .filter(|c| !matches!(c.state.as_str(), "ended" | "incoming-ended"))
            .map(|c| c.state == "incoming");
        let group = s
            .group_call
            .as_ref()
            .filter(|g| !matches!(g.state.as_str(), "ended" | "incoming-ended"))
            .map(|g| g.incoming());
        (one, group)
    };
    if one.is_none() && group.is_none() {
        if matches!(key, "h" | "s" | "d" | "m" | "o") {
            store.update(cx, |s, cx| {
                s.announce(tr("Không có cuộc gọi nào", "No call in progress"), false, cx)
            });
            return true;
        }
        return false;
    }
    let st = store.clone();
    let say = |text: &'static str, cx: &mut App| {
        store.update(cx, |s, cx| s.announce(text, true, cx));
    };
    match (key, one, group) {
        // Kết thúc / từ chối
        ("h", Some(true), _) | ("d", Some(true), _) => {
            ca::call_decline(st, cx);
            say(tr("Đã từ chối cuộc gọi", "Call declined"), cx);
        }
        ("h", Some(false), _) => {
            ca::call_hangup(st, cx);
            say(tr("Đã kết thúc cuộc gọi", "Call ended"), cx);
        }
        ("h", None, Some(true)) | ("d", None, Some(true)) => {
            ca::group_decline(st, cx);
            say(tr("Đã từ chối cuộc gọi nhóm", "Group call declined"), cx);
        }
        ("h", None, Some(false)) => {
            ca::group_hangup(st, cx);
            say(tr("Đã rời cuộc gọi nhóm", "Left group call"), cx);
        }
        // Trả lời
        ("s", Some(true), _) => {
            ca::call_accept(st, cx);
            say(tr("Đã trả lời cuộc gọi", "Call answered"), cx);
        }
        ("s", None, Some(true)) => {
            ca::group_accept(st, cx);
            say(tr("Đã tham gia cuộc gọi nhóm", "Joined group call"), cx);
        }
        // Micro / camera trong cuộc gọi
        ("m", Some(false), _) => {
            let muted = store.read(cx).call_state.as_ref().is_some_and(|c| c.muted);
            ca::call_toggle_mute(st, cx);
            say(if muted { tr("Đã bật micro", "Microphone on") } else { tr("Đã tắt micro", "Microphone muted") }, cx);
        }
        ("m", None, Some(false)) => {
            ca::group_toggle_mute(st, cx);
            say(tr("Đã đổi trạng thái micro", "Microphone toggled"), cx);
        }
        ("o", Some(false), _) => {
            let on = store.read(cx).call_state.as_ref().is_some_and(|c| c.cam_on);
            ca::call_toggle_camera(st, cx);
            say(if on { tr("Đã tắt camera", "Camera off") } else { tr("Đã bật camera", "Camera on") }, cx);
        }
        ("o", None, Some(false)) => {
            ca::group_toggle_camera(st, cx);
            say(tr("Đã đổi trạng thái camera", "Camera toggled"), cx);
        }
        ("s" | "d" | "m" | "o", _, _) => {
            say(tr("Phím này không dùng được lúc này", "Not available right now"), cx);
        }
        _ => return false,
    }
    true
}

fn attachment_url(att: &crate::api::Attachment) -> String {
    if att.href.trim().is_empty() {
        att.url.trim().to_string()
    } else {
        att.href.trim().to_string()
    }
}

/// Gợi ý phím cho tin có tệp đính kèm, đọc sau nội dung tin.
fn action_hint(m: &crate::api::Message) -> Option<&'static str> {
    let kind = m.attachment.as_ref()?.kind.as_str();
    Some(match kind {
        "voice" => tr("Nhấn Enter để phát, D để lưu", "Press Enter to play, D to save"),
        "file" => tr("Nhấn Enter để mở, D để lưu", "Press Enter to open, D to save"),
        "image" | "gif" => tr("Nhấn Enter để xem ảnh, D để lưu", "Press Enter to view, D to save"),
        "video" => tr("Nhấn Enter để xem video, D để lưu", "Press Enter to play, D to save"),
        "link" => tr("Nhấn Enter để mở liên kết", "Press Enter to open the link"),
        _ => return None,
    })
}

fn step(cur: usize, len: usize, mv: &Move) -> usize {
    if len == 0 {
        return 0;
    }
    match mv {
        Move::First => 0,
        Move::Last => len - 1,
        Move::By(d) => (cur as isize + d).clamp(0, len as isize - 1) as usize,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_clamps_to_bounds() {
        assert_eq!(step(0, 5, &Move::By(-1)), 0);
        assert_eq!(step(4, 5, &Move::By(1)), 4);
        assert_eq!(step(2, 5, &Move::By(PAGE)), 4);
        assert_eq!(step(3, 5, &Move::First), 0);
        assert_eq!(step(1, 5, &Move::Last), 4);
    }
}
