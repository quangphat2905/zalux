//! Hỗ trợ người khiếm thị: trình đọc màn hình (NVDA, JAWS, Narrator trên Windows qua
//! UI Automation; Orca trên Linux qua AT-SPI; VoiceOver trên macOS) và điều hướng bàn phím.
//!
//! GPUI chỉ đưa vào cây accessibility những phần tử có `id` **và** `role`; chữ thuần
//! (`.child("...")`) bị bỏ qua. Module này gom các tiện ích để:
//! - gắn vai trò + nhãn cho nút bấm (`A11yExt::a11y_button`), tự cho phép Tab tới nút khi
//!   chế độ trình đọc màn hình đang bật (không đổi hành vi chuột của người dùng sáng mắt);
//! - đặt nhãn đọc được cho các nút chỉ có biểu tượng (`icon_label`);
//! - dựng câu đọc cho hội thoại (`thread_label`) và tin nhắn (`message_label`);
//! - lưu thứ tự hội thoại đang hiển thị ở sidebar để phím mũi tên đi đúng thứ tự (`set_nav_threads`).
//!
//! Chế độ trình đọc màn hình bật tự động khi có công nghệ hỗ trợ kết nối vào cửa sổ
//! (`Window::is_a11y_active`) hoặc khi người dùng bật thủ công bằng Ctrl+Alt+A.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use gpui::{Hsla, Role, SharedString, StatefulInteractiveElement, Styled};

use crate::api;
use crate::i18n::Lang;
use crate::ui::icons::IconKind;

static DETECTED: AtomicBool = AtomicBool::new(false);
static FORCED: AtomicBool = AtomicBool::new(false);
static LANG_EN: AtomicBool = AtomicBool::new(false);

/// Màu viền tiêu điểm tương phản cao (vàng hổ phách, >= 3:1 trên cả nền sáng lẫn tối).
const FOCUS_RING: u32 = 0xffb000;

/// `true` khi chế độ trình đọc màn hình đang bật (tự phát hiện hoặc bật thủ công).
pub fn active() -> bool {
    DETECTED.load(Ordering::Relaxed) || FORCED.load(Ordering::Relaxed)
}

/// Ghi nhận trạng thái công nghệ hỗ trợ đang kết nối. Trả `true` nếu `active()` đổi.
pub fn set_detected(on: bool) -> bool {
    let before = active();
    DETECTED.store(on, Ordering::Relaxed);
    before != active()
}

/// Chế độ trình đọc màn hình có đang được bật thủ công (Ctrl+Alt+A) không.
pub fn is_forced() -> bool {
    FORCED.load(Ordering::Relaxed)
}

/// Bật/tắt thủ công chế độ trình đọc màn hình.
pub fn set_forced(on: bool) {
    FORCED.store(on, Ordering::Relaxed);
}

pub fn set_lang(lang: Lang) {
    LANG_EN.store(lang == Lang::En, Ordering::Relaxed);
}

fn en() -> bool {
    LANG_EN.load(Ordering::Relaxed)
}

/// `true` khi giao diện đang dùng tiếng Anh.
pub fn is_en() -> bool {
    en()
}

/// Chọn chuỗi theo ngôn ngữ giao diện hiện tại.
pub fn tr(vi: &'static str, en_text: &'static str) -> &'static str {
    if en() { en_text } else { vi }
}

/// Thứ tự Tab theo vùng, khớp bố cục từ trái sang phải, trên xuống dưới.
pub const TAB_RAIL: isize = 1;
pub const TAB_SIDEBAR: isize = 2;
pub const TAB_THREADS: isize = 3;
pub const TAB_HEADER: isize = 4;
pub const TAB_MESSAGES: isize = 5;
pub const TAB_COMPOSER: isize = 6;
pub const TAB_INFO: isize = 7;

static KEYBOARD: AtomicBool = AtomicBool::new(false);

/// Chế độ bàn phím: nút nhận tiêu điểm Tab. Bật khi có trình đọc màn hình, hoặc khi người
/// dùng bắt đầu điều hướng bằng Tab/F6/Alt+số (giữ nguyên tới khi đóng ứng dụng).
pub fn keyboard_nav() -> bool {
    active() || KEYBOARD.load(Ordering::Relaxed)
}

/// Trả `true` nếu vừa chuyển sang chế độ bàn phím (cần dựng lại khung hình).
pub fn enable_keyboard_nav() -> bool {
    !KEYBOARD.swap(true, Ordering::Relaxed) && !active()
}

fn focus_ring() -> Hsla {
    gpui::rgb(FOCUS_RING).into()
}

/// Tiện ích gắn ngữ nghĩa accessibility cho phần tử có `id`.
pub trait A11yExt: StatefulInteractiveElement + Styled + Sized {
    /// Nút bấm có tên đọc được. Khi chế độ trình đọc màn hình bật, nút nhận được tiêu điểm
    /// bằng Tab và kích hoạt bằng Enter/Space (GPUI tự gọi `on_click`), có viền tiêu điểm rõ.
    fn a11y_button(self, label: impl Into<SharedString>) -> Self {
        let el = self.role(Role::Button).aria_label(label);
        if keyboard_nav() {
            el.focusable()
                .tab_stop(true)
                .focus_visible(|s| s.border_2().border_color(focus_ring()))
        } else {
            el
        }
    }

    /// Nút bật/tắt (ví dụ tab đang chọn, tắt tiếng): đọc thêm trạng thái "đã chọn".
    /// Chỉ đặt `selected` khi đang bật, tránh để trình đọc nói "không được chọn" ở mọi nút.
    fn a11y_toggle(self, label: impl Into<SharedString>, on: bool) -> Self {
        let el = self.a11y_button(label);
        if on { el.aria_selected(true) } else { el }
    }

    /// Đặt nút vào một vùng trong thứ tự Tab (xem `TAB_*`). Chỉ có tác dụng ở chế độ bàn phím.
    fn a11y_tab_region(self, region: isize) -> Self {
        if keyboard_nav() { self.tab_index(region) } else { self }
    }

    /// Hộp thoại modal.
    fn a11y_dialog(self, label: impl Into<SharedString>) -> Self {
        self.role(Role::Dialog).aria_label(label)
    }

    /// Đoạn chữ tĩnh cần đọc được (tiêu đề, trạng thái...).
    fn a11y_text(self, label: impl Into<SharedString>) -> Self {
        self.role(Role::Label).aria_label(label)
    }

    /// Tiêu đề cấp `level`.
    fn a11y_heading(self, label: impl Into<SharedString>, level: usize) -> Self {
        self.role(Role::Heading).aria_level(level).aria_label(label)
    }
}

impl<E: StatefulInteractiveElement + Styled> A11yExt for E {}

/// Tên đọc được cho các nút chỉ có biểu tượng.
pub fn icon_label(kind: IconKind) -> &'static str {
    use IconKind::*;
    match kind {
        Chat => tr("Tin nhắn", "Messages"),
        Contacts => tr("Danh bạ", "Contacts"),
        Bell => tr("Thông báo", "Notifications"),
        Cloud => tr("Cloud của tôi", "My cloud"),
        Trash => tr("Xoá", "Delete"),
        CheckSquare => tr("Chọn", "Select"),
        Settings => tr("Cài đặt", "Settings"),
        Sync => tr("Đồng bộ", "Sync"),
        Search => tr("Tìm kiếm", "Search"),
        Phone => tr("Gọi thoại", "Voice call"),
        Video => tr("Gọi video", "Video call"),
        Info => tr("Thông tin hội thoại", "Conversation info"),
        MoreVert | MoreHoriz => tr("Thêm tuỳ chọn", "More options"),
        Pin => tr("Ghim", "Pin"),
        PinOff => tr("Bỏ ghim", "Unpin"),
        Mute => tr("Tắt thông báo", "Mute"),
        Unmute => tr("Bật thông báo", "Unmute"),
        Send => tr("Gửi", "Send"),
        Smile => tr("Biểu tượng cảm xúc", "Emoji"),
        Sticker => tr("Sticker", "Stickers"),
        Image => tr("Gửi ảnh", "Send image"),
        Paperclip => tr("Đính kèm tệp", "Attach file"),
        Like => tr("Thích", "Like"),
        Reply => tr("Trả lời", "Reply"),
        Forward => tr("Chuyển tiếp", "Forward"),
        Copy => tr("Sao chép", "Copy"),
        Star | StarFilled => tr("Đánh dấu sao", "Star"),
        Clock => tr("Hẹn giờ", "Schedule"),
        Eye => tr("Hiện", "Show"),
        EyeOff => tr("Ẩn", "Hide"),
        Close => tr("Đóng", "Close"),
        Check | CheckDouble => tr("Xác nhận", "Confirm"),
        ChevronLeft => tr("Quay lại", "Back"),
        ChevronRight => tr("Tiếp", "Next"),
        ChevronUp => tr("Lên", "Up"),
        ChevronDown => tr("Xuống", "Down"),
        Plus => tr("Thêm", "Add"),
        Minus => tr("Bớt", "Remove"),
        RotateCw => tr("Xoay", "Rotate"),
        Download => tr("Tải xuống", "Download"),
        ExternalLink => tr("Mở bên ngoài", "Open externally"),
        ZoomIn => tr("Phóng to", "Zoom in"),
        ZoomOut => tr("Thu nhỏ", "Zoom out"),
        UserPlus => tr("Thêm bạn", "Add friend"),
        Users => tr("Thành viên", "Members"),
        Lock => tr("Khoá", "Lock"),
        Unlock => tr("Mở khoá", "Unlock"),
        Mic => tr("Micro", "Microphone"),
        MicOff => tr("Tắt micro", "Mute microphone"),
        Volume => tr("Âm thanh", "Sound"),
        VolumeOff => tr("Tắt âm thanh", "Sound off"),
        Camera => tr("Camera", "Camera"),
        CameraOff => tr("Tắt camera", "Camera off"),
        Monitor => tr("Chia sẻ màn hình", "Share screen"),
        PhoneOff => tr("Kết thúc cuộc gọi", "End call"),
        Maximize => tr("Phóng to cửa sổ", "Maximize"),
        Minimize => tr("Thu nhỏ cửa sổ", "Minimize"),
        Play => tr("Phát", "Play"),
        Pause => tr("Tạm dừng", "Pause"),
        File => tr("Tệp", "File"),
        Folder => tr("Thư mục", "Folder"),
        PieChart => tr("Dung lượng", "Storage"),
        History => tr("Lịch sử", "History"),
        MapPin => tr("Vị trí", "Location"),
        Poll => tr("Bình chọn", "Poll"),
        FormatAa => tr("Định dạng văn bản", "Text formatting"),
        Bold => tr("In đậm", "Bold"),
        Italic => tr("In nghiêng", "Italic"),
        Underline => tr("Gạch chân", "Underline"),
        Strike => tr("Gạch ngang", "Strikethrough"),
        ListBullet => tr("Danh sách dấu chấm", "Bulleted list"),
        ListNumber => tr("Danh sách đánh số", "Numbered list"),
        Logout => tr("Đăng xuất", "Sign out"),
        Refresh => tr("Làm mới", "Refresh"),
        Filter => tr("Lọc", "Filter"),
        Tag => tr("Thẻ phân loại", "Labels"),
        Shield => tr("Bảo mật", "Security"),
        Sparkles => tr("Hiệu ứng", "Effects"),
        Link => tr("Liên kết", "Link"),
        Edit => tr("Sửa", "Edit"),
        Heart | HeartFilled => tr("Thả tim", "Heart"),
        Sun => tr("Giao diện sáng", "Light theme"),
        Moon => tr("Giao diện tối", "Dark theme"),
        Globe => tr("Ngôn ngữ", "Language"),
        Sliders => tr("Tuỳ chỉnh", "Adjust"),
    }
}

// ---------------------------------------------------------------------------
// Thứ tự hội thoại đang hiển thị ở sidebar (để phím mũi tên đi đúng thứ tự)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub enum NavThread {
    Thread(String),
    /// Mục gộp "Tin nhắn từ người lạ".
    Strangers { count: usize, unread: i64 },
}

/// So khớp theo danh tính mục (không theo số đếm) để con trỏ không mất khi số tin thay đổi.
impl PartialEq for NavThread {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Thread(a), Self::Thread(b)) => a == b,
            (Self::Strangers { .. }, Self::Strangers { .. }) => true,
            _ => false,
        }
    }
}

static NAV_THREADS: Mutex<Vec<NavThread>> = Mutex::new(Vec::new());

/// Sidebar gọi mỗi lần dựng danh sách để ghi lại thứ tự đang hiển thị.
pub fn set_nav_threads(entries: Vec<NavThread>) {
    if let Ok(mut g) = NAV_THREADS.lock() {
        *g = entries;
    }
}

pub fn nav_threads() -> Vec<NavThread> {
    NAV_THREADS.lock().map(|g| g.clone()).unwrap_or_default()
}

// ---------------------------------------------------------------------------
// Con trỏ duyệt hiển thị trên màn hình (viền vàng) — cho người nhìn được cùng theo dõi
// ---------------------------------------------------------------------------

static VISUAL_THREAD: Mutex<Option<NavThread>> = Mutex::new(None);
static VISUAL_MSG: Mutex<Option<usize>> = Mutex::new(None);

/// RootShell gọi đầu mỗi khung hình, trước khi sidebar/khung chat dựng.
pub fn set_visual_cursor(thread: Option<NavThread>, msg_idx: Option<usize>) {
    if let Ok(mut g) = VISUAL_THREAD.lock() {
        *g = thread;
    }
    if let Ok(mut g) = VISUAL_MSG.lock() {
        *g = msg_idx;
    }
}

pub fn visual_thread_is(entry: &NavThread) -> bool {
    VISUAL_THREAD
        .lock()
        .map(|g| g.as_ref() == Some(entry))
        .unwrap_or(false)
}

/// `true` nếu tin `idx` (hoặc nhóm tin `run`) đang được con trỏ trỏ tới.
pub fn visual_msg_hit(idx: usize, run: &[usize]) -> bool {
    VISUAL_MSG
        .lock()
        .map(|g| g.is_some_and(|c| c == idx || run.contains(&c)))
        .unwrap_or(false)
}

/// Phủ viền vàng lên một dòng (không chặn chuột, không đổi kích thước dòng).
pub fn with_focus_ring(el: gpui::AnyElement, on: bool) -> gpui::AnyElement {
    use gpui::{IntoElement, ParentElement, div, px};
    if !on {
        return el;
    }
    div()
        .relative()
        .w_full()
        .child(el)
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .bottom_0()
                .rounded(px(8.0))
                .border_3()
                .border_color(focus_ring()),
        )
        .into_any_element()
}

// ---------------------------------------------------------------------------
// Câu đọc cho hội thoại & tin nhắn
// ---------------------------------------------------------------------------

/// Gộp khoảng trắng / xuống dòng để trình đọc màn hình đọc liền mạch.
pub fn collapse_ws(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn thread_display_name(th: &api::Thread) -> String {
    let alias = th.alias.trim();
    if !alias.is_empty() {
        alias.to_string()
    } else if !th.name.trim().is_empty() {
        th.name.trim().to_string()
    } else {
        tr("Hội thoại không tên", "Untitled conversation").to_string()
    }
}

/// Câu đọc cho một hội thoại trong danh sách, ví dụ:
/// "Nhóm Gia đình, 3 tin chưa đọc, đã ghim. Mẹ: tối nay ăn gì, 20:15".
pub fn thread_label(th: &api::Thread) -> String {
    let mut parts: Vec<String> = Vec::new();
    let name = thread_display_name(th);
    parts.push(if th.group {
        format!("{} {name}", tr("Nhóm", "Group"))
    } else {
        name
    });
    if th.unread > 0 {
        parts.push(if en() {
            format!("{} unread", th.unread)
        } else {
            format!("{} tin chưa đọc", th.unread)
        });
    }
    if th.pinned {
        parts.push(tr("đã ghim", "pinned").to_string());
    }
    if th.muted {
        parts.push(tr("đã tắt thông báo", "muted").to_string());
    }
    let mut out = parts.join(", ");
    let last = collapse_ws(&th.last);
    if !last.is_empty() {
        out.push_str(". ");
        out.push_str(&last);
    }
    if th.last_ts > 0 {
        out.push_str(", ");
        out.push_str(&when_label(th.last_ts));
    }
    out
}

pub fn strangers_label(count: usize, unread: i64) -> String {
    let mut out = if en() {
        format!("Messages from strangers, {count} conversations")
    } else {
        format!("Tin nhắn từ người lạ, {count} hội thoại")
    };
    if unread > 0 {
        out.push_str(&if en() {
            format!(", {unread} unread")
        } else {
            format!(", {unread} tin chưa đọc")
        });
    }
    out
}

/// "20:15" nếu là hôm nay, ngược lại kèm ngày: "20:15 ngày 03/12".
pub fn when_label(ts_ms: i64) -> String {
    let time = crate::ui::common::fmt_time(ts_ms);
    let today = crate::ui::common::day_of(crate::ui::common::now_ms());
    let day = crate::ui::common::day_of(ts_ms);
    if day == today {
        time
    } else if en() {
        format!("{time} on {:02}/{:02}/{}", day.1, day.2, day.0)
    } else {
        format!("{time} ngày {:02}/{:02}/{}", day.2, day.1, day.0)
    }
}

/// Nội dung tin nhắn ở dạng đọc được (không cắt ngắn với tin văn bản).
pub fn message_body(m: &api::Message) -> String {
    let plain_kind = m.kind.is_empty() || m.kind == "webchat";
    let text = collapse_ws(&m.text);
    let mut body = if plain_kind && !text.is_empty() {
        text
    } else {
        collapse_ws(&api::preview_text(m))
    };
    if let Some(a) = m.attachment.as_ref() {
        if matches!(a.kind.as_str(), "file") && a.size > 0 {
            body.push_str(&format!(" ({})", crate::ui::common::fmt_size(a.size)));
        }
        if a.kind == "link" && !a.url.trim().is_empty() && !body.contains(a.url.trim()) {
            body.push_str(&format!(" {}", a.url.trim()));
        }
    }
    body
}

/// Câu đọc cho một tin nhắn, ví dụ: "Lan: hẹn 7 giờ nhé. 20:15, 2 cảm xúc".
/// `peer_name` là tên người kia trong hội thoại 1-1 (dùng khi `sender` trống).
pub fn message_label(m: &api::Message, is_group: bool, peer_name: &str) -> String {
    let who = if m.mine {
        tr("Bạn", "You").to_string()
    } else {
        let s = m.sender.trim();
        let looks_raw = s.is_empty() || (s.len() >= 6 && s.bytes().all(|b| b.is_ascii_digit()));
        if !looks_raw {
            s.to_string()
        } else if !is_group && !peer_name.trim().is_empty() {
            peer_name.trim().to_string()
        } else {
            tr("Thành viên", "Member").to_string()
        }
    };
    let body = message_body(m);
    let is_sys = crate::ui::rows::is_system_in(m, is_group);
    let mut out = if is_sys { body } else { format!("{who}: {body}") };
    if m.ts > 0 {
        out.push_str(". ");
        out.push_str(&when_label(m.ts));
    }
    let mut extra: Vec<String> = Vec::new();
    if m.quote.is_some() {
        extra.push(tr("là trả lời", "is a reply").to_string());
    }
    let reacts: usize = m.reactions.iter().map(|r| r.count).sum();
    if reacts > 0 {
        extra.push(if en() {
            format!("{reacts} reactions")
        } else {
            format!("{reacts} cảm xúc")
        });
    }
    if m.starred {
        extra.push(tr("đã đánh dấu sao", "starred").to_string());
    }
    if m.mine {
        if m.failed {
            extra.push(tr("gửi lỗi", "failed to send").to_string());
        } else if m.pending {
            extra.push(tr("đang gửi", "sending").to_string());
        } else if m.seen {
            extra.push(tr("đã xem", "seen").to_string());
        } else if m.delivered {
            extra.push(tr("đã nhận", "delivered").to_string());
        }
    }
    if !extra.is_empty() {
        out.push_str(", ");
        out.push_str(&extra.join(", "));
    }
    out
}

/// Hướng dẫn phím tắt đọc khi nhấn F1.
pub fn help_text() -> &'static str {
    tr(
        "Phím tắt cho trình đọc màn hình. \
         Tab đi lần lượt qua menu bên trái, ô tìm kiếm, danh sách hội thoại, các nút trên đầu khung chat, danh sách tin nhắn và ô soạn tin; Shift Tab để quay lại. F6 nhảy thẳng giữa danh sách hội thoại, danh sách tin nhắn và ô soạn tin. \
         Alt 1: danh sách hội thoại. Alt 2: tin nhắn của hội thoại đang mở. Alt 3: ô soạn tin. \
         Trong danh sách: mũi tên lên xuống để duyệt, Home và End về đầu cuối, \
         Enter để mở hội thoại; ở tin nhắn, Enter để phát tin thoại, mở tệp, xem ảnh hoặc mở liên kết, phím cách để đọc toàn bộ tin, D để lưu tệp về máy, gõ chữ cái để nhảy tới tên hội thoại, \
         Control C để sao chép tin nhắn, Escape để về ô soạn tin. \
         Alt L: đọc tin nhắn cuối. Alt U: mở hội thoại chưa đọc kế tiếp. \
         Control K: tìm kiếm. Control F: tìm trong hội thoại. Control dấu phẩy: cài đặt. \
         Cuộc gọi: Control Shift H kết thúc hoặc từ chối, Control Shift S trả lời, Control Shift D từ chối, Control Shift M bật tắt micro, Control Shift O bật tắt camera. \
         Control Alt A: bật tắt chế độ trình đọc màn hình.",
        "Screen reader shortcuts. \
         Tab moves through the left menu, the search box, the conversation list, the chat header buttons, the message list and the message box; Shift Tab goes back. F6 jumps between the conversation list, the message list and the message box. \
         Alt 1: conversation list. Alt 2: messages of the open conversation. Alt 3: message box. \
         In a list: up and down arrows to browse, Home and End for first and last, \
         Enter to open a conversation; on a message, Enter plays a voice message, opens a file, shows an image or opens a link, Space reads the whole message, D saves the file, type a letter to jump to a name, \
         Control C to copy a message, Escape to return to the message box. \
         Alt L: read the last message. Alt U: open the next unread conversation. \
         Control K: search. Control F: find in conversation. Control comma: settings. \
         Calls: Control Shift H ends or declines, Control Shift S answers, Control Shift D declines, Control Shift M toggles the microphone, Control Shift O toggles the camera. \
         Control Alt A: toggle screen reader mode.",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collapse_ws_joins_lines() {
        assert_eq!(collapse_ws("  a\n\n b\tc "), "a b c");
    }

    #[test]
    fn message_label_mine_reports_status() {
        let m = api::Message {
            text: "xin chào".into(),
            mine: true,
            seen: true,
            ..Default::default()
        };
        let label = message_label(&m, false, "Lan");
        assert!(label.starts_with("Bạn: xin chào"), "{label}");
        assert!(label.contains("đã xem"), "{label}");
    }

    #[test]
    fn message_label_peer_uses_thread_name_for_raw_uid() {
        let m = api::Message {
            text: "ok".into(),
            sender: "123456789".into(),
            ..Default::default()
        };
        assert!(message_label(&m, false, "Lan").starts_with("Lan: ok"));
    }

    #[test]
    fn thread_label_mentions_unread_and_group() {
        let th = api::Thread {
            name: "Gia đình".into(),
            group: true,
            unread: 3,
            last: "Mẹ: tối nay\năn gì".into(),
            ..Default::default()
        };
        let label = thread_label(&th);
        assert!(label.starts_with("Nhóm Gia đình, 3 tin chưa đọc"), "{label}");
        assert!(label.contains("Mẹ: tối nay ăn gì"), "{label}");
    }
}
