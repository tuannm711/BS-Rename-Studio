# 05 · Xây dựng và kiểm thử

## 1. Môi trường

| Thành phần | Phiên bản / ghi chú |
|---|---|
| Windows | 10/11 x64 |
| Rust | 1.100 (rustup), toolchain **`stable-x86_64-pc-windows-gnu`** |
| GNU binutils | Chỉ cần `dlltool.exe` và `as.exe` (cùng DLL đi kèm), đặt trong `D:\DevTools\binutils` (đổi bằng biến `SRS_BINUTILS`) |

### Cài lần đầu

1. Cài rustup từ https://rustup.rs, chọn host `x86_64-pc-windows-gnu`, hoặc chạy:

   ```powershell
   rustup toolchain install stable-x86_64-pc-windows-gnu
   rustup default stable-x86_64-pc-windows-gnu
   ```

2. Lấy `dlltool.exe`, `as.exe` và các DLL chúng cần (`libiconv-2.dll`, `libintl-8.dll`, `libwinpthread-1.dll`, `libzstd.dll`, `zlib1.dll`) từ bản WinLibs (MinGW-w64, UCRT). Chép vào `D:\DevTools\binutils`.

   **Không** đưa thư mục `bin` đầy đủ của MinGW (có gcc) vào PATH. Xem lesson learned L-02.

3. Nếu có Visual Studio Build Tools (MSVC), có thể dùng toolchain `x86_64-pc-windows-msvc` và bỏ qua bước 2.

## 2. Lệnh thường dùng

```powershell
.\build.ps1                      # test + clippy (-D warnings) + build release
.\build.ps1 -Fast                # chỉ build release
cargo test --workspace           # khoảng 120 test
cargo run -p srs-app             # chạy bản debug
cargo run -p srs-core --example make_demo -- D:\SRS-Demo   # tạo dữ liệu mẫu
```

Mở PowerShell mới thì đặt lại PATH:

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;D:\DevTools\binutils;" + $env:PATH
```

Kết quả là `target\release\BSRenameStudio.exe`, khoảng 12 MB, và `target\release\srs.exe`. Bản release đã strip, dùng LTO thin và chạy không có cửa sổ console. Exe chỉ import DLL hệ thống (kernel32, user32, gdi32, opengl32, shell32, ole32…), nên sao chép sang máy khác là chạy được.

## 3. Kiểm thử tự động (`srs-core`)

| Nhóm | Nội dung chính |
|---|---|
| names | ký tự cấm, tên dành riêng, dấu chấm/khoảng trắng cuối, so sánh hoa/thường |
| template | cú pháp, định dạng ngày/số, dự phòng, lỗi có vị trí |
| rules | 10 loại quy tắc, điều kiện, đánh số theo thư mục, truy vết |
| metadata | EXIF từ JPEG có EXIF thật (`testdata::jpeg_with_exif`), MP4/MKV/AVI tối thiểu, Office, file hỏng không làm sập |
| plan | trùng đích, đích tồn tại, chuỗi, vòng, hoán đổi, đổi hoa/thường, thư mục lồng nhau |
| exec | thực thi, hoàn lại khi lỗi, dừng giữa chừng |
| fsops | đường dẫn dài, đường dẫn có `/`, `.` và `..`, File ID, phát hiện file bị khoá |
| history | hoàn tác tôn trọng file đã đổi; lần chạy gián đoạn bị khoá đến khi đối chiếu; tiếp tục; chuỗi gián đoạn → tiếp tục → hoàn tác cả chuỗi |
| mapping | CSV nhiều bảng mã, Excel, mọi trạng thái dòng, xuất báo cáo |
| preset, settings, workspace, scan, preview | đọc/ghi, mẫu có sẵn hợp lệ, quét không theo link |
| `tests/moving.rs` | moving into folders: undo, foreign files in created folders, links, name clashes, folders renamed in the same run, interruption while creating folders |
| `tests/english.rs` | everything the engine says has an English text |
| batch, lock, journal, thumb | final check, one run at a time, old and newer formats, broken pictures |
| `srs-cli` | real `srs` processes: preview → rename → undo, exit codes, JSON, two runs at once, recovery after a kill |
| `srs-app`: explorer, handover, thumbs | menu registration, 100 paths gathered in one window (Windows only), thumbnail cache |
| `srs-app`: update | which releases are offered, sums, redirects, cut and changed downloads against a small local server, exchange of the exe and its undo |
| `srs-app` (giao diện) | định dạng số/i18n; `theme::click_card` — nút trong thẻ nhận click của chính nó, chỗ trống của thẻ thì chọn thẻ (chạy egui headless, bơm sự kiện chuột thật); `AdvUi::duplicate` giữ trạng thái bật/tắt và đặt bản sao ngay sau bản gốc |

## 4. Kiểm thử giao diện tự động (chạy app thật)

`crates/srs-app/src/shot.rs` điều khiển **ứng dụng thật** qua một kịch bản. Tại mỗi bước, nó chờ mọi việc nền xong rồi chụp cửa sổ bằng `ViewportCommand::Screenshot` và lưu PNG. Kịch bản không chạy nếu không đặt biến môi trường.

| Biến | Ý nghĩa |
|---|---|
| `SRS_DATA_DIR` | Thư mục dữ liệu thay cho `%APPDATA%\SmartRename`, giúp tách biệt khi thử |
| `SRS_OPEN` | Danh sách thư mục/file nạp lúc khởi động, cách nhau bằng `;` |
| `SRS_SCREEN` | Màn hình mở đầu: `quick`, `advanced`, `metadata`, `mapping`, `review`, `history`, `presets`, `settings` |
| `SRS_MAP` | Tệp Excel/CSV nạp ở bước `mapping` |
| `SRS_SHOT_DIR` | Nơi lưu ảnh `NN-<bước>.png` |
| `SRS_SHOTS` | Các bước, cách nhau bằng dấu phẩy |
| `SRS_UPDATE_URL` | Stand-in for GitHub, `http://127.0.0.1:<port>` only: serves `/latest` and `/download/vX.Y.Z/<file>`. Without it, scripted runs do not check for updates |

Các bước có sẵn:

- **Chuyển màn hình:** `quick`, `advanced`, `metadata`, `mapping`, `mapcols`, `mapresult`, `review`, `history`, `presets`, `settings`.
- **Thao tác:**
  - `select`: chọn file thứ hai;
  - `quickdemo`: Tìm `IMG_` thay `Hue_` và thêm số;
  - `swapdemo`: tạo xung đột trùng tên;
  - `usepreset`: nạp mẫu "Ảnh theo ngày chụp".
- **Thực hiện:**
  - `run`: tick xác nhận và đổi tên;
  - `undo`: hoàn tác từ hộp kết quả;
  - `histundo`: hoàn tác lần chạy đang chọn ở Lịch sử;
  - `confirm`: xác nhận hộp hoàn tác;
  - `close`: đóng hộp thoại.
- **Giao diện:** `dark`, `light`, `en`, `vi`.
- **Khác:** `savews`, `openws`, `clear`.
- **New in v0.1:** `movedemo` (into folders, with the default template), `explorer` (the Windows Explorer section in Settings), `files=N` (wait until N files are listed).
- **Update** (needs `SRS_UPDATE_URL`): `askupdate` (click *Update* in the sidebar), `update` (install without asking; as the last step the app is really replaced and opened again).
- **Tiến trình:** `runlive` (đổi tên và chụp **trong lúc** đang chạy), `stop` (bấm "Dừng sau mục hiện tại").
- **Xuất/nhập** (gọi đúng hàm mà nút gọi, chỉ thay hộp thoại bằng đường dẫn trong `SRS_SHOT_DIR`):
  - `exportxlsx`, `exportcsv`: xuất báo cáo → `report.xlsx` / `report.csv`;
  - `exportpreset`: xuất mẫu "Ảnh theo ngày chụp" → `preset.json`;
  - `importpreset`: nhập lại `preset.json`.
- **Lịch sử:**
  - chọn lần chạy: `selint` (lần bị gián đoạn), `selroot` (lần gốc), `selresume` (lần tiếp tục), `selfirst` (mới nhất);
  - thao tác: `inspect` (Đối chiếu ổ đĩa), `reconcile` (Ghi nhận), `histresume` (Tiếp tục phần còn lại).

Ví dụ: chạy trọn luồng đổi tên → hoàn tác → xem lịch sử.

```powershell
$env:SRS_DATA_DIR = "$env:TEMP\srs-test"
$env:SRS_OPEN     = "D:\SRS-Demo\Ảnh Huế"
$env:SRS_SHOT_DIR = "$env:TEMP\srs-shots"
$env:SRS_SHOTS    = "quickdemo,review,run,history,histundo,confirm,history"
.\target\release\BSRenameStudio.exe
```

Sau khi chạy, kiểm tra trên đĩa rằng tên file đã về như cũ. Kịch bản này đã được dùng để kiểm thử mọi màn hình ở cả giao diện sáng, tối và tiếng Anh. Nó cũng đã dùng để chạy thật các luồng sau:

- Đổi tên nhanh → hoàn tác;
- Ghép CSV → đổi tên → hoàn tác từ Lịch sử;
- Bộ mẫu EXIF → đổi tên → hoàn tác;
- Lưu/mở workspace;
- Tải nặng 20.000 file: đổi tên và hoàn tác.

### Kịch bản tắt ngang (mô phỏng mất điện)

Chạy trong PowerShell. Chỉ dừng đúng tiến trình mà kịch bản đã mở.

```powershell
$d = "D:\SRS-Test"   # thư mục có nhiều file IMG_*.txt (vd 20.000 file)
$env:SRS_DATA_DIR = "$env:TEMP\srs-kill"; $env:SRS_OPEN = $d
$env:SRS_SHOT_DIR = "$env:TEMP\srs-kill\a"; $env:SRS_SHOTS = "quickdemo,runlive,history"
$p = Start-Process .\target\release\BSRenameStudio.exe -PassThru
while (-not (Test-Path "$env:SRS_SHOT_DIR\01-runlive.png")) { Start-Sleep -Milliseconds 200 }
Start-Sleep 2; Stop-Process -Id $p.Id -Force          # tắt ngang giữa lúc đổi tên
Remove-Item Env:SRS_OPEN; $env:SRS_SHOT_DIR = "$env:TEMP\srs-kill\b"
$env:SRS_SHOTS = "history,selint,inspect,reconcile,histresume,confirm,close,history,selroot"
Start-Process .\target\release\BSRenameStudio.exe -Wait
```

Sau đó đếm file trên đĩa: toàn bộ phải ở tên mới và không còn file `.srs-stage-*`. Chạy thêm `history,selroot,histundo,confirm` để hoàn tác cả chuỗi, rồi kiểm tra lại rằng toàn bộ đã về tên cũ.

## 5. Checklist trước khi phát hành

- [ ] `.\build.ps1` xanh (test + clippy `-D warnings` + build).
- [ ] Chạy kịch bản giao diện trên dữ liệu mẫu, xem qua toàn bộ ảnh chụp.
- [ ] Thử thủ công theo mục 7: kéo thả, mọi hộp thoại Windows, bộ mẫu, file đang mở trong Excel/Word và file bị sửa sau khi xem trước.
- [ ] Thử tắt ứng dụng giữa lúc đổi tên một thư mục lớn. Mở lại: lần chạy phải ở trạng thái *Bị gián đoạn* và bị khoá đến khi đối chiếu.
- [ ] Explorer: select a few files with the mouse, right-click, open them. Try it on Windows 10 and 11.
- [ ] Cập nhật `docs/06-nhat-ky-phat-trien.md` và phiên bản trong `Cargo.toml`.

## 6. Ma trận kiểm chứng chức năng

Mỗi chức năng trong thiết kế (Figma 01–12) cùng cách đã kiểm chứng ở bản 4.0. Cột **GUI** nghĩa là đã chạy thật bằng kịch bản ở mục 4, rồi xem ảnh chụp và kiểm tra kết quả trên ổ đĩa.

| Chức năng | Khung | Test lõi | GUI (chạy thật) |
|---|---|---|---|
| Nạp thư mục/file, quét đệ quy, không theo link, đường dẫn có `/` `..` Unicode | 01, 09 | scan, fsops | ✓ (`SRS_OPEN`, 20.000 file) |
| Workspace trống: kéo thả, chọn, workspace gần đây | 09 | – | ✓ `clear,quick`; **tay**: kéo thư mục bằng OLE drag-drop thật → “Đã thêm 13 mục” |
| Đổi tên nhanh: 6 thao tác + đánh số, xem trước tức thì | 01 | rules, preview | ✓ `quickdemo`, đổi thật + hoàn tác |
| Quy tắc nâng cao: pipeline, điều kiện, truy vết | 02 | rules, `AdvUi::duplicate` | ✓ `advanced,select`, `usepreset`; **tay**: Bật/tắt, Lên/Xuống, Nhân bản, Xoá bước |
| Metadata & mẫu tên: EXIF/nhạc/video/PDF/Office, dự phòng, định dạng | 03 | metadata, template | ✓ EXIF thật → `20240501_xxx.jpg` |
| Ghép Excel/CSV: bảng mã, dấu phân cách, mọi trạng thái dòng | 04 | mapping (CSV + XLSX) | ✓ CSV có BOM, đổi thật + hoàn tác |
| Xuất báo cáo xem trước / ghép ra CSV & XLSX | 04, 05 | mapping::reports | ✓ `exportcsv`, `exportxlsx` (14 dòng; báo cáo ghép có cả dòng không thấy file/khoá trống) |
| Kiểm tra lô: trùng đích, đã tồn tại, tên cấm, quá dài, đổi đuôi bị chặn | 05 | plan, names, preview | ✓ `swapdemo` (2 lỗi trùng đích) |
| Xác nhận bắt buộc, đổi tên, chuỗi/vòng/hoa-thường qua tên tạm | 05 | plan, exec | ✓ `run` |
| Hộp tiến trình + Dừng sau mục hiện tại | 10 | exec | ✓ `runlive,stop` (dừng ở 1.135/20.000) |
| Hộp kết quả + Hoàn tác ngay | 11 | – | ✓ `run,undo,confirm` |
| Bỏ qua file đổi nội dung / đang bị khoá | 05 | exec | **tay**: file mở trong **Excel thật**, file bị tiến trình khác giữ (chia sẻ chỉ-đọc như Word), file sửa sau xem trước → bỏ qua đúng lý do, phần còn lại đổi xong; đóng Excel/xem lại → đổi nốt được |
| Lịch sử, vị trí hiện tại của file | 06 | history | ✓ `history` |
| Hoàn tác có điều kiện + hộp xác nhận | 06, 12 | history | ✓ `histundo,confirm` |
| Gián đoạn → Đối chiếu → Ghi nhận | 06 | history | ✓ tắt ngang thật khi đổi 20.000 file |
| Tiếp tục phần còn lại (sau dừng / sau gián đoạn) | 06 | history | ✓ `histresume,confirm` → 20.000/20.000 |
| Hoàn tác cả chuỗi từ lần gốc | 06 | history (chuỗi) | ✓ 20.000 file về đúng tên, nội dung, thư mục |
| Bộ mẫu: dùng mẫu, xuất JSON, nhập JSON (`sys.*` → `user.*`) | 07 | preset | ✓ `usepreset`, `exportpreset,importpreset` |
| Lưu quy tắc thành mẫu, nhân bản, xoá (có xác nhận), yêu thích | 07 | preset (save/load/delete), `click_card` | **tay**: lưu mẫu tên có dấu, sao ★ + lọc Yêu thích, nhân bản, xoá → Huỷ / Xoá; kiểm file JSON và `favorites` trong settings.json |
| Cài đặt: ngôn ngữ, chủ đề, màu nhấn, các công tắc | 08 | settings | ✓ `dark`, `en`, công tắc |
| Lưu/mở workspace `.srsw` | 01 | workspace | ✓ `savews,clear,openws`; **tay**: lưu qua hộp “Save As”, Workspace mới, mở lại qua hộp “Open” |
| Hộp thoại Windows: Thêm file (chọn nhiều), Thêm thư mục, Xuất/Nhập JSON, Chọn bảng Excel/CSV | 01, 04, 07 | – | **tay**: mọi hộp thoại mở ở cạnh thư mục đang làm, chọn xong dữ liệu vào đúng chỗ |
| Hiệu năng 20.000 file | – | – | ✓ khoảng 700 file/s (có fsync), giao diện không đứng |

Cột GUI ghi **tay** là đã chạy thật bằng chuột và bàn phím trên bản release (mục 7), không qua kịch bản `SRS_SHOTS`.

## 7. Kiểm thử bằng thao tác thật (chuột, bàn phím, hộp thoại Windows)

Kịch bản ở mục 4 gọi thẳng hàm của app, nên không chạm tới kéo thả, hộp thoại Windows hay việc bấm vào từng nút. Phần này được thử bằng thao tác thật trên `target\release\BSRenameStudio.exe`, với `SRS_DATA_DIR` trỏ tới thư mục thử để không đụng dữ liệu thật.

**Chuẩn bị**

- Dữ liệu mẫu: `Ảnh Huế\Ngày 1\IMG_000x.JPG`, `Ngày 2\IMG_010x.jpg`, `Nhạc mới\Album 1\…`, `Văn phòng\bang gia.csv`, `bang-ma.csv`.
- Kéo thả: một chương trình WinForms nhỏ (`DoDragDrop` với `DataFormats.FileDrop`) đóng vai Explorer, vì kéo bằng OLE mới đúng là đường đi thật của Windows.
- File bị khoá: hoặc mở file bằng **Excel** (Excel giữ file, chặn đổi tên), hoặc một tiến trình PowerShell giữ `File.Open(path, Open, ReadWrite, Read)`, cùng chế độ chia sẻ mà Word dùng. Trước khi thử, kiểm tra rằng `File.Move` báo “being used by another process”.
- Nếu máy có cửa sổ khác luôn nằm trên cùng, click có thể rơi vào cửa sổ đó (xem L-27). Khi đó tạm đặt cửa sổ app lên trên cùng trong lúc thử.

**Các bước và kết quả mong đợi**

| # | Thao tác | Kết quả đúng |
|---|---|---|
| 1 | Kéo thư mục “Ảnh Huế” vào vùng thả | Lớp phủ “Thả để thêm…”, toast “Đã thêm 13 mục” |
| 2 | Thêm file → chọn 2 file trong hộp “Open” | Hộp mở ở cạnh thư mục đang làm; “Đã thêm 2 mục” |
| 3 | Thêm thư mục → chọn “Nhạc mới” | Thêm cả file trong thư mục con |
| 4 | Lưu workspace (Save As) → Workspace mới → Mở workspace | File `.srsw` có đủ thư mục đầu vào; mở lại ra đúng tên và số mục |
| 5 | Gõ quy tắc có dấu, Lưu thành mẫu | File `presets\user.*.json` đúng tên, nhóm, mô tả, quy tắc |
| 6 | Bấm ★ trên thẻ mẫu → lọc “Yêu thích” | Sao tô màu, **thẻ không bị chọn theo**, `favorites` trong settings.json có id |
| 7 | Chọn thẻ → Nhân bản → Xuất JSON → Xoá (Huỷ rồi Xoá) → Nhập JSON | Bản sao không mang ★; Huỷ giữ nguyên; Xoá gỡ file; nhập lại được |
| 8 | Quy tắc nâng cao: tắt bước 1, Xuống, Nhân bản, Xoá | Bản sao nằm ngay sau và vẫn tắt; thứ tự, lựa chọn đi theo |
| 9 | Ghép Excel/CSV → Chọn file… | Nạp bảng, sang bước 2 |
| 10 | Khoá IMG_0002, sửa nội dung IMG_0003, rồi Đổi tên | 8 xong, 2 bỏ qua với lý do “Đang bị ứng dụng khác mở/khoá” và “File bị đổi sau khi xem trước”; không còn `.srs-stage-*` |
| 11 | Đóng chương trình giữ file, đóng hộp kết quả, xem lại, đổi lại | **Cả hai** file đổi xong (app đã đọc lại thông tin file bị bỏ qua) |
| 12 | Mở `bang gia.csv` bằng Excel thật, đổi tên; đóng Excel, đổi lại | Lần đầu bỏ qua file CSV, file khác vẫn đổi; lần sau đổi xong |
| 13 | Hoàn tác ngay | Về tên cũ, nội dung đã sửa giữ nguyên |

## 8. CI and official builds

Official builds come from GitHub Actions, not from a development machine.

| | Development machine | CI and releases |
|---|---|---|
| Toolchain | `x86_64-pc-windows-gnu` or `-msvc` | `x86_64-pc-windows-msvc` |
| C runtime | – | Linked statically (`.cargo/config.toml`), so no Visual C++ redistributable is needed |
| Icon and version in the exe | Only with `-msvc` | Yes (`crates/srs-app/build.rs`) |
| Installer | Optional, with Inno Setup 6 | `installer/BSRenameStudio.iss` |

`.github/workflows/ci.yml` runs on every push: tests, clippy, a package job that builds the programs
and the installer, a job that signs them with a throwaway certificate and checks the signatures, and
`scripts/smoke.ps1`, which uses the **real** programs and installer:

1. open a folder given as an argument, rename 10 photos, check the files on disk;
2. start the app again and undo the run from History, check that every name is back;
3. move files into folders and undo it, check that the folders are gone;
4. preview, rename and undo with `srs`;
5. install silently in Vietnamese, with the Explorer menu and the PATH entry, open a `.srsw` through its file association, rename;
6. run the menu entry on 100 files through the Windows shell, check that one window lists all 100;
7. update the portable and the installed app from a stand-in for GitHub, check that the new files are in place, the app is open again and the Explorer menu is kept;
8. uninstall, check that the program, the association, the menu and the PATH entry are gone and the journals are not;
9. let the real v0.1.0, still called Smart Rename Studio, update itself to this version, portable and installed: one program, one shortcut, one entry in *Installed apps*, all with the new name.

The runner has no GPU, so the test uses Mesa's software OpenGL. It is not shipped. The window
pictures are kept as the `screenshots` artifact of each run.

Not covered by CI, still to be tried by hand before a release (section 7): drag and drop, the
Windows file dialogs, files locked by Excel or Word, real GPU drivers, Windows 10.

`.github/workflows/release.yml` runs when a `v*` tag is pushed. See [CLAUDE.md](../CLAUDE.md) for the steps. Signing is off until
the repository has a certificate ([10 · section 9](10-spec.md)).

## 9. Checking Windows code on Linux

For a quick check before CI. Windows CI stays the reference.

```bash
sudo apt-get install -y mingw-w64 wine64
rustup target add x86_64-pc-windows-gnu
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
cargo clippy --workspace --all-targets --target x86_64-pc-windows-gnu -- -D warnings
cargo test --workspace --no-run --target x86_64-pc-windows-gnu
```

- Use the Rust version that CI prints (1.100 at the time of writing). A newer clippy knows more rules (L-41).
- Run a test program with a clean environment: `env -i HOME=$HOME PATH=$PATH WINEDEBUG=-all wine <test>.exe`.
- One test fails under Wine only, because Wine cannot create junctions (L-39).
- `SRS_TEST_FILES=20000 cargo test --release -p srs-cli a_killed_run` repeats the kill-and-recover test at full size.
