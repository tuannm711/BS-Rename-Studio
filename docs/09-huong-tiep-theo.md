# 09 · Hướng tiếp theo

Kế hoạch sau bản 4.0, viết để một phiên làm việc mới (kể cả trên cloud) bắt đầu được ngay. Cập nhật ngày 23/12/2026.

> **Update, 23 December 2026: this plan is done.** Everything below ships in **v0.1.0** (called "4.0"
> here), except `LICENSE` (1.3), added right after it, and a signing certificate (1.6), which needs
> the owner. The current state and the requirements are in [10-spec.md](10-spec.md); this document is
> kept for its reasoning. Work happens on `develop`, see [CLAUDE.md](../CLAUDE.md).

## 1. Trạng thái hiện tại

- Các chức năng trong thiết kế Figma (khung 01–12) đã làm xong. Bằng chứng nằm ở [05 · mục 6](05-xay-dung-va-kiem-thu.md#6-ma-trận-kiểm-chứng-chức-năng).
- Chạy lại ngày 23/12/2026 trên Windows: 75/75 test đạt (71 lõi + 4 app), clippy `-D warnings` sạch, bản release 11,8 MB.
- Chưa có: CI, `LICENSE`, bộ cài, chữ ký số, bản phát hành trên GitHub.

## 2. Lưu ý khi làm trên cloud

Phiên cloud thường chạy Linux, còn đây là ứng dụng Windows. Mã **chưa từng được build hay test trên Linux**. Đọc mã thì thấy:

| Phần | Tình trạng trên Linux |
|---|---|
| `srs-core` | Có nhánh `cfg(not(windows))` nên có thể build được. Một số test dùng đường dẫn `C:\…` (trong `plan`, `preview`, `rules`, `mapping`, `settings`, `workspace`) nên có thể đỏ vì lý do nền tảng |
| `srs-app` | `eframe` đang tắt default features và không bật `x11`/`wayland`, nên nhiều khả năng không build được |
| `fsops::rename_no_replace` | Bản không phải Windows kiểm tra rồi mới đổi tên, nên có khe hở tranh chấp. Chỉ dùng để phát triển, **không** dùng để kết luận về an toàn |
| `fsops::is_locked` | Luôn trả `false` ngoài Windows, nên không thử được trường hợp file bị khoá |

Cách làm:

1. Làm **việc 1.4 (CI trên `windows-latest`) đầu tiên**. Từ đó mọi thay đổi đều được build và test trên Windows thật.
2. Trên Linux, chạy `cargo test -p srs-core` trước khi sửa để biết sẵn test nào đỏ do nền tảng. Không sửa hay bỏ test chỉ để Linux xanh.
3. Phần giao diện, hộp thoại, Explorer và bộ cài vẫn phải thử tay trên máy Windows trước khi phát hành. Ghi rõ phần nào chưa thử.

**Nguyên tắc không được phá** (chi tiết ở [03-kien-truc.md](03-kien-truc.md)): không ghi đè; ghi nhật ký và fsync trước khi làm; hoàn tác có điều kiện; lần chạy gián đoạn phải đối chiếu trước; không chặn luồng giao diện.

## 3. Thứ tự đề xuất

| Hướng | Nội dung | Phụ thuộc |
|---|---|---|
| **1** | Hoàn thiện để phát hành v4.0 | Không |
| **2** | Chuyển file vào thư mục theo mẫu | Nên có CI (1.4) |
| **3** | Ảnh thu nhỏ, menu chuột phải Explorer | Menu chuột phải nên làm cùng bộ cài (1.5) |
| **4** | Bản dòng lệnh (CLI) | Nên có CI (1.4) |

Nên làm hướng 1 trước. Các hướng 2, 3, 4 độc lập với nhau, có thể đổi thứ tự.

## 4. Hướng 1: Hoàn thiện để phát hành

### 1.1. `build.ps1` hỏng khi có MinGW gcc trên PATH

- **Hiện tượng:** `cargo test` lỗi liên kết: `ld.exe: cannot find C:/Users/<phần đầu tên user>`.
- **Nguyên nhân:** script chỉ thêm thư mục vào đầu PATH. Nếu máy có WinLibs trên PATH, rustc dùng `x86_64-w64-mingw32-gcc` của WinLibs, và bản này hỏng khi tên user có dấu cách (L-02).
- **Cách sửa:** trong `build.ps1`, loại khỏi `$env:PATH` của tiến trình mọi thư mục chứa `x86_64-w64-mingw32-gcc.exe`. Đã thử cách này bằng tay ngày 23/12/2026, build và test đều qua:

  ```powershell
  $env:PATH = (($env:PATH -split ';') | Where-Object { $_ -and -not (Test-Path (Join-Path $_ 'x86_64-w64-mingw32-gcc.exe')) }) -join ';'
  ```

- **Xong khi:** `.\build.ps1` chạy hết trên máy có WinLibs trong PATH; cập nhật L-02 và tài liệu 05. Không sửa PATH của hệ thống.

### 1.2. Chữ bị che ở màn Cài đặt

- **Hiện tượng:** mô tả "Ngày giờ có múi giờ" bị nút "Như đã ghi" đè lên (thấy trong `docs/images/09-cai-dat.png`).
- **Vị trí:** hàm `row` trong `crates/srs-app/src/screens/settings.rs`. Cột chữ luôn chừa cố định 200 px cho phần điều khiển, trong khi ba nút của dòng này rộng hơn.
- **Cách sửa:** đặt phần điều khiển trước, rồi cho cột chữ dùng bề rộng còn lại; hoặc cho `row` nhận bề rộng cần chừa.
- **Xong khi:** không dòng nào bị đè ở cửa sổ nhỏ nhất (1100×680) và 1440×900, cả tiếng Việt lẫn tiếng Anh; chụp lại ảnh 09.

### 1.3. Thêm `LICENSE`

- README và `Cargo.toml` ghi MIT nhưng repo chưa có file `LICENSE`.
- **Cần chủ dự án cho biết:** tên người giữ bản quyền muốn ghi.

### 1.4. CI trên GitHub Actions

- Tạo `.github/workflows/ci.yml` ở **gốc repo**, chạy khi push và pull request trên `windows-latest`. Workflow trong `src_v3.19/.github` là của bản C# cũ và GitHub không chạy nó.
- Các bước: `cargo test --workspace --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo build --release -p srs-app --locked`, rồi tải exe lên làm artifact.
- Dùng toolchain `x86_64-pc-windows-msvc` trên CI để không cần binutils. Bản build trên máy hiện dùng `windows-gnu`, nên cần chọn một toolchain chính thức cho bản phát hành và ghi vào tài liệu 05.
- **Xong khi:** CI xanh trên `main`, có huy hiệu trạng thái trong README.

### 1.5. Bộ cài và bản phát hành v4.0

- Chọn công cụ đóng gói (đề xuất Inno Setup: đơn giản, cài theo người dùng, không cần quyền admin). Giữ thêm bản exe chạy ngay.
- Nhúng icon và thông tin phiên bản vào exe. Hiện `srs-app` chưa có `build.rs`, icon chỉ được vẽ lúc chạy.
- Liên kết tệp `.srsw` với ứng dụng. Ứng dụng hiện **chưa đọc tham số dòng lệnh**, nên phải thêm phần mở tệp hoặc thư mục từ tham số.
- Gỡ cài đặt không được tự xoá `%APPDATA%\SmartRename` (nhật ký dùng để hoàn tác).
- Workflow phát hành chạy khi đẩy tag `v*`, tạo GitHub Release kèm mã SHA-256.
- **Xong khi:** cài, chạy, gỡ được trên một máy Windows sạch, và dữ liệu người dùng còn nguyên.

### 1.6. Chữ ký số (làm sau được)

- Chưa ký thì Windows SmartScreen có thể cảnh báo khi người dùng mở file tải về.
- **Cần chủ dự án:** mua chứng chỉ hoặc đăng ký dịch vụ ký. Khoá chỉ đặt trong GitHub Secrets, không đưa vào repo.

## 5. Hướng 2: Chuyển file vào thư mục theo mẫu

Ví dụ mẫu `{Exif.DateTaken:yyyy}\{Exif.DateTaken:MM}` đưa ảnh vào `2024\05\`.

**Điểm cần thay đổi trong lõi**

| Nơi | Hiện nay | Cần thêm |
|---|---|---|
| `plan::Proposal` | Chỉ có `new_name`; `target()` luôn ở cùng thư mục cha | Thư mục đích tuỳ chọn |
| `plan::validate` | Kiểm tra một thành phần tên | Kiểm tra từng cấp thư mục; chặn `..`, đường dẫn tuyệt đối và đích nằm ngoài thư mục gốc |
| `plan::build_plan` | Nhóm theo thư mục cha, nên chuỗi/vòng chỉ được tìm trong cùng thư mục | Tìm chuỗi/vòng trên toàn lô |
| `plan::StepKind` | `Direct`, `ToTemp`, `FromTemp` | Bước tạo thư mục |
| `journal`, `history` | Chỉ ghi và hoàn tác đổi tên | Ghi thư mục đã tạo; hoàn tác chỉ xoá thư mục do lần chạy đó tạo **và** đang trống |
| Đối chiếu, tiếp tục | Theo bước đổi tên | Xử lý cả bước tạo thư mục bị gián đoạn |

**Quyết định đề xuất**

- Bản đầu chỉ chuyển trong **cùng ổ đĩa**. Khác ổ đĩa là chép rồi xoá, cần mô hình an toàn riêng, nên báo lỗi rõ ràng ở bước xem trước.
- Dấu `\` chỉ là ngăn cách thư mục khi nằm trong phần chữ của mẫu. Dấu `\` hoặc `/` đến từ metadata phải được thay như ký tự cấm, để dữ liệu trong file không tự tạo ra thư mục.
- Không đi xuyên qua symbolic link hay junction ở đường dẫn đích.
- Nhật ký của v4.0 phải vẫn đọc và hoàn tác được.

**Xong khi:** có test cho trùng đích giữa các thư mục, vòng xuyên thư mục, thiếu metadata, gián đoạn giữa lúc tạo thư mục và lúc chuyển, hoàn tác giữ lại thư mục đã có file khác; thử lại lô 20.000 file kèm tắt ngang; thiết kế Figma và tài liệu 01, 03, 04, 08 được cập nhật.

## 6. Hướng 3: Tiện ích nhỏ

### 3.1. Ảnh thu nhỏ ở màn Metadata

- Đọc và thu nhỏ ảnh ở luồng nền, chỉ cho các dòng đang hiển thị; bộ nhớ đệm có giới hạn. Ưu tiên ảnh thu nhỏ có sẵn trong EXIF.
- Bắt đầu với JPEG/PNG. HEIC và RAW hiện biểu tượng loại file.
- **Xong khi:** cuộn danh sách 20.000 ảnh vẫn mượt, ảnh hỏng không làm sập ứng dụng, bộ nhớ không tăng mãi.

### 3.2. Menu chuột phải trong Explorer

- Thêm mục "Đổi tên bằng Smart Rename Studio" cho file và thư mục, đăng ký theo người dùng (`HKCU\Software\Classes`), bật/tắt trong bộ cài hoặc Cài đặt.
- Cần phần đọc tham số dòng lệnh (chung với 1.5).
- Khi chọn nhiều file, Explorer có thể mở một tiến trình cho mỗi file. Cần cơ chế gom về một cửa sổ.
- Cách đăng ký này nằm trong "Show more options" của Windows 11. Muốn hiện ở menu chính thì cần gói có định danh (MSIX) và để sau.
- **Xong khi:** chọn 100 file chỉ mở một cửa sổ có đủ 100 file; gỡ cài đặt xoá sạch mục menu.

## 7. Hướng 4: Bản dòng lệnh (CLI)

- Thêm crate `crates/srs-cli`, chỉ phụ thuộc `srs-core`. Không chép lại logic của ứng dụng: phần dùng chung đang nằm trong `srs-app/src/jobs.rs` (ví dụ chuẩn bị lô đổi tên) nên chuyển xuống lõi.
- Lệnh dự kiến:

  ```text
  srs preview --workspace lo-anh.srsw [--json]
  srs rename  --preset user.anh.json --input D:\Anh [--yes]
  srs history [--json]
  srs undo    <run_id> [--yes]
  ```

- Mặc định **chỉ xem trước**; phải có `--yes` mới đổi tên. Có file lỗi thì dừng cả lô, trừ khi dùng tuỳ chọn cho phép bỏ qua.
- Dùng chung thư mục nhật ký với ứng dụng, nên lần chạy từ CLI hoàn tác được trong màn Lịch sử. Cần khoá để hai tiến trình không cùng đổi tên một lúc.
- Quy ước mã thoát: `0` thành công, `1` lỗi, `2` có mục bị bỏ qua.
- **Xong khi:** có test chạy thật xem trước → đổi tên → hoàn tác trên thư mục tạm, và hướng dẫn chạy bằng Task Scheduler.

## 8. Việc cần chủ dự án quyết định

| Việc | Cần cho |
|---|---|
| Tên người giữ bản quyền trong `LICENSE` | 1.3 |
| Có mua chứng chỉ ký số không | 1.6 |
| Repo để công khai hay chuyển riêng tư (hiện công khai, gồm cả `src_v3.19/`) | Trước khi phát hành |

## 9. Khi hoàn thành một việc

1. Test và clippy xanh trên Windows (CI hoặc `.\build.ps1`).
2. Ghi giai đoạn mới vào [06-nhat-ky-phat-trien.md](06-nhat-ky-phat-trien.md), vấn đề gặp phải vào [07-lesson-learned.md](07-lesson-learned.md).
3. Cập nhật mục tương ứng trong tài liệu này.
4. Nếu giao diện đổi, cập nhật cả [bản Figma](https://www.figma.com/design/W5RX3uRjj2EB3QNOysajCm) và ảnh trong `docs/images`.

## 10. Câu lệnh mở đầu cho phiên cloud

```text
Đọc README.md và docs/09-huong-tiep-theo.md, rồi làm hướng 1 theo thứ tự 1.4 → 1.1 → 1.2.
Tạo nhánh riêng và mở pull request. Ghi rõ phần nào chưa thử được trên Windows.
```
