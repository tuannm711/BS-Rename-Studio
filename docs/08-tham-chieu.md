# 08 · Tham chiếu

## 1. Cú pháp mẫu tên (phiên bản 1)

```text
template := (chữ thường | "{{" | "}}" | token)*
token    := "{" alt ("|" alt)* "}"
alt      := khoá [":" định dạng] | "chữ cố định trong ngoặc kép"
khoá     := Nhóm "." Trường | "Counter"
```

| Ví dụ | Ý nghĩa |
|---|---|
| `{Exif.DateTaken:yyyyMMdd}` | Ngày chụp, định dạng 20240501 |
| `{Exif.DateTaken:yyyyMMdd\|File.Modified}` | Nếu thiếu ngày chụp, dùng ngày sửa file (dùng lại định dạng của khoá đầu) |
| `{Audio.Track:00\|"xx"}` | Số bài 2 chữ số; nếu thiếu thì ghi `xx` |
| `{Counter:000}` | Số thứ tự 3 chữ số (bắt đầu và bước đặt trong quy tắc) |
| `{Office.Title:slug}` | Tiêu đề dạng slug |
| `{{` `}}` | Dấu ngoặc nhọn thật |

Mẫu được phân tích thành cây cú pháp (AST) một lần rồi đánh giá cho từng file. Không có thay thế chuỗi thô và không thực thi bất cứ thứ gì.

**Định dạng ngày:** `yyyy yy MM M dd d HH H hh h mm m ss s fff tt`; chữ trong dấu nháy đơn được giữ nguyên (ví dụ `yyyyMMdd_HHmmss`, `dd-MM-yyyy 'lúc' HH'h'mm`). Mặc định `yyyyMMdd_HHmmss`.

**Thời lượng** (Audio/Video.Duration): mặc định `mm-ss` hoặc `h-mm-ss`; `:s` cho tổng số giây; hoặc dùng định dạng giờ như `:HH-mm-ss`.

**Định dạng số:** `000` (đệm số 0), `0.0` (số chữ số thập phân).

**Định dạng chữ:** `upper`, `lower`, `title`, `trim`, `ascii` (bỏ dấu), `slug`.

**Ngày có múi giờ:** theo cài đặt *Như đã ghi / Giờ máy / UTC*. Ngày không có múi giờ luôn giữ nguyên như đã ghi.

## 2. Trường metadata

| Nhóm | Trường |
|---|---|
| File | Name, BaseName, Ext, Parent, RelativeDir, Size, Modified, ModifiedUtc, Created |
| Exif | DateTaken, DateDigitized, DateModified, CameraMake, CameraModel, LensModel, Iso, FNumber, ExposureTime, FocalLength, Orientation, GpsLat, GpsLon (chỉ khi bật GPS) |
| Image | Width, Height |
| Audio | Title, Artist, AlbumArtist, Album, Track, Disc, Year, Genre, Duration, Bitrate, SampleRate |
| Video | Created, Duration, Width, Height, Fps (MP4/MOV, MKV/WebM, AVI) |
| Pdf | Title, Author, Subject, Producer, Created, Pages |
| Office | Title, Subject, Author, Keywords, LastModifiedBy, Created, Modified, Company, Pages (docx/xlsx/pptx) |
| Table | `Table.<tên cột>`: giá trị ô của dòng được ghép (chỉ ở Ghép Excel/CSV) |
| Counter | Số thứ tự |

Danh sách đầy đủ, kèm tên hiển thị, nằm trong `srs_core::template` (bảng khoá dùng cho menu "Chèn trường").

## 3. Mã trạng thái xem trước

| Mã | Mức | Ý nghĩa |
|---|---|---|
| `DUPLICATE_TARGET` | Lỗi | Hai file trở lên có cùng tên đích (không phân biệt hoa/thường) |
| `TARGET_EXISTS` | Lỗi | Đích đã có file khác không tham gia lần đổi |
| `SOURCE_MISSING` | Lỗi | File nguồn không còn |
| `NAME_EMPTY` | Lỗi | Tên rỗng |
| `NAME_INVALID_CHAR` | Lỗi | Có ký tự `\ / : * ? " < > \|` |
| `NAME_CONTROL_CHAR` | Lỗi | Có ký tự điều khiển |
| `NAME_RESERVED` | Lỗi | CON, PRN, AUX, NUL, COM1–9, LPT1–9 |
| `NAME_TRAILING_DOT_SPACE` | Lỗi | Kết thúc bằng dấu chấm hoặc khoảng trắng |
| `NAME_DOTS_ONLY` | Lỗi | Chỉ gồm dấu chấm |
| `NAME_TOO_LONG` | Lỗi | Tên quá 255 ký tự |
| `PATH_TOO_LONG` | Lỗi | Đường dẫn vượt giới hạn |
| `EXT_CHANGE_BLOCKED` | Lỗi | Đổi đuôi khi chưa cho phép trong Cài đặt |
| `EXT_CHANGED` | Cảnh báo | Đuôi file thay đổi (đã cho phép) |
| `CASE_ONLY` | Cảnh báo | Chỉ đổi hoa/thường; sẽ đi qua tên tạm |
| `RULE_WARNING` | Cảnh báo | Quy tắc báo cảnh báo (ví dụ thiếu dữ liệu, giữ tên cũ) |
| `SKIPPED` | Bỏ qua | Quy tắc yêu cầu bỏ qua file này |

## 4. Mã trạng thái Ghép Excel/CSV

| Mã | Nhãn |
|---|---|
| (ok) | Khớp |
| `MAP_NOT_FOUND` | Không thấy file |
| `MAP_DUPLICATE_KEY` | Khoá trùng trong bảng |
| `MAP_MULTIPLE_FILES` | Một khoá khớp nhiều file |
| `MAP_EMPTY_KEY` | Khoá trống |
| `MAP_EMPTY_TARGET` | Tên mới trống |
| `MAP_FORMULA_BLOCKED` | Ô có công thức (bị chặn mặc định) |
| `MAP_DUPLICATE_TARGET` | Trùng tên đích |
| `MAP_INVALID_NAME` | Tên không hợp lệ |
| `MAP_TEMPLATE_ERROR` | Mẫu tên lỗi |

## 5. Bộ mẫu có sẵn

| Id | Tên | Nhóm |
|---|---|---|
| `sys.photo-date` | Ảnh theo ngày chụp | Ảnh |
| `sys.photo-camera` | Ảnh: ngày + máy ảnh | Ảnh |
| `sys.photo-size` | Ảnh theo kích thước | Ảnh |
| `sys.audio-artist` | Nhạc: Nghệ sĩ – Bài hát | Nhạc |
| `sys.audio-track` | Nhạc: số bài + tên bài | Nhạc |
| `sys.video-res` | Video theo độ phân giải | Video |
| `sys.video-date` | Video theo ngày quay | Video |
| `sys.pdf-author` | PDF theo tác giả | Tài liệu |
| `sys.office-title` | Office theo tiêu đề | Tài liệu |
| `sys.excel-code` | Mã sản phẩm từ Excel | Excel |
| `sys.clean-downloads` | Dọn tên file tải về | Thư mục |
| `sys.number-folder` | Đánh số theo thư mục | Thư mục |
| `sys.prefix-number` | Số thứ tự đứng trước | Thư mục |
| `sys.title-case` | Viết hoa chữ đầu | Thư mục |

Khi nhập JSON, mẫu có id `sys.*` được đổi sang `user.*` để không đè lên mẫu có sẵn.

## 6. Định dạng tệp

### Workspace `.srsw` (JSON)

```json
{ "schema_version": 1, "name": "…", "inputs": ["D:\\Ảnh"], "mode": "Quick|Advanced|Mapping",
  "quick_rule": {…}, "quick_numbering": {…}, "advanced_rules": [ {…} ],
  "mapping": { "path": "…", "sheet": "…", "header_row": 1, "csv": {…}, "config": {…} } }
```

### Nhật ký `run-*.jsonl`

- Dòng đầu là **header**: run_id, kind (Rename/Undo/Resume), label, created, rule_summary, source_run, items, steps.
- Các dòng tiếp theo (trường `t`): `Intent` (sắp làm bước), `Done`, `Fail`, `RollbackIntent`, `RollbackDone`, `RollbackFail`, `SkipUnit` (đơn vị bị bỏ qua và lý do), `Reconcile` (kết quả đối chiếu: Done/NotDone/Unknown).
- Dòng cuối là `End { status, finished }`, với status là `completed`, `partial`, `cancelled` hoặc `reconciled`.
- Thiếu `End` nghĩa là lần chạy **bị gián đoạn**.
