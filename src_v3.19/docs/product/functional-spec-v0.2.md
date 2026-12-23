# SMART RENAME STUDIO
## Thiết kế UI/UX và đặc tả chức năng — v0.2

**Ngày:** 30/10/2026  
**Nền tảng:** Windows Desktop (ưu tiên Windows 11 x64)  
**Phạm vi phát hành đầu tiên:** Gộp đầy đủ phạm vi V1 và V2, không tách metadata sang một bản phát hành sau.  
**Trạng thái:** Đề xuất thiết kế để rà soát và làm đầu vào phát triển, chưa phải sản phẩm đã hoàn thiện.

---

## 1. Tầm nhìn và nguyên tắc

Smart Rename Studio là phần mềm đổi tên file và thư mục hàng loạt, hoạt động offline, kết hợp các quy tắc tên thông thường, metadata đa định dạng và bảng dữ liệu Excel/CSV. Metadata là phân hệ lõi, không phải plugin tùy chọn. Phần mềm tập trung vào tốc độ thao tác, khả năng giải thích kết quả, tính an toàn và xử lý số lượng file lớn.

**Nguyên tắc thiết kế:**

1. **Một danh sách file dùng chung:** Giữ selection, filter, thứ tự, metadata cache và preview khi chuyển màn hình.
2. **Hai cấp độ thao tác:** Quick Rename dễ sử dụng; Advanced Rename có pipeline nhiều quy tắc.
3. **Không đổi dữ liệu trước khi xác nhận:** Mọi tác vụ chỉ thay đổi hệ thống file sau khi kiểm tra và người dùng đồng ý.
4. **Preview và thực thi cùng một pipeline:** Chia sẻ cùng logic chuẩn hóa/tính tên/kiểm tra, tránh hiện một tên nhưng thực hiện một tên khác.
5. **Metadata có nguồn gốc minh bạch:** Hiển thị kiểu dữ liệu, nguồn tag, giá trị gốc, giá trị chuẩn hóa và trạng thái trường.
6. **Không tự suy đoán khi mapping dữ liệu:** Các trường hợp ghép mơ hồ phải được đánh dấu để giải quyết trước khi chạy.
7. **Không bắt buộc tài khoản, cloud hoặc AI.**

## 2. Sơ đồ điều hướng và màn hình

```text
Smart Rename Studio
├── Workbench (danh sách file và trạng thái phiên)
│   ├── 01 Quick Rename
│   └── 02 Advanced Rename
├── Metadata & Data
│   ├── 03 Metadata Explorer
│   ├── 04 Metadata Rule Builder
│   └── 05 Excel / CSV Mapping
└── Management
    ├── 06 Preset Library
    ├── 07 History & Recovery
    └── 08 Settings
```

### Thanh công cụ chung

- Thêm file/thư mục, kéo thả, loại bỏ khỏi danh sách (không xóa file thật).
- Chọn chế độ duyệt thư mục con; có tùy chọn loại trừ thư mục ẩn, system, symlink/junction và đường dẫn cụ thể.
- Lưu/mở workspace; thao tác New Workspace chỉ thay đổi danh sách trong ứng dụng.
- Bộ lọc tập trung: tên file, glob, Regex, extension, kích thước, ngày, metadata, trạng thái và thư mục.
- Các cột bảng có thể chọn hiển thị, thay đổi kích thước, sắp xếp, cố định; có hỗ trợ chọn nhiều dòng và dán cột.
- Các cột mặc định: chọn, icon/loại, tên cũ, tên mới, đường dẫn tương đối, trạng thái. Cột metadata có thể thêm tùy ý.
- Phía dưới: tổng số file, hợp lệ, cảnh báo, lỗi, đang đợi đọc metadata; **Xem chi tiết lỗi** và **Kiểm tra & Thực hiện**.

### Màn hình 01 — Quick Rename

**Đối tượng:** Người dùng đổi tên thường ngày; mục tiêu hoàn tất nhanh trong một màn hình.

**Bố cục:** Danh sách file rộng 65–70%; cột bên phải 30–35% chứa loại quy tắc và tham số; thanh trạng thái dưới cùng.

**Chức năng:** Tìm-thay thế; tiền tố/hậu tố; chèn/xóa vị trí; chữ hoa/thường; chuẩn hóa Unicode/dấu/khoảng trắng; đánh số; đổi phần mở rộng có cảnh báo; thao tác mẫu. Đầu vào nào thay đổi thì preview của các dòng liên quan được tính lại.

**Trạng thái:** Chưa có file; đang scan; đang tính preview; preview hợp lệ; xung đột; metadata thiếu; file bị khóa; đang thực thi; hoàn tất một phần.

### Màn hình 02 — Advanced Rename

**Bố cục:** Danh sách quy tắc có drag-and-drop hoặc nút lên/xuống; editor tham số; bảng preview; pane kiểm tra từng bước.

**Quy tắc:** Các rule đều có ID, tên, điều kiện áp dụng, trạng thái enable/disable, tham số, thứ tự, loại thao tác. Bộ quy tắc có thể áp dụng cho mọi file hoặc chỉ với file thỏa bộ lọc.

**Pipeline:** Tìm-thay thế, Regex, substrings, tách/ghép, chuẩn hóa chữ, số thứ tự, metadata formula, Excel field, điều kiện, di chuyển/copy, đổi tên thư mục.

**Quyết định UX:** Bảng 'Trước/Sau từng bước' giúp xác định quy tắc gây lỗi; không chỉ hiển thị kết quả cuối cùng.

### Màn hình 03 — Metadata Explorer

**Bố cục đề xuất:** Bên trái danh sách file (30–40%); bên phải (60–70%) có metadata theo nhóm. Thanh tìm kiếm tag ở trên; tabs `Tóm tắt`, `Tất cả trường`, `So sánh nhiều file`, `Thông tin nguồn`.

**Thông tin mỗi trường:** Tên hiển thị, canonical key, raw tag/backend, giá trị gốc, giá trị đã chuẩn hóa, kiểu dữ liệu, trạng thái đọc, nguồn parser, cảnh báo độ tin cậy (nếu có). Không giả định rằng tag nào cũng tồn tại.

**Tương tác:** Chọn file; chọn nhiều file để so sánh; thêm cột metadata vào Workbench; Copy value; Copy variable token; sử dụng trường trong Rule Builder; lọc chỉ trường có giá trị; chọn nhiều trường để export metadata theo bảng.

**Nhóm:** File system; Image EXIF/IPTC/XMP; Audio; Video/Container; PDF; Office; Custom/Raw Tags.

### Màn hình 04 — Metadata Rule Builder

**Bố cục:** Bên trái trường tìm kiếm + nhóm biến + vùng nhập công thức; bên phải preview kết quả và bảng giải thích từng token; bên dưới là cấu hình thiếu dữ liệu, định dạng giá trị và điều kiện.

**Cú pháp đề xuất:** `{Namespace.Key[:Format][|Fallback]}`. Ví dụ:

- `{Exif.DateTaken:yyyyMMdd}_{Exif.CameraModel}_{Counter:000}`
- `{Audio.Artist}_{Audio.Track:00}_{Audio.Title}`
- `{Video.Width}x{Video.Height}_{Video.Duration}`
- `{Pdf.Author}_{Pdf.Title}`
- `{File.Parent}_{File.BaseName}`

**Chú ý:** Đây là cú pháp **do sản phẩm định nghĩa**, không phải lời cam kết ExifTool/ffprobe cung cấp các token cùng tên. Cần trình phân tích biểu thức (parser/AST), versioning cú pháp, chuẩn hóa định dạng, escape `{{` và `}}`, kiểm tra dấu ngoặc và tên trường. Không xử lý công thức bằng cách thay thế chuỗi đơn giản trong bản production.

**Điều kiện:** Nếu trường có giá trị → dùng; nếu trống/đọc lỗi → fallback; hoặc giữ nguyên tên, bỏ qua file, báo cảnh báo. Người dùng chọn thứ tự ưu tiên nguồn (EXIF Original, XMP, file timestamp, metadata bảng), không được lặng lẽ coi các loại ngày là tương đương.

**Số thứ tự:** Sắp xếp xác định trước; nhóm đánh số độc lập theo thư mục/ngày/album; thiết lập start, step, width, reset group; preview và execute dùng cùng thứ tự đã chốt.

**Chuẩn hóa:** Date/time không có timezone phải được gắn nhãn 'không rõ múi giờ' và được xử lý theo lựa chọn của người dùng; giá trị GPS cần bảo vệ quyền riêng tư; tên ký tự không hợp lệ Windows được xử lý bằng mapping được cấu hình.

### Màn hình 05 — Excel/CSV Mapping

**Bố cục:** Wizard trên cùng (`Nguồn bảng → Chọn sheet → Ghép khóa → Công thức → Đối chiếu → Thực hiện`), danh sách file song song bảng dữ liệu, panel cảnh báo hàng không ghép.

**Nguồn:** .xlsx/.xls và .csv. Với CSV: tự nhận diện BOM, cho chọn encoding (UTF-8 ưu tiên), dấu phân cách, hàng tiêu đề, cách xử lý giá trị trong dấu nháy kép. Với Excel: chọn file, sheet, vùng/header, giữ nguyên giá trị hiển thị khi cần (đặc biệt mã có số 0 đầu).

**Mapping:** Chọn cột để ghép: đường dẫn tương đối (ưu tiên), tên gốc + thư mục, hoặc mã khóa. Hỗ trợ cột tên mới trực tiếp hoặc công thức ghép nhiều cột với metadata. So khớp mờ chỉ gợi ý, không tự thay đổi file.

**Kiểm tra bắt buộc:** Không tìm thấy file; nhiều file trùng một khóa; một file khớp nhiều dòng; hai hàng đặt cùng tên đích; file đích có sẵn; đường dẫn không hợp lệ; trống giá trị bắt buộc; khác biệt chữ hoa/thường; ký tự Unicode; tên vượt giới hạn. Cung cấp bộ lọc 'Chỉ lỗi', 'Chỉ chưa ghép', 'Chỉ hợp lệ'.

**Xuất kết quả:** Bảng CSV/XLSX với `OriginalPath`, `OriginalName`, `ProposedPath`, `ProposedName`, `SourceRow`, `Status`, `ErrorCode`, `Reason`. Dùng định danh file nội bộ để không bị nhầm khi có nhiều file trùng tên ở thư mục khác nhau.

### Màn hình 06 — Preset Library

Mẫu hệ thống và mẫu của người dùng; phân nhóm (ảnh, nhạc, video, tài liệu, thư mục, Excel); tìm kiếm, yêu thích, mô tả đầu vào cần cung cấp; preview trên 3–5 file mẫu; import/export JSON với schemaVersion và kiểm tra tính hợp lệ. Không tự thực thi khi chọn mẫu.

### Màn hình 07 — History & Recovery

Lịch sử từng operation gồm ID, timestamp, rule snapshot, danh sách file, giá trị cũ/mới, trạng thái từng bước, error detail và hash/size/timestamp lúc thao tác nếu cần. Undo chỉ khi đường dẫn hiện tại an toàn, không mặc định ghi đè thay đổi bên ngoài. Có cơ chế đổi tên hai giai đoạn cho trường hợp hoán đổi tên, case-only rename và chu trình xung đột; copy/move qua ổ đĩa có semantics phục hồi riêng.

### Màn hình 08 — Settings

Ngôn ngữ Việt/Anh, light/dark, layout/cột, phím tắt, yêu cầu xác nhận; độ sâu quét, số luồng, cache metadata và TTL; đường dẫn ExifTool/ffprobe đóng gói; hành vi thiếu metadata, định dạng ngày, Unicode; giới hạn xử lý, timeout; tích hợp Explorer; chính sách lịch sử và nhật ký; diagnostics, kiểm tra thư viện và license.

## 3. Metadata Engine — Chuẩn dữ liệu

### 3.1. Nhóm định dạng

| Nhóm | Ví dụ | Metadata mục tiêu | Lưu ý |
|---|---|---|---|
| Image | JPG, TIFF, PNG, WebP, HEIC/HEIF, RAW phổ biến | EXIF, IPTC, XMP, camera, ngày chụp, tọa độ, kích thước | Phụ thuộc container và file thực; RAW theo khả năng backend |
| Audio | MP3, FLAC, WAV, M4A, OGG | ID3/Vorbis/MP4 tags, artist, album, title, track, bitrate, duration | Cần thống nhất tag và tình huống nhiều artist |
| Video | MP4, MOV, MKV, AVI, WMV | thời lượng, độ phân giải, frame rate, stream codec, container tags | Không đồng nhất 'ngày quay' giữa mọi định dạng |
| PDF | PDF | title, author, subject, date, pages | File mã hóa có thể không đọc được |
| Office | DOCX, XLSX, PPTX và tùy chọn legacy | core properties, app properties, custom properties | Định dạng legacy cần backend/thư viện riêng |
| System | Mọi file | original name/path, created/modified/accessed, size, extension, attributes | `CreatedDate` Windows không phải ngày chụp |

### 3.2. Kiến trúc gợi ý

- `MetadataProvider`: interface đọc theo loại file, capability discovery, timeout và cancellation.
- `MetadataRecord`: danh sách `MetadataField` gồm `CanonicalKey`, `RawKey`, `Value`, `ValueType`, `Source`, `Status`, `ReadAt`, `FormatId`.
- `MetadataNormalizer`: mapping key chuẩn, cách phân biệt thời gian timezone, số thực, multi-valued fields, text/Unicode.
- `MetadataCache`: khóa theo định danh file + dung lượng + mtime + parser-version khi thích hợp; chủ động invalidation khi file đổi.
- `MetadataIndex`: chỉ lập chỉ mục các trường đang dùng, không bắt tất cả parser xử lý mọi file ngay khi quét.
- `MetadataError`: NotFound, Unsupported, Encrypted, AccessDenied, Timeout, Malformed, MissingValue.

**Các công cụ nguồn tiềm năng cần đánh giá khi thực hiện:** ExifTool cho độ rộng tag/format (metadata tổng quát), ffprobe cho thông tin stream video/audio, thư viện .NET cho PDF/Office và dữ liệu bổ sung. Cần khóa phiên bản, đo tốc độ, kiểm tra cách đóng gói/giấy phép của từng thư viện trước khi phân phối. Với ffprobe có hỗ trợ xuất JSON. Tham khảo: https://ffmpeg.org/ffprobe.html

**Không triển khai trong phát hành hợp nhất:** ghi/sửa metadata vào nội dung file, trừ khi xác định lại phạm vi; mục tiêu hiện tại là **đọc metadata để tìm kiếm và đổi tên**. Điều này giảm rủi ro làm thay đổi nội dung ảnh/video/tài liệu.

## 4. Rename Engine và tính an toàn

```text
Input Discovery
  -> Normalize Identity and Paths
  -> Read Required Metadata (lazy/asynchronous)
  -> Evaluate Rule Pipeline
  -> Generate Proposed Names / Paths
  -> Validate (per-row + whole-batch conflicts)
  -> User Confirmation
  -> Plan Dependencies / Temporary Names
  -> Durable Journal -> Execute
  -> Result Report + Conditional Undo
```

- Tính conflict toàn cục trong toàn batch, không chỉ đối với từng file độc lập.
- Với rename cùng thư mục, thực hiện kế hoạch không ghi đè; hoán đổi A↔B hoặc chu trình phải dùng tên tạm.
- Với đổi tên thư mục và con, cần thứ tự xử lý an toàn và cập nhật đường dẫn; tránh đổi tên parent trước khi child được tham chiếu theo đường dẫn cũ.
- Với copy/move cross-volume, dùng copy an toàn + kiểm tra dữ liệu tùy mức bảo đảm; không tuyên bố transaction nguyên tử toàn hệ thống.
- Nhật ký ghi bền vững; khi ứng dụng đóng bất thường, kiểm tra hiện trạng rồi mới cho Resume/Rollback.
- Chỉ Undo khi nguồn và đích tương ứng còn đủ điều kiện; không ghi đè thay đổi của phần mềm khác.
- Mặc định không tự đổi extension chỉ vì metadata codec/format; cần cảnh báo để tránh làm file không mở được.
- Hỗ trợ UNC, network share, long paths, quyền file và đường dẫn Unicode theo chính sách Windows; kiểm thử case-only rename và case-insensitive collisions.

## 5. Yêu cầu phi chức năng

| Thuộc tính | Mục tiêu kiểm thử |
|---|---|
| Quy mô | 10.000 file và 100.000 file trên bộ dữ liệu kiểm thử; benchmark thực tế trước khi chốt mức hỗ trợ |
| UI | Không chặn giao diện khi scan/đọc metadata/preview/execute; có tiến trình và nút hủy |
| Bộ nhớ | Virtualize danh sách; paging dữ liệu, cache có giới hạn, lazy metadata |
| Đồng nhất | Preview và execute sử dụng cùng bộ rule evaluator và normalization |
| Bảo mật | Không upload file; không thực thi biểu thức không tin cậy; sandbox/timeout external parsers khi cần |
| Bảo vệ dữ liệu | Không overwrite mặc định; nhật ký phục hồi; thông báo lỗi có hành động đề xuất |
| Đa ngôn ngữ | Tiếng Việt và tiếng Anh, tách chuỗi localization |
| Phân phối | EXE installer và portable; chức năng tích hợp Explorer có thể khác ở bản portable |
| Accessibility | Keyboard navigation, focus rõ, contrast, screen reader semantics |
| Licensing | Rà soát license và điều kiện redistribution tất cả thư viện/CLI đóng gói |

**Thực thi giao diện:** WPF + MVVM phù hợp với DataGrid nhiều cột; cần UI virtualization và data virtualization riêng (WPF mặc định không tự data-virtualize). Microsoft guidance: https://learn.microsoft.com/en-us/dotnet/desktop/wpf/advanced/optimizing-performance-controls

**Explorer Windows 11:** Nếu cần lệnh hiển thị trong menu chuột phải mới, nghiên cứu `IExplorerCommand` và package identity theo hướng dẫn Microsoft; bản portable có thể phải dùng phương án tích hợp khác. https://learn.microsoft.com/en-us/windows/apps/desktop/modernize/integrate-packaged-app-with-file-explorer

## 6. Data Model gợi ý

```text
Workspace(id, name, created_at, last_opened_at, settings_json)
FileItem(id, workspace_id, original_full_path, original_name,
         original_parent_path, extension, size, timestamp, scan_state)
MetadataField(file_item_id, canonical_key, raw_key, source,
              raw_value, normalized_value, value_type, read_status)
RuleSet(id, name, schema_version, created_at, updated_at)
Rule(id, ruleset_id, sort_order, type, enabled, scope_json, config_json)
MappingJob(id, workspace_id, source_path, sheet, mapping_config_json)
MappingRow(id, job_id, row_number, key_value, file_item_id, status, error)
PreviewRow(file_item_id, proposed_name, proposed_path, status, warnings)
Operation(id, rule_snapshot_json, started_at, finished_at, status)
OperationStep(id, operation_id, file_item_id, source, target,
              temporary_path, phase, status, error, event_timestamp)
```

**Lưu ý:** `PreviewRow` có thể là view/cache tính toán, không cần lưu bền vững theo đúng dạng bảng; không gắn dữ liệu lâu dài bằng tên file vì tên có thể trùng hoặc thay đổi. `OperationStep` là cơ sở phục hồi và kiểm tra lỗi.

## 7. Những tình huống nghiệm thu quan trọng

| Mã | Kịch bản | Kết quả mong đợi |
|---|---|---|
| AC-01 | 500 ảnh có EXIF DateTimeOriginal | Đọc, preview và đổi tên theo mẫu ngày + máy + số thứ tự, không đổi nội dung ảnh |
| AC-02 | Ảnh không có ngày chụp | Dùng nguồn dự phòng cấu hình hoặc đánh cảnh báo đúng |
| AC-03 | 2 file đổi cùng tên trong cùng thư mục | Bị chặn trước khi ghi hoặc yêu cầu giải quyết |
| AC-04 | Hoán đổi tên A và B | Được lập kế hoạch an toàn, không mất file |
| AC-05 | Ảnh và video metadata hỗn hợp | Rule điều kiện hoạt động đúng theo từng loại |
| AC-06 | Excel chứa mã `0001`, `0002` | Không tự mất số 0 đầu do chuyển numeric |
| AC-07 | Hai thư mục cùng có `IMG_001.jpg` | Mapping theo path/ID không ghép nhầm |
| AC-08 | File PDF có metadata trống | Không sinh literal `null`, báo cách xử lý |
| AC-09 | File đang bị ứng dụng khác khóa | Không làm hỏng tác vụ chung; ghi nhận failed/skipped |
| AC-10 | Đóng app khi đang rename | Khởi động lại và kiểm tra journal, không tự overwrite |
| AC-11 | Rename nhiều bước rồi Undo | Chỉ hoàn tác khi kiểm tra các đường dẫn còn hợp lệ |
| AC-12 | Danh sách 100.000 file | Giao diện không bị đóng băng; có search/scroll/hủy phù hợp |
| AC-13 | File thiếu GPS hoặc timezone | Thể hiện rõ missing/unknown, không suy diễn |
| AC-14 | Copy/move giữa ổ đĩa | Phân biệt rename với copy+delete và báo trạng thái an toàn |
| AC-15 | File chứa Unicode tiếng Việt | Preview/execute/Undo bảo toàn ký tự theo chính sách đặt tên |

## 8. Phân chia giai đoạn phát triển (cùng một bản phát hành)

1. **Foundation:** Workspace, import file/folder, danh sách, Quick Rename, UI/navigation, tests.
2. **Rule & Preview:** Rule AST, pipeline, scope, counters, Regex, conflicts, advanced UI.
3. **Metadata:** Provider interface, ExifTool/ffprobe integration, normalized model/cache, Explorer, Rule Builder.
4. **Table Integration:** Excel/CSV import, multi-column mapping, conflict review, export.
5. **Safe Execution:** rename/copy/move planning, durable journal, history, conditional Undo/Resume.
6. **Desktop Delivery:** Explorer, localization, package/portable, performance/security/compatibility/license review.

**Điều kiện hoàn thành phát hành đầu:** Không còn phân hệ V1/V2 nào bị chuyển sang bản phát hành sau; mọi acceptance case được chạy trên bộ file kiểm thử; parser metadata không sập app khi gặp file hỏng; lịch sử/Undo kiểm thử thực tế; bộ cài và portable hoạt động độc lập.

## 9. Phân biệt prototype và bản production

File `Smart_Rename_Studio_UI_Prototype.html` là bản xem thiết kế có thể mở trực tiếp bằng trình duyệt. Nó có các màn hình, dữ liệu mẫu và thao tác tương tác để xem UX. **Không có filesystem rename thật, không đọc metadata thật và không có bộ giải mã Excel hoàn chỉnh.** Những nhãn 'mô phỏng' được thiết kế nhằm tránh nhầm đây là app dùng được trong sản xuất. Việc lập trình bản Windows production phải dùng đặc tả ở tài liệu này làm đầu vào rồi kiểm chứng thêm bằng test với file thật.
