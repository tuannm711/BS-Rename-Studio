# Smart Rename Studio — M5 Candidate v3.19

**Ngày:** 2026-11-02  
**Trạng thái:** C# source candidate / CHƯA nghiệm thu Windows / CHƯA chạy .NET 10 build hoặc xUnit.

## Mục tiêu

Giải quyết phần còn thiếu của v3.18 đối với đổi tên hoán đổi/vòng có sử dụng vị trí tạm. v3.18 chỉ đối chiếu được các bước đổi tên trực tiếp; các bước `StageInReservedSlot` và `FinalizeReservedSlot` không có đường dẫn vật lý trong lịch logic.

## Các thành phần được bổ sung

- `ReadOnlyStagingDiskReconciliationService` (Filesystem): đối chiếu trạng thái giả định khi dùng đúng các **tên tạm dự kiến**, không sửa file. Yêu cầu nhật ký Execution Evidence hợp lệ, mô phỏng prefix đã Verified, staging intent **Sealed**, digest và danh sách ứng viên khớp chính xác. Dựng danh sách chiếm chỗ sau các bước Verified, gồm nguồn, đích, tên tạm; kiểm tra File ID, size, mtime và các đường dẫn cha qua hai lần quan sát.
- `ReadOnlyStagingDiskReconciliationModels` (Domain): báo cáo hiện trạng, các dấu băm thông tin và cờ `CanAutomaticallyUndo/Recover/Resume` luôn `false`; `HasVerifiedExecutedStageBinding` luôn `false`.
- `M5StagingDiskReconciliationTests.cs`: 10 bài xUnit đã viết (chưa chạy) bao gồm swap sau stage, sau finalize, stage file bị thay thế/thất lạc, intent chưa seal, source/stage trùng tên, trạng thái thay đổi giữa hai lần quan sát, step chưa Verified, tên tạm đang bị chiếm và reparse parent.
- Python guard mới: 21 điều kiện mã nguồn, 7 cờ fail-closed, 9 ca mutation selftests.
- Python sandbox: 13 bài thực nghiệm trên file tạm riêng trong Linux, xác minh mô hình hoán đổi, chiếm đích, file mới có inode khác, vắng vị trí tạm, hành vi khi dừng giữa chừng. **Không phải test C# hoặc Windows File ID**.
- CI Windows và `verify-current-windows.ps1` cập nhật, ADR-044 và tài liệu tiến độ.

## Ranh giới an toàn

Điểm rất quan trọng: **intent ghi tên tạm dự kiến không phải bằng chứng thao tác thật đã dùng tên đó**. Dù báo cáo `MatchesCandidateHypothesisAtObservationTime` là `true`, vẫn **không** xác nhận được có một binding execution-time, không giữ handle/lock và không loại bỏ race/ABA. Báo cáo không cho phép Undo, Resume, Recovery hoặc đổi tên tự động. Chưa có Execution Engine hoạt động trên file người dùng. v3.18 strict direct-only checkpoint được giữ nguyên.

## Kiểm thử đã chạy

| Kiểm tra | Kết quả |
| --- | --- |
| 10 script kiểm tra nguồn M5 có liên quan | PASS |
| Source guard v3.19 | 21/21 conditions + 7 fail-closed flags |
| Source guard mutation tests | 9/9 PASS |
| Python sandbox thực nghiệm file tạm | 13/13 PASS |
| Python hồi quy v3.18 source mutation | 6/6 PASS |
| Python hồi quy v3.18 checkpoint | 10/10 PASS (5.440 prefix model observations) |
| Python hồi quy v3.17 interrupted Undo | 12/12 PASS (6.269 prefix model cases) |
| XML .NET project | 15 project parse OK |
| Python syntax | 65 script parse OK |
| Build .NET 10, C# xUnit | **CHƯA CHẠY** |
| WPF và Win32 File ID thực tế | **CHƯA CHẠY** |

Các con số Python không chứng minh C# hoạt động. Cần chạy `Verify-on-Windows.cmd` trên máy Windows có .NET 10 SDK, PowerShell 7 và Python 3 để lấy build/xUnit/TRX, sau đó mới sửa các lỗi build/runtime thực tế.

## Bước sau v3.19

1. Chạy Windows build và hai xUnit suites (bắt buộc trước khi chấp nhận milestone).
2. Thiết kế/ghi nhật ký execution-time **physical stage path + Windows File ID** cho đúng từng bước, bảo đảm không ghi đè, xử lý crash windows/uncertain results.
3. Chỉ sau đó triển khai Batch Execution Engine, Undo/Recovery thật và nghiệm thu M6/M7 (installer/portable).

**Phạm vi V1 + V2 hợp nhất** (Metadata EXIF/RAW/HEIC, audio, video, PDF/Office, Excel/CSV mapping) giữ nguyên.
