# 02 · Thiết kế giao diện

## 1. Tệp Figma

- **Link:** https://www.figma.com/design/W5RX3uRjj2EB3QNOysajCm
- **Trang:** `Smart Rename Studio` (id `0:1`)
- **Section `Thành phần`** (id `2:2`): các thành phần dùng chung, gồm nút chính/phụ, chip, badge trạng thái, ô thống kê, mục điều hướng, thẻ, ô nhập, hàng bảng.
- **Section `Màn hình`** (id `3:145`): 12 màn hình, khung 1440 × 960.
- **Biến màu:** collection `VariableCollectionId:1:2`, mode **"Sáng · tươi"**.

| # | Khung | Node id | Ghi chú |
|---|---|---|---|
| 01 | Đổi tên nhanh | `3:146` | |
| 02 | Đổi tên nâng cao | `3:251` | pipeline, truy vết |
| 03 | Metadata & mẫu tên | `3:357` | |
| 04 | Ghép Excel / CSV | `3:464` | trình hướng dẫn 3 bước |
| 05 | Kiểm tra & thực hiện | `3:570` | |
| 06 | Lịch sử & khôi phục | `3:676` | |
| 07 | Bộ mẫu | `12:1094` | |
| 08 | Cài đặt | `12:1208` | |
| 09 | [Đề xuất] Workspace trống | `12:1323` | màn chào, kéo thả, workspace gần đây |
| 10 | [Đề xuất] Đang thực hiện | `12:1439` | hộp tiến trình, "Dừng sau mục hiện tại" |
| 11 | [Đề xuất] Kết quả sau khi chạy | `12:1619` | thống kê, Hoàn tác ngay |
| 12 | [Đề xuất] Xác nhận hoàn tác | `12:1799` | số file trở về / giữ nguyên |

Các khung "[Đề xuất]" là phần chủ động bổ sung ngoài bản thiết kế ban đầu. Cả bốn khung đã được hiện thực trong ứng dụng Rust.

Mở một khung trực tiếp bằng cách thêm `?node-id=<id thay ':' bằng '-'>` vào link, ví dụ `...?node-id=3-146`.

## 2. Ngôn ngữ thiết kế

Yêu cầu: **đẹp, dễ nhìn, dễ sử dụng, màu sắc tươi sáng, trẻ trung, năng động.**

- **Nền sáng có ánh tím nhạt** (`#F4F6FF`), các thẻ trắng bo góc lớn (16–18 px) và đổ bóng mềm. Cảm giác thoáng, không "văn phòng".
- **Màu nhấn tím điện** `#5B47F5` cho hành động chính. Người dùng đổi được sang Xanh dương, Xanh ngọc, Hồng hoặc Cam.
- **Mỗi mục điều hướng có một "ô màu" riêng** (vàng, tím, xanh ngọc, xanh lá, xanh dương, hồng, cam, xám), giúp nhận ra màn hình bằng màu trước khi đọc chữ.
- **Trạng thái bằng màu và chữ**, không chỉ màu: Hợp lệ (xanh lá), Cảnh báo (vàng cam), Lỗi (đỏ hồng), Qua tên tạm (tím), Giữ nguyên (xám).
- **Chữ:**
  - Trên Figma: **Be Vietnam Pro** cho chữ thường và **JetBrains Mono** cho mã và mẫu tên.
  - Trong ứng dụng: thay bằng font hệ thống tương đương là **Segoe UI** và **Cascadia Mono**, icon dùng Segoe Fluent Icons/MDL2. Như vậy exe không phải nhúng hay tải font, mà vẫn hiển thị tiếng Việt chuẩn.
  - Tiêu đề dùng Bold/Semibold. Nếu sau này muốn giống Figma tuyệt đối, có thể nhúng Be Vietnam Pro (giấy phép OFL) vào `theme.rs`.
- **Bố cục 3 cột cố định:**
  - thanh điều hướng 250 px;
  - vùng làm việc với bảng xem trước;
  - bảng thuộc tính bên phải.

  Thanh trên cùng có tên workspace, nguồn tên, ô tìm và nút **Thêm thư mục**. Thanh dưới cùng có bộ đếm, bộ lọc và nút **Kiểm tra & đổi tên**.
- **An toàn hiển thị liên tục**: thẻ "An toàn trước hết" ở cuối thanh bên, danh sách cam kết ở màn Kiểm tra, ô "Tôi đã xem lại N thay đổi" bắt buộc.

## 3. Bảng màu (đồng bộ giữa Figma và `crates/srs-app/src/theme.rs`)

| Vai trò | Sáng | Tối |
|---|---|---|
| canvas (nền) | `#F4F6FF` | `#12131F` |
| surface (thẻ) | `#FFFFFF` | `#1B1C2B` |
| subtle | `#F8F9FF` | `#222336` |
| hover | `#EEF0FF` | `#2A2B42` |
| border | `#E3E6F5` | `#2F3149` |
| border strong | `#D2D7EE` | `#3B3E5C` |
| text | `#1A1C3B` | `#ECEDFA` |
| text 2 | `#575C7E` | `#B4B7D3` |
| text 3 | `#6B7094` | `#8B8FB0` |
| accent | `#5B47F5` | accent pha trắng 25% |

Accent soft, accent dark và nền mục đang chọn được tính từ accent (pha trắng 88% / pha đen 22%), nên đổi màu nhấn sẽ đổi đồng bộ toàn bộ giao diện.

Màu nhấn có sẵn: Tím `#5B47F5`, Xanh dương `#2563EB`, Xanh ngọc `#0F9488`, Hồng `#E11D48`, Cam `#EA6A0C`.

## 4. Từng màn hình trong ứng dụng

| Ảnh | Màn hình |
|---|---|
| ![](images/01-doi-ten-nhanh.png) | **Đổi tên nhanh**: chip chọn thao tác, form bên phải, xem trước tức thì |
| ![](images/02-quy-tac-nang-cao.png) | **Quy tắc nâng cao**: thẻ pipeline có số thứ tự, lên/xuống/nhân bản/xoá; khung **Truy vết** cho file đang chọn |
| ![](images/03-metadata.png) | **Metadata & mẫu tên**: danh sách file và số trường, bảng trường (bấm để chèn), trình tạo mẫu có **Xem thử** |
| ![](images/04-ghep-excel.png) | **Ghép Excel/CSV**: 3 bước Nguồn → Ghép cột → Kết quả, lọc theo trạng thái từng dòng |
| ![](images/05-kiem-tra.png) | **Kiểm tra & thực hiện**: 5 ô thống kê, bảng, khung xác nhận |
| ![](images/06-ket-qua.png) | **Kết quả**: đã xong / qua tên tạm / bỏ qua / lỗi (đã hoàn lại), nút Hoàn tác ngay |
| ![](images/07-lich-su.png) | **Lịch sử**: danh sách lần chạy, vị trí hiện tại của từng file (tính cả lần hoàn tác) |
| ![](images/11-xac-nhan-hoan-tac.png) | **Xác nhận hoàn tác** (khung 12) |
| ![](images/12-workspace-trong.png) | **Workspace trống** (khung 09): kéo thả, chọn thư mục/file, mở workspace, workspace gần đây, mẹo nhanh |
| ![](images/13-doi-chieu.png) | **Lần chạy bị gián đoạn**: đối chiếu ổ đĩa, ghi nhận, sau đó mới mở khoá hoàn tác/tiếp tục |
| ![](images/14-chuoi-tiep-tuc.png) | **Lần tiếp tục** sau khi cả chuỗi đã được hoàn tác từ lần chạy gốc |
| ![](images/08-bo-mau.png) | **Bộ mẫu**: lưới thẻ theo nhóm, chi tiết bên phải |
| ![](images/09-cai-dat.png) | **Cài đặt**: công tắc gạt, chip lựa chọn, chấm màu nhấn |
| ![](images/10-giao-dien-toi.png) | **Giao diện tối** |

## 5. Quy ước thành phần (egui ↔ Figma)

Tên hàm trong `theme.rs` khớp tên thành phần Figma:

| Figma | `theme.rs` |
|---|---|
| Button / Primary | `primary`, `primary_icon` |
| Button / Secondary | `secondary`, `icon_text` |
| Button / Danger | `danger` |
| Chip | `chip` |
| Badge / Trạng thái | `badge(ui, text, Tone)` |
| Stat | `stat(ui, value, label, Tone, width)` (số trên, nhãn dưới) |
| Nav item | `nav_item` (ô màu + nhãn + badge rút gọn kiểu `20k`) |
| Card | `card`, `soft_card` |
| Checkbox | `Check` (ô vuông bo 5 px, nền accent và dấu tick trắng khi bật) |
| Switch | `toggle` (dùng trong Cài đặt) |
| Steps | `steps` (trình hướng dẫn Ghép Excel) |

Khi thêm thành phần mới, vẽ trong section `Thành phần` trước, rồi thêm hàm cùng tên vào `theme.rs`.

## Sizes and window frame (v0.1)

These differ from the Figma file and win over it. They live in `crates/srs-app/src/theme.rs`.

| Element | Size |
|---|---|
| Text fields, drop-downs, number boxes, buttons (`CONTROL_H`) | 32 px high, corners 6 px, text in the middle |
| Main button across a panel (`theme::wide`) | 36 px high, text centred |
| Choices and insert buttons (`theme::choices`, `choice_row`, `tokens`) | 32 px high, corners 6 px, all of a group equally wide; in a panel they fill its width |
| Badges | 20 px high, whatever the row height is |
| Number boxes | 76 px wide |
| Placeholders | colour `text3`, never the colour of a value |

- The window has no Windows frame. `titlebar.rs` draws minimise, maximise and close, moves the window, and resizes it by its edges. Windows 11 adds the round corners and the shadow.
- Scroll bars have a strip of their own next to the cards.
- Messages appear at the bottom right of the list, not on top of the side panel.
