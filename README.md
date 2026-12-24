# BS Rename Studio

[![CI](https://github.com/tuannm711/BS-Rename-Studio/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/tuannm711/BS-Rename-Studio/actions/workflows/ci.yml)

Phần mềm đổi tên file hàng loạt cho Windows, an toàn trước hết: **không bao giờ ghi đè**, mọi lần chạy đều được **ghi nhật ký** và **hoàn tác được**.

Đây là bản viết lại hoàn toàn bằng **Rust** của Smart Rename Studio v3.19 (C#/WPF). Bản phát hành công khai đầu tiên là **v0.1.0**; trong tài liệu 01–09, bản này mang tên làm việc “4.0”. Đến hết v0.1.0, ứng dụng có tên là *Smart Rename Studio*. Giao diện được thiết kế trên **Figma** trước, rồi dựng bằng **egui**.

![Đổi tên nhanh](docs/images/01-doi-ten-nhanh.png)

## Chức năng chính

| Chức năng | Mô tả ngắn |
|---|---|
| Đổi tên nhanh | Tìm & thay, thêm chữ, đánh số, hoa/thường, làm sạch, đổi đuôi; xem trước ngay khi gõ |
| Quy tắc nâng cao | Chuỗi nhiều bước, mỗi bước có điều kiện, có **truy vết** từng bước làm gì với từng file |
| Metadata & mẫu tên | Đọc EXIF, tag nhạc, video, PDF, Office; đặt tên bằng mẫu `{Exif.DateTaken:yyyyMMdd}_{Counter:000}` |
| Ghép Excel / CSV | Đổi tên theo bảng (xlsx, xls, ods, csv), ghép **chính xác**, có báo cáo từng dòng |
| Kiểm tra & thực hiện | Thống kê, lọc, xác nhận rồi mới đổi; chuỗi/vòng/đổi hoa-thường đi qua tên tạm |
| Lịch sử & khôi phục | Hoàn tác có điều kiện, tiếp tục phần còn lại, đối chiếu ổ đĩa sau khi bị gián đoạn |
| Chuyển vào thư mục | Xếp file vào thư mục con theo mẫu, ví dụ `{Exif.DateTaken:yyyy}\{Exif.DateTaken:MM}`; hoàn tác trả file về chỗ cũ và xoá thư mục đã tạo nếu còn trống |
| Menu chuột phải | Chọn file trong Explorer rồi đổi tên; chọn bao nhiêu file cũng chỉ mở một cửa sổ |
| Dòng lệnh `srs` | Xem trước, đổi tên, hoàn tác từ PowerShell hoặc Task Scheduler, có đầu ra JSON |
| Cập nhật một chạm | Báo khi GitHub có bản mới; bấm “Cập nhật” là tải, đối chiếu SHA-256, cài rồi mở lại. Không tự cài, tắt được trong Cài đặt |
| Bộ mẫu | 16 mẫu có sẵn, lưu/nhập/xuất mẫu của bạn (JSON) |
| Cài đặt | Tiếng Việt/English, Sáng/Tối/Theo Windows, 5 màu nhấn, múi giờ, Unicode… |

## Tải về

Lấy ở trang [Releases](https://github.com/tuannm711/BS-Rename-Studio/releases): bộ cài `…-setup.exe` (tiếng Việt/English, không cần quyền admin, gồm cả dòng lệnh), `…-portable.exe` (chạy ngay, không cần cài) hoặc `srs-….exe` (chỉ dòng lệnh). File chưa có chữ ký số nên Windows SmartScreen có thể cảnh báo ở lần chạy đầu; hãy đối chiếu mã trong `SHA256SUMS.txt`.

## Build từ mã nguồn

```powershell
# Build bản phát hành (cần Rust — xem docs/05-xay-dung-va-kiem-thu.md)
.\build.ps1
# Chạy
.\target\release\BSRenameStudio.exe
```

File chạy là **một file exe duy nhất** (~12 MB), chỉ dùng DLL có sẵn của Windows, không cần cài đặt. Dữ liệu (cài đặt, bộ mẫu, nhật ký) lưu tại `%APPDATA%\SmartRename`.

## Cấu trúc thư mục

```
Cargo.toml                 workspace (phiên bản của ứng dụng)
build.ps1                  build + test + clippy một lệnh
crates/
  srs-core/                lõi: quy tắc, mẫu tên, metadata, kế hoạch đổi tên, nhật ký, hoàn tác (không phụ thuộc UI)
    examples/make_demo.rs  tạo thư mục dữ liệu mẫu để thử
  srs-cli/                 dòng lệnh `srs`
  srs-app/                 ứng dụng Windows (eframe/egui): theme, màn hình, luồng nền
docs/                      tài liệu dự án (đọc theo thứ tự số)
installer/                 bộ cài (Inno Setup)
scripts/                   đóng gói, ký số, chạy thật exe và bộ cài trên CI
src_v3.19/                 mã nguồn C# v3.19 (tham khảo)
```

## Tài liệu

| Tệp | Nội dung |
|---|---|
| [docs/01-tong-quan.md](docs/01-tong-quan.md) | Mục tiêu, phạm vi, danh sách chức năng chi tiết |
| [docs/02-thiet-ke-giao-dien.md](docs/02-thiet-ke-giao-dien.md) | Thiết kế Figma, ngôn ngữ thiết kế, bảng màu, từng màn hình |
| [docs/03-kien-truc.md](docs/03-kien-truc.md) | Kiến trúc, mô hình an toàn, luồng xử lý, quyết định kỹ thuật |
| [docs/04-huong-dan-su-dung.md](docs/04-huong-dan-su-dung.md) | Hướng dẫn sử dụng cho người dùng cuối |
| [docs/05-xay-dung-va-kiem-thu.md](docs/05-xay-dung-va-kiem-thu.md) | Môi trường build, test, kiểm thử giao diện tự động và bằng thao tác thật, ma trận kiểm chứng |
| [docs/06-nhat-ky-phat-trien.md](docs/06-nhat-ky-phat-trien.md) | Quá trình phát triển theo từng giai đoạn |
| [docs/07-lesson-learned.md](docs/07-lesson-learned.md) | Vấn đề phát sinh, nguyên nhân, cách khắc phục |
| [docs/08-tham-chieu.md](docs/08-tham-chieu.md) | Cú pháp mẫu tên, trường metadata, mã lỗi, bộ mẫu |
| [docs/09-huong-tiep-theo.md](docs/09-huong-tiep-theo.md) | Kế hoạch sau bản 4.0, lưu ý khi làm trên cloud, tiêu chí hoàn thành |
| [docs/10-spec.md](docs/10-spec.md) | Overall specification: progress, release plan, requirements (English) |
| [docs/11-file-formats.md](docs/11-file-formats.md) | Workspace, preset, journal and `--json` formats (English) |
| [CHANGELOG.md](CHANGELOG.md) | Release notes (English) |
| [CLAUDE.md](CLAUDE.md) | Project rules: branches, language, lessons learned, releasing (English) |

## Giấy phép

[MIT](LICENSE) © 2026 tuannm711.
