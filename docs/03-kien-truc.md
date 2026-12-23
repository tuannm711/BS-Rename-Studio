# 03 · Kiến trúc và quyết định kỹ thuật

## 1. Tổng thể

```
┌──────────────────────── srs-app (eframe/egui, luồng UI) ────────────────────────┐
│ App (state)  ──►  screens/*  (vẽ mỗi khung hình, không bao giờ chờ I/O)          │
│    ▲   │                                                                         │
│    │   └── jobs::* (std::thread / rayon) ──► Bus { mpsc::Sender<Msg>, ctx }       │
│    └──────────── poll(): nhận Msg mỗi khung hình, cập nhật state, request_repaint │
└──────────────────────────────────────┬──────────────────────────────────────────┘
                                       │ gọi hàm thuần
┌──────────────────────── srs-core (không phụ thuộc UI) ──────────────────────────┐
│ scan → metadata → rules/template/mapping → preview → plan → exec(journal) → history │
│ names · fsops · settings · preset · workspace                                    │
└──────────────────────────────────────────────────────────────────────────────────┘
```

- **Cargo workspace** có 3 crate.
  - `srs-core` chứa toàn bộ logic quyết định *tên gì* và *đổi thế nào*, kèm test.
  - `srs-app` chỉ có giao diện và điều phối luồng.
  - `srs-cli` là dòng lệnh `srs`, chỉ phụ thuộc `srs-core`.
- **Xem trước và thực hiện dùng chung một pipeline** (`preview::compute` → `plan::build_plan`), nên không thể xảy ra chuyện "xem một đằng, đổi một nẻo".

## 2. Vì sao chọn công nghệ này

| Quyết định | Lý do |
|---|---|
| **Rust** | Một exe độc lập, nhanh, an toàn bộ nhớ; không cần .NET |
| **egui 0.31 + eframe (glow/OpenGL)** | Immediate-mode, vẽ 60 fps, bảng ảo hoá sẵn (`egui_extras::TableBuilder`); toàn quyền tạo phong cách tươi sáng giống Figma; không phụ thuộc WebView |
| Toolchain **x86_64-pc-windows-gnu** | Máy phát triển không có Visual Studio Build Tools; exe kết quả chỉ dùng DLL hệ thống (đã kiểm tra) |
| **rayon** | Đọc metadata song song, chia khối 24 file |
| **kamadak-exif, lofty, lopdf, zip/quick-xml, calamine, rust_xlsxwriter, csv, encoding_rs** | Đọc/ghi định dạng bằng Rust thuần, không cần thư viện C |
| **windows-sys** | `MoveFileExW` (không ghi đè), File ID (`GetFileInformationByHandle`), kiểm tra khoá file (`CreateFileW` với quyền DELETE) |
| **rfd** | Hộp thoại mở/lưu file gốc của Windows |
| Font hệ thống (`C:\Windows\Fonts`) | Không phải tải hay nhúng font; Segoe UI hiển thị tiếng Việt chuẩn |

## 3. Làm sao cho mượt (yêu cầu "vận hành mượt nhất có thể")

1. **Luồng UI không bao giờ làm I/O.** Quét, đọc metadata, xem trước, đọc Excel, đổi tên, đọc lịch sử, chuẩn bị hoàn tác đều chạy trên luồng nền. Kết quả gửi về qua một kênh `mpsc` (`jobs::Msg`), và `Bus` gọi `ctx.request_repaint()` để đánh thức UI.
2. **Xem trước có debounce 120 ms, chỉ một job chạy cùng lúc, kèm bộ đếm thế hệ (generation).**
   - Kết quả cũ bị bỏ nếu người dùng đã gõ tiếp.
   - Có thay đổi hay không được xác định bằng *chữ ký nguồn*: JSON của các quy tắc đang bật, chế độ, chính sách thời gian và cờ đổi đuôi.
3. **Dữ liệu chia sẻ bằng `Arc`.**
   - Danh sách file là `Arc<Vec<FileEntry>>`, metadata là `Arc<HashMap<u64, MetadataRecord>>`.
   - Gửi sang luồng nền chỉ tốn một lần clone con trỏ.
   - Sửa đổi dùng `Arc::make_mut` (copy-on-write).
4. **Bảng ảo hoá:** `TableBuilder::body.rows` chỉ vẽ các hàng đang thấy. 20.000 hàng vẫn cuộn mượt.
5. **Bộ lọc được cache** theo khoá `(phiên bản dữ liệu, bộ lọc, từ khoá tìm)`. Không lọc lại mỗi khung hình.
6. **Màn Lịch sử cũng được cache** (`HistView`). Vị trí hiện tại của mọi file trong lần chạy đang chọn được tính một lượt O(n) (`locations_after`) khi đổi lựa chọn hoặc khi danh sách lần chạy được nạp lại, không tính lại mỗi khung hình. Dữ liệu lần chạy được giữ trong `Arc`.
7. **Metadata** đọc song song bằng `par_chunks(24)`. Kết quả được gộp vào state mỗi 300 ms thay vì mỗi file, để giảm số lần vẽ lại.

Quy ước giao diện đáng nhớ:

- **Thẻ bấm được** (thẻ mẫu, thẻ quy tắc, dòng lịch sử) luôn dùng `theme::click_card`. Hàm này đăng ký vùng click của thẻ *trước* nội dung, để nút bên trong (★, Bật, Xoá…) vẫn nhận click của chính nó. Không dùng `Frame::show(...).response.interact(...)` (xem L-25).
- **Hộp thoại Windows** luôn tạo qua `App::file_dialog()`, mở ở cạnh thư mục đang làm việc. Phần “làm việc” tách thành hàm nhận đường dẫn (`*_to`, `*_from`) để kịch bản tự động gọi được.
- **Sau mỗi lần chạy**, file bị bỏ qua hoặc lỗi được đọc lại từ đĩa (`refresh_entries`), để lần xem lại sau phản ánh đúng trạng thái hiện tại.

Số đo thực tế (bản release, 20.000 file trong 40 thư mục):

| Việc | Thời gian |
|---|---|
| Quét + đọc metadata + xem trước | vài giây, UI vẫn phản hồi |
| Đổi tên 20.000 file (mỗi bước fsync nhật ký) | 27,9 s (khoảng 700 file/s) |
| Hoàn tác 20.000 file | tương đương |
| Kích thước nhật ký | khoảng 16 MB mỗi lần chạy |

## 4. Mô hình an toàn khi đổi tên

1. **Không thay đổi gì trước khi người dùng xác nhận.**
2. **Kiểm tra cả lô** (`plan::validate`), so sánh tên không phân biệt hoa/thường theo cách Windows làm:
   - trùng tên đích trong lô;
   - đích đã tồn tại và không phải là một file sẽ rời đi;
   - tên không hợp lệ: ký tự cấm, ký tự điều khiển, tên dành riêng, dấu chấm hoặc khoảng trắng cuối tên, quá 255 ký tự, đường dẫn quá dài.
3. **Lập kế hoạch** (`plan::build_plan`):
   - Chuỗi A→B, B→C được chạy từ **đầu tự do** (C trước).
   - Vòng (A↔B), hoán đổi và đổi chỉ hoa/thường đi qua **tên tạm** `.srs-stage-{tag}-{n}`.
   - Thư mục được xử lý **từ sâu nhất ra ngoài**.
4. **Ngay trước khi chạy** (`batch::prepare`, dùng chung cho ứng dụng và dòng lệnh):
   - kiểm tra file có đang bị khoá không (`fsops::is_locked`);
   - kiểm tra lại toàn bộ;
   - chụp **định danh** của từng file: File ID (volume serial + file index) cộng kích thước và thời gian sửa lúc quét.

   File đã đổi nội dung hoặc đang mở sẽ bị **bỏ qua**, không đổi dở.
5. **Thực hiện** (`exec::execute`):
   - Mỗi bước: ghi bản ghi `Intent` vào nhật ký JSONL, **fsync**, gọi `MoveFileExW` với flags 0 (không bao giờ ghi đè), rồi ghi `Done`.
   - Khi lỗi, các bước đã làm của **đơn vị** đó (một chuỗi hoặc vòng) được hoàn lại theo thứ tự ngược.
   - Lệnh dừng chỉ có hiệu lực giữa các đơn vị.
6. **Gián đoạn** (mất điện, tắt ứng dụng):
   - Nhật ký không có bản ghi `End`, nên lần chạy được đánh dấu *Bị gián đoạn*.
   - Hoàn tác và tiếp tục bị **khoá** (fail closed) cho đến khi người dùng chạy **Đối chiếu ổ đĩa** (`history::inspect`) và **Ghi nhận** (`history::reconcile`).
7. **Hoàn tác có điều kiện** (`history::prepare_undo`):
   - Lập lại kế hoạch ngược bằng chính `plan`.
   - Chỉ đổi lại những file còn đúng định danh ở vị trí mới. File khác được giữ nguyên và liệt kê ra.
   - Lần hoàn tác cũng là một lần chạy có nhật ký riêng (`source_run`).
8. **Chuỗi lần chạy** (`history::follow_ups`):
   - Lần gốc → các lần **tiếp tục** → lần **hoàn tác** được nối với nhau qua `source_run`.
   - Vị trí của file được tính qua cả chuỗi: lần tiếp tục đưa file tới tên mới, lần hoàn tác đưa về tên cũ.
   - **Hoàn tác lần gốc sẽ hoàn tác cả chuỗi.** Lần tiếp tục không tự hoàn tác riêng được; màn Lịch sử hướng người dùng về lần gốc. Nhờ vậy không có hai lần hoàn tác tranh nhau cùng một file.

### 4.1. Moving files into folders

- The `MoveTo` rule yields folder levels. Only `\` and `/` typed in the template separate levels;
  the same characters inside metadata are replaced, so data cannot create folders.
- `..`, absolute paths, links in the destination, another drive and invalid folder names are
  errors in the preview.
- The plan looks for chains and cycles across the whole batch, not per folder. Creating or removing
  folders are steps in units of their own (`UnitKind::Folder`), journalled like any other step.
- The journal says whether this run made a folder (`Made`) or found it (`Existed`). Undo removes only
  folders it made, and only with `remove_dir`, which refuses a folder that holds anything.
- Undo follows files whose folder was renamed later in the same run.

### 4.2. One run at a time

`lock.rs` holds an exclusive lock on `journal\.lock` for the length of a run. Windows releases it
when the process ends, however it ends, so there is no stale lock. A journal without `End` is a run
*in progress* while the lock is held, and *interrupted* otherwise.

### 4.3. One window per selection

Explorer starts one process per selected file. The first one creates a named pipe
(`FILE_FLAG_FIRST_PIPE_INSTANCE`) and opens the window; the others send their path through it and
exit. The pipe belongs to one user and session, refuses remote clients and accepts absolute paths
only; the client checks that the server runs as the same user. If nobody answers in 15 seconds, the
process opens its own window, so a file is never dropped silently.

## 5. Bản đồ mã nguồn

### `crates/srs-core/src`

| Module | Vai trò |
|---|---|
| `model.rs` | `FileEntry`, `FileKind`, tách tên/đuôi |
| `names.rs` | Quy tắc tên Windows, so sánh không phân biệt hoa/thường (`fold`, `fold_path`) |
| `template.rs` | Parser và trình đánh giá mẫu tên (AST, không thực thi gì) |
| `metadata/` | `exif_img`, `audio`, `video` (MP4/MOV, MKV, AVI tự đọc), `pdf`, `office`, cùng trường hệ thống file |
| `rules.rs` | 10 loại quy tắc, điều kiện, pipeline kèm truy vết |
| `mapping.rs` | Đọc CSV/Excel, ghép chính xác, trạng thái từng dòng, xuất báo cáo |
| `preview.rs` | Một hàm `compute` cho mọi nguồn tên |
| `plan.rs` | Kiểm tra lô, lập kế hoạch an toàn |
| `fsops.rs` | `long_path` (`\\?\`), `identity`, `rename_no_replace`, `is_locked` |
| `journal.rs` | Định dạng nhật ký JSONL, fsync |
| `exec.rs` | Bộ thực thi có hoàn lại theo đơn vị |
| `history.rs` | Liệt kê lần chạy, vị trí file (kể cả sau hoàn tác), đối chiếu, hoàn tác, tiếp tục, dọn nhật ký |
| `batch.rs` | Final check before a run: locked files, identities, a second validation; shared by the app and `srs` |
| `lock.rs` | One run at a time |
| `lang.rs` | Language switch and `tr(vi, en)` for the whole process |
| `thumb.rs` | Small pictures from the EXIF preview or the file, with size limits |
| `scan.rs` | Quét thư mục (không theo link), có thể dừng |
| `preset.rs` | 16 mẫu có sẵn, mẫu người dùng (JSON, ghi nguyên tử) |
| `settings.rs`, `workspace.rs` | Cài đặt và tệp `.srsw` |
| `testdata.rs` | JPEG mẫu có EXIF cho test và `examples/make_demo.rs` |

### `crates/srs-app/src`

| File | Vai trò |
|---|---|
| `main.rs` | Cửa sổ 1440×900 (tối thiểu 1100×680), icon, kéo thả |
| `app.rs` | State `App`, điều hướng, thanh trên/dưới, bảng file dùng chung, poll, phím tắt |
| `jobs.rs` | Mọi việc nền và `Msg` |
| `theme.rs` | Bảng màu, font, widget theo Figma |
| `i18n.rs` | Định dạng số; `tr(vi, en)` nằm ở `srs_core::lang` |
| `explorer.rs` | Registers the right-click menu in `HKCU` |
| `handover.rs` | Named pipe that gathers one selection in one window |
| `titlebar.rs` | The window's own title bar: moving, resizing, minimise, maximise, close |
| `update.rs` | One-click update: version check, download, SHA-256, installer or exchange of the exe. WinHTTP and BCrypt of Windows, no library |
| `thumbs.rs` | Two worker threads and a cache of 256 thumbnails |
| `screens/*` | Mỗi màn hình một file, cộng `dialogs.rs` và `rule_edit.rs` |
| `shot.rs` | Kịch bản chạy giao diện tự động và chụp ảnh (chỉ bật khi có biến môi trường) |

### `crates/srs-cli/src`

`args.rs` parses the arguments; `main.rs` runs `preview`, `rename`, `history` and `undo`.

## 6. Dữ liệu lưu trên máy

`%APPDATA%\SmartRename\` (ghi đè được bằng biến `SRS_DATA_DIR`):

| Đường dẫn | Nội dung |
|---|---|
| `settings.json` | Cài đặt (ghi nguyên tử) |
| `presets\*.json` | Mẫu của người dùng (`schema_version` = 1) |
| `journal\run-YYYYMMDD-HHMMSS-xxxx.jsonl` | Một tệp cho mỗi lần chạy |
| `journal\.lock` | Held while a run changes files, or while an update is being installed |
| `update\` | The downloaded installer; removed by the next start |

Formats: [11-file-formats.md](11-file-formats.md).

Nhật ký cũ hơn số ngày cài đặt (mặc định 90) được dọn tự động. Nhật ký của lần chạy **bị gián đoạn thì không bao giờ bị xoá tự động**.
