# Hỗ trợ người khiếm thị

Zalux đưa giao diện ra cây accessibility của hệ điều hành qua AccessKit, nên dùng được với trình đọc màn hình:

- **Windows:** NVDA, JAWS, Narrator (UI Automation)
- **Linux:** Orca (AT-SPI)
- **macOS:** VoiceOver

## Chế độ trình đọc màn hình

Chế độ này tự bật khi có trình đọc màn hình kết nối vào cửa sổ Zalux. Khi bật:

- Mọi nút trong ứng dụng có tên đọc được, nhận tiêu điểm bằng **Tab** và bấm được bằng **Enter** hoặc **Space**. Nút đang có tiêu điểm có viền màu hổ phách.
- Tin nhắn mới được đọc tự động: tin trong hội thoại đang mở, và tin từ hội thoại khác chưa tắt thông báo ("Tin mới từ …").
- Thông báo ngắn (toast), trạng thái đăng nhập QR và kết quả thao tác đều được đọc ra.

Nếu trình đọc màn hình không được nhận ra, nhấn **Ctrl+Alt+A** để bật hoặc tắt chế độ này bằng tay.

Kể cả khi không có trình đọc màn hình, lần đầu nhấn **Tab** (hoặc F6, Alt+1) sẽ bật chế độ bàn phím: mọi nút nhận được tiêu điểm bằng Tab, và lần Tab đầu tiên đưa thẳng vào danh sách hội thoại.

Mục đang duyệt bằng bàn phím (hội thoại hoặc tin nhắn) luôn có **viền vàng** và được cuộn vào giữa màn hình, nên người nhìn được (hoặc nhìn kém) có thể theo dõi cùng, kể cả khi không bật trình đọc màn hình.

## Đăng nhập

1. Nhấn **Tab** để tới nút **Lấy mã QR**, rồi nhấn **Enter**.
2. Mở Zalo trên điện thoại, chọn biểu tượng quét mã QR và hướng camera vào màn hình máy tính.
3. Dòng trạng thái được đọc tự động khi đã quét ("Xác nhận trên điện thoại") và khi đăng nhập xong.

## Phím tắt

| Phím | Tác dụng |
| :--- | :--- |
| **F1** | Đọc hướng dẫn phím tắt |
| **F6** / **Shift+F6** | Chuyển giữa danh sách hội thoại, danh sách tin nhắn và ô soạn tin |
| **Tab** / **Shift+Tab** | Đi qua từng vùng theo thứ tự: menu bên trái → tìm kiếm và các tab Ưu tiên/Khác/Phân loại → danh sách hội thoại → nút trên đầu khung chat (tìm kiếm, gọi thoại, gọi video, thêm tuỳ chọn) → danh sách tin nhắn → ô soạn tin và các nút đính kèm, gửi |
| **Mũi tên lên/xuống** (khi chưa chọn gì) | Vào danh sách hội thoại |
| **Alt+1** | Tới danh sách hội thoại |
| **Alt+2** | Tới tin nhắn của hội thoại đang mở |
| **Alt+3** | Tới ô soạn tin |
| **Alt+L** | Đọc tin nhắn cuối cùng |
| **Alt+U** | Mở hội thoại chưa đọc kế tiếp |
| **Ctrl+K** | Tìm kiếm hội thoại, bạn bè, tin nhắn |
| **Ctrl+F** | Tìm trong hội thoại đang mở |
| **Ctrl+,** hoặc **Ctrl+Shift+P** | Mở/đóng cài đặt |
| **Ctrl+Q** | Thoát ứng dụng |
| **Esc** | Đóng hộp thoại hoặc menu |
| **Ctrl+Alt+A** | Bật hoặc tắt chế độ trình đọc màn hình |

### Cuộc gọi

Dùng được ở mọi cửa sổ: cửa sổ chính, cửa sổ cuộc gọi, popup cuộc gọi đến.

| Phím | Tác dụng |
| :--- | :--- |
| **Ctrl+Shift+H** | Kết thúc cuộc gọi, rời cuộc gọi nhóm, hoặc từ chối cuộc gọi đến |
| **Ctrl+Shift+S** | Trả lời cuộc gọi đến |
| **Ctrl+Shift+D** | Từ chối cuộc gọi đến |
| **Ctrl+Shift+M** | Bật hoặc tắt micro |
| **Ctrl+Shift+O** | Bật hoặc tắt camera |

Trong cửa sổ cuộc gọi, **Tab** đi qua các nút Micro, Camera, Kết thúc…; nhấn **Enter** hoặc **Space** để bấm.

### Trong danh sách hội thoại

- **Mũi tên lên/xuống**: duyệt từng hội thoại. Mỗi mục đọc tên, số tin chưa đọc, trạng thái ghim hoặc tắt thông báo, tin cuối và thời gian.
- **Home** / **End**, **Page Up** / **Page Down**: về đầu, cuối, hoặc nhảy 10 mục.
- Gõ **một chữ cái**: nhảy tới hội thoại có tên bắt đầu bằng chữ đó (không phân biệt dấu).
- **Enter** hoặc **mũi tên phải**: mở hội thoại và chuyển sang danh sách tin nhắn, đứng ở tin mới nhất.
- **Esc**: về ô soạn tin.

Khi đang tìm kiếm (Ctrl+K), Alt+1 duyệt các hội thoại khớp từ khoá.

### Trong danh sách tin nhắn

- **Mũi tên lên/xuống**: duyệt từng tin. Mỗi tin đọc người gửi, nội dung, thời gian và trạng thái (đã xem, đang gửi, gửi lỗi, số cảm xúc).
- Ở tin cũ nhất, nhấn **mũi tên lên** thêm lần nữa để tải tin cũ hơn.
- **Enter**: thao tác chính của tin đang chọn:
  - Tin nhắn thoại: phát, nhấn Enter lần nữa để dừng.
  - Tệp đính kèm: mở tệp. Nếu chưa có trên máy, tệp được tải về rồi tự mở.
  - Ảnh, video: mở trình xem, nhấn **Esc** để đóng.
  - Liên kết: mở trong trình duyệt.
  - Tin chữ: đọc toàn bộ nội dung.
- **Phím cách (Space)**: đọc toàn bộ tin, kèm tên tệp và chi tiết cảm xúc.
- **D**: lưu tệp, ảnh, video hoặc tin thoại về máy (mở hộp thoại chọn nơi lưu).
- **R**: trả lời tin đang chọn (chuyển tới ô soạn tin).
- **Ctrl+C**: sao chép nội dung tin.
- **Mũi tên trái**: quay lại danh sách hội thoại.
- **Esc**: về ô soạn tin.

### Trong ô soạn tin

- **Enter**: gửi tin (theo cài đặt "Enter để gửi"). **Shift+Enter**: xuống dòng.
- **Ctrl+B** / **Ctrl+I** / **Ctrl+U**: chữ đậm / nghiêng / gạch chân.
- Khi gõ **@tên**: **Tab** hoặc **Enter** chọn người được nhắc, **Esc** bỏ gợi ý.
- **Esc**: đóng bảng emoji/sticker hoặc gợi ý emoji.
- **Tab** đi tới các nút đính kèm, emoji, định dạng và gửi.
