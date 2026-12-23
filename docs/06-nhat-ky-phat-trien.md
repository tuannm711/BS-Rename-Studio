# 06 · Nhật ký phát triển

Ghi lại quá trình chuyển Smart Rename Studio từ C#/WPF v3.19 sang Rust v4.0.

## Giai đoạn 0: Tiếp nhận dự án

- Giải nén `Smart_Rename_Studio_M5_StagingCandidateDisk_Candidate_v3.19.zip` vào `src_v3.19/`. Đọc báo cáo v3.19 và log kiểm thử.
- v3.19 đã có mô hình an toàn đầy đủ: không ghi đè, staging qua tên tạm, nhật ký, hoàn tác có điều kiện, ghép Excel an toàn với công thức.
- Thử build bản C# thì máy không có .NET SDK. Đây là một lý do để chọn viết lại bằng Rust, cho ra một exe độc lập.

## Giai đoạn 1: Thiết kế giao diện trên Figma

- Ban đầu phác trên canvas Design của claude-artifacts. Theo yêu cầu "vẽ bằng Figma để người khác cùng tham gia", toàn bộ thiết kế được chuyển sang tệp Figma `W5RX3uRjj2EB3QNOysajCm`.
- Dựng **biến màu** (collection "Sáng · tươi") và section **Thành phần**, gồm nút, chip, badge, thẻ, mục điều hướng.
- Vẽ 6 màn hình chính: Đổi tên nhanh, Nâng cao, Metadata, Ghép Excel, Kiểm tra & thực hiện, Lịch sử.
- Bổ sung yêu cầu **"đẹp, dễ nhìn, dễ sử dụng, tươi sáng, trẻ trung, năng động"**:
  - nền ánh tím, màu nhấn tím điện;
  - mỗi mục điều hướng có ô màu riêng;
  - thẻ bo góc lớn, chip tròn.
- **Chủ động đề xuất và vẽ thêm**: 07 Bộ mẫu, 08 Cài đặt, và các màn [Đề xuất] 09 Workspace trống, 10 Đang thực hiện, 11 Kết quả, 12 Xác nhận hoàn tác.
- Sửa lỗi bản vẽ:
  - màn hình trống phải vẽ lại;
  - nhãn điều hướng bị xuống dòng (đổi sang font Medium và cố định độ rộng);
  - một số chỗ tràn khung.

## Giai đoạn 2: Lõi `srs-core`

Viết theo thứ tự phụ thuộc:

1. `model`, `names`, `template`;
2. `metadata/*`;
3. `rules`;
4. `fsops`, `plan`, `journal`, `exec`;
5. `history`, `scan`, `mapping`, `preset`, `settings`, `workspace`, `preview`.

Ghi chú:

- Ở mỗi module, viết test trước khi chuyển sang module kế tiếp.
- Lỗi gặp phải trong giai đoạn này (xem lesson learned): calamine thiếu feature `dates`, serde_json không hỗ trợ `i128`, test bảng mã Windows-1258, bộ đếm đánh số dùng chung.
- Kết thúc giai đoạn với 68 test xanh.

## Giai đoạn 3: Ứng dụng `srs-app`

- Kiến trúc:
  - luồng UI chỉ vẽ;
  - mọi I/O chạy ở `jobs` và trả kết quả qua mpsc;
  - xem trước có debounce và đếm thế hệ;
  - bảng ảo hoá.
- `theme.rs` chuyển bảng màu và thành phần từ Figma sang egui. Dùng font hệ thống Segoe UI, Segoe Fluent Icons và Cascadia Mono.
- Viết đủ 8 màn hình và các hộp thoại: tiến trình, kết quả, xác nhận hoàn tác/tiếp tục, xoá danh sách, lưu mẫu, mục bị bỏ qua.
- Biên dịch được ngay lần đầu. Dọn cảnh báo (`float_literal_f32_fallback`, mã thừa) xuống còn 0.

## Giai đoạn 4: Chạy thử thật và sửa lỗi

- Không chụp được cửa sổ OpenGL bằng `PrintWindow` hay `CopyFromScreen`. Viết `shot.rs` để app tự chụp chính nó và tự chạy kịch bản thao tác.
- Lỗi tìm ra khi chạy thật, đã sửa:
  1. Đường dẫn dạng `C:/a/b` (dấu `/`) cộng tiền tố `\\?\` làm Windows báo "không tìm thấy file". Giờ `long_path` chuẩn hoá đường dẫn trước bằng `std::path::absolute`.
  2. Thẻ ở màn Bộ mẫu bị dựng chữ theo chiều dọc. Nguyên nhân là `Frame` thừa hưởng layout ngang của hàng chứa nó; đã thêm `ui.vertical`.
  3. Ô tìm kiếm trên thanh trên đè lên chip "Nguồn tên". Giờ độ rộng ô tính theo chỗ còn trống và ô được ẩn khi quá hẹp.
  4. Sau khi hoàn tác, màn Lịch sử vẫn báo "ở tên mới". Thêm `location_after` và `counts_after` để tính cả lần hoàn tác, kèm test.
  5. Sau khi đổi tên, danh sách mất thứ tự. Giờ danh sách được sắp xếp lại trong từng thư mục, giống thứ tự lúc quét.
  6. Ô đánh dấu của egui bị vẽ thành hình tròn mờ, khó nhìn. Viết widget `Check` (ô vuông, tick trắng trên nền accent) và công tắc `toggle` cho Cài đặt.
  7. Số lớn (20.000) làm nhãn thanh bên bị cắt và ô thống kê xuống dòng hoặc tràn. Badge giờ hiển thị kiểu `20k`; ô thống kê để số trên, nhãn dưới và chia đều độ rộng.
- Dữ liệu demo cũ là file giả 2 byte, nên hiện "lỗi đọc" (đúng). Đã thêm `testdata::jpeg_with_exif` và `examples/make_demo.rs` để tạo ảnh có EXIF thật. Bộ mẫu "Ảnh theo ngày chụp" đổi đúng `IMG_0001.JPG → 20240501_002.jpg`.
- Các luồng đã chạy thật trên đĩa và kiểm tra kết quả:
  - đổi tên nhanh;
  - ghép CSV;
  - bộ mẫu EXIF;
  - hoàn tác từ hộp kết quả và từ Lịch sử;
  - lưu/mở workspace;
  - giao diện tối và tiếng Anh;
  - 20.000 file (đổi tên 27,9 s, hoàn tác tương đương).
- `cargo clippy --workspace --all-targets` sạch. 71 test xanh.

## Giai đoạn 5: Tài liệu

- `README.md`, `docs/01…08`, `build.ps1`, ảnh chụp trong `docs/images` (nén lại từ khoảng 11 MB xuống khoảng 0,4 MB mỗi ảnh).

## Giai đoạn 6: Kiểm chứng toàn bộ chức năng

Mục tiêu: mọi chức năng trong thiết kế đều phải được **chạy thật** qua giao diện, không chỉ qua test của lõi.

- Các nút dùng hộp thoại chọn file (Xuất báo cáo, Xuất/Nhập JSON mẫu) được tách thành hàm nhận đường dẫn (`export_report_to`, `export_preset_to`, `import_presets_from`). Nhờ vậy kịch bản tự động gọi được đúng đoạn mã mà nút gọi.
- Thêm các bước kịch bản: `runlive`, `stop`, `exportxlsx`, `exportcsv`, `exportpreset`, `importpreset`, `selint`, `selroot`, `selresume`, `selfirst`, `inspect`, `reconcile`, `histresume`.
- Chạy thật trên 20.000 file:
  1. **Tắt ngang** (kill process) giữa lúc đổi tên → mở lại → lần chạy bị khoá ở trạng thái *Gián đoạn* → Đối chiếu → Ghi nhận → Tiếp tục → đủ 20.000 file, số thứ tự 1…20.000 không trùng.
  2. Hoàn tác từ lần gốc → cả 20.000 file về đúng tên, đúng nội dung, đúng thư mục (0 sai lệch).
  3. Bấm **Dừng sau mục hiện tại** → dừng ở 1.135 file → Tiếp tục → 20.000 file.
- **Lỗi tìm ra và đã sửa:**
  - Sau khi tiếp tục, lần chạy gốc vẫn báo phần đã tiếp tục là "ở tên cũ", và nút Hoàn tác ở lần gốc chỉ hoàn tác phần của chính nó. Thêm khái niệm **chuỗi lần chạy** (`follow_ups`, `locations_after`), kèm test `interrupted_then_resumed_then_undone_as_one_chain`.
  - Màn Lịch sử tính vị trí O(n²) mỗi khung hình với lần chạy lớn. Chuyển sang bản đồ vị trí O(n) và cache theo lựa chọn.
  - Thẻ "Kết quả đối chiếu" trống khi không có bước nào chưa rõ. Giờ có câu giải thích.
- Kết quả: 72 test xanh, clippy `-D warnings` sạch. Ma trận kiểm chứng nằm ở [05-xay-dung-va-kiem-thu.md](05-xay-dung-va-kiem-thu.md#6-ma-trận-kiểm-chứng-chức-năng).

## Giai đoạn 7: Thử bằng thao tác thật

Mục tiêu: chạy những phần mà kịch bản tự động không chạm tới, bằng chuột, bàn phím và hộp thoại Windows thật trên bản release. Gồm kéo thả, mọi hộp thoại chọn file/thư mục, bộ mẫu, file đang mở trong Excel/Word, file bị sửa sau khi xem trước. Quy trình nằm ở [05 · mục 7](05-xay-dung-va-kiem-thu.md#7-kiểm-thử-bằng-thao-tác-thật-chuột-bàn-phím-hộp-thoại-windows).

- **Chạy đúng ngay:** kéo thả thư mục (OLE), Thêm file (chọn nhiều), Thêm thư mục, Lưu/Mở workspace, Lưu thành mẫu (tên có dấu), Nhân bản/Xuất/Nhập mẫu, Chọn bảng Excel/CSV, Hoàn tác ngay. File mở trong **Excel thật** bị bỏ qua đúng lý do và không hỏng gì.
- **Lỗi tìm ra và đã sửa:**
  - **Ngôi sao yêu thích không bấm được.** Các nút Bật/Lên/Xuống/Nhân bản/Xoá trên thẻ quy tắc nâng cao cũng vậy. Thẻ gọi `response.interact(Sense::click())` *sau* khi vẽ nội dung, nên khung thẻ đè lên và nuốt click của nút con. Thêm `theme::click_card` (dùng `UiBuilder::sense`, đăng ký vùng click *trước* nội dung) cho thẻ mẫu, thẻ quy tắc, dòng lịch sử. Thêm 2 test egui headless bơm sự kiện chuột thật (L-25).
  - **File bị bỏ qua vì “đổi sau khi xem trước” bị bỏ qua mãi.** App vẫn giữ kích thước/ngày giờ cũ của file. Giờ sau mỗi lần chạy, file bị bỏ qua hoặc lỗi được đọc lại từ đĩa (`refresh_entries`), metadata được trích lại, và xem trước được tính lại. Hộp kết quả có thêm câu hướng dẫn bước tiếp theo (L-26).
  - **Nhân bản bước quy tắc** đặt bản sao ở cuối và luôn *bật*, dù bản gốc đang tắt. Giờ bản sao nằm ngay sau bản gốc và giữ nguyên mọi thiết lập (`AdvUi::duplicate`, có test).
  - **Xoá mẫu không hỏi lại** và mất luôn. Thêm hộp xác nhận “Xoá mẫu?” (gợi ý Xuất JSON trước), đồng thời gỡ mẫu khỏi danh sách yêu thích.
  - **Hộp thoại chọn thư mục luôn mở ở Documents.** `App::file_dialog()` mở ở cạnh thư mục đầu vào gần nhất, hoặc workspace đang mở / mở gần nhất.
  - Số file của workspace gần đây luôn ghi 0 khi mở lại. Giờ cập nhật sau khi quét xong.
- Kết quả: 75 test xanh (71 lõi + 4 app), clippy `-D warnings` sạch, bản release 11,8 MB.

## Phase 8: First public release, v0.1.0

- Checked the state of the project and wrote the overall specification, [10-spec.md](10-spec.md). The public version numbering starts at 0.1.0; "4.0" was the working name.
- Set the project rules in [CLAUDE.md](../CLAUDE.md): work on `develop`, release from `main`, documentation in English, every problem recorded in document 07.
- Release work: Windows CI, static C runtime, icon and version information in the exe, per-user installer with `.srsw` association, opening paths from the command line, release workflow.
- Fixed: text covered by the buttons on the Settings screen (L-30); `build.ps1` failing with a MinGW gcc on PATH (L-02).

- The owner then asked for all planned work in this one version. Added, in this order:
  1. the final check before a run (`batch.rs`) and the run lock (`lock.rs`) in the engine, and journal format 2;
  2. moving files into folders by a template, with undo of the created folders;
  3. the command line `srs`;
  4. the Explorer menu, with one window for a selection of any size;
  5. thumbnails on the Metadata screen;
  6. the installer in Vietnamese, with the menu and PATH options, and code signing that waits for a certificate;
  7. English texts for every message of the engine.
- Fixed on the way: undo skipped files whose folder was renamed in the same run (L-36).
- Checked: all tests on Windows CI; 20,000 files with a forced kill, then reconcile, resume and undo; the real programs and the installer in `smoke.ps1`.

## What could come next

Nothing is planned. Open points are in [10-spec.md](10-spec.md): the `LICENSE` holder, a signing
certificate, and the Figma file, which does not show the new screens yet.
