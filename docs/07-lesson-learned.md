# 07 · Lesson learned

Mỗi mục gồm **Vấn đề → Nguyên nhân → Khắc phục → Bài học**.

## Môi trường build

### L-01 · Thiếu `dlltool.exe` khi build với toolchain GNU
- **Vấn đề:** `cargo build` báo lỗi không tìm thấy `dlltool.exe`. Một số crate (windows-sys/raw-dylib) cần công cụ này để tạo import library.
- **Nguyên nhân:** máy không có Visual Studio Build Tools, mà toolchain `windows-gnu` cần GNU binutils.
- **Khắc phục:** cài WinLibs (MinGW-w64). Chỉ chép `dlltool.exe`, `as.exe` và các DLL chúng cần vào `D:\DevTools\binutils`, rồi đưa thư mục này vào PATH.
- **Bài học:** ghi rõ yêu cầu môi trường trong `build.ps1` và tài liệu 05. Chỉ lấy đúng công cụ cần dùng.

### L-02 · Có gcc trên PATH thì build hỏng vì đường dẫn chứa dấu cách
- **Vấn đề:** khi cả thư mục `mingw64\bin` nằm trên PATH, build lỗi ở bước liên kết. Thư mục người dùng (`C:\Users\<tên có dấu cách>`) bị tách đôi.
- **Khắc phục:** **không** đưa gcc vào PATH. Linker đi kèm rustup tự xử lý; chỉ cần dlltool và as. From v0.1.0, `build.ps1` hides folders with a MinGW gcc from its own PATH.
- **Bài học:** đường dẫn có dấu cách là nguồn lỗi kinh điển trên Windows. Luôn thử build trong thư mục có dấu cách (dự án này nằm ở `D:\Projects\Smart Rename Studio`).

### L-03 · Phiên bản và feature của crate
- **lopdf** khi tắt default features không biên dịch được → dùng lopdf 0.34 với default features.
- **calamine 0.26** không tương thích → nâng lên 0.31. Hàm `ExcelDateTime::as_datetime` báo "not found" → phải bật feature **`dates`**.
- **Bài học:** khi API "không tồn tại", kiểm tra feature flag trong `Cargo.toml` của crate (`~/.cargo/registry/src`) trước khi sửa mã.

### L-04 · Lỗi tạm thời `os error 1006`
- **Vấn đề:** build báo lỗi 1006 (volume thay đổi bên ngoài) một lần.
- **Khắc phục:** build lại là qua. Lỗi do antivirus hoặc đồng bộ khoá file tạm.
- **Bài học:** gặp lỗi I/O lạ thì thử lại một lần trước khi điều tra sâu.

### L-05 · .NET SDK không có sẵn
- **Vấn đề:** không build được bản C# v3.19 để so sánh.
- **Bài học:** đây là một lý do chọn Rust và một exe độc lập. Người dùng cuối cũng không cần cài runtime.

## Lõi `srs-core`

### L-06 · serde_json không hỗ trợ `i128`
- **Vấn đề:** ghi nhật ký báo `i128 is not supported` (thời gian sửa file tính bằng nano giây).
- **Khắc phục:** đổi sang `i64`. Nano giây kể từ 1970 vẫn đủ tới năm 2262. `mtime_ns()` trả về `Option<i64>`.
- **Bài học:** kiểm tra kiểu dữ liệu với định dạng lưu trữ ngay từ đầu, nhất là với tệp phải đọc lại được sau nhiều năm (nhật ký).

### L-07 · Test CSV Windows-1258 với chữ "Huế"
- **Vấn đề:** test mã hoá "Huế" bằng Windows-1258 rồi đọc lại thì không khớp.
- **Nguyên nhân:** Windows-1258 không có ký tự dựng sẵn `ế`. Nó biểu diễn chữ này bằng chữ cơ sở cộng dấu thanh tổ hợp, nên kết quả đọc lại ở dạng NFD.
- **Khắc phục:** test dùng "Huê" (có trong bảng mã). Phần đọc CSV chuẩn hoá NFC sau khi giải mã.
- **Bài học:** tiếng Việt trong bảng mã cũ luôn có vấn đề dựng sẵn/tổ hợp; chuẩn hoá Unicode ở biên vào/ra.

### L-08 · Bộ đếm đánh số dùng chung giữa các bước
- **Vấn đề:** nhiều bước đánh số trong cùng pipeline dùng chung một bộ đếm, nên số bị nhảy.
- **Khắc phục:** mỗi bước có bộ đếm riêng, tăng tuần tự theo thứ tự file (`Counters`).
- **Bài học:** trạng thái theo bước phải gắn với bước, không gắn với cả pipeline.

### L-09 · Đổi chỉ hoa/thường không phải "không đổi"
- **Vấn đề:** test mong đợi `a.JPG → A.JPG` là *Giữ nguyên*, nhưng thực tế phải đổi.
- **Khắc phục:** đây là thay đổi thật, chạy qua tên tạm, có cảnh báo `CASE_ONLY`. Đã sửa kỳ vọng của test.
- **Bài học:** Windows không phân biệt hoa/thường khi *so sánh* nhưng *giữ nguyên* hoa/thường khi *lưu*. Cả kiểm tra lẫn thực hiện đều phải tính đến điều này.

### L-10 · Tiền tố `\\?\` cộng dấu `/` làm hỏng đường dẫn
- **Vấn đề:** kéo thả thư mục hoặc nhận đường dẫn dạng `C:/Users/.../Ảnh Huế` thì báo "The system cannot find the file specified".
- **Nguyên nhân:** `\\?\` tắt hoàn toàn việc chuẩn hoá đường dẫn của Win32, nên `/`, `.` và `..` không còn được hiểu.
- **Khắc phục:** `fsops::long_path` gọi `std::path::absolute` trước khi thêm `\\?\`; `scan` cũng chuẩn hoá đầu vào. Đã thêm test `forward_slashes_and_dots_are_normalised`.
- **Bài học:** muốn dùng đường dẫn dài thì phải chuẩn hoá trước. Luôn test với đường dẫn "bẩn": dấu `/`, `..`, Unicode, dấu cách đôi.

## Ứng dụng `srs-app` (egui)

### L-11 · Không chụp được cửa sổ OpenGL từ bên ngoài
- **Vấn đề:** `PrintWindow` cho ảnh trắng, `CopyFromScreen` cho ảnh đen (cửa sổ dùng GPU, đang bị che hoặc ở nền).
- **Khắc phục:** app tự chụp bằng `ViewportCommand::Screenshot` và tự ghi PNG (`shot.rs`), có kịch bản thao tác tự động.
- **Bài học:** kiểm thử giao diện bằng cách cho app tự điều khiển và tự chụp. Cách này ổn định hơn mọi công cụ bên ngoài, và còn dùng được để tạo ảnh tài liệu.

### L-12 · `FindWindow` từ PowerShell không tìm thấy cửa sổ
- **Khắc phục:** lấy `MainWindowHandle` qua `Get-Process`. Sau đó cách chụp ngoài này được thay hẳn bằng L-11.

### L-13 · `Frame` trong egui thừa hưởng layout của cha
- **Vấn đề:** thẻ ở Bộ mẫu hiển thị mô tả theo **chiều dọc từng chữ**.
- **Nguyên nhân:** thẻ nằm trong `ui.horizontal`, nên nội dung trong `Frame::show` cũng xếp ngang. Nhãn wrap bị ép vào cột hẹp.
- **Khắc phục:** bọc nội dung trong `ui.vertical`.
- **Bài học:** trong egui, luôn đặt layout tường minh bên trong khung.

### L-14 · Khung (Frame) trong `horizontal_wrapped` không tự xuống dòng
- **Vấn đề:** ô thống kê nở ra theo số lớn làm hàng tràn sang bảng bên phải.
- **Nguyên nhân:** egui chỉ wrap widget đơn. Frame được đặt ở vị trí con trỏ trước khi biết kích thước.
- **Khắc phục:** chia đều độ rộng theo chỗ trống, đặt số ở trên và nhãn ở dưới, nhãn cắt bớt khi quá dài.
- **Bài học:** với layout gồm nhiều khung, tự tính độ rộng; đừng trông vào wrap.

### L-15 · Thành phần mặc định của egui chưa đạt yêu cầu "dễ nhìn"
- **Vấn đề:** checkbox lấy bo góc chung (8 px) trên ô 14 px nên thành hình tròn mờ.
- **Khắc phục:** viết widget `theme::Check` (ô vuông 18 px, bo 5, nền accent và tick trắng) và `theme::toggle` (công tắc gạt có hiệu ứng). Thay toàn bộ 25 chỗ dùng.
- **Bài học:** xem ảnh chụp thật ở độ phân giải cao; đừng chỉ tin vào code theme.

### L-16 · Số lớn phá bố cục
- **Vấn đề:** badge "20.011" trên thanh bên đè lên nhãn.
- **Khắc phục:** thêm `i18n::short` hiển thị `20k`, `1,2k`, `1,5M` (có test) và nới thanh bên lên 250 px.
- **Bài học:** luôn thử giao diện với 20.000+ mục, không chỉ với dữ liệu mẫu nhỏ.

### L-17 · Trạng thái hiển thị phải tính đến các lần chạy sau
- **Vấn đề:** sau khi hoàn tác, Lịch sử vẫn báo file "ở tên mới", vì vị trí chỉ được tính từ nhật ký của chính lần chạy đó.
- **Khắc phục:** `RunInfo::location_after(item, undo_run)` và `counts_after`, có test.
- **Bài học:** dữ liệu suy ra (vị trí hiện tại) phải xét mọi sự kiện liên quan. Test tự động nên kiểm tra cả *hiển thị* sau chuỗi thao tác.

### L-18 · Danh sách mất thứ tự sau khi đổi tên
- **Khắc phục:** sau khi áp dụng kết quả đổi tên, sắp xếp lại từng nhóm cùng thư mục theo tên, giống thứ tự lúc quét. Đổi tên không làm đổi thư mục.
- **Bài học:** thứ tự file ảnh hưởng tới **đánh số**, nên phải ổn định và dự đoán được.

### L-19 · Cảnh báo tương lai `float_literal_f32_fallback`
- **Khắc phục:** viết rõ `1.0_f32` trong `Stroke::new(...)`.
- **Bài học:** để build 0 cảnh báo ngay từ đầu, và chạy clippy với `-D warnings` trong `build.ps1`.

### L-22 · Lần "tiếp tục" bị bỏ quên khi tính trạng thái
- **Vấn đề:** chạy bị tắt ngang → đối chiếu → tiếp tục xong, nhưng lần chạy gốc vẫn báo 16.182 file "ở tên cũ". Hoàn tác lần gốc cũng chỉ trả lại 3.818 file của chính nó.
- **Nguyên nhân:** bản sửa L-17 chỉ xét *lần hoàn tác*, chưa xét *lần tiếp tục*. Mỗi lần chạy vẫn tự suy vị trí từ nhật ký riêng.
- **Khắc phục:**
  - Định nghĩa **chuỗi lần chạy** (`history::follow_ups`) và tính vị trí qua cả chuỗi (`locations_after`).
  - Hoàn tác lần gốc sẽ hoàn tác cả chuỗi; lần tiếp tục không tự hoàn tác riêng.
  - Thêm test cho cả chuỗi gián đoạn → tiếp tục → hoàn tác.
- **Bài học:** khi có nhiều loại "lần chạy sau" (hoàn tác, tiếp tục…), mô hình hoá thành một chuỗi ngay từ đầu, thay vì vá từng trường hợp. Kịch bản "tắt ngang thật" tìm ra lỗi mà test đơn vị riêng lẻ không thấy.

### L-23 · O(n²) ẩn trong giao diện immediate-mode
- **Vấn đề:** `RunInfo::location(item)` duyệt mọi bước cho mỗi file. Màn Lịch sử gọi hàm này cho 20.000 file *mỗi khung hình*, kèm clone cả nhật ký.
- **Khắc phục:** `location_map()` tính một lượt O(n). Màn Lịch sử cache `HistView` (`Arc`) và chỉ tính lại khi đổi lựa chọn hoặc khi nạp lại danh sách.
- **Bài học:** trong egui, mọi thứ trong hàm vẽ đều chạy 60 lần/giây. Dữ liệu suy ra phải được cache theo khoá thay đổi, và luôn thử với dữ liệu lớn.

### L-24 · Hộp thoại chọn file chặn kiểm thử tự động
- **Vấn đề:** các nút Xuất báo cáo, Xuất/Nhập mẫu mở hộp thoại Windows, nên kịch bản tự động không đi qua được, và chức năng chưa từng được chạy thật qua giao diện.
- **Khắc phục:** tách "chọn đường dẫn" khỏi "làm việc" (`export_report_to`, `export_preset_to`, `import_presets_from`). Kịch bản gọi đúng hàm mà nút gọi.
- **Bài học:** viết UI theo kiểu *hộp thoại → hàm thuần nhận tham số*, để mọi hành động đều kiểm thử tự động được.

### L-25 · Thẻ bấm được nuốt mất click của nút bên trong (egui)
- **Vấn đề:** bấm ngôi sao yêu thích không có tác dụng. Các nút Bật/Lên/Xuống/Nhân bản/Xoá trên thẻ quy tắc nâng cao cũng chết. Test lõi và kịch bản tự động đều xanh, vì chúng gọi thẳng hàm chứ không bấm.
- **Nguyên nhân:** mẫu mã `Frame::show(...)` rồi `response.interact(Sense::click())` đăng ký vùng click của thẻ **sau** các nút con. egui ưu tiên widget đăng ký sau, nên khung thẻ nằm trên và nhận hết click.
- **Khắc phục:** `theme::click_card(ui, frame, |ui| …)` bọc thẻ trong `ui.scope_builder(UiBuilder::new().sense(Sense::click()), …)`. Vùng click của thẻ được tạo **trước** nội dung, nên nút con thắng, còn chỗ trống vẫn chọn được thẻ. Áp cho thẻ mẫu, thẻ quy tắc, dòng lịch sử. Test `click_card_tests` chạy egui headless và bơm sự kiện nhấn/thả chuột.
- **Bài học:** với egui, mọi thứ “bấm được chứa thứ bấm được khác” phải đăng ký vùng ngoài trước. Phải có ít nhất một lần thử bằng **chuột thật**, hoặc test bơm sự kiện chuột, cho mỗi loại thẻ. Gọi hàm trực tiếp không phát hiện được lỗi hit-test.

### L-26 · Từ chối an toàn nhưng không có lối ra
- **Vấn đề:** file bị sửa sau khi xem trước bị bỏ qua (đúng). Nhưng chạy lại bao nhiêu lần cũng bị bỏ qua tiếp, vì app vẫn giữ kích thước/ngày giờ lúc quét.
- **Khắc phục:** sau mỗi lần chạy, `refresh_entries` đọc lại kích thước/ngày giờ của file bị bỏ qua hoặc lỗi, trích lại metadata và tính lại xem trước. Lần chạy đó vẫn từ chối; người dùng xem lại bản mới rồi mới đổi. Hộp kết quả nói rõ bước tiếp theo, kể cả với file bị khoá phát hiện trước khi chạy (`pre_skipped`).
- **Bài học:** mỗi lần hệ thống từ chối vì an toàn cần đi kèm đường để người dùng làm tiếp. Hãy thử cả “lần chạy thứ hai sau khi sửa nguyên nhân”, không chỉ lần đầu.

### L-27 · Thử giao diện bằng điều khiển máy: click rơi vào cửa sổ khác
- **Vấn đề:** khi điều khiển chuột tự động, các click ở nửa phải app không có tác dụng. Thêm log sự kiện chuột vào app cho thấy click không hề tới app. `WindowFromPoint` chỉ ra một cửa sổ khác (bị ẩn khỏi ảnh chụp) đang đè lên.
- **Khắc phục:** trong lúc thử, tạm đặt cửa sổ app lên trên cùng (`SetWindowPos HWND_TOPMOST`). Hộp thoại Windows của app thì điều khiển qua cây accessibility. Gỡ cờ trên cùng khi cần thao tác hộp thoại.
- **Bài học:** trước khi kết luận “nút hỏng”, kiểm tra click có tới app không: log `PointerButton` tạm thời, hoặc `WindowFromPoint`. Phân biệt lỗi app (L-25) với lỗi môi trường thử (L-27) bằng dữ liệu, không đoán.

### L-28 · Thao tác “nhỏ” trên dữ liệu người dùng cũng cần nghĩ tới hậu quả
- **Vấn đề:** Xoá mẫu xoá ngay không hỏi. Nhân bản một bước đang *tắt* lại tạo bản sao *bật* ở cuối pipeline, nên lần chạy sau có thể làm thêm một bước người dùng không muốn.
- **Khắc phục:** hộp “Xoá mẫu?” có gợi ý Xuất JSON. Nhân bản giữ nguyên trạng thái và đặt ngay sau bản gốc.
- **Bài học:** “nhân bản” phải tạo bản giống hệt ở ngay cạnh. Xoá thứ không khôi phục được phải hỏi lại.

## Dữ liệu thử

### L-20 · Dữ liệu mẫu giả che lấp lỗi thật
- **Vấn đề:** ảnh demo là file 2 byte, nên mọi ảnh đều "lỗi đọc" và luồng EXIF chưa từng được thử qua giao diện.
- **Khắc phục:** `srs_core::testdata::jpeg_with_exif` tạo JPEG hợp lệ có EXIF (dùng writer của kamadak-exif); thêm test `reads_exif_from_jpeg` và `examples/make_demo.rs`.
- **Bài học:** dữ liệu thử phải đủ thật để đi qua đường "thành công", không chỉ đường lỗi.

## Thiết kế Figma

### L-21 · Màn hình trống và nhãn xuống dòng trong Figma
- **Vấn đề:** vài khung dựng xong bị trống; nhãn điều hướng xuống dòng; nội dung tràn khung.
- **Khắc phục:** vẽ lại khung trống. Dùng font Medium cho nhãn điều hướng và cố định độ rộng. Dùng auto-layout với FILL/HUG đúng chỗ.
- **Bài học:** sau mỗi lần dựng khung, chụp ảnh kiểm tra. Đặt biến màu và thành phần trước rồi mới ráp màn hình.

## Release and CI

New entries are in English (project rule 2).

### L-29 · An MSVC build is not standalone by default
- **Problem:** the README promises one exe that runs on a clean Windows, which was true for the `windows-gnu` build. CI builds with MSVC, whose default output needs `VCRUNTIME140.dll`, and a clean Windows may not have it.
- **Fix:** link the C runtime statically in `.cargo/config.toml`. `smoke.ps1` fails if the exe mentions that DLL.
- **Lesson:** changing the toolchain changes what the exe depends on. Check promises like "nothing to install" in CI, not on a development machine that has everything installed.

### L-30 · A fixed width reserved for a control
- **Problem:** on the Settings screen, "As recorded / Local / UTC" covered the description next to it. The row always kept 200 px for the control, and three buttons are wider.
- **Fix:** `row` measures the control and gives the text what is left; when that is under 160 px the control moves to its own line. A test runs the row at several widths and checks that the two never overlap. The first version of the fix still started from the 200 px guess, so in a narrow window even small switches moved to their own line; the overlap test passed, and only a screenshot at 1100×680 showed it. The test now also checks *when* the control moves.
- **Lesson:** do not guess the width of translated text. Measure it, and look at the screen at the smallest window size: a test that only checks for the old bug does not notice a new one.

### L-31 · The app does not build on Linux as is
- **Problem:** `cargo test -p srs-app` fails in `winit` on Linux with "platform not supported", because eframe's `x11` and `wayland` features are off.
- **Fix:** add `--features eframe/x11` on the command line. `Cargo.toml` stays as it is, since users only get Windows builds.
- **Lesson:** a cloud session can check layout and logic on Linux, but only Windows CI counts as proof.

### L-32 · A layout test that could not fail
- **Problem:** the first test for L-30 passed for every width, including with a broken `row`. `ui.set_width` does not narrow a panel, so every case ran in a panel almost 10,000 px wide.
- **Fix:** give egui a real `screen_rect`, and assert the available width inside the test.
- **Lesson:** see a new test fail before trusting it: run it against the old code, and assert that its setup is what you think it is.

### L-33 · A GUI app that "hangs" on a CI machine
- **Problem:** in the first smoke test the app never closed and saved no picture. The log only said "did not finish".
- **Cause:** Mesa's `opengl32.dll` also needs `libglapi.dll`, which was not copied. After adding it, the same test passed. Windows most likely showed its missing-DLL message and waited for a click.
- **Fix:** copy all three DLLs. When a step times out, `smoke.ps1` now lists the open windows and saves a picture of the desktop.
- **Lesson:** a GUI failure is invisible in a text log. Save evidence on failure from the first version of the test. Keep slow builds and quick tests in separate CI jobs, so a failed test does not cost a rebuild.

### L-34 · A cloud session can push branches but not tags
- **Problem:** `git push origin v0.1.0` from a Claude Code cloud session failed with `HTTP 403` and "Everything up-to-date", although pushing `develop` and `main` worked. The last line looks like success; `git ls-remote --tags origin` shows that the tag is not there.
- **Fix:** the project owner creates the tag on the green `main` commit, from their own machine or from GitHub's *Releases → Draft a new release* page, which `release.yml` then fills with files and notes. The GitHub API refuses the session too (`HTTP 403`), even with the owner's approval.
- **Lesson:** plan the tag as the owner's step, and check the remote after a push instead of trusting its last line.

## Folders, command line and Explorer menu

### L-35 · The newest run was not first
- **Problem:** a test took `runs()[0]` as the newest run and sometimes got another one.
- **Cause:** the list was sorted by run id, which is precise to the second only.
- **Fix:** sort by `created`.
- **Lesson:** an identifier that contains a time is not an ordering. Sort by the real time.

### L-36 · Undo skipped files inside a renamed folder
- **Problem:** when a run renamed files *and* the folder they are in, undo said the files had changed and left them.
- **Cause:** undo looked for each file at the path written in the journal, but its folder had moved since. The bug was older than this work.
- **Fix:** undo maps every path through the folder renames of the run. Test `undo_follows_folders_renamed_in_the_same_run`.
- **Lesson:** a journalled path is only true at the moment it was written. Test combinations of features, not only each one alone.

### L-37 · Tests that never ran looked like tests that passed
- **Problem:** under Wine every test program crashed with `free(): invalid pointer`, and the filtered output showed no failures.
- **Cause:** Wine does not cope with the environment of a cloud session. The output filter only looked for failed tests.
- **Fix:** start Wine with `env -i` and only the variables it needs, and count the `test result` lines.
- **Lesson:** no failures is not a pass. Check that the expected number of tests ran.

### L-38 · 100 processes at once took the container down
- **Problem:** trying the Explorer menu with 100 processes under Wine used up the memory and the session's processes were killed.
- **Fix:** 12 processes locally; the test with 100 runs on Windows CI, and in the app tests as 100 threads.
- **Lesson:** estimate the memory of one process before starting many.

### L-39 · `mklink` reported success without creating the link
- **Problem:** a test about links in the destination failed under Wine as if the app followed links.
- **Cause:** Wine's `mklink /J` creates nothing and still exits with 0.
- **Fix:** the test helper checks that the link exists. Windows CI runs the real case.
- **Lesson:** check the setup of a test, not only its exit code (see also L-32).

### L-40 · An upgrade could undo the user's choices
- **Problem:** Inno Setup remembers the tasks of the previous install. After switching the Explorer menu off in Settings, the next upgrade would have switched it on again.
- **Fix:** `UsePreviousTasks=no`, with `checkedonce` for the menu: offered at the first install, and left alone after that.
- **Lesson:** when a setting can change in two places, decide which one wins and check the upgrade path.

### L-41 · Clippy passed here and failed on CI
- **Problem:** `clippy -D warnings` was clean in the cloud session and failed on CI.
- **Cause:** the container had an older Rust than CI, which installs the newest stable version, and newer versions have more rules.
- **Fix:** install the version that CI prints and lint with that one.
- **Lesson:** compare tool versions before trusting a local check.

### L-42 · Messages that existed in Vietnamese only
- **Problem:** in English mode, read errors, preset names and damaged-file messages were still Vietnamese. The command line made it obvious.
- **Cause:** `tr(vi, en)` lived in the app, so the engine returned single-language strings.
- **Fix:** the language switch moved into the engine (`lang.rs`). `tests/english.rs` fails when a message contains Vietnamese letters in English mode.
- **Lesson:** a rule like "all text goes through `tr`" holds only where a test checks it.

### L-43 · Dark lines between the panels
- **Problem:** a black line ran along the sidebar and under the top bar in the light theme.
- **Cause:** in egui 0.31 the stroke of a `Frame` is added to its size. A panel of exactly 250 px with a 1 px stroke took 252 px, but was clipped at 250, so the background of the window showed through.
- **Fix:** panels have no stroke; they draw their own separator line. `clear_color` is the canvas colour, so a gap can never be black again.
- **Lesson:** when a line has a colour that is in no palette, read the pixel. It told at once that nothing was painted there.

### L-44 · Controls of five different heights
- **Problem:** text fields were 20–24 px high next to drop-downs of 30 and buttons of 34 and 36. Badges were 18 or 33 px, depending on the row they were in.
- **Cause:** every call site used egui's defaults or its own number. egui's `TextEdit` ignores `interact_size`, and a `Frame` inside a horizontal layout grows to `interact_size`.
- **Fix:** `theme::input`, `input_area`, `number`, `choices`, `tokens`, `badge` and `CONTROL_H`; no screen creates a `TextEdit` or `DragValue` of its own any more. Test `controls_have_one_height`.
- **Lesson:** sizes belong in the theme. `TextEdit` reports only the part inside its margin, so measure it with `theme::input_rect`.

### L-45 · Symbols that Segoe UI does not have
- **Problem:** "＋" and "␠" were shown as empty boxes.
- **Fix:** icons from the icon font (`theme::icon_label`) or plain words.
- **Lesson:** do not type symbols into the text of a button. Look at the screenshots for empty boxes.

### L-46 · A title bar of our own stops working behind a dialog
- **Problem:** egui blocks everything below a `Modal`. Window buttons in a normal panel would be dead while a dialog is open.
- **Fix:** the buttons and the moving area are in a layer above the dialogs (`Order::Tooltip`). Test `the_three_buttons_work_even_behind_a_dialog`.
- **Lesson:** whatever replaces a part of Windows has to work in every state of the app, not only in the normal one.

### L-47 · The status column disappeared in a small window
- **Problem:** at the smallest window size the file table ran under the side panel: the status column, one of the statistics and the end of long texts could not be seen.
- **Cause:** the smallest widths of the columns added up to more than the room there is (about 410 px), and egui keeps the widths of resizable columns when the window gets smaller. A table that is too wide also widens everything below it.
- **Fix:** narrow tables leave out the folder column, and the widths are reset when the available width changes (`theme::width_changed`). Test `the_file_table_fits_also_after_the_window_got_smaller`.
- **Lesson:** take screenshots at the smallest size as well, and also after making a large window smaller; starting small does not show this.

### L-48 · A test that waited 30 ms for a worker thread
- **Problem:** `a_damaged_file_is_tried_once_until_it_changes` failed once, while a release build kept all processor cores busy.
- **Cause:** it gave the worker thread a fixed 30 ms and then expected the result.
- **Fix:** it now waits until the file was tried, and only then goes on for a while to see that it is not tried again.
- **Lesson:** wait for the event, not for a time. A fixed pause is only right for proving that something does *not* happen.

### L-49 · A card upside down in the sidebar
- **Problem:** in the note at the bottom of the sidebar the title stood below its text, and a second card above it grew over the whole free height.
- **Cause:** `Layout::bottom_up` is inherited by everything inside, so the contents are also placed from the bottom up, and a nested `vertical` takes all the height.
- **Fix:** a `TopBottomPanel::bottom` inside the sidebar; its contents use the normal direction.
- **Lesson:** use `bottom_up` for single widgets only.

### L-50 · A scripted run closed the app in the middle of its last step
- **Problem:** the trial of the update ended with the old version: the plan had taken its last picture during the download and then closed the app.
- **Fix:** `update` as the last step takes no picture before it is done.
- **Lesson:** try an update with a slow server as well. With a fast one everything was over before the picture was due, and the test passed by luck.

### L-51 · Renaming an app that updates itself
- **Problem:** v0.1.0 looks for updates under the old repository address and for files with the old name. Simply renaming everything would have left every v0.1.0 without updates, with an Explorer menu and a desktop icon that point to a deleted program.
- **Fix:** releases also carry the files under the old name (`UPD-8`), the installer replaces the old program, shortcuts and menu entry, and `smoke.ps1` lets the real v0.1.0 update itself.
- **Lesson:** before renaming, list what copies already out there read: addresses, file names, registry, folders. Test with the version that was really released, not with today's code.
