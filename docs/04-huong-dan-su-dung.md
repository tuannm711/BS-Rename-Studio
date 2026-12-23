# 04 · Hướng dẫn sử dụng

> Nguyên tắc chung: **chưa có file nào bị đổi cho đến khi bạn bấm "Đổi tên N mục" ở màn Kiểm tra & thực hiện.** Mọi thứ trước đó chỉ là xem trước.

## 1. Bắt đầu

1. Mở `SmartRenameStudio.exe`.
2. Thêm file bằng một trong hai cách:
   - **kéo thả** thư mục hoặc file vào cửa sổ;
   - bấm **Thêm thư mục** / **Thêm file**.
3. Thanh dưới cùng hiện số mục và số file **sẽ đổi**. Bấm vào chip lọc (Tất cả, Sẽ đổi, Cảnh báo, Lỗi, Chờ/bỏ qua) để lọc bảng.
4. Ô **Tìm** ở thanh trên lọc theo tên hoặc thư mục.
5. Bỏ tick ở cột đầu của một dòng để **loại file đó** khỏi lần chạy. Bấm chuột phải vào dòng để: Mở thư mục chứa, Loại khỏi / Đưa lại vào lần chạy, Xoá khỏi danh sách.

Thử nhanh với dữ liệu mẫu:

```powershell
cargo run -p srs-core --example make_demo -- D:\SRS-Demo
```

Lệnh này tạo `D:\SRS-Demo\Ảnh Huế` (ảnh có EXIF thật, file text) và `D:\SRS-Demo\bang-ma.csv`.

## 2. Đổi tên nhanh

Chọn thao tác ở bảng bên phải:

| Thao tác | Ví dụ |
|---|---|
| Tìm & thay | `IMG_` → `Hue_`; có tuỳ chọn phân biệt hoa/thường, regex (`$1`, `$2`…), chỉ thay lần đầu, áp dụng cho tên / đuôi / cả hai |
| Thêm chữ | tiền tố `2024_`, hậu tố `_final` |
| Đánh số | bắt đầu, bước, số chữ số, vị trí (trước/sau/thay cả tên), dấu nối, đếm lại theo thư mục |
| Hoa / thường | HOA, thường, Hoa Đầu Từ, Hoa đầu câu |
| Làm sạch | bỏ dấu tiếng Việt, gộp khoảng trắng, cắt khoảng trắng, thay ký tự Windows cấm, chuẩn Unicode NFC/NFD |
| Vào thư mục | chuyển file vào thư mục con theo mẫu, xem [mục 11](#11-move-into-folders) |
| Đuôi file | đổi thành chữ thường/HOA (luôn được phép), đặt đuôi mới hoặc bỏ đuôi (cần bật "Cho phép đổi phần mở rộng" trong Cài đặt) |

Tick **"Thêm số thứ tự sau bước này"** để đánh số ngay sau thao tác. **Mở trong Nâng cao** chuyển thao tác thành pipeline để chỉnh tiếp.

## 3. Quy tắc nâng cao

- **Thêm** một bước, rồi chọn loại quy tắc. Các bước chạy **từ trên xuống**; bước sau nhận tên do bước trước tạo ra.
- Mỗi thẻ có Bật/tắt, lên/xuống, nhân bản và xoá. **Nhân bản** tạo bản giống hệt (kể cả đang bật hay tắt), đặt ngay dưới bước gốc.
- **Điều kiện áp dụng** (mở rộng ở cuối form) giới hạn bước theo: loại file (Ảnh/Nhạc/Video/Tài liệu/Excel/Thư mục…), danh sách đuôi (`jpg, heic`), tên khớp mẫu glob (`IMG_*`), hoặc file phải có một trường metadata (ví dụ `Exif.DateTaken`).
- Chọn một file trong bảng để xem khung **Truy vết**: từng bước đã làm gì với file đó, và giá trị của từng trường trong mẫu tên.

## 4. Metadata & mẫu tên

- Cột **Metadata** cho biết số trường đọc được. Các nhãn có thể gặp:
  - *chỉ hệ thống*: loại file không có metadata bên trong;
  - *lỗi đọc*: file hỏng hoặc không đọc được.
- Chọn file để xem bảng trường. **Bấm vào một trường để chèn** vào mẫu tên.
- Mẫu tên ví dụ: `{Exif.DateTaken:yyyyMMdd|File.Modified}_{Counter:000}`. Mẫu này lấy ngày chụp, nếu không có thì dùng ngày sửa file, rồi thêm số thứ tự 3 chữ số. Cú pháp đầy đủ xem [08-tham-chieu.md](08-tham-chieu.md).
- **Khi thiếu dữ liệu** (sau khi đã thử hết giá trị dự phòng) có ba lựa chọn: *Báo lỗi, không đổi tên* (mặc định, an toàn nhất), *Giữ tên cũ (cảnh báo)*, hoặc *Bỏ qua file này*.
- Khung **Xem thử** hiện kết quả cho vài file đầu tiên.

## 5. Ghép Excel / CSV

1. **Nguồn:** chọn hoặc kéo thả tệp `.xlsx/.xls/.xlsm/.ods/.csv`.
   - Với Excel: chọn sheet và dòng tiêu đề.
   - Với CSV: chọn bảng mã (Tự động, UTF-8, UTF-16, Windows-1258, Windows-1252), dấu phân cách, và cho biết dòng đầu có phải tiêu đề không.
2. **Ghép cột:**
   - chọn **cột khoá** và cách so khớp: đường dẫn tương đối (`Ngày 1/IMG_0001.JPG`), tên file, hoặc tên không đuôi;
   - chọn **tên mới** lấy từ một cột hoặc từ mẫu, ví dụ `SP-{Table.Ma}_{File.BaseName}` (`Table.<tên cột>` lấy giá trị ô của dòng đó).

   Phần mềm ghép **chính xác**, không đoán.
3. **Kết quả:** mỗi dòng có trạng thái: Khớp, Không thấy file, Khoá trùng, Nhiều file khớp, Khoá trống, Tên mới trống, Có công thức (bị chặn mặc định), Trùng tên đích, Tên không hợp lệ.
   - **Xuất báo cáo** ra CSV hoặc XLSX.
   - Chỉ dòng "Khớp" và không lỗi khi kiểm tra ổ đĩa mới được đổi.

## 6. Kiểm tra & thực hiện

1. Xem 5 ô thống kê: *sẽ đổi tên, cảnh báo, lỗi — giữ nguyên, qua tên tạm, không đổi*. Lọc bảng nếu cần.
2. Tick **"Tôi đã xem lại N thay đổi"**.
3. Bấm **Đổi tên N mục**. Hộp tiến trình hiện ra, có nút **Dừng sau mục hiện tại**.
4. Hộp **Kết quả** hiện ra khi xong, kèm nút **Hoàn tác ngay** và **Xem lịch sử**.

Những file đang mở trong chương trình khác (ví dụ Excel, Word), hoặc đã thay đổi kể từ lúc quét, sẽ được **bỏ qua** và liệt kê lại kèm lý do. Chúng không bị đổi dở; các file khác vẫn đổi bình thường.

Để đổi nốt các file đó: đóng chương trình đang mở file, bấm **Xong**, rồi vào lại **Kiểm tra & thực hiện**. App đã tự đọc lại thông tin mới nhất của những file bị bỏ qua, nên chỉ cần xem lại và bấm đổi tên lần nữa.

## 7. Lịch sử & khôi phục

- Bên trái là danh sách lần chạy. Bên phải là chi tiết: số file đang ở tên mới / tên cũ / tên tạm, và bảng từng file.
- **Hoàn tác lần chạy**: hộp xác nhận cho biết bao nhiêu file sẽ trở về tên cũ và bao nhiêu file được giữ nguyên vì đã thay đổi.
- **Tiếp tục phần còn lại**: dùng cho lần chạy đã dừng giữa chừng hoặc bị gián đoạn (sau khi đã đối chiếu). Phần mềm đổi nốt những file còn ở tên cũ, đúng tên đích đã lên kế hoạch.
- Lần tiếp tục được tính là **một phần của lần chạy gốc**:
  - lần gốc hiển thị đủ số file đã đổi, kể cả phần do lần tiếp tục làm;
  - muốn trả lại tên cũ, bấm **Hoàn tác lần chạy** ở lần gốc, cả chuỗi sẽ được hoàn tác cùng lúc.
- Lần chạy **Bị gián đoạn** (thẻ đỏ): bấm **Đối chiếu ổ đĩa**, xem kết quả, rồi **Ghi nhận kết quả**. Sau đó mới hoàn tác hoặc tiếp tục được.
- **Mở nhật ký**: mở thư mục chứa tệp `.jsonl` của lần chạy.

## 8. Bộ mẫu

- Lọc theo nhóm, theo ★ Yêu thích, hoặc tìm kiếm.
- **Dùng mẫu này** (hoặc bấm đúp vào thẻ) nạp các bước vào Quy tắc nâng cao.
- Bấm ★ trên thẻ để đánh dấu yêu thích. Bấm vào chỗ trống của thẻ để xem chi tiết.
- **Lưu quy tắc hiện tại**, **Nhân bản**, **Xuất JSON**, **Nhập JSON** để chia sẻ mẫu với người khác.
- **Xoá mẫu** (chỉ mẫu của bạn) sẽ hỏi lại trước khi xoá. Muốn giữ một bản, hãy Xuất JSON trước.

## 9. Workspace

- Nút đĩa mềm ở thanh trên có các lệnh: Workspace mới, Mở…, Lưu (**Ctrl+S**), Lưu thành…, Quét lại thư mục, Xoá danh sách.
- **Ctrl+O** mở workspace. Có thể kéo thả tệp `.srsw` vào cửa sổ.
- Màn chào liệt kê các workspace gần đây. Có tuỳ chọn tự mở lại workspace gần nhất khi khởi động.

## 10. Cài đặt

Thay đổi được lưu ngay.

| Mục | Ghi chú |
|---|---|
| Ngôn ngữ | Tiếng Việt / English |
| Chủ đề | Sáng / Tối / Theo Windows |
| Màu nhấn | 5 màu |
| Ngày giờ có múi giờ | Như đã ghi / Giờ máy / UTC. Ngày không có múi giờ luôn giữ nguyên |
| Đọc toạ độ GPS | Tắt mặc định để bảo vệ quyền riêng tư |
| Chuẩn Unicode | NFC (mặc định), NFD, Giữ |
| Ký tự thay ký tự cấm | Mặc định `_` |
| Cho phép đổi phần mở rộng | Tắt mặc định; khi tắt, mọi thay đổi đuôi bị chặn ở bước xem trước |
| Giữ nhật ký | Số ngày, mặc định 90 |
| Explorer Windows | Bật/tắt mục trong menu chuột phải |
| Ảnh thu nhỏ | Cho JPEG và PNG ở màn Metadata |

## 11. Move into folders

Files a whole trip of photos into `2024\05`, or music into `Artist\Album`.

1. In *Quick rename* choose **Vào thư mục / Into folders**, or add that step in *Advanced rules*. The
   presets *Xếp ảnh theo năm và tháng* and *Xếp nhạc theo nghệ sĩ và album* do it in one click.
2. Type the folder. `\` starts a new level and fields work as in names:
   `{Exif.DateTaken:yyyy|File.Modified}\{Exif.DateTaken:MM|File.Modified}`.
3. Choose where the folders go: in the folder you added to the list, or in the folder each file is in.
4. Choose what happens when data is missing: report an error, leave the file where it is, or skip it.
5. *Review & run* lists the folders that will be created. Names can change in the same run.

Undo brings every file back and removes the folders that the run created. A folder that now holds
anything else stays. Files move within one drive only, and folders themselves are not moved.

## 12. Right-click menu in Explorer

Select files or folders, right-click, then **Đổi tên bằng Smart Rename Studio** (on Windows 11 under
*Show more options*). The whole selection opens in one window. If that window already holds work,
the app asks: add the files, replace the list, or ignore them.

The installer adds the entry. Switch it on or off under *Settings → Windows Explorer*, which also
works for the portable exe.

## 13. Command line

`srs.exe` comes with the installer. Tick *add to PATH* there to call it from any folder; otherwise use
its full path. It renames with a workspace or a preset saved in the app.

```powershell
srs preview --workspace D:\Photos\trip.srsw
srs rename  --preset sys.photo-folders --input D:\Photos\Inbox          # preview only
srs rename  --preset sys.photo-folders --input D:\Photos\Inbox --yes    # does it
srs history
srs undo run-20261223-051303-908a --yes
```

- **Nothing changes without `--yes`.**
- One file with an error stops the whole batch. `--skip-errors` renames the others.
- Runs appear in *History* in the app and can be undone there. Interrupted runs are reconciled in the app.
- `--json` prints the result for scripts ([11 · section 6](11-file-formats.md)).

| Exit code | Meaning |
|---|---|
| 0 | Done |
| 1 | An error; nothing was changed |
| 2 | Done, but some files were skipped or failed |
| 3 | Another run is in progress |

**Run it every night.** This files whatever arrived in the inbox at 22:00. Change the two paths:

```powershell
$srs = "$env:LOCALAPPDATA\Programs\Smart Rename Studio\srs.exe"
$job = New-ScheduledTaskAction -Execute $srs -Argument 'rename --preset sys.photo-folders --input "D:\Photos\Inbox" --yes --skip-errors'
Register-ScheduledTask -TaskName 'File photos' -Action $job -Trigger (New-ScheduledTaskTrigger -Daily -At 22:00)
```
