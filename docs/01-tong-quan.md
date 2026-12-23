# 01 · Tổng quan dự án

## 1. Bối cảnh

Smart Rename Studio v3.19 được viết bằng C#/WPF (.NET). Mã nguồn và báo cáo kiểm thử nằm ở `src_v3.19/`, `Smart_Rename_Studio_v3.19_Report.md` và `Smart_Rename_Studio_v3.19_Validation.log`.

Đến v3.19, dự án đã có lõi an toàn tốt. Còn ba điểm hạn chế:

- cần .NET SDK/runtime;
- giao diện WPF khó đồng bộ với thiết kế;
- khó đóng gói thành một file chạy gọn.

Dự án chuyển sang **Rust** (phiên bản 4.0) với các mục tiêu:

1. **Một file exe độc lập** chạy trên Windows 10/11, không cần cài runtime.
2. **Mượt** khi có hàng chục nghìn file: không bao giờ chặn giao diện, bảng ảo hoá, đọc metadata song song.
3. **Giữ nguyên mô hình an toàn** của v3.19: không ghi đè, nhật ký trước khi làm, hoàn tác có điều kiện, xử lý gián đoạn.
4. **Giao diện thiết kế trước trên Figma** để cả nhóm dùng chung, theo ngôn ngữ **tươi sáng, trẻ trung, năng động, dễ nhìn, dễ dùng**.

## 2. Phạm vi chức năng

### 2.1. Nạp file

- Kéo thả thư mục/file vào cửa sổ, hoặc bấm **Thêm thư mục** / **Thêm file**.
- Quét đệ quy (tuỳ chọn).
- Bỏ qua file ẩn/hệ thống.
- Có thể đưa cả thư mục con vào danh sách để đổi tên.
- Giới hạn số mục (mặc định 200.000).
- **Không bao giờ đi theo** symbolic link hay junction.
- Quét chạy ở luồng nền và có thể dừng.

### 2.2. Bốn nguồn tên

| Nguồn | Mô tả |
|---|---|
| Đổi tên nhanh | Một thao tác phổ biến cùng tuỳ chọn "thêm số thứ tự sau bước này" |
| Quy tắc nâng cao | Pipeline nhiều bước; mỗi bước bật/tắt, đặt tên, có điều kiện (loại file, đuôi, regex tên, kích thước…) |
| Metadata & mẫu tên | Mẫu tên lấy dữ liệu bên trong file, với giá trị dự phòng và định dạng ngày/số |
| Ghép Excel/CSV | Mỗi dòng của bảng chỉ ra file nào sẽ có tên gì; ghép theo đường dẫn tương đối, tên file hoặc tên không đuôi |

Có 10 loại quy tắc: Tìm & thay, Thêm tiền tố/hậu tố, Chèn, Xoá ký tự, Hoa/thường, Chuẩn hoá (Unicode, bỏ dấu, gộp khoảng trắng, thay ký tự cấm), Đánh số, Phần mở rộng, Mẫu metadata, Chuyển vào thư mục.

### 2.3. Xem trước và kiểm tra

- Xem trước cập nhật ngay khi gõ, với debounce 120 ms.
- Mỗi file có một trạng thái: Hợp lệ, Cảnh báo, Lỗi, Chờ, Bỏ qua, Loại khỏi lần chạy hoặc Giữ nguyên.
- Kiểm tra xung đột **trên toàn bộ lô**, không phân biệt hoa/thường như Windows: trùng tên đích, tên đã tồn tại, ký tự cấm, tên dành riêng (CON, NUL…), dấu chấm/khoảng trắng cuối tên, đường dẫn quá dài.
- Có thể bỏ tick từng file để loại khỏi lần chạy.

### 2.4. Thực hiện

- Phải tick **"Tôi đã xem lại N thay đổi"** rồi mới đổi tên được.
- Ngay trước khi chạy, phần mềm kiểm tra lại:
  - file có đang bị chương trình khác mở không;
  - file có còn đúng là file đã quét không (File ID, kích thước, thời gian sửa).
- Đổi theo chuỗi từ "đầu tự do". Các vòng, phép hoán đổi và đổi chỉ hoa/thường đi qua **tên tạm** `.srs-stage-…`.
- Mỗi bước được ghi vào nhật ký JSONL và **fsync** trước khi thực hiện.
- Khi lỗi, phần mềm hoàn lại đơn vị đang làm dở.
- Có thể dừng giữa chừng, nhưng chỉ ở ranh giới giữa hai đơn vị.

### 2.5. Lịch sử và khôi phục

- Liệt kê mọi lần chạy cùng trạng thái: Hoàn tất, Một phần, Đã dừng, Bị gián đoạn hoặc Đã đối chiếu.
- **Hoàn tác có điều kiện**: chỉ file còn đúng là file của lần chạy đó (cùng định danh) mới được đổi lại. File đã bị thay đổi sau đó được giữ nguyên.
- **Tiếp tục phần còn lại** cho lần chạy bị dừng.
- Lần chạy **bị gián đoạn** (mất điện, tắt ngang) bị khoá cho đến khi người dùng **đối chiếu ổ đĩa** và ghi nhận kết quả. Phần mềm không tự sửa gì.

### 2.6. Khác

- **Bộ mẫu**: 16 mẫu có sẵn, yêu thích, lưu quy tắc hiện tại thành mẫu, nhân bản, nhập/xuất JSON.
- **Workspace**: lưu/mở tệp `.srsw` (thư mục, quy tắc, cấu hình ghép); có danh sách workspace gần đây; Ctrl+S, Ctrl+O.
- **Xuất báo cáo** xem trước hoặc kết quả ghép ra CSV (UTF-8 BOM) hoặc XLSX.
- **Cài đặt**: ngôn ngữ, chủ đề, màu nhấn, mở lại workspace, quét, múi giờ, GPS (tắt mặc định), Unicode, ký tự thay thế, cho phép đổi đuôi, số ngày giữ nhật ký.

### 2.7. Added for v0.1.0

- **Move into folders** by a template, on the same drive. Undo removes the folders it created, if empty.
- **Command line** `srs`, sharing the engine, the presets and the history with the app.
- **Explorer menu** for files and folders; a selection of any size opens one window.
- **Thumbnails** on the Metadata screen.
- **Installer** in Vietnamese and English.

## 3. Out of scope

- Moving between drives. That is a copy followed by a delete, and needs its own safety model.
- Moving folders.
- The first level of the Windows 11 context menu, which needs a packaged (MSIX) app.
